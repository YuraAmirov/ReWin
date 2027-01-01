//! Windows Package Manager adapter. The only module that starts a process.

use std::{
    io::{self, Read},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

use thiserror::Error;

use crate::{
    catalog::{PackageId, PackageVersion},
    install_options::InstallChoices,
    platform,
};

const QUERY_TIMEOUT: Duration = Duration::from_secs(90);
const POLL_INTERVAL: Duration = Duration::from_millis(50);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_LINE_CHARS: usize = 500;

// https://github.com/microsoft/winget-cli/blob/master/doc/windows/package-manager/winget/returnCodes.md
const NO_APPLICATIONS_FOUND: u32 = 0x8A15_0014;
const REBOOT_REQUIRED_TO_FINISH: u32 = 0x8A15_0109;
const REBOOT_INITIATED: u32 = 0x8A15_010B;

/// A package that winget resolved from its official source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedPackage {
    id: PackageId,
    version: PackageVersion,
    details: Vec<String>,
}

impl VerifiedPackage {
    pub fn id(&self) -> &PackageId {
        &self.id
    }

    pub fn version(&self) -> &PackageVersion {
        &self.version
    }

    /// What `winget show` printed: publisher, installer URL, hash and so on.
    pub fn details(&self) -> &[String] {
        &self.details
    }

    #[cfg(test)]
    pub fn for_tests(id: &str, version: &str) -> Self {
        Self {
            id: id.parse().unwrap(),
            version: version.parse().unwrap(),
            details: vec![format!("Found Test [{id}]")],
        }
    }
}

/// The result of the read-only checks made before a change is offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Preflight {
    Ready(VerifiedPackage),
    AlreadyInstalled,
    Failed(String),
}

/// How an install attempt ended, as reported by winget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallResult {
    Completed,
    RestartRequired,
    Failed(String),
}

pub trait PackageManager: Send + Sync {
    /// Looks the package up without changing anything.
    fn preflight(&self, id: &PackageId) -> Preflight;

    fn is_installed(&self, id: &PackageId) -> Result<bool, String>;

    fn install(
        &self,
        id: &PackageId,
        version: &PackageVersion,
        options: &InstallChoices,
        on_output: &mut dyn FnMut(String),
    ) -> InstallResult;
}

/// Agreement-accepting and hash-skipping flags are left out on purpose. If winget needs an
/// agreement it fails, and ReWin tells the user how to read and accept it themselves.
pub fn install_args(
    id: &PackageId,
    version: &PackageVersion,
    options: &InstallChoices,
) -> Vec<String> {
    let mut args = [
        "install",
        "--id",
        id.as_str(),
        "--exact",
        "--version",
        version.as_str(),
        "--source",
        "winget",
        "--no-upgrade",
        "--disable-interactivity",
    ]
    .map(str::to_owned)
    .to_vec();
    if let Some(argument) = options.installer_argument() {
        args.extend(["--custom".to_owned(), argument]);
    }
    args
}

#[derive(Debug, Error)]
enum RunError {
    #[error("Windows Package Manager (winget) was not found.")]
    NotFound,
    #[error("winget could not be run: {0}")]
    Io(#[from] io::Error),
    #[error("winget did not answer within {} seconds.", QUERY_TIMEOUT.as_secs())]
    TimedOut,
}

pub struct Winget {
    path: Option<PathBuf>,
}

impl Winget {
    pub fn detect() -> Self {
        Self {
            path: platform::winget_path(),
        }
    }

    fn query(&self, command: &str, id: &PackageId) -> Result<(u32, Vec<String>), RunError> {
        let args = [
            command,
            "--id",
            id.as_str(),
            "--exact",
            "--source",
            "winget",
            "--disable-interactivity",
        ];
        let mut lines = Vec::new();
        let code = self.run(&args, Some(QUERY_TIMEOUT), &mut |line| lines.push(line))?;
        Ok((code, lines))
    }

