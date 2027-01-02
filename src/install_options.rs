//! Optional extras in an app's own installer. The catalog can only name an option. The argument
//! it stands for is fixed here, so catalog and profile data never reach an installer as text.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallOption {
    SharexPrintScreen,
    SharexStartWithWindows,
    SharexExplorerMenu,
    SharexSendTo,
    SharexDesktopShortcut,
    SharexBrowserExtension,
    DittoStartWithWindows,
}

impl InstallOption {
    pub fn label(self) -> &'static str {
        match self {
            Self::SharexPrintScreen => {
                "Use Print Screen for ShareX instead of Snipping Tool. Changes the Print Screen key. \
             Windows does not restore it when ShareX is removed."
            }
            Self::SharexStartWithWindows => "Start ShareX when Windows starts",
            Self::SharexExplorerMenu => "Add \"Upload with ShareX\" to the File Explorer menu",
            Self::SharexSendTo => "Add ShareX to the Send to menu",
            Self::SharexDesktopShortcut => "Add a ShareX desktop shortcut",
            Self::SharexBrowserExtension => "Turn on support for the ShareX browser extension",
            Self::DittoStartWithWindows => "Start Ditto when Windows starts",
        }
    }

    /// The winget package whose installer has this option.
    pub fn package(self) -> &'static str {
        match self {
            Self::SharexPrintScreen
            | Self::SharexStartWithWindows
            | Self::SharexExplorerMenu
            | Self::SharexSendTo
            | Self::SharexDesktopShortcut
            | Self::SharexBrowserExtension => "ShareX.ShareX",
            Self::DittoStartWithWindows => "Ditto.Ditto",
        }
    }

    /// The name in the `[Tasks]` section of the app's Inno Setup script.
    fn inno_task(self) -> &'static str {
        match self {
            Self::SharexPrintScreen => "DisablePrintScreenKeyForSnippingTool",
            Self::SharexStartWithWindows => "CreateStartupIcon",
            Self::SharexExplorerMenu => "CreateContextMenuButton",
            Self::SharexSendTo => "CreateSendToIcon",
            Self::SharexDesktopShortcut => "CreateDesktopIcon",
            Self::SharexBrowserExtension => "EnableBrowserExtensionSupport",
            Self::DittoStartWithWindows => "RunAtStartup",
        }
    }
}

/// The options an installer offers, and which of them the user turned on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstallChoices(Vec<(InstallOption, bool)>);

impl InstallChoices {
    pub fn new(offered: &[InstallOption], chosen: &BTreeSet<InstallOption>) -> Self {
        Self(offered.iter().map(|o| (*o, chosen.contains(o))).collect())
    }

    pub fn iter(&self) -> impl Iterator<Item = (InstallOption, bool)> {
        self.0.iter().copied()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn labels_on(&self) -> Vec<String> {
        self.with_state(true)
    }

    pub fn labels_off(&self) -> Vec<String> {
        self.with_state(false)
    }

    fn with_state(&self, wanted: bool) -> Vec<String> {
        self.iter()
            .filter(|(_, on)| *on == wanted)
            .map(|(option, _)| option.label().to_owned())
            .collect()
    }

    /// `/TASKS=` turns off every task it does not name. It is therefore passed even when the user
    /// chose nothing, because the installers turn their extras on by default.
    /// <https://jrsoftware.org/ishelp/topic_setupcmdline.htm>
    pub fn installer_argument(&self) -> Option<String> {
        if self.is_empty() {
            return None;
        }
        let tasks: Vec<_> = self
            .iter()
            .filter(|(_, on)| *on)
            .map(|(option, _)| option.inno_task())
            .collect();
        Some(format!("/TASKS={}", tasks.join(",")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installers_are_told_to_turn_off_what_the_user_did_not_choose() {
        let offered = [
            InstallOption::SharexPrintScreen,
            InstallOption::SharexStartWithWindows,
            InstallOption::SharexSendTo,
        ];
        let argument = |chosen: &[InstallOption]| {
            InstallChoices::new(&offered, &chosen.iter().copied().collect()).installer_argument()
        };
        assert_eq!(argument(&[]).unwrap(), "/TASKS=");
        assert_eq!(
            argument(&[
                InstallOption::SharexSendTo,
                InstallOption::SharexPrintScreen
            ])
            .unwrap(),
            "/TASKS=DisablePrintScreenKeyForSnippingTool,CreateSendToIcon"
        );
        assert_eq!(InstallChoices::default().installer_argument(), None);
    }
}
