//! Export and import of the user's choices. A profile only selects entries. Each change still
//! goes through the plan and its own confirmation.

use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{catalog::Catalog, install_options::InstallOption, planner::Selections};

const SCHEMA_VERSION: u32 = 1;
const MAX_BYTES: u64 = 256 * 1024;

#[derive(Debug, Error)]
pub enum ProfileError {
    #[error("the file could not be read: {0}")]
    Io(#[from] io::Error),
    #[error("the file is too large to be a ReWin profile")]
    TooLarge,
    #[error("the file is not a ReWin profile: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("the profile uses version {0}, which this version of ReWin does not support")]
    SchemaVersion(u32),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    schema_version: u32,
    choices: Vec<Choice>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    feature: String,
    alternative: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    options: Vec<InstallOption>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Imported {
    pub selections: Selections,
    /// Choices that were left out, with the reason.
    pub skipped: Vec<String>,
}

pub fn export(selections: &Selections) -> serde_json::Result<String> {
    let choices = selections
        .iter()
        .map(|(feature, choice)| Choice {
            feature: feature.to_owned(),
            alternative: choice.alternative.clone(),
            options: choice.options.iter().copied().collect(),
        })
        .collect();
    serde_json::to_string_pretty(&Profile {
        schema_version: SCHEMA_VERSION,
        choices,
    })
}

pub fn import_file(path: &Path, catalog: &Catalog) -> Result<Imported, ProfileError> {
    let mut json = String::new();
    File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_string(&mut json)?;
    if json.len() as u64 > MAX_BYTES {
        return Err(ProfileError::TooLarge);
    }
    import(&json, catalog)
}

pub fn import(json: &str, catalog: &Catalog) -> Result<Imported, ProfileError> {
    let profile: Profile = serde_json::from_str(json)?;
    if profile.schema_version != SCHEMA_VERSION {
        return Err(ProfileError::SchemaVersion(profile.schema_version));
    }
    let mut selections = Selections::default();
    let mut skipped = Vec::new();
    for choice in profile.choices {
        if let Err(error) = selections.choose(catalog, &choice.feature, &choice.alternative) {
            skipped.push(error.to_string());
            continue;
        }
        for option in choice.options {
            if let Err(error) = selections.set_option(catalog, &choice.feature, option, true) {
                skipped.push(error.to_string());
            }
        }
    }
    Ok(Imported {
        selections,
        skipped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_survive_export_and_import() {
        let catalog = Catalog::embedded().unwrap();
        let mut selections = Selections::default();
        selections
            .choose(&catalog, "workflow.screenshots", "sharex")
            .unwrap();
        let option = InstallOption::SharexPrintScreen;
        selections
            .set_option(&catalog, "workflow.screenshots", option, true)
            .unwrap();
        let imported = import(&export(&selections).unwrap(), &catalog).unwrap();
        assert_eq!(imported.selections, selections);
        assert!(imported.skipped.is_empty());
    }

    #[test]
    fn unavailable_choices_are_reported_not_applied() {
        let catalog = Catalog::embedded().unwrap();
        let json = r#"{"schema_version":1,"choices":[
            {"feature":"shell.taskbar","alternative":"explorerpatcher"},
            {"feature":"workflow.gone","alternative":"x"}]}"#;
        let imported = import(json, &catalog).unwrap();
        assert!(imported.selections.is_empty());
        assert_eq!(imported.skipped.len(), 2);
    }

    #[test]
    fn profiles_cannot_carry_extra_instructions() {
        let catalog = Catalog::embedded().unwrap();
        let extra = r#"{"schema_version":1,"choices":[],"auto_apply":true}"#;
        assert!(matches!(
            import(extra, &catalog),
            Err(ProfileError::Parse(_))
        ));
        let newer = r#"{"schema_version":2,"choices":[]}"#;
        assert!(matches!(
            import(newer, &catalog),
            Err(ProfileError::SchemaVersion(2))
        ));
    }
}
