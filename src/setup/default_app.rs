use super::{SetupStep, StepStatus, WindowsSettings};
use crate::{
    catalog::{DefaultAppSpec, SettingsPage},
    platform::Target,
};

/// Windows lets only the user change default apps, through its own interface.
/// <https://learn.microsoft.com/windows/apps/develop/windows-integration/default-apps-platform>
pub struct DefaultAppStep<'a>(pub &'a DefaultAppSpec);

impl SetupStep for DefaultAppStep<'_> {
    fn title(&self) -> String {
        let types: Vec<&str> = self.0.file_types.iter().map(|t| t.as_str()).collect();
        format!("Choose the app that opens {} files", types.join(", "))
    }

    fn first(&self) -> Option<String> {
        self.0.first.clone()
    }

    fn status(&self, windows: &dyn WindowsSettings) -> StepStatus {
        let mut others = Vec::new();
        for file_type in &self.0.file_types {
            match windows.default_app(file_type) {
                Err(reason) => return StepStatus::Unknown { reason },
                Ok(None) => others.push(format!("{file_type} has no default app")),
                Ok(Some(app)) => {
                    let is_this_app = app
                        .executable
                        .is_some_and(|name| name.eq_ignore_ascii_case(&self.0.executable));
                    if !is_this_app {
                        others.push(format!("{file_type} opens in {}", app.name));
                    }
                }
            }
        }
        if others.is_empty() {
            StepStatus::Done
        } else {
            StepStatus::Open {
                current: format!("Now: {}.", others.join(", ")),
            }
        }
    }

    fn target(&self, windows: &dyn WindowsSettings) -> Target {
        let registered = self.0.registered_name.as_deref();
        match registered.and_then(|name| windows.registered_app(name)) {
            Some(app) => Target::DefaultAppsFor(app),
            None => Target::Settings(SettingsPage::DefaultApps),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::fake::FakeWindows;

    fn vlc() -> DefaultAppSpec {
        DefaultAppSpec {
            executable: "vlc.exe".to_owned(),
            file_types: vec![".mp4".parse().unwrap(), ".mp3".parse().unwrap()],
            registered_name: Some("VLC".to_owned()),
            first: None,
        }
    }

    #[test]
    fn is_done_only_when_every_file_type_opens_in_the_app() {
        let (spec, windows) = (vlc(), FakeWindows::default());
        let step = DefaultAppStep(&spec);
        windows.set_default(".mp4", "VLC media player", Some("VLC.EXE"));
        let current = "Now: .mp3 has no default app.".to_owned();
        assert_eq!(step.status(&windows), StepStatus::Open { current });

        // The display name alone is not enough: any app can call itself VLC.
        windows.set_default(".mp3", "vlc.exe", None);
        let current = "Now: .mp3 opens in vlc.exe.".to_owned();
        assert_eq!(step.status(&windows), StepStatus::Open { current });

        windows.set_default(".mp3", "VLC media player", Some("vlc.exe"));
        assert_eq!(step.status(&windows), StepStatus::Done);
    }

    #[test]
    fn opens_the_general_page_when_the_app_has_none_of_its_own() {
        let spec = vlc();
        let step = DefaultAppStep(&spec);
        assert_eq!(
            step.target(&FakeWindows::default()),
            Target::Settings(SettingsPage::DefaultApps)
        );
        let installed = FakeWindows {
            registered: vec!["VLC"],
            ..Default::default()
        };
        assert!(
            matches!(step.target(&installed), Target::DefaultAppsFor(app) if app.name == "VLC")
        );
    }
}
