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
    planner::{ApprovedInstall, OperationKind},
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
