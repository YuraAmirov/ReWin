//! Reading Windows' state, and opening links and Settings pages.
//!
//! All `unsafe` code in ReWin is in this file. None of these calls change system settings.
#![allow(unsafe_code)]

use std::{
    borrow::Cow,
    env,
    path::{Path, PathBuf},
};

use windows::{
    ApplicationModel::DataTransfer::Clipboard,
    Wdk::System::SystemServices::RtlGetVersion,
    Win32::{
        Foundation::{ERROR_NO_ASSOCIATION, ERROR_SUCCESS},
        System::{
            Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW},
            SystemInformation::{
                IMAGE_FILE_MACHINE, IMAGE_FILE_MACHINE_AMD64, IMAGE_FILE_MACHINE_ARM64,
                OSVERSIONINFOW,
            },
            Threading::{GetCurrentProcess, IsWow64Process2},
        },
        UI::{
            Shell::{
                ASSOCF_INIT_IGNOREUNKNOWN, ASSOCSTR, ASSOCSTR_EXECUTABLE, ASSOCSTR_FRIENDLYAPPNAME,
                AssocQueryStringW, IsUserAnAdmin, ShellExecuteW,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
    core::{HSTRING, PCWSTR, PWSTR, w},
};

use crate::{
    catalog::{Architecture, FileType, HttpsUrl, SettingsPage},
    setup::{DefaultApp, WindowsSettings},
};

const WINDOWS_11_BUILD: u32 = 22000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInfo {
    pub build: u32,
    /// `None` when the processor type is one ReWin does not know.
    pub architecture: Option<Architecture>,
    pub elevated: bool,
    pub winget_available: bool,
}

impl SystemInfo {
    pub fn detect() -> Self {
        Self {
            build: windows_build(),
            architecture: native_architecture(),
            // SAFETY: takes no arguments and only inspects the current process token.
            elevated: unsafe { IsUserAnAdmin() }.as_bool(),
            winget_available: winget_path().is_some(),
        }
    }

    pub fn is_windows_11(&self) -> bool {
        self.build >= WINDOWS_11_BUILD
    }

    pub fn describe(&self) -> String {
        let name = if self.is_windows_11() {
            "Windows 11 or later"
        } else {
            "Windows 10 or earlier"
        };
        let architecture = self.architecture.map_or("unknown", Architecture::label);
        format!("{name}, build {}, {architecture}", self.build)
    }

    #[cfg(test)]
    pub fn for_tests() -> Self {
        Self {
            build: 26100,
            architecture: Some(Architecture::X64),
            elevated: false,
            winget_available: true,
        }
    }
}

/// `RtlGetVersion` reports the real version, unlike `GetVersionEx`, which depends on the manifest.
fn windows_build() -> u32 {
    let mut info = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is a valid structure whose size field is set, as the call requires.
    let status = unsafe { RtlGetVersion(&mut info) };
    if status.is_ok() {
        info.dwBuildNumber
    } else {
        0
    }
}

/// The PC's own architecture, even when ReWin runs under x64 emulation on ARM.
fn native_architecture() -> Option<Architecture> {
    let mut process = IMAGE_FILE_MACHINE::default();
    let mut native = IMAGE_FILE_MACHINE::default();
    // SAFETY: both pointers refer to live locals, and the pseudo-handle is always valid.
    unsafe { IsWow64Process2(GetCurrentProcess(), &mut process, Some(&mut native)) }.ok()?;
    match native {
        IMAGE_FILE_MACHINE_AMD64 => Some(Architecture::X64),
        IMAGE_FILE_MACHINE_ARM64 => Some(Architecture::Arm64),
        _ => None,
    }
}

fn local_app_data() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

/// The folder for ReWin's own history and log files.
pub fn data_dir() -> Option<PathBuf> {
    Some(local_app_data()?.join("ReWin"))
}

/// The full path to winget. Starting it by name alone would also search the folder ReWin runs
/// from, where a downloaded `winget.exe` could take its place.
pub fn winget_path() -> Option<PathBuf> {
    let path = local_app_data()?.join(r"Microsoft\WindowsApps\winget.exe");
    // The file is an app execution alias, which `Path::exists` cannot follow.
    path.symlink_metadata().is_ok().then_some(path)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistrationScope {
    User,
    Machine,
}

/// An app listed under `RegisteredApplications`, which gives it its own default apps page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppRegistration {
    pub scope: RegistrationScope,
    pub name: String,
}

/// Something ReWin can show the user outside its own window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Website(HttpsUrl),
    Settings(SettingsPage),
    DefaultAppsFor(AppRegistration),
}

impl Target {
    /// <https://learn.microsoft.com/windows/apps/develop/launch/launch-default-apps-settings>
    fn address(&self) -> Cow<'_, str> {
        match self {
            Self::Website(url) => url.as_str().into(),
            Self::Settings(page) => page.uri().into(),
            Self::DefaultAppsFor(app) => {
                let parameter = match app.scope {
                    RegistrationScope::User => "registeredAppUser",
                    RegistrationScope::Machine => "registeredAppMachine",
                };
                let page = SettingsPage::DefaultApps.uri();
                format!("{page}?{parameter}={}", percent_encode(&app.name)).into()
            }
        }
    }
}

fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// The settings of the PC ReWin runs on. Use it from the interface thread, because Windows allows
/// the clipboard check only on a single-threaded apartment.
pub struct LiveSettings;

impl WindowsSettings for LiveSettings {
    fn default_app(&self, file_type: &FileType) -> Result<Option<DefaultApp>, String> {
        let Some(name) = query_association(file_type, ASSOCSTR_FRIENDLYAPPNAME)? else {
            return Ok(None);
        };
        // Store apps have no program path, which is not a problem here.
        let program = query_association(file_type, ASSOCSTR_EXECUTABLE).unwrap_or_default();
        let executable = program
            .as_deref()
            .and_then(|path| Path::new(path).file_name())
            .map(|name| name.to_string_lossy().into_owned());
        Ok(Some(DefaultApp { name, executable }))
    }

    fn registered_app(&self, name: &str) -> Option<AppRegistration> {
        [
            (HKEY_CURRENT_USER, RegistrationScope::User),
            (HKEY_LOCAL_MACHINE, RegistrationScope::Machine),
        ]
        .into_iter()
        .find(|(root, _)| is_registered(*root, name))
        .map(|(_, scope)| AppRegistration {
            scope,
            name: name.to_owned(),
        })
    }

    fn clipboard_history_enabled(&self) -> Result<bool, String> {
        Clipboard::IsHistoryEnabled().map_err(|error| error.message())
    }
}

/// Asks Windows which app opens a file type, including the user's own choice.
fn query_association(file_type: &FileType, what: ASSOCSTR) -> Result<Option<String>, String> {
    let mut buffer = [0_u16; 1024];
    let mut length = buffer.len() as u32;
    // SAFETY: the strings are null-terminated and outlive the call, and `length` holds the size
    // of `buffer`, which Windows does not write past.
    let result = unsafe {
        AssocQueryStringW(
            ASSOCF_INIT_IGNOREUNKNOWN,
            what,
            &HSTRING::from(file_type.as_str()),
            PCWSTR::null(),
            Some(PWSTR(buffer.as_mut_ptr())),
            &mut length,
        )
    };
    if result == ERROR_NO_ASSOCIATION.to_hresult() {
        return Ok(None);
    }
    result.ok().map_err(|error| error.message())?;
    let end = buffer.iter().position(|&unit| unit == 0).unwrap_or(0);
    let text = String::from_utf16_lossy(&buffer[..end]);
    Ok((!text.is_empty()).then_some(text))
}

fn is_registered(root: HKEY, name: &str) -> bool {
    // SAFETY: the strings are null-terminated and outlive the call. No output is requested, so
    // this only checks that the value exists.
    let result = unsafe {
        RegGetValueW(
            root,
            w!(r"Software\RegisteredApplications"),
            &HSTRING::from(name),
            RRF_RT_REG_SZ,
            None,
            None,
            None,
        )
    };
    result == ERROR_SUCCESS
}

pub fn open(target: &Target) -> Result<(), String> {
    let address = target.address();
    // SAFETY: every string is null-terminated and outlives the call. `address` is either a
    // checked https URL or an ms-settings URI, so this cannot start a program by path.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(&*address),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecuteW reports success as a value greater than 32.
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!("Windows could not open {address}"))
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

    use super::*;

    #[test]
    fn app_names_cannot_add_parameters_to_a_settings_link() {
        let target = Target::DefaultAppsFor(AppRegistration {
            scope: RegistrationScope::Machine,
            name: "A&b=c d".to_owned(),
        });
        assert_eq!(
            target.address(),
            "ms-settings:defaultapps?registeredAppMachine=A%26b%3Dc%20d"
        );
    }

    /// Read-only: `cargo test live_settings -- --ignored --nocapture`
    #[test]
    #[ignore = "depends on this PC's settings"]
    fn live_settings_can_be_read() {
        for file_type in [".pdf", ".txt", ".png", ".mp4", ".zip", ".7z", ".nosuchtype"] {
            let app = LiveSettings.default_app(&file_type.parse().unwrap());
            println!("{file_type}: {app:?}");
            assert_eq!(app.unwrap().is_none(), file_type == ".nosuchtype");
        }
        // SAFETY: this test's thread has not used COM yet, and it ends with the test.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.unwrap();
        println!("clipboard: {:?}", LiveSettings.clipboard_history_enabled());
        assert!(LiveSettings.clipboard_history_enabled().is_ok());
        let found = LiveSettings.registered_app("Windows Media Player");
        assert_eq!(found.unwrap().scope, RegistrationScope::Machine);
        assert_eq!(LiveSettings.registered_app("No such app"), None);
    }
}