    fn run(
        &self,
        args: &[&str],
        timeout: Option<Duration>,
        on_line: &mut dyn FnMut(String),
    ) -> Result<u32, RunError> {
        let path = self.path.as_ref().ok_or(RunError::NotFound)?;
        let (reader, writer) = io::pipe()?;
        // The command owns the write ends, so it must be dropped for the reader to see the end.
        let mut child = {
            let mut command = Command::new(path);
            command
                .args(args)
                .stdin(Stdio::null())
                .stdout(writer.try_clone()?)
                .stderr(writer)
                .creation_flags(CREATE_NO_WINDOW);
            command.spawn()?
        };
        let (sender, lines) = mpsc::channel();
        thread::spawn(move || read_lines(reader, |line| sender.send(line).is_ok()));

        let started = Instant::now();
        let status = loop {
            match lines.recv_timeout(POLL_INTERVAL) {
                Ok(line) => on_line(line),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => thread::sleep(POLL_INTERVAL),
            }
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if timeout.is_some_and(|limit| started.elapsed() > limit) {
                child.kill()?;
                child.wait()?;
                return Err(RunError::TimedOut);
            }
        };
        // An app started by the installer can inherit the pipe and keep it open, so stop
        // reading shortly after winget itself has exited.
        let drain_until = Instant::now() + Duration::from_secs(2);
        while let Some(remaining) = drain_until.checked_duration_since(Instant::now())
            && let Ok(line) = lines.recv_timeout(remaining)
        {
            on_line(line);
        }
        Ok(status.code().unwrap_or(-1).cast_unsigned())
    }
}

impl PackageManager for Winget {
    fn preflight(&self, id: &PackageId) -> Preflight {
        match self.is_installed(id) {
            Ok(true) => return Preflight::AlreadyInstalled,
            Ok(false) => {}
            Err(problem) => return Preflight::Failed(problem),
        }
        match self.query("show", id) {
            Ok((0, details)) => match parse_version(id, &details) {
                Some(version) => Preflight::Ready(VerifiedPackage {
                    id: id.clone(),
                    version,
                    details,
                }),
                None => Preflight::Failed(
                    "winget answered, but ReWin could not confirm the package ID and version."
                        .to_owned(),
                ),
            },
            Ok((code, _)) => Preflight::Failed(explain(code)),
            Err(error) => Preflight::Failed(error.to_string()),
        }
    }

    fn is_installed(&self, id: &PackageId) -> Result<bool, String> {
        match self.query("list", id) {
            Ok((0, _)) => Ok(true),
            Ok((NO_APPLICATIONS_FOUND, _)) => Ok(false),
            Ok((code, _)) => Err(explain(code)),
            Err(error) => Err(error.to_string()),
        }
    }

