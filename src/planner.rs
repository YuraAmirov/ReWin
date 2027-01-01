//! Turns explicit user choices into a readable plan, and a confirmed step into an approval.
//!
//! The executor accepts only an [`ApprovedInstall`]. The one way to get that value is
//! [`Confirmation::approve`], it cannot be cloned, and running it consumes it. Every change
//! therefore needs its own confirmation.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    catalog::{Alternative, Catalog, Elevation, HttpsUrl, PackageId, PackageVersion, Risk},
    install_options::{InstallChoices, InstallOption},
    platform::SystemInfo,
    winget::{self, Preflight, VerifiedPackage},
};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ChoiceError {
    #[error("{feature}/{alternative} is not in this version's catalog")]
    Unknown {
        feature: String,
        alternative: String,
    },
    #[error("ReWin does not offer to install {0}")]
    NotInstallable(String),
    #[error("the installer option \"{}\" does not belong to this app", .0.label())]
    OptionNotOffered(InstallOption),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub alternative: String,
    /// Installer options the user turned on.
    pub options: BTreeSet<InstallOption>,
}

/// The alternatives the user picked, at most one per feature.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selections(BTreeMap<String, Choice>);

impl Selections {
    pub fn choose(
        &mut self,
        catalog: &Catalog,
        feature_id: &str,
        alternative_id: &str,
    ) -> Result<(), ChoiceError> {
        let Some((_, alternative)) = catalog.find(feature_id, alternative_id) else {
            return Err(ChoiceError::Unknown {
                feature: feature_id.to_owned(),
                alternative: alternative_id.to_owned(),
            });
        };
        if alternative.installable_package().is_none() {
            return Err(ChoiceError::NotInstallable(alternative.name.clone()));
        }
        if self.chosen(feature_id) != Some(alternative_id) {
            let choice = Choice {
                alternative: alternative_id.to_owned(),
                options: BTreeSet::new(),
            };
            self.0.insert(feature_id.to_owned(), choice);
        }
        Ok(())
    }

    pub fn set_option(
        &mut self,
        catalog: &Catalog,
        feature_id: &str,
        option: InstallOption,
        on: bool,
    ) -> Result<(), ChoiceError> {
        let choice = self.0.get_mut(feature_id);
        let offered = choice.filter(|choice| {
            catalog
                .find(feature_id, &choice.alternative)
                .is_some_and(|(_, alternative)| alternative.install_options.contains(&option))
        });
        let choice = offered.ok_or(ChoiceError::OptionNotOffered(option))?;
        if on {
            choice.options.insert(option);
        } else {
            choice.options.remove(&option);
        }
        Ok(())
    }

    pub fn clear(&mut self, feature_id: &str) {
        self.0.remove(feature_id);
    }

