//! Application state. Views in `views` only read this state and return [`Command`]s, and
//! [`ReWinApp::apply`] is the one place where commands take effect.

mod theme;
mod views;

#[cfg(test)]
mod tests;

use std::{
    collections::BTreeMap,
    fs, iter,
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use eframe::egui;

use crate::{
    catalog::{Catalog, Category, PackageId},
    executor,
    history::{self, History, Loaded, Outcome},
    install_options::InstallOption,
    planner::{self, Confirmation, PlanStep, Selections},
    platform::{SystemInfo, Target},
    profile,
    setup::{self, StepView, WindowsSettings},
    winget::{PackageManager, Preflight},
};

const MAX_ACTIVITY_LINES: usize = 2000;

type Opener = Box<dyn Fn(&Target) -> Result<(), String>>;

/// Everything the app needs from outside, so tests can run without touching the system.
pub struct Services {
    pub catalog: Catalog,
    pub system: SystemInfo,
    pub packages: Arc<dyn PackageManager>,
    pub windows: Arc<dyn WindowsSettings>,
    pub history: History,
    pub open: Opener,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Page {
    Catalog,
    Feature(String),
    Plan,
    History,
    About,
}

#[derive(Debug)]
enum Command {
    Go(Page),
    Search(String),
    Filter(Option<Category>),
    Choose {
        feature: String,
        alternative: String,
    },
    ClearChoice(String),
    SetOption {
        feature: String,
        option: InstallOption,
        on: bool,
    },
    CheckAgain,
    Review(Box<PlanStep>),
    Acknowledge(bool),
    CancelReview,
    Approve,
    DismissActivity,
    Open(Target),
    ImportProfile,
    ExportProfile,
    SaveReport,
    CopySummary,
    CheckSteps,
    DismissNotice,
    KeepOpen,
    CloseAnyway,
}

enum Event {
    Checked(PackageId, Preflight),
    Output(String),
    Finished(Outcome),
}

enum Check {
    Running,
    Done(Preflight),
}

/// The confirmation dialog.
struct Review {
    confirmation: Confirmation,
    acknowledged: bool,
}

/// The current or most recent change.
struct Activity {
    title: String,
    feature_id: String,
    package_id: PackageId,
    started: Instant,
    lines: Vec<(Duration, String)>,
    outcome: Option<Outcome>,
}

pub struct ReWinApp {
    services: Services,
    page: Page,
    search: String,
    category: Option<Category>,
    selections: Selections,
    checks: BTreeMap<PackageId, Check>,
    review: Option<Review>,
    activity: Option<Activity>,
    history: Result<Loaded, String>,
    /// The optional steps now on screen, by alternative.
    setup: BTreeMap<String, Vec<StepView>>,
    had_focus: bool,
    notice: Option<String>,
    close_prompt: bool,
    close_anyway: bool,
    events: Receiver<Event>,
    sender: Sender<Event>,
}

impl ReWinApp {
    pub fn new(ctx: &egui::Context, services: Services) -> Self {
        theme::apply(ctx);
        let (sender, events) = mpsc::channel();
        let mut app = Self {
            services,
            page: Page::Catalog,
            search: String::new(),
            category: None,
            selections: Selections::default(),
            checks: BTreeMap::new(),
            review: None,
            activity: None,
            history: Ok(Loaded::default()),
            setup: BTreeMap::new(),
            had_focus: true,
            notice: None,
            close_prompt: false,
            close_anyway: false,
            events,
            sender,
        };
        app.reload_history();
        app
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.receive_events();
        self.guard_close(ui.ctx());
        self.check_setup_on_return(ui.ctx());
        for command in self.view(ui) {
            self.apply(command, ui.ctx());
        }
    }

    fn plan(&self) -> Vec<PlanStep> {
        planner::build_plan(
            &self.services.catalog,
            &self.selections,
            &self.services.system,
        )
    }

    fn is_changing(&self) -> bool {
        self.activity.as_ref().is_some_and(|a| a.outcome.is_none())
    }

    fn apply(&mut self, command: Command, ctx: &egui::Context) {
        match command {
            Command::Go(page) => {
                self.page = page;
                self.check_packages(ctx);
                self.check_setup();
            }
            Command::Search(text) => self.search = text,
            Command::Filter(category) => self.category = category,
            Command::Choose {
                feature,
                alternative,
            } => {
                let result = self
                    .selections
                    .choose(&self.services.catalog, &feature, &alternative);
                if let Err(error) = result {
                    self.notice = Some(error.to_string());
                }
            }
            Command::ClearChoice(feature) => self.selections.clear(&feature),
            Command::SetOption {
                feature,
                option,
                on,
            } => {
                let catalog = &self.services.catalog;
                if let Err(error) = self.selections.set_option(catalog, &feature, option, on) {
                    self.notice = Some(error.to_string());
                }
            }
            Command::CheckAgain => {
                self.checks
                    .retain(|_, check| matches!(check, Check::Running));
                self.check_packages(ctx);
            }
            Command::Review(step) => self.review(&step),
            Command::Acknowledge(value) => {
                if let Some(review) = &mut self.review {
                    review.acknowledged = value;
                }
            }
            Command::CancelReview => self.review = None,
            Command::Approve => self.approve(ctx),
            Command::DismissActivity => {
                if !self.is_changing() {
                    self.activity = None;
                }
            }
            Command::Open(target) => self.notice = (self.services.open)(&target).err(),
            Command::ImportProfile => self.import_profile(ctx),
            Command::ExportProfile => self.export_profile(),
            Command::SaveReport => self.save_report(),
            Command::CopySummary => {
                if let Ok(loaded) = &self.history {
                    ctx.copy_text(history::summary(loaded, &self.services.system.describe()));
                    self.notice = Some("Copied. You can paste it into a bug report.".to_owned());
                }
            }
            Command::CheckSteps => self.check_setup(),
            Command::DismissNotice => self.notice = None,
            Command::KeepOpen => self.close_prompt = false,
            Command::CloseAnyway => {
                self.close_anyway = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Looks up planned packages, and only while the user is viewing the plan.
    fn check_packages(&mut self, ctx: &egui::Context) {
        if self.page != Page::Plan {
            return;
        }
        for step in self.plan() {
            let id = step.package_id;
            if !step.blockers.is_empty() || self.checks.contains_key(&id) {
                continue;
            }
            self.checks.insert(id.clone(), Check::Running);
            let packages = Arc::clone(&self.services.packages);
            let (sender, ctx) = (self.sender.clone(), ctx.clone());
            thread::spawn(move || {
                let result = packages.preflight(&id);
                let _ = sender.send(Event::Checked(id, result));
                ctx.request_repaint();
            });
        }
    }

    /// Reads the state of the optional steps that are on screen. It never runs in the background.
    fn check_setup(&mut self) {
        let installed = self.activity.as_ref().map(|a| a.feature_id.as_str());
        let open = match &self.page {
            Page::Feature(id) => Some(id.as_str()),
            _ => None,
        };
        self.setup = installed
            .into_iter()
            .chain(open)
            .filter_map(|id| self.services.catalog.feature(id))
            .flat_map(|feature| &feature.alternatives)
            .map(|alternative| {
                let steps = setup::check(&alternative.setup_steps, &*self.services.windows);
                (alternative.id.clone(), steps)
            })
            .collect();
    }

    /// The user comes back from Windows Settings by returning to this window.
    fn check_setup_on_return(&mut self, ctx: &egui::Context) {
        let has_focus = ctx.input(|input| input.focused);
        if has_focus && !self.had_focus {
            self.check_setup();
        }
        self.had_focus = has_focus;
    }

    fn review(&mut self, step: &PlanStep) {
        let Some(Check::Done(preflight)) = self.checks.get(&step.package_id) else {
            return;
        };
        if self.is_changing() {
            return;
        }
        match Confirmation::request(step, preflight) {
            Ok(confirmation) => {
                self.review = Some(Review {
                    confirmation,
                    acknowledged: false,
                });
            }
            Err(error) => self.notice = Some(format!("This change is not ready: {error}.")),
        }
    }

    /// The only path to a system change. It needs the open dialog with its box ticked.
    fn approve(&mut self, ctx: &egui::Context) {
        if self.is_changing() {
            return;
        }
        let Some(review) = self.review.take_if(|review| review.acknowledged) else {
            return;
        };
        let approved = review.confirmation.approve();
        self.activity = Some(Activity {
            title: format!(
                "{} {}",
                approved.step().alternative_name,
                approved.version()
            ),
            feature_id: approved.step().feature_id.clone(),
            package_id: approved.step().package_id.clone(),
            started: Instant::now(),
            lines: Vec::new(),
            outcome: None,
        });
        let packages = Arc::clone(&self.services.packages);
        let history = self.services.history.clone();
        let (sender, ctx) = (self.sender.clone(), ctx.clone());
        thread::spawn(move || {
            let outcome = executor::execute(approved, &*packages, &history, &mut |line| {
                let _ = sender.send(Event::Output(line));
                ctx.request_repaint();
            });
            let _ = sender.send(Event::Finished(outcome));
            ctx.request_repaint();
        });
    }

    fn receive_events(&mut self) {
        let events: Vec<Event> = iter::from_fn(|| self.events.try_recv().ok()).collect();
        for event in events {
            match event {
                Event::Checked(id, preflight) => {
                    self.checks.insert(id, Check::Done(preflight));
                }
                Event::Output(line) => {
                    if let Some(activity) = &mut self.activity
                        && activity.lines.len() < MAX_ACTIVITY_LINES
                    {
                        activity.lines.push((activity.started.elapsed(), line));
                    }
                }
                Event::Finished(outcome) => {
                    if let Some(activity) = &mut self.activity {
                        // The earlier check no longer describes this PC.
                        self.checks.remove(&activity.package_id);
                        activity.outcome = Some(outcome);
                    }
                    self.reload_history();
                    self.check_setup();
                }
            }
        }
    }

    fn reload_history(&mut self) {
        self.history = self.services.history.load().map_err(|e| e.to_string());
    }

    /// Closing during an install would lose its result, so ask first.
    fn guard_close(&mut self, ctx: &egui::Context) {
        let closing = ctx.input(|input| input.viewport().close_requested());
        if closing && self.is_changing() && !self.close_anyway {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.close_prompt = true;
        }
    }

    fn import_profile(&mut self, ctx: &egui::Context) {
        let Some(path) = profile_dialog().pick_file() else {
            return;
        };
        match profile::import_file(&path, &self.services.catalog) {
            Ok(imported) => {
                let mut notice = format!(
                    "Imported {} choice(s), replacing the previous ones. Nothing on this PC has changed.",
                    imported.selections.len()
                );
                if !imported.skipped.is_empty() {
                    notice.push_str(&format!(" Left out: {}.", imported.skipped.join("; ")));
                }
                self.notice = Some(notice);
                self.selections = imported.selections;
                self.check_packages(ctx);
            }
            Err(error) => self.notice = Some(format!("Could not import: {error}.")),
        }
    }

    fn export_profile(&mut self) {
        let Some(path) = profile_dialog()
            .set_file_name("rewin-profile.json")
            .save_file()
        else {
            return;
        };
        let result = profile::export(&self.selections)
            .map_err(|error| error.to_string())
            .and_then(|json| fs::write(&path, json).map_err(|error| error.to_string()));
        self.notice = Some(match result {
            Ok(()) => format!("Saved your choices to {}.", path.display()),
            Err(error) => format!("Could not save your choices: {error}"),
        });
    }

    fn save_report(&mut self) {
        let Ok(loaded) = &self.history else { return };
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Text", &["txt"])
            .set_file_name("rewin-history.txt")
            .save_file()
        else {
            return;
        };
        let report = history::report(loaded, self.services.history.path());
        self.notice = Some(match fs::write(&path, report) {
            Ok(()) => format!("Saved the report to {}.", path.display()),
            Err(error) => format!("Could not save the report: {error}"),
        });
    }
}

fn profile_dialog() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("ReWin profile", &["json"])
}

impl eframe::App for ReWinApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