    fn install(
        &self,
        id: &PackageId,
        version: &PackageVersion,
        options: &InstallChoices,
        on_output: &mut dyn FnMut(String),
    ) -> InstallResult {
        let args = install_args(id, version, options);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        // No timeout: stopping an installer part-way could leave a broken installation.
        match self.run(&args, None, on_output) {
            Ok(0) => InstallResult::Completed,
            Ok(REBOOT_REQUIRED_TO_FINISH | REBOOT_INITIATED) => InstallResult::RestartRequired,
            Ok(code) => InstallResult::Failed(explain(code)),
            Err(error) => InstallResult::Failed(error.to_string()),
        }
    }
}

/// Finds the version in `winget show` output. Labels are translated on non-English Windows, so
/// this relies on position: a line ending in `[<id>]`, followed by `<label>: <version>`.
fn parse_version(id: &PackageId, lines: &[String]) -> Option<PackageVersion> {
    let marker = format!("[{id}]").to_lowercase();
    let heading = lines
        .iter()
        .position(|line| line.to_lowercase().ends_with(&marker))?;
    let (_, version) = lines.get(heading + 1)?.split_once([':', '：'])?;
    version.trim().parse().ok()
}

fn explain(code: u32) -> String {
    let reason = match code {
        0x8A15_0001 => {
            "winget hit an internal error. Try again. If it keeps failing, update winget from the \
             Microsoft Store (App Installer)."
        }
        0x8A15_0002 => "ReWin sent winget a command it does not accept. Please report this bug.",
        0x8A15_0003 => {
            "winget could not run the command. Update winget from the Microsoft Store (App \
             Installer), then try again."
        }
        0x8A15_0004 => {
            "winget could not read this package's details. Try again later. If it keeps failing, \
             the package entry may be out of date."
        }
        0x8A15_0005 => "winget was stopped before it finished. Try again.",
        0x8A15_0007 => {
            "This package uses a newer format than this winget understands. Update winget from the \
             Microsoft Store (App Installer), then try again."
        }
        0x8A15_0008 => "The installer could not be downloaded. Check your connection.",
        0x8A15_0010 => "No installer in this package supports this PC.",
        0x8A15_0011 => {
            "The downloaded installer did not match its published hash, so winget did not run it."
        }
        NO_APPLICATIONS_FOUND | 0x8A15_0017 => {
            "winget did not find this package. It may have been renamed or removed."
        }
        0x8A15_003A | 0x8A15_010F => "An organization policy on this PC blocks this.",
        0x8A15_0041 => {
            "This package needs you to accept its license terms. ReWin does not accept terms for \
             you. Run the install in a terminal to read them."
        }
        0x8A15_000B | 0x8A15_000F | 0x8A15_0045 => {
            "winget could not open its package source. Check your connection, then try again."
        }
        0x8A15_0046 => {
            "winget needs you to accept its source terms. ReWin does not accept terms for you. Run \
             \"winget search test\" in a terminal to read them, then try again."
        }
        0x8A15_0061 | 0x8A15_010D => "This app is already installed.",
        0x8A15_0101 | 0x8A15_0103 | 0x8A15_0111 => {
            "The app or one of its files is in use. Close it, then try again."
        }
        0x8A15_0102 => "Another installation is running. Wait for it to finish, then try again.",
        0x8A15_0105 => "There is not enough disk space.",
        0x8A15_0106 => "There is not enough memory to install. Close other apps, then try again.",
        0x8A15_0107 => "The installer needs an internet connection.",
        0x8A15_010A => "The installation failed. Restart your PC, then try again.",
        0x8A15_010C => "The installation was cancelled.",
        0x8A15_010E => {
            "A newer version of this app is already installed, so winget did not downgrade it."
        }
        _ => "winget reported an error. Its output may have more detail.",
    };
    format!("{reason} (winget code 0x{code:08X})")
}

/// Splits output into printable lines until the end of the stream or until `send` returns false.
fn read_lines(mut reader: impl Read, mut send: impl FnMut(String) -> bool) {
    let mut pending = Vec::new();
    let mut buffer = [0; 4096];
    loop {
        let count = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        };
        for &byte in &buffer[..count] {
            if !matches!(byte, b'\n' | b'\r') {
                pending.push(byte);
            } else if let Some(line) = printable(&std::mem::take(&mut pending))
                && !send(line)
            {
                return;
            }
        }
    }
    if let Some(line) = printable(&pending) {
        send(line);
    }
}

