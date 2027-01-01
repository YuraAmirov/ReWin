use super::{SetupStep, StepStatus, WindowsSettings};
use crate::{catalog::SettingsPage, platform::Target};

/// ShareX's installer can do this too, see `InstallOption::SharexPrintScreen`. This step is for
/// people who left that off or already had ShareX.
pub struct PrintScreenKeyStep;

impl SetupStep for PrintScreenKeyStep {
    fn title(&self) -> String {
        "Choose whether Print Screen opens Snipping Tool".to_owned()
    }

    fn status(&self, _windows: &dyn WindowsSettings) -> StepStatus {
        StepStatus::Unknown {
            reason: "Windows has no documented way for ReWin to read this setting.".to_owned(),
        }
    }

    fn target(&self, _windows: &dyn WindowsSettings) -> Target {
        Target::Settings(SettingsPage::KeyboardAccessibility)
    }
}
