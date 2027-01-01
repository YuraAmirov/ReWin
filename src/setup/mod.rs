//! Optional steps after an install that only the user can finish in Windows.
//!
//! Each kind of step is one [`SetupStep`] in its own file. Steps read Windows' state and say where
//! the user can change it. They never change anything themselves. To add a kind, add a variant to
//! [`SetupStepSpec`], a file here, and a line in [`step`].

mod clipboard_history;
mod default_app;
mod print_screen;
mod search_settings;

use crate::{
    catalog::{FileType, SetupStepSpec},
    platform::{AppRegistration, Target},
};

/// The Windows state that steps can read.
pub trait WindowsSettings {
    /// The app that opens this file type, or `None` if there is none.
    fn default_app(&self, file_type: &FileType) -> Result<Option<DefaultApp>, String>;

    /// Finds an app that has its own page in the default apps settings.
    fn registered_app(&self, name: &str) -> Option<AppRegistration>;

    fn clipboard_history_enabled(&self) -> Result<bool, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultApp {
    pub name: String,
    /// The program's file name. Store apps may not have one.
    pub executable: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepStatus {
    Done,
    /// The user can still make this change. `current` says how things are now.
    Open {
        current: String,
    },
    Unknown {
        reason: String,
    },
}

trait SetupStep {
    fn title(&self) -> String;

    /// Something to do before opening Settings.
    fn first(&self) -> Option<String> {
        None
    }

    fn status(&self, windows: &dyn WindowsSettings) -> StepStatus;

    fn target(&self, windows: &dyn WindowsSettings) -> Target;
}

/// A step as it was when last checked, ready to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepView {
    pub title: String,
    pub first: Option<String>,
    pub status: StepStatus,
    pub target: Target,
}

pub fn check(specs: &[SetupStepSpec], windows: &dyn WindowsSettings) -> Vec<StepView> {
    specs
        .iter()
        .map(|spec| {
            let step = step(spec);
            StepView {
                title: step.title(),
                first: step.first(),
                status: step.status(windows),
                target: step.target(windows),
            }
        })
        .collect()
}

fn step(spec: &SetupStepSpec) -> Box<dyn SetupStep + '_> {
    match spec {
        SetupStepSpec::DefaultApp(app) => Box::new(default_app::DefaultAppStep(app)),
        SetupStepSpec::ClipboardHistoryOff => Box::new(clipboard_history::ClipboardHistoryOffStep),
        SetupStepSpec::PrintScreenKey => Box::new(print_screen::PrintScreenKeyStep),
        SetupStepSpec::SearchSettings => Box::new(search_settings::SearchSettingsStep),
    }
}

#[cfg(test)]
pub mod fake {
    use std::{collections::BTreeMap, sync::Mutex};

    use super::*;
    use crate::platform::RegistrationScope;

    /// Windows settings that a test can change while the app is running.
    #[derive(Default)]
    pub struct FakeWindows {
        pub defaults: Mutex<BTreeMap<&'static str, DefaultApp>>,
        pub registered: Vec<&'static str>,
        pub clipboard_history: Option<bool>,
    }

    impl FakeWindows {
        pub fn set_default(&self, file_type: &'static str, name: &str, executable: Option<&str>) {
            let app = DefaultApp {
                name: name.to_owned(),
                executable: executable.map(str::to_owned),
            };
            self.defaults.lock().unwrap().insert(file_type, app);
        }
    }

    impl WindowsSettings for FakeWindows {
        fn default_app(&self, file_type: &FileType) -> Result<Option<DefaultApp>, String> {
            let defaults = self.defaults.lock().unwrap();
            Ok(defaults.get(file_type.as_str()).cloned())
        }

        fn registered_app(&self, name: &str) -> Option<AppRegistration> {
            let found = self.registered.contains(&name);
            found.then(|| AppRegistration {
                scope: RegistrationScope::Machine,
                name: name.to_owned(),
            })
        }

        fn clipboard_history_enabled(&self) -> Result<bool, String> {
            self.clipboard_history
                .ok_or_else(|| "not available".to_owned())
        }
    }
}
