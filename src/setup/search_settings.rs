use super::{SetupStep, StepStatus, WindowsSettings};
use crate::{catalog::SettingsPage, platform::Target};

/// A launcher does not change Windows Search, so show where the user can look at it.
pub struct SearchSettingsStep;

impl SetupStep for SearchSettingsStep {
    fn title(&self) -> String {
        "Look at your Windows Search settings".to_owned()
    }

    fn status(&self, _windows: &dyn WindowsSettings) -> StepStatus {
        StepStatus::Unknown {
            reason: "ReWin does not read these settings.".to_owned(),
        }
    }

    fn target(&self, _windows: &dyn WindowsSettings) -> Target {
        Target::Settings(SettingsPage::Search)
    }
}
