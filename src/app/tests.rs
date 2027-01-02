//! Drives the real interface with a fake package manager. Nothing here touches the system.

use std::{
    fs,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use egui_kittest::{Harness, kittest::Queryable};

use super::*;
use crate::{
    catalog::PackageVersion,
    install_options::InstallChoices,
    setup::fake::FakeWindows,
    winget::{InstallResult, VerifiedPackage},
};

struct FakePackages {
    result: InstallResult,
    installed: AtomicBool,
    installs: Mutex<Vec<String>>,
    /// When set, installs wait for a message, so a test can look at the app mid-install.
    hold: Mutex<Option<mpsc::Receiver<()>>>,
}

impl FakePackages {
    fn new(result: InstallResult) -> Arc<Self> {
        Arc::new(Self {
            result,
            installed: AtomicBool::new(false),
            installs: Mutex::default(),
            hold: Mutex::default(),
        })
    }

    fn installs(&self) -> Vec<String> {
        self.installs.lock().unwrap().clone()
    }
}

impl PackageManager for FakePackages {
    fn preflight(&self, id: &PackageId) -> Preflight {
        if self.installed.load(Ordering::SeqCst) {
            Preflight::AlreadyInstalled
        } else {
            Preflight::Ready(VerifiedPackage::for_tests(id.as_str(), "1.2.3"))
        }
    }

    fn is_installed(&self, _id: &PackageId) -> Result<bool, String> {
        Ok(self.installed.load(Ordering::SeqCst))
    }

    fn install(
        &self,
        id: &PackageId,
        version: &PackageVersion,
        options: &InstallChoices,
        on_output: &mut dyn FnMut(String),
    ) -> InstallResult {
        let argument = options.installer_argument().unwrap_or_default();
        let install = format!("{id} {version} {argument}");
        self.installs.lock().unwrap().push(install);
        on_output("Downloading".to_owned());
        if let Some(hold) = &*self.hold.lock().unwrap() {
            hold.recv().unwrap();
        }
        self.result.clone()
    }
}

type App = Harness<'static, ReWinApp>;

fn start(name: &str, packages: &Arc<FakePackages>) -> App {
    start_with(name, packages, Arc::default())
}

fn start_with(name: &str, packages: &Arc<FakePackages>, windows: Arc<FakeWindows>) -> App {
    start_on(SystemInfo::for_tests(), name, packages, windows)
}

fn start_on(
    system: SystemInfo,
    name: &str,
    packages: &Arc<FakePackages>,
    windows: Arc<FakeWindows>,
) -> App {
    let services = Services {
        catalog: Catalog::embedded().unwrap(),
        system,
        packages: Arc::clone(packages) as Arc<dyn PackageManager>,
        windows,
        history: History::for_tests(name),
        open: Box::new(|_| Ok(())),
    };
    let app = ReWinApp::new(&egui::Context::default(), services);
    let mut harness = Harness::builder()
        .with_size([1080.0, 1400.0])
        .build_ui_state(|ui, app: &mut ReWinApp| app.show(ui), app);
    harness.run_steps(3);
    harness
}

fn click(harness: &mut App, label: &str) {
    harness.get_by_label(label).click();
    // A new dialog needs a few frames to settle into place.
    harness.run_steps(8);
}

fn wait_for(harness: &mut App, what: &str, done: impl Fn(&ReWinApp) -> bool) {
    for _ in 0..200 {
        harness.run_steps(1);
        if done(harness.state()) {
            harness.run_steps(2);
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out waiting for {what}");
}

/// Goes from the catalog to a plan whose package has been checked.
fn plan_sharex(harness: &mut App) {
    click(harness, "Details: Screenshots and screen capture");
    click(harness, "Install ShareX");
    click(harness, "Your plan (1)");
    wait_for(harness, "the package check", |app| {
        app.checks.values().all(|c| matches!(c, Check::Done(_)))
    });
}

fn finish(harness: &mut App) -> Outcome {
    wait_for(harness, "the install to finish", |app| {
        app.activity.as_ref().is_some_and(|a| a.outcome.is_some())
    });
    let history = &harness.state().services.history;
    let records = history.load().unwrap().records;
    fs::remove_file(history.path()).unwrap();
    assert_eq!(records.len(), 1);
    let shown = harness.state().activity.as_ref().unwrap().outcome.clone();
    assert_eq!(Some(&records[0].outcome), shown.as_ref());
    records[0].outcome.clone()
}

#[test]
fn installing_needs_the_box_ticked_and_the_button_pressed() {
    let packages = FakePackages::new(InstallResult::Completed);
    let mut harness = start("confirm", &packages);
    plan_sharex(&mut harness);
    click(&mut harness, "Review ShareX...");
    click(&mut harness, "Install now");
    assert!(packages.installs().is_empty(), "installed without consent");

    click(
        &mut harness,
        "I have read this and want to make this change",
    );
    assert!(
        packages.installs().is_empty(),
        "installed before the button"
    );

    packages.installed.store(true, Ordering::SeqCst);
    click(&mut harness, "Install now");
    assert_eq!(finish(&mut harness), Outcome::Succeeded);
    assert_eq!(packages.installs(), ["ShareX.ShareX 1.2.3 /TASKS="]);
}

#[test]
fn consent_does_not_carry_over_to_the_next_dialog() {
    let packages = FakePackages::new(InstallResult::Completed);
    let mut harness = start("fresh-consent", &packages);
    plan_sharex(&mut harness);
    click(&mut harness, "Review ShareX...");
    click(
        &mut harness,
        "I have read this and want to make this change",
    );
    click(&mut harness, "Cancel");
    click(&mut harness, "Review ShareX...");
    click(&mut harness, "Install now");
    assert!(packages.installs().is_empty());
}

#[test]
fn problems_are_not_shown_as_success() {
    let failed = FakePackages::new(InstallResult::Failed("no space".into()));
    let missing = FakePackages::new(InstallResult::Completed);
    for (name, packages) in [("failed", failed), ("missing", missing)] {
        let mut harness = start(name, &packages);
        plan_sharex(&mut harness);
        click(&mut harness, "Review ShareX...");
        click(
            &mut harness,
            "I have read this and want to make this change",
        );
        click(&mut harness, "Install now");
        let outcome = finish(&mut harness);
        assert!(
            matches!(
                (name, &outcome),
                ("failed", Outcome::Failed { .. }) | ("missing", Outcome::Unverified { .. })
            ),
            "{name}: {outcome:?}"
        );
    }
}

#[test]
fn a_second_change_waits_for_the_first() {
    let packages = FakePackages::new(InstallResult::Completed);
    let (release, hold) = mpsc::channel();
    *packages.hold.lock().unwrap() = Some(hold);
    let mut harness = start("one-at-a-time", &packages);
    plan_sharex(&mut harness);
    click(&mut harness, "Review ShareX...");
    click(
        &mut harness,
        "I have read this and want to make this change",
    );
    click(&mut harness, "Install now");
    wait_for(&mut harness, "the install to start", ReWinApp::is_changing);

    click(&mut harness, "Review ShareX...");
    assert!(harness.state().review.is_none());

    release.send(()).unwrap();
    finish(&mut harness);
    assert_eq!(packages.installs().len(), 1);
}

#[test]
fn escape_cancels_the_confirmation_without_installing() {
    let packages = FakePackages::new(InstallResult::Completed);
    let mut harness = start("escape", &packages);
    plan_sharex(&mut harness);
    click(&mut harness, "Review ShareX...");
    click(
        &mut harness,
        "I have read this and want to make this change",
    );
    harness.key_press(egui::Key::Escape);
    harness.run_steps(8);
    assert!(harness.state().review.is_none());
    assert!(packages.installs().is_empty());
}

#[test]
fn a_change_can_be_confirmed_with_the_keyboard() {
    let packages = FakePackages::new(InstallResult::Completed);
    let mut harness = start("keyboard", &packages);
    plan_sharex(&mut harness);
    click(&mut harness, "Review ShareX...");
    for (label, key) in [
        (
            "I have read this and want to make this change",
            egui::Key::Space,
        ),
        ("Install now", egui::Key::Enter),
    ] {
        harness.get_by_label(label).focus();
        harness.run_steps(2);
        harness.key_press(key);
        harness.run_steps(8);
    }
    finish(&mut harness);
    assert_eq!(packages.installs().len(), 1);
}

#[test]
fn an_older_windows_gets_one_clear_notice() {
    let packages = FakePackages::new(InstallResult::Completed);
    let system = SystemInfo {
        build: 19045,
        ..SystemInfo::for_tests()
    };
    let harness = start_on(system, "windows-10", &packages, Arc::default());
    harness.get_by_label("ReWin is made for Windows 11");
}

#[test]
fn the_history_summary_can_be_copied() {
    let packages = FakePackages::new(InstallResult::Failed("no space".into()));
    let mut harness = start("copy", &packages);
    plan_sharex(&mut harness);
    click(&mut harness, "Review ShareX...");
    click(
        &mut harness,
        "I have read this and want to make this change",
    );
    click(&mut harness, "Install now");
    wait_for(&mut harness, "the install to finish", |app| {
        app.activity.as_ref().is_some_and(|a| a.outcome.is_some())
    });
    click(&mut harness, "History");

    harness.get_by_label("Copy summary").click();
    let copied = (0..4).find_map(|_| {
        harness.step();
        harness
            .output()
            .platform_output
            .commands
            .iter()
            .find_map(|command| match command {
                egui::OutputCommand::CopyText(text) => Some(text.clone()),
                _ => None,
            })
    });
    fs::remove_file(harness.state().services.history.path()).unwrap();
    assert!(copied.unwrap().contains("ShareX 1.2.3: Failed"));
}

#[test]
fn only_the_installer_options_the_user_ticks_are_used() {
    let packages = FakePackages::new(InstallResult::Completed);
    let mut harness = start("options", &packages);
    plan_sharex(&mut harness);
    click(&mut harness, InstallOption::SharexPrintScreen.label());
    click(&mut harness, "Review ShareX...");
    click(
        &mut harness,
        "I have read this and want to make this change",
    );
    click(&mut harness, "Install now");
    finish(&mut harness);
    let expected = "ShareX.ShareX 1.2.3 /TASKS=DisablePrintScreenKeyForSnippingTool";
    assert_eq!(packages.installs(), [expected]);
}

#[test]
fn a_step_is_marked_done_after_the_user_returns_from_settings() {
    let packages = FakePackages::new(InstallResult::Completed);
    let windows = Arc::new(FakeWindows {
        registered: vec!["SumatraPDF"],
        ..Default::default()
    });
    windows.set_default(".pdf", "Microsoft Edge", Some("msedge.exe"));
    let mut harness = start_with("setup", &packages, Arc::clone(&windows));
    click(&mut harness, "Details: PDF viewing");
    harness.get_by_label("Now: .pdf opens in Microsoft Edge.");
    click(&mut harness, "Open Settings: Default apps for SumatraPDF");

    harness.input_mut().focused = false;
    harness.run_steps(2);
    windows.set_default(".pdf", "SumatraPDF", Some("SumatraPDF.exe"));
    harness.run_steps(2);
    assert!(harness.query_by_label("Done").is_none());
    harness.input_mut().focused = true;
    harness.run_steps(3);
    harness.get_by_label("Done");
}

#[test]
fn research_only_entries_cannot_be_selected() {
    let packages = FakePackages::new(InstallResult::Completed);
    let mut harness = start("research", &packages);
    click(&mut harness, "Details: Taskbar");
    click(&mut harness, "Install ExplorerPatcher");
    click(&mut harness, "Disable or uninstall Taskbar");
    assert!(harness.state().selections.is_empty());
}

/// Writes pictures of the main screens for a person to look at:
/// `cargo test screenshots -- --ignored`
#[test]
#[ignore = "writes images to target/screenshots"]
fn screenshots() {
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/target/screenshots");
    fs::create_dir_all(directory).unwrap();
    let packages = FakePackages::new(InstallResult::Completed);
    let windows = Arc::new(FakeWindows {
        registered: vec!["VLC"],
        ..Default::default()
    });
    windows.set_default(".mp4", "Media Player", None);
    windows.set_default(".mp3", "VLC media player", Some("vlc.exe"));
    let mut harness = start_with("screenshots", &packages, windows);
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        theme::apply(&harness.ctx);
        harness.ctx.set_theme(theme);
        harness.set_size(egui::vec2(1080.0, 860.0));
        harness.state_mut().page = Page::Catalog;
        harness.state_mut().selections = Selections::default();
        harness.run_steps(4);
        let save = |harness: &mut App, name: &str| {
            let image = harness.render().unwrap();
            let path = format!("{directory}/{theme:?}-{name}.png");
            image.save(path).unwrap();
        };
        save(&mut harness, "catalog");
        plan_sharex(&mut harness);
        save(&mut harness, "plan");
        click(&mut harness, "Review ShareX...");
        save(&mut harness, "confirm");
        click(&mut harness, "Cancel");
        click(&mut harness, "Browse");
        harness.state_mut().search = "vlc".to_owned();
        harness.run_steps(2);
        click(&mut harness, "Details: Media playback");
        save(&mut harness, "setup");
        harness.state_mut().search.clear();
        harness.state_mut().page = Page::Feature("shell.taskbar".to_owned());
        harness.run_steps(4);
        save(&mut harness, "research-only");
    }
}