    pub fn chosen(&self, feature_id: &str) -> Option<&str> {
        self.0.get(feature_id).map(|c| c.alternative.as_str())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Choice)> {
        self.0.iter().map(|(f, c)| (f.as_str(), c))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The kinds of change ReWin can make.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationKind {
    InstallWingetPackage,
}

#[derive(Debug, Clone)]
pub struct PlanStep {
    pub feature_id: String,
    pub feature_name: String,
    pub windows_component: String,
    pub alternative_name: String,
    pub operation: OperationKind,
    pub package_id: PackageId,
    pub repository_url: HttpsUrl,
    pub risk: Risk,
    pub elevation: Elevation,
    pub impact: Vec<String>,
    pub options: InstallChoices,
    /// Unmet prerequisites. The step cannot be confirmed while any remain.
    pub blockers: Vec<String>,
}

pub fn uninstall_command(package_id: &PackageId) -> String {
    format!("winget uninstall --id {package_id} --exact")
}

pub fn rollback_instructions(name: &str, package_id: &PackageId) -> String {
    let command = uninstall_command(package_id);
    format!(
        "ReWin cannot undo this for you. To remove {name}, uninstall it in Windows Settings > \
         Apps > Installed apps, or run: {command}. Its settings, \
         its data and any shared components installed with it may remain."
    )
}

pub fn build_plan(
    catalog: &Catalog,
    selections: &Selections,
    system: &SystemInfo,
) -> Vec<PlanStep> {
    selections
        .iter()
        .filter_map(|(feature_id, choice)| {
            let (feature, alternative) = catalog.find(feature_id, &choice.alternative)?;
            Some(PlanStep {
                feature_id: feature.id.clone(),
                feature_name: feature.name.clone(),
                windows_component: feature.windows_component.name.clone(),
                alternative_name: alternative.name.clone(),
                operation: OperationKind::InstallWingetPackage,
                package_id: alternative.installable_package()?.clone(),
                repository_url: alternative.repository_url.clone(),
                risk: alternative.risk,
                elevation: alternative.elevation,
                impact: alternative.notes.clone(),
                options: InstallChoices::new(&alternative.install_options, &choice.options),
                blockers: blockers(alternative, system),
            })
        })
        .collect()
}

fn blockers(alternative: &Alternative, system: &SystemInfo) -> Vec<String> {
    let supported = &alternative.supported_windows;
    let mut blockers = Vec::new();
    if system.build < supported.min_build {
        blockers.push(format!(
            "Needs Windows build {} or later. This PC has build {}.",
            supported.min_build, system.build
        ));
    }
    match system.architecture {
        Some(architecture) if supported.architectures.contains(&architecture) => {}
        Some(architecture) => {
            blockers.push(format!("Not reviewed for {} PCs.", architecture.label()));
        }
        None => blockers.push("ReWin does not recognize this PC's processor type.".to_owned()),
    }
    if !system.winget_available {
        blockers.push(
            "Windows Package Manager (winget) was not found. Install \"App Installer\" from the \
             Microsoft Store, then restart ReWin."
                .to_owned(),
        );
    }
    blockers
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NotReady {
    #[error("a prerequisite is not met")]
    Blocked,
    #[error("the package has not been verified")]
    NotVerified,
}

/// A change waiting for the user's decision.
#[derive(Debug)]
pub struct Confirmation {
    step: PlanStep,
    package: VerifiedPackage,
}

impl Confirmation {
    pub fn request(step: &PlanStep, preflight: &Preflight) -> Result<Self, NotReady> {
        if !step.blockers.is_empty() {
            return Err(NotReady::Blocked);
        }
        match preflight {
            Preflight::Ready(package) if package.id() == &step.package_id => Ok(Self {
                step: step.clone(),
                package: package.clone(),
            }),
            _ => Err(NotReady::NotVerified),
        }
    }

    pub fn step(&self) -> &PlanStep {
        &self.step
    }

    pub fn version(&self) -> &PackageVersion {
        self.package.version()
    }

    /// The exact command that will run, for display only.
    pub fn command_preview(&self) -> String {
        let (id, version) = (self.package.id(), self.package.version());
        let args = winget::install_args(id, version, &self.step.options);
        format!("winget {}", args.join(" "))
    }

    /// Call only in direct response to the user confirming this change.
    pub fn approve(self) -> ApprovedInstall {
        ApprovedInstall {
            step: self.step,
            package: self.package,
        }
    }
}

/// Permission to make one change once. Deliberately not `Clone`.
#[derive(Debug)]
pub struct ApprovedInstall {
    step: PlanStep,
    package: VerifiedPackage,
}

impl ApprovedInstall {
    pub fn step(&self) -> &PlanStep {
        &self.step
    }

    pub fn version(&self) -> &PackageVersion {
        self.package.version()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Architecture;

    fn sharex_step(system: &SystemInfo) -> PlanStep {
        let catalog = Catalog::embedded().unwrap();
        let mut selections = Selections::default();
        selections
            .choose(&catalog, "workflow.screenshots", "sharex")
            .unwrap();
        build_plan(&catalog, &selections, system).remove(0)
    }

    fn ready(id: &str) -> Preflight {
        Preflight::Ready(VerifiedPackage::for_tests(id, "1.0"))
    }

    #[test]
    fn nothing_is_planned_until_the_user_chooses() {
        let catalog = Catalog::embedded().unwrap();
        let system = SystemInfo::for_tests();
        assert!(build_plan(&catalog, &Selections::default(), &system).is_empty());
    }

    #[test]
    fn research_only_and_unknown_entries_cannot_be_chosen() {
        let catalog = Catalog::embedded().unwrap();
        let mut selections = Selections::default();
        assert!(matches!(
            selections.choose(&catalog, "shell.taskbar", "explorerpatcher"),
            Err(ChoiceError::NotInstallable(_))
        ));
        assert!(matches!(
            selections.choose(&catalog, "workflow.screenshots", "vlc"),
            Err(ChoiceError::Unknown { .. })
        ));
        assert!(selections.is_empty());
    }

    #[test]
    fn installer_options_start_off_and_must_belong_to_the_app() {
        let step = sharex_step(&SystemInfo::for_tests());
        assert!(step.options.iter().all(|(_, on)| !on));

        let catalog = Catalog::embedded().unwrap();
        let mut selections = Selections::default();
        let (feature, option) = ("workflow.screenshots", InstallOption::SharexPrintScreen);
        assert!(
            selections
                .set_option(&catalog, feature, option, true)
                .is_err()
        );
        selections.choose(&catalog, feature, "sharex").unwrap();
        selections
            .set_option(&catalog, feature, option, true)
            .unwrap();
        let other = InstallOption::DittoStartWithWindows;
        assert_eq!(
            selections.set_option(&catalog, feature, other, true),
            Err(ChoiceError::OptionNotOffered(other))
        );
        let plan = build_plan(&catalog, &selections, &SystemInfo::for_tests());
        let on: Vec<_> = plan[0].options.iter().filter(|(_, on)| *on).collect();
        assert_eq!(on, [(option, true)]);
    }

    #[test]
    fn unmet_prerequisites_block_confirmation() {
        let good = SystemInfo::for_tests();
        let unsupported = [
            SystemInfo {
                build: 19045,
                ..good.clone()
            },
            SystemInfo {
                architecture: Some(Architecture::Arm64),
                ..good.clone()
            },
            SystemInfo {
                architecture: None,
                ..good.clone()
            },
            SystemInfo {
                winget_available: false,
                ..good
            },
        ];
        for system in unsupported {
            let step = sharex_step(&system);
            assert_eq!(step.blockers.len(), 1, "{system:?}");
            assert_eq!(
                Confirmation::request(&step, &ready("ShareX.ShareX")).unwrap_err(),
                NotReady::Blocked
            );
        }
    }

    #[test]
    fn only_a_verified_matching_package_can_be_confirmed() {
        let step = sharex_step(&SystemInfo::for_tests());
        for preflight in [
            ready("Other.Package"),
            Preflight::AlreadyInstalled,
            Preflight::Failed("offline".into()),
        ] {
            assert_eq!(
                Confirmation::request(&step, &preflight).unwrap_err(),
                NotReady::NotVerified
            );
        }
        let confirmation = Confirmation::request(&step, &ready("ShareX.ShareX")).unwrap();
        assert!(
            confirmation
                .command_preview()
                .contains("--id ShareX.ShareX --exact --version 1.0")
        );
    }
}
