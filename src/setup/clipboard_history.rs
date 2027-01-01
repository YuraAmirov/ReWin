use super::{SetupStep, StepStatus, WindowsSettings};
use crate::{catalog::SettingsPage, platform::Target};

/// Windows documents a way to read this setting, but not to change it.
pub struct ClipboardHistoryOffStep;

impl SetupStep for ClipboardHistoryOffStep {
    fn title(&self) -> String {
        "Turn off Windows clipboard history".to_owned()
    }

    fn status(&self, windows: &dyn WindowsSettings) -> StepStatus {
        match windows.clipboard_history_enabled() {
            Ok(false) => StepStatus::Done,
            Ok(true) => StepStatus::Open {
                current: "Now: on, so Windows also keeps a copy of what you copy.".to_owned(),
            },
            Err(reason) => StepStatus::Unknown { reason },
        }
    }

    fn target(&self, _windows: &dyn WindowsSettings) -> Target {
        Target::Settings(SettingsPage::Clipboard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::fake::FakeWindows;

    #[test]
    fn a_failed_check_is_not_reported_as_off() {
        let status = |clipboard_history| {
            ClipboardHistoryOffStep.status(&FakeWindows {
                clipboard_history,
                ..Default::default()
            })
        };
        assert_eq!(status(Some(false)), StepStatus::Done);
        assert!(matches!(status(Some(true)), StepStatus::Open { .. }));
        assert!(matches!(status(None), StepStatus::Unknown { .. }));
    }
}
