//! A local record of every change ReWin attempted.
//!
//! The file is append-only JSON Lines. A change is written when it starts and again when it
//! ends, so one cut short by a crash or power loss still shows up.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::{
    catalog::{PackageId, PackageVersion},
    planner::{ApprovedInstall, OperationKind, uninstall_command},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Outcome {
    Started,
    Succeeded,
    RestartRequired,
    /// winget reported success, but ReWin could not confirm it.
    Unverified {
        message: String,
    },
    Failed {
        message: String,
    },
}

impl Outcome {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Started => "Started, no result recorded",
            Self::Succeeded => "Installed",
            Self::RestartRequired => "Restart Windows to finish",
            Self::Unverified { .. } => "Could not be verified",
            Self::Failed { .. } => "Failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub id: String,
    pub started_at: String,
    pub operation: OperationKind,
    pub name: String,
    pub package_id: PackageId,
    pub version: PackageVersion,
    /// Installer options that were on, as shown to the user. Missing in older records.
    #[serde(default)]
    pub options: Vec<String>,
    pub outcome: Outcome,
}

impl Record {
    pub fn started(approved: &ApprovedInstall) -> Self {
        let now = OffsetDateTime::now_utc();
        Self {
            id: format!("{:x}", now.unix_timestamp_nanos()),
            started_at: now
                .replace_nanosecond(0)
                .unwrap_or(now)
                .format(&Rfc3339)
                .unwrap_or_default(),
            operation: approved.step().operation,
            name: approved.step().alternative_name.clone(),
            package_id: approved.step().package_id.clone(),
            version: approved.version().clone(),
            options: approved.step().options.labels_on(),
            outcome: Outcome::Started,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Loaded {
    /// Oldest first.
    pub records: Vec<Record>,
    pub unreadable_lines: usize,
}

/// Every change in plain text, newest first, for the user to keep.
pub fn report(loaded: &Loaded, history_file: &Path) -> String {
    // Only the file name: the folder holds the Windows account name.
    let file_name = history_file
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let mut text = format!("ReWin history report\nHistory file: {file_name}\n");
    for record in loaded.records.iter().rev() {
        let time = record.started_at.replace('T', " ").replace('Z', " UTC");
        text.push_str(&format!(
            "\n{time}  Install {} {}\n  Result: {}\n  Package: {}\n",
            record.name,
            record.version,
            record.outcome.label(),
            record.package_id
        ));
        if !record.options.is_empty() {
            let options = record.options.join("; ");
            text.push_str(&format!("  Installer options: {options}.\n"));
        }
        if let Outcome::Failed { message } | Outcome::Unverified { message } = &record.outcome {
            text.push_str(&format!("  Details: {message}\n"));
        }
        if !matches!(record.outcome, Outcome::Failed { .. }) {
            let command = uninstall_command(&record.package_id);
            text.push_str(&format!("  To remove it: {command}\n"));
        }
    }
    if loaded.unreadable_lines > 0 {
        text.push_str(&format!(
            "\n{} damaged line(s) in the history file were skipped.\n",
            loaded.unreadable_lines
        ));
    }
    text
}

/// A short text for a public bug report. Error messages can quote paths from this PC, so only the
/// winget code is taken from them, and times are cut to the day.
pub fn summary(loaded: &Loaded, windows: &str) -> String {
    let mut text = format!("ReWin {}, {windows}\n", env!("CARGO_PKG_VERSION"));
    for record in loaded.records.iter().rev() {
        let day = record.started_at.get(..10).unwrap_or_default();
        text.push_str(&format!(
            "- {day} {} {}: {}",
            record.name,
            record.version,
            record.outcome.label()
        ));
        if let Outcome::Failed { message } = &record.outcome
            && let Some((_, rest)) = message.split_once("(winget code ")
            && let Some((code, _)) = rest.split_once(')')
        {
            text.push_str(&format!(" (winget code {code})"));
        }
        if !record.options.is_empty() {
            text.push_str(&format!(". Options: {}", record.options.join("; ")));
        }
        text.push('\n');
    }
    text
}

#[derive(Debug, Clone)]
pub struct History {
    path: PathBuf,
}

impl History {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn append(&self, record: &Record) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        // The leading newline ends any line that an earlier crash left incomplete.
        let line = format!("\n{}\n", serde_json::to_string(record)?);
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        file.write_all(line.as_bytes())?;
        file.sync_data()
    }

    pub fn load(&self) -> io::Result<Loaded> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Loaded::default()),
            Err(error) => return Err(error),
        };
        let mut loaded = Loaded::default();
        for line in String::from_utf8_lossy(&bytes).lines() {
            if line.trim().is_empty() {
                continue;
            }
            let Ok(record) = serde_json::from_str::<Record>(line) else {
                loaded.unreadable_lines += 1;
                continue;
            };
            match loaded.records.iter_mut().find(|r| r.id == record.id) {
                Some(existing) => *existing = record,
                None => loaded.records.push(record),
            }
        }
        Ok(loaded)
    }

    /// A history in a new, uniquely named temporary file.
    #[cfg(test)]
    pub fn for_tests(name: &str) -> Self {
        let file = format!("rewin-test-{}-{name}.jsonl", std::process::id());
        let path = std::env::temp_dir().join(file);
        let _ = fs::remove_file(&path);
        Self { path }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, outcome: Outcome) -> Record {
        Record {
            id: id.into(),
            started_at: "2026-12-27T00:00:00Z".into(),
            operation: OperationKind::InstallWingetPackage,
            name: "ShareX".into(),
            package_id: "ShareX.ShareX".parse().unwrap(),
            version: "1.0".parse().unwrap(),
            options: Vec::new(),
            outcome,
        }
    }

    #[test]
    fn report_offers_removal_only_for_changes_that_may_have_happened() {
        let failed = Outcome::Failed {
            message: "no space".into(),
        };
        let loaded = Loaded {
            records: vec![record("a", Outcome::Succeeded), record("b", failed)],
            unreadable_lines: 1,
        };
        let text = report(&loaded, Path::new(r"C:\Users\someone\ReWin\history.jsonl"));
        assert!(text.contains("History file: history.jsonl"), "{text}");
        assert!(!text.contains("someone"), "{text}");
        assert_eq!(
            text.matches("winget uninstall --id ShareX.ShareX --exact")
                .count(),
            1
        );
        assert!(text.contains("Details: no space"), "{text}");
        assert!(text.contains("1 damaged line(s)"), "{text}");
    }

    #[test]
    fn summary_has_no_paths_or_times_of_day() {
        let failed = Outcome::Failed {
            message: r"Could not write C:\Users\someone\x (winget code 0x8A150105)".into(),
        };
        let loaded = Loaded {
            records: vec![record("a", failed)],
            unreadable_lines: 0,
        };
        let text = summary(&loaded, "Windows 11");
        assert!(!text.contains("someone"), "{text}");
        assert!(!text.contains("00:00"), "{text}");
        assert!(
            text.contains("- 2026-12-27 ShareX 1.0: Failed (winget code 0x8A150105)"),
            "{text}"
        );
    }

    #[test]
    fn records_from_before_installer_options_still_load() {
        let mut json = serde_json::to_value(record("a", Outcome::Succeeded)).unwrap();
        json.as_object_mut().unwrap().remove("options");
        let loaded: Record = serde_json::from_value(json).unwrap();
        assert_eq!(loaded, record("a", Outcome::Succeeded));
    }

    #[test]
    fn survives_a_truncated_line_and_keeps_interrupted_changes() {
        let history = History::for_tests("truncated");
        assert_eq!(history.load().unwrap(), Loaded::default());

        history.append(&record("a", Outcome::Started)).unwrap();
        history.append(&record("a", Outcome::Succeeded)).unwrap();
        let mut file = OpenOptions::new()
            .append(true)
            .open(history.path())
            .unwrap();
        file.write_all(b"{\"id\":\"trunc").unwrap();
        history.append(&record("b", Outcome::Started)).unwrap();

        let loaded = history.load().unwrap();
        fs::remove_file(history.path()).unwrap();
        assert_eq!(loaded.unreadable_lines, 1);
        assert_eq!(
            loaded.records,
            [
                record("a", Outcome::Succeeded),
                record("b", Outcome::Started)
            ]
        );
    }
}
