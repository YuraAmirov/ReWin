//! Catalog data: what Windows does, and which alternatives exist.
//!
//! Everything here is inert data. Values that later reach a process or the Windows shell
//! (package ids, versions, URLs) are parsed into types that cannot hold an unsafe value.

use std::{collections::HashSet, fmt, str::FromStr};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use time::{Date, macros::format_description};

use crate::install_options::InstallOption;

pub const SCHEMA_VERSION: u32 = 2;

macro_rules! embedded {
    ($name:literal) => {
        ($name, include_str!(concat!("../catalog/features/", $name)))
    };
}

/// Catalog files compiled into the binary, so they cannot be altered on disk after release.
const EMBEDDED: &[(&str, &str)] = &[
    embedded!("app-launcher.json"),
    embedded!("archives.json"),
    embedded!("clipboard.json"),
    embedded!("file-manager.json"),
    embedded!("image-viewer.json"),
    embedded!("media-player.json"),
    embedded!("pdf-viewer.json"),
    embedded!("screenshots.json"),
    embedded!("start-menu.json"),
    embedded!("taskbar.json"),
    embedded!("terminal.json"),
    embedded!("text-editor.json"),
    embedded!("volume-mixer.json"),
];

#[derive(Debug, Error)]
pub enum CatalogError {
    #[error("{file}: not a valid catalog entry: {source}")]
    Parse {
        file: String,
        source: serde_json::Error,
    },
    #[error("{file}: schema version {found} is not supported (expected {SCHEMA_VERSION})")]
    SchemaVersion { file: String, found: u32 },
    #[error("{file}: {problem}")]
    Invalid { file: String, problem: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{kind} is not valid: {value:?}")]
pub struct InvalidValue {
    kind: &'static str,
    value: String,
}

/// Defines a string type that can only be built from a value accepted by `$check`.
macro_rules! checked_string {
    ($(#[$doc:meta])* $name:ident, $kind:literal, $check:expr) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = InvalidValue;

            fn try_from(value: String) -> Result<Self, InvalidValue> {
                let check: fn(&str) -> bool = $check;
                if check(&value) {
                    Ok(Self(value))
                } else {
                    Err(InvalidValue { kind: $kind, value })
                }
            }
        }

        impl FromStr for $name {
            type Err = InvalidValue;

            fn from_str(value: &str) -> Result<Self, InvalidValue> {
                Self::try_from(value.to_owned())
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

checked_string!(
    /// A winget package identifier such as `ShareX.ShareX`.
    PackageId,
    "winget package id",
    |value| {
        value.len() <= 128
            && !value.starts_with('-')
            && value.split('.').count() >= 2
            && value.split('.').all(|part| {
                !part.is_empty()
                    && part
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+'))
            })
    }
);

checked_string!(
    /// A package version as reported by winget.
    PackageVersion,
    "package version",
    |value| {
        !value.is_empty()
            && value.len() <= 128
            && !value.starts_with('-')
            && value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
    }
);

checked_string!(
    /// A plain `https` link without credentials or a port.
    HttpsUrl,
    "https URL",
    |value| {
        let Some(rest) = value.strip_prefix("https://") else {
            return false;
        };
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        host.contains('.')
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
            && rest
                .chars()
                .all(|c| c.is_ascii_graphic() && !r#""'<>\^`{|}"#.contains(c))
    }
);

checked_string!(
    /// A file extension with its dot, such as `.pdf`.
    FileType,
    "file type",
    |value| {
        value.strip_prefix('.').is_some_and(|name| {
            !name.is_empty()
                && name.len() <= 16
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
    }
);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Productivity,
    Files,
    Media,
    System,
    Developer,
    Shell,
}

impl Category {
    pub const ALL: [Self; 6] = [
        Self::Productivity,
        Self::Files,
        Self::Media,
        Self::System,
        Self::Developer,
        Self::Shell,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Productivity => "Productivity",
            Self::Files => "Files",
            Self::Media => "Media",
            Self::System => "System",
            Self::Developer => "Developer",
            Self::Shell => "Windows shell",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoftwareType {
    OpenSource,
    Freeware,
    SourceAvailable,
    Proprietary,
}

impl SoftwareType {
    pub fn label(self) -> &'static str {
        match self {
            Self::OpenSource => "Open source",
            Self::Freeware => "Freeware",
            Self::SourceAvailable => "Source available",
            Self::Proprietary => "Proprietary",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    Low,
    Medium,
    High,
}

impl Risk {
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Low risk",
            Self::Medium => "Medium risk",
            Self::High => "High risk",
        }
    }
}

/// Whether the package's own installer is expected to ask for administrator rights.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Elevation {
    NotExpected,
    Possible,
    Required,
}

impl Elevation {
    pub fn describe(self) -> &'static str {
        match self {
            Self::NotExpected => "Not expected. The app installs for your user account only.",
            Self::Possible => {
                "Possibly. The installer may show a Windows permission prompt, which you can decline."
            }
            Self::Required => {
                "Yes. The app installs for all users, so its installer shows a Windows permission \
                 prompt, which you can decline."
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Available,
    ResearchOnly,
}

/// The complete set of changes a catalog entry may ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Install,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageManagerKind {
    Winget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Architecture {
    X64,
    Arm64,
}

impl Architecture {
    pub fn label(self) -> &'static str {
        match self {
            Self::X64 => "x64",
            Self::Arm64 => "ARM64",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relationship {
    WorkflowAlternative,
    ShellIntegration,
}

impl Relationship {
    pub fn describe(self) -> &'static str {
        match self {
            Self::WorkflowAlternative => "Works alongside it. The Windows component stays.",
            Self::ShellIntegration => "Changes how this part of the Windows shell behaves.",
        }
    }
}

/// Windows Settings pages ReWin can open. Opening one changes nothing by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPage {
    DefaultApps,
    InstalledApps,
    Clipboard,
    KeyboardAccessibility,
    Search,
}

impl SettingsPage {
    pub fn label(self) -> &'static str {
        match self {
            Self::DefaultApps => "Default apps",
            Self::InstalledApps => "Installed apps",
            Self::Clipboard => "Clipboard",
            Self::KeyboardAccessibility => "Accessibility > Keyboard",
            Self::Search => "Search",
        }
    }

    pub fn uri(self) -> &'static str {
        match self {
            Self::DefaultApps => "ms-settings:defaultapps",
            Self::InstalledApps => "ms-settings:appsfeatures",
            Self::Clipboard => "ms-settings:clipboard",
            Self::KeyboardAccessibility => "ms-settings:easeofaccess-keyboard",
            Self::Search => "ms-settings:search",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowsComponent {
    pub name: String,
    pub relationship: Relationship,
    pub removal_supported: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupportedWindows {
    pub min_build: u32,
    pub architectures: Vec<Architecture>,
}

/// An optional step after installing. The `setup` module gives each kind its behavior.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SetupStepSpec {
    DefaultApp(DefaultAppSpec),
    ClipboardHistoryOff,
    PrintScreenKey,
    SearchSettings,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DefaultAppSpec {
    /// The file name of the app's program, used to recognize it as the current default.
    pub executable: String,
    pub file_types: Vec<FileType>,
    /// The app's name under `RegisteredApplications`, if it has its own default apps page.
    pub registered_name: Option<String>,
    /// Something to do in the app before Windows can offer it.
    pub first: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alternative {
    pub id: String,
    pub name: String,
    pub repository_url: HttpsUrl,
    pub project_url: HttpsUrl,
    pub license_spdx: String,
    pub license_url: HttpsUrl,
    pub license_note: Option<String>,
    pub software_type: SoftwareType,
    pub package_manager: Option<PackageManagerKind>,
    pub package_id: Option<PackageId>,
    pub supported_actions: Vec<Action>,
    pub status: Status,
    pub risk: Risk,
    pub elevation: Elevation,
    pub supported_windows: SupportedWindows,
    pub notes: Vec<String>,
    pub install_options: Vec<InstallOption>,
    pub setup_steps: Vec<SetupStepSpec>,
    pub last_reviewed: String,
}

impl Alternative {
    /// The package to install, or `None` when ReWin does not offer installation.
    pub fn installable_package(&self) -> Option<&PackageId> {
        let offered =
            self.status == Status::Available && self.supported_actions.contains(&Action::Install);
        self.package_id.as_ref().filter(|_| offered)
    }

    fn validate(&self) -> Result<(), String> {
        check_id(&self.id)?;
        check_text("name", &self.name)?;
        check_text("license_spdx", &self.license_spdx)?;
        for note in self.notes.iter().chain(&self.license_note) {
            check_text("note", note)?;
        }
        for step in &self.setup_steps {
            if let SetupStepSpec::DefaultApp(app) = step {
                check_text("executable", &app.executable)?;
                for text in app.registered_name.iter().chain(&app.first) {
                    check_text("setup step", text)?;
                }
                if app.file_types.is_empty() {
                    return Err("a default_app step needs file_types".into());
                }
            }
        }
        if self.notes.is_empty() {
            return Err("at least one note about the actual effect is required".into());
        }
        if self.supported_windows.architectures.is_empty() {
            return Err("supported_windows.architectures is empty".into());
        }
        Date::parse(
            &self.last_reviewed,
            format_description!("[year]-[month]-[day]"),
        )
        .map_err(|_| "last_reviewed must be a YYYY-MM-DD date".to_owned())?;
        if self.supported_actions.contains(&Action::Install) {
            if self.status == Status::ResearchOnly {
                return Err("a research_only entry cannot support install".into());
            }
            if self.package_id.is_none() || self.package_manager.is_none() {
                return Err("install needs a package_manager and a verified package_id".into());
            }
        }
        for option in &self.install_options {
            let package = self.installable_package().map(PackageId::as_str);
            if package != Some(option.package()) {
                return Err(format!("{option:?} belongs to {}", option.package()));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feature {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: Category,
    pub windows_component: WindowsComponent,
    pub alternatives: Vec<Alternative>,
}

impl Feature {
    fn parse(file: &str, json: &str) -> Result<Self, CatalogError> {
        #[derive(Deserialize)]
        struct Versioned {
            schema_version: u32,
        }
        let parse_error = |source| CatalogError::Parse {
            file: file.to_owned(),
            source,
        };
        // Checked first, so a newer format reports its version and not an unknown field.
        let found = serde_json::from_str::<Versioned>(json)
            .map_err(parse_error)?
            .schema_version;
        if found != SCHEMA_VERSION {
            return Err(CatalogError::SchemaVersion {
                file: file.to_owned(),
                found,
            });
        }
        let feature: Self = serde_json::from_str(json).map_err(parse_error)?;
        feature
            .validate()
            .map_err(|problem| CatalogError::Invalid {
                file: file.to_owned(),
                problem,
            })?;
        Ok(feature)
    }

    fn validate(&self) -> Result<(), String> {
        check_id(&self.id)?;
        check_text("name", &self.name)?;
        check_text("description", &self.description)?;
        check_text("windows_component.name", &self.windows_component.name)?;
        if self.windows_component.removal_supported {
            return Err("removal_supported must be false: ReWin cannot remove components".into());
        }
        if self.alternatives.is_empty() {
            return Err("at least one alternative is required".into());
        }
        self.alternatives.iter().try_for_each(|alternative| {
            alternative
                .validate()
                .map_err(|problem| format!("{}: {problem}", alternative.id))
        })
    }

    fn matches(&self, query: &str) -> bool {
        let contains = |text: &str| text.to_lowercase().contains(query);
        contains(&self.name)
            || contains(&self.description)
            || contains(&self.windows_component.name)
            || self.alternatives.iter().any(|a| contains(&a.name))
    }
}

fn check_id(id: &str) -> Result<(), String> {
    let valid = !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-'));
    if valid {
        Ok(())
    } else {
        Err(format!("id {id:?} must use only a-z, 0-9, '.' and '-'"))
    }
}

fn check_text(field: &str, text: &str) -> Result<(), String> {
    if text.trim().is_empty() || text.chars().any(char::is_control) {
        Err(format!("{field} is empty or contains control characters"))
    } else {
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct Catalog {
    features: Vec<Feature>,
}

impl Catalog {
    pub fn embedded() -> Result<Self, CatalogError> {
        Self::from_files(EMBEDDED.iter().copied())
    }

    pub fn from_files<'a>(
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Self, CatalogError> {
        let mut features = Vec::new();
        let mut seen = HashSet::new();
        for (file, json) in files {
            let feature = Feature::parse(file, json)?;
            let mut keys = vec![format!("feature {}", feature.id)];
            for alternative in &feature.alternatives {
                keys.push(format!("alternative {}", alternative.id));
                if let Some(package) = &alternative.package_id {
                    keys.push(format!("package {}", package.as_str().to_lowercase()));
                }
            }
            for key in keys {
                if let Some(duplicate) = seen.replace(key) {
                    return Err(CatalogError::Invalid {
                        file: file.to_owned(),
                        problem: format!("duplicate {duplicate}"),
                    });
                }
            }
            features.push(feature);
        }
        features.sort_by(|a, b| (a.category, &a.name).cmp(&(b.category, &b.name)));
        Ok(Self { features })
    }

    pub fn features(&self) -> &[Feature] {
        &self.features
    }

    pub fn feature(&self, id: &str) -> Option<&Feature> {
        self.features.iter().find(|f| f.id == id)
    }

    pub fn find(&self, feature_id: &str, alternative_id: &str) -> Option<(&Feature, &Alternative)> {
        let feature = self.feature(feature_id)?;
        let alternative = feature
            .alternatives
            .iter()
            .find(|a| a.id == alternative_id)?;
        Some((feature, alternative))
    }

    pub fn search(&self, query: &str, category: Option<Category>) -> Vec<&Feature> {
        let query = query.trim().to_lowercase();
        self.features
            .iter()
            .filter(|f| category.is_none_or(|c| f.category == c) && f.matches(&query))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENSHOTS: &str = include_str!("../catalog/features/screenshots.json");

    fn load(json: &str) -> Result<Catalog, CatalogError> {
        Catalog::from_files([("test.json", json)])
    }

    fn edited(from: &str, to: &str) -> String {
        assert!(SCREENSHOTS.contains(from), "fixture no longer has {from}");
        SCREENSHOTS.replacen(from, to, 1)
    }

    #[test]
    fn every_catalog_file_is_embedded_and_valid() {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/catalog/features");
        let mut on_disk: Vec<String> = std::fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        on_disk.sort();
        let embedded: Vec<&str> = EMBEDDED.iter().map(|(name, _)| *name).collect();
        assert_eq!(on_disk, embedded);
        assert_eq!(
            Catalog::embedded().unwrap().features().len(),
            embedded.len()
        );
    }

    #[test]
    fn rejects_unsafe_or_unknown_catalog_content() {
        let status = r#""status": "available""#;
        let package = r#""ShareX.ShareX""#;
        let cases = [
            (r#""schema_version": 2"#, r#""schema_version": 3"#, "schema"),
            (r#""install""#, r#""run_script""#, "unknown variant"),
            (
                status,
                r#""status": "available", "command": "calc""#,
                "unknown field",
            ),
            (package, r#""ShareX.ShareX --override x""#, "package id"),
            (package, "null", "verified package_id"),
            (status, r#""status": "research_only""#, "research_only"),
            (
                r#""removal_supported": false"#,
                r#""removal_supported": true"#,
                "removal_supported",
            ),
            (
                "https://getsharex.com/",
                "file:///C:/Windows/System32/calc.exe",
                "https URL",
            ),
            ("2026-12-27", "YYYY-MM-DD", "last_reviewed"),
            (
                "sharex_send_to",
                "ditto_start_with_windows",
                "belongs to Ditto.Ditto",
            ),
            ("print_screen_key", "write_registry", "unknown variant"),
        ];
        for (from, to, expected) in cases {
            let error = load(&edited(from, to)).unwrap_err().to_string();
            assert!(error.contains(expected), "{to}: {error}");
        }
    }

    #[test]
    fn rejects_duplicate_entries() {
        let files = [("a.json", SCREENSHOTS), ("b.json", SCREENSHOTS)];
        let error = Catalog::from_files(files).unwrap_err().to_string();
        assert!(error.contains("b.json: duplicate feature"), "{error}");
    }

    #[test]
    fn package_ids_cannot_become_arguments() {
        for valid in ["ShareX.ShareX", "Notepad++.Notepad++", "7zip.7zip"] {
            assert!(PackageId::from_str(valid).is_ok(), "{valid}");
        }
        for invalid in ["", "ShareX", "-x.y", "a..b", "a.b c", "a.b\"", "a.b&calc"] {
            assert!(PackageId::from_str(invalid).is_err(), "{invalid}");
        }
        assert!(PackageVersion::from_str("20240203-110809-5046fc22").is_ok());
        assert!(PackageVersion::from_str("--force").is_err());
    }

    #[test]
    fn urls_must_be_plain_https() {
        assert!(HttpsUrl::from_str("https://github.com/a/b?c=d#e").is_ok());
        for invalid in [
            "http://example.com",
            "ms-settings:defaultapps",
            "https://",
            "https://user@example.com",
            "https://example.com/a b",
            "https://example.com/\"calc",
        ] {
            assert!(HttpsUrl::from_str(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn search_combines_text_and_category() {
        let catalog = Catalog::embedded().unwrap();
        let ids = |query, category| -> Vec<&str> {
            catalog
                .search(query, category)
                .iter()
                .map(|f| f.id.as_str())
                .collect()
        };
        assert_eq!(ids(" SHAREX ", None), ["workflow.screenshots"]);
        assert_eq!(ids("snipping", None), ["workflow.screenshots"]);
        assert!(ids("sharex", Some(Category::Media)).is_empty());
        assert_eq!(ids("", None).len(), catalog.features().len());
    }
}