/// Process output is untrusted: drop control and text-direction characters and cap the length.
fn printable(bytes: &[u8]) -> Option<String> {
    let reorders_text = |c: char| matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    let line: String = String::from_utf8_lossy(bytes)
        .chars()
        .filter(|&c| !c.is_control() && !reorders_text(c))
        .take(MAX_LINE_CHARS)
        .collect();
    let line = line.trim_end();
    (!line.is_empty()).then(|| line.to_owned())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::install_options::InstallOption;

    fn sharex() -> PackageId {
        "ShareX.ShareX".parse().unwrap()
    }

    fn lines(values: &[&str]) -> Vec<String> {
        values.iter().map(|&v| v.to_owned()).collect()
    }

    #[test]
    fn install_never_accepts_terms_or_skips_checks() {
        let (id, version) = (sharex(), "22.5.0".parse().unwrap());
        let args = install_args(&id, &version, &InstallChoices::default());
        for forbidden in ["--accept", "--force", "--ignore", "--override", "--custom"] {
            assert!(
                !args.iter().any(|a| a.starts_with(forbidden)),
                "{forbidden}"
            );
        }
        assert!(args.windows(2).any(|w| w == ["--version", "22.5.0"]));
        assert!(args.contains(&"--no-upgrade".to_owned()));
    }

    #[test]
    fn version_is_read_from_english_and_translated_output() {
        let english = lines(&["Found ShareX [ShareX.ShareX]", "Version: 22.5.0"]);
        let chinese = lines(&["已找到 ShareX [ShareX.ShareX]", "版本：22.5.0"]);
        for output in [english, chinese] {
            let version = parse_version(&sharex(), &output).unwrap();
            assert_eq!(version.as_str(), "22.5.0");
        }
    }

    #[test]
    fn a_different_package_or_odd_version_is_not_verified() {
        let other = lines(&["Found ShareX [Evil.ShareX]", "Version: 22.5.0"]);
        let odd = lines(&["Found ShareX [ShareX.ShareX]", "Version: 1.0 --force"]);
        let missing = lines(&["Found ShareX [ShareX.ShareX]"]);
        for output in [other, odd, missing] {
            assert_eq!(parse_version(&sharex(), &output), None);
        }
    }

    #[test]
    fn output_is_split_and_cleaned() {
        let mut output = Vec::new();
        let raw = "one\r\n\r\n\u{1b}[31mtwo\rthree \u{202E}x\nlast";
        read_lines(raw.as_bytes(), |line| {
            output.push(line);
            true
        });
        assert_eq!(output, ["one", "[31mtwo", "three x", "last"]);
    }

    #[test]
    fn install_codes_get_a_next_step_not_the_generic_message() {
        let codes = [
            0x8A15_0001,
            0x8A15_0002,
            0x8A15_0003,
            0x8A15_0004,
            0x8A15_0005,
            0x8A15_0007,
            0x8A15_0106,
            0x8A15_010E,
        ];
        for code in codes {
            let message = explain(code);
            assert!(
                !message.starts_with("winget reported an error"),
                "{message}"
            );
            assert!(
                message.ends_with(&format!("(winget code 0x{code:08X})")),
                "{message}"
            );
        }
    }

    /// Read-only. Run before a release: `cargo test catalog_packages -- --ignored --nocapture`
    #[test]
    #[ignore = "needs winget and an internet connection"]
    fn catalog_packages_exist_in_winget() {
        let winget = Winget::detect();
        let catalog = crate::catalog::Catalog::embedded().unwrap();
        for alternative in catalog.features().iter().flat_map(|f| &f.alternatives) {
            let Some(id) = &alternative.package_id else {
                continue;
            };
            let result = winget.preflight(id);
            println!("{id}: {result:?}");
            assert!(!matches!(result, Preflight::Failed(_)), "{id}: {result:?}");
        }
    }

    /// Runs the real install command for a package that does not exist, so nothing is installed.
    #[test]
    #[ignore = "needs winget and an internet connection"]
    fn winget_accepts_the_install_arguments() {
        let id = "ReWin.ThisPackageDoesNotExist".parse().unwrap();
        let version = "1.0".parse().unwrap();
        let sharex = [
            InstallOption::SharexPrintScreen,
            InstallOption::SharexSendTo,
        ];
        let all_on = InstallChoices::new(&sharex, &sharex.iter().copied().collect());
        let all_off = InstallChoices::new(&sharex, &BTreeSet::new());
        for options in [InstallChoices::default(), all_off, all_on] {
            let result = Winget::detect().install(&id, &version, &options, &mut |_| {});
            assert_eq!(
                result,
                InstallResult::Failed(explain(NO_APPLICATIONS_FOUND))
            );
        }
    }
}
