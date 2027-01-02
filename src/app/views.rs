//! Rendering. Nothing here changes state: each view reports what the user asked for.

use std::time::Duration;

use eframe::egui::{
    self, Align, Button, CentralPanel, Color32, Id, Layout, Margin, Modal, Panel, RichText,
    ScrollArea, TextEdit, Ui, vec2,
};

use super::{Activity, Check, Command, Page, ReWinApp, Review, theme};
use crate::{
    catalog::{Alternative, Category, Feature, Risk, SettingsPage, SoftwareType, Status},
    history::{Outcome, Record},
    planner::{PlanStep, rollback_instructions},
    platform::{SystemInfo, Target},
    setup::{StepStatus, StepView},
    winget::Preflight,
};

const CONTENT_WIDTH: f32 = 820.0;
const LONG_INSTALL: Duration = Duration::from_secs(60);

type Commands = Vec<Command>;

impl ReWinApp {
    pub(super) fn view(&self, ui: &mut Ui) -> Commands {
        let mut commands = Commands::new();
        Panel::left("navigation")
            .resizable(false)
            .exact_size(196.0)
            .show(ui, |ui| self.navigation(ui, &mut commands));
        if let Some(activity) = &self.activity {
            Panel::bottom("activity")
                .resizable(false)
                .show(ui, |ui| self.activity(ui, activity, &mut commands));
        }
        CentralPanel::default().show(ui, |ui| {
            // A separate scroll position for each page.
            ScrollArea::vertical()
                .id_salt(format!("{:?}", self.page))
                .auto_shrink(false)
                .show(ui, |ui| {
                    egui::Frame::new()
                        .inner_margin(Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.set_max_width(CONTENT_WIDTH);
                            self.notices(ui, &mut commands);
                            match &self.page {
                                Page::Catalog => self.catalog(ui, &mut commands),
                                Page::Feature(id) => self.feature(ui, id, &mut commands),
                                Page::Plan => self.plan_page(ui, &mut commands),
                                Page::History => self.history(ui, &mut commands),
                                Page::About => self.about(ui, &mut commands),
                            }
                        });
                });
        });
        if let Some(review) = &self.review {
            confirmation_dialog(ui, review, &mut commands);
        }
        if self.close_prompt && self.is_changing() {
            close_dialog(ui, &mut commands);
        }
        commands
    }

    fn navigation(&self, ui: &mut Ui, commands: &mut Commands) {
        ui.add_space(14.0);
        ui.label(RichText::new("ReWin").size(26.0).strong());
        ui.weak("Your Windows. Your rules.");
        ui.add_space(16.0);
        let plan = match self.selections.len() {
            0 => "Your plan".to_owned(),
            count => format!("Your plan ({count})"),
        };
        let entries = [
            (Page::Catalog, "Browse".to_owned()),
            (Page::Plan, plan),
            (Page::History, "History".to_owned()),
            (Page::About, "About".to_owned()),
        ];
        for (page, label) in entries {
            let selected = self.page == page
                || (page == Page::Catalog && matches!(self.page, Page::Feature(_)));
            let button = Button::selectable(selected, label).min_size(vec2(172.0, 34.0));
            if ui.add(button).clicked() {
                commands.push(Command::Go(page));
            }
        }
    }

    fn notices(&self, ui: &mut Ui, commands: &mut Commands) {
        let colors = theme::palette(ui);
        if !self.services.system.is_windows_11() {
            theme::card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.colored_label(colors.caution, "ReWin is made for Windows 11");
                ui.label(
                    "You can browse the catalog on this PC, but installing is blocked on this \
                     version of Windows.",
                );
            });
        }
        if self.services.system.elevated {
            theme::card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.colored_label(colors.caution, "ReWin is running as administrator");
                ui.label(
                    "It does not need to, and everything it installs would inherit those rights. \
                     Close it and start it normally.",
                );
            });
        }
        if let Some(notice) = &self.notice {
            theme::card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(notice);
                if ui.button("Dismiss").clicked() {
                    commands.push(Command::DismissNotice);
                }
            });
        }
    }

    fn catalog(&self, ui: &mut Ui, commands: &mut Commands) {
        ui.heading("Browse");
        ui.label("See what Windows does today, and what else could do it. Nothing changes until you confirm it.");
        ui.add_space(4.0);

        let mut search = self.search.clone();
        let field = TextEdit::singleline(&mut search)
            .hint_text("Search features and apps")
            .desired_width(f32::INFINITY)
            .margin(vec2(10.0, 8.0));
        if ui.add(field).changed() {
            commands.push(Command::Search(search));
        }
        ui.horizontal_wrapped(|ui| {
            let choices = std::iter::once(None).chain(Category::ALL.map(Some));
            for category in choices {
                let label = category.map_or("All", Category::label);
                if ui
                    .selectable_label(self.category == category, label)
                    .clicked()
                {
                    commands.push(Command::Filter(category));
                }
            }
        });
        ui.add_space(4.0);

        let features = self.services.catalog.search(&self.search, self.category);
        if features.is_empty() {
            ui.weak("Nothing matches. Try another word or category.");
        }
        for feature in features {
            self.feature_card(ui, feature, commands);
        }
    }

    fn feature_card(&self, ui: &mut Ui, feature: &Feature, commands: &mut Commands) {
        theme::card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(&feature.name).size(17.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let open = ui.button("Details");
                    // Name the button for screen readers, since every card has one.
                    open.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::Button,
                            true,
                            format!("Details: {}", feature.name),
                        )
                    });
                    if open.clicked() {
                        commands.push(Command::Go(Page::Feature(feature.id.clone())));
                    }
                });
            });
            ui.label(&feature.description);
            for alternative in &feature.alternatives {
                ui.horizontal_wrapped(|ui| {
                    ui.weak(format!(
                        "{}  >  {}",
                        feature.windows_component.name, alternative.name
                    ));
                    alternative_badges(ui, alternative);
                    if self.selections.chosen(&feature.id) == Some(&alternative.id) {
                        badge(ui, "In your plan", theme::palette(ui).accent);
                    }
                });
            }
        });
    }

    fn feature(&self, ui: &mut Ui, id: &str, commands: &mut Commands) {
        if ui.button("Back").clicked() {
            commands.push(Command::Go(Page::Catalog));
        }
        let Some(feature) = self.services.catalog.feature(id) else {
            ui.label("This entry is not in the catalog.");
            return;
        };
        ui.heading(&feature.name);
        section(ui, "In Windows", |ui| {
            ui.strong(&feature.windows_component.name);
            ui.label(&feature.description);
        });
        for alternative in &feature.alternatives {
            section(ui, "Alternative", |ui| {
                alternative_details(ui, feature, alternative, commands);
                self.setup_steps(ui, alternative, commands);
            });
        }
        section(ui, "What do you want to do?", |ui| {
            self.intentions(ui, feature, commands);
        });
    }

    fn intentions(&self, ui: &mut Ui, feature: &Feature, commands: &mut Commands) {
        let chosen = self.selections.chosen(&feature.id);
        if ui
            .radio(chosen.is_none(), "Nothing. I'm just looking")
            .clicked()
        {
            commands.push(Command::ClearChoice(feature.id.clone()));
        }
        for alternative in &feature.alternatives {
            let offered = alternative.installable_package().is_some();
            ui.add_enabled_ui(offered, |ui| {
                let selected = chosen == Some(&alternative.id);
                if ui
                    .radio(selected, format!("Install {}", alternative.name))
                    .clicked()
                {
                    commands.push(Command::Choose {
                        feature: feature.id.clone(),
                        alternative: alternative.id.clone(),
                    });
                }
            });
            if chosen == Some(&alternative.id) {
                ui.label("In your plan. Nothing is installed until you confirm it there.");
                if primary_button(ui, true, "Go to your plan").clicked() {
                    commands.push(Command::Go(Page::Plan));
                }
            }
            if !offered {
                ui.weak(format!(
                    "{} is listed for research only, so ReWin does not offer to install it.",
                    alternative.name
                ));
            }
        }
        let component = &feature.windows_component.name;
        ui.add_enabled_ui(false, |ui| {
            ui.radio(false, format!("Disable or uninstall {component}"))
        });
        ui.weak("Not available. ReWin has no supported, tested way to do this yet.");
    }

    fn plan_page(&self, ui: &mut Ui, commands: &mut Commands) {
        ui.heading("Your plan");
        ui.label("These are proposals. You review and confirm each one separately.");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Import choices...").clicked() {
                commands.push(Command::ImportProfile);
            }
            if ui
                .add_enabled(
                    !self.selections.is_empty(),
                    Button::new("Export choices..."),
                )
                .clicked()
            {
                commands.push(Command::ExportProfile);
            }
            if !self.selections.is_empty() && ui.button("Check packages again").clicked() {
                commands.push(Command::CheckAgain);
            }
        });
        let steps = self.plan();
        if steps.is_empty() {
            ui.add_space(12.0);
            ui.label("Your plan is empty.");
            if primary_button(ui, true, "Browse alternatives").clicked() {
                commands.push(Command::Go(Page::Catalog));
            }
        }
        for step in steps {
            self.plan_card(ui, step, commands);
        }
    }

    fn plan_card(&self, ui: &mut Ui, step: PlanStep, commands: &mut Commands) {
        let check = self.checks.get(&step.package_id);
        theme::card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("Install {}", step.alternative_name))
                        .size(17.0)
                        .strong(),
                );
                risk_badge(ui, step.risk);
            });
            field(ui, "For", |ui| {
                ui.label(format!(
                    "{}. {} stays installed.",
                    step.feature_name, step.windows_component
                ));
            });
            field(ui, "Administrator rights", |ui| {
                ui.label(step.elevation.describe());
            });
            let ready = self.package_status(ui, &step, check);
            if ready && !step.options.is_empty() {
                field(
                    ui,
                    "Installer options. All are off unless you turn them on",
                    |ui| {
                        for (option, mut on) in step.options.iter() {
                            if ui.checkbox(&mut on, option.label()).changed() {
                                commands.push(Command::SetOption {
                                    feature: step.feature_id.clone(),
                                    option,
                                    on,
                                });
                            }
                        }
                    },
                );
            }
            ui.horizontal(|ui| {
                let enabled = ready && !self.is_changing();
                let label = format!("Review {}...", step.alternative_name);
                let review = primary_button(ui, enabled, &label);
                if ui.button("Remove from plan").clicked() {
                    commands.push(Command::ClearChoice(step.feature_id.clone()));
                }
                if review.clicked() {
                    commands.push(Command::Review(Box::new(step)));
                }
            });
            if ready && self.is_changing() {
                ui.weak("Wait for the current installation to finish.");
            }
        });
    }

    /// Shows whether the step can go ahead, and returns true if it can.
    fn package_status(&self, ui: &mut Ui, step: &PlanStep, check: Option<&Check>) -> bool {
        let colors = theme::palette(ui);
        if !step.blockers.is_empty() {
            for blocker in &step.blockers {
                ui.colored_label(colors.danger, blocker);
            }
            return false;
        }
        match check {
            Some(Check::Running) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("Looking up {} in winget...", step.package_id));
                });
                false
            }
            Some(Check::Done(Preflight::Ready(package))) => {
                field(ui, "Package", |ui| {
                    ui.label(format!(
                        "{} {} from the winget source",
                        package.id(),
                        package.version()
                    ));
                });
                ui.collapsing("Publisher, download address and hash", |ui| {
                    for line in package.details() {
                        ui.monospace(line);
                    }
                });
                true
            }
            Some(Check::Done(Preflight::AlreadyInstalled)) => {
                ui.colored_label(
                    colors.good,
                    format!(
                        "{} is already installed. There is nothing to install.",
                        step.alternative_name
                    ),
                );
                false
            }
            Some(Check::Done(Preflight::Failed(problem))) => {
                ui.colored_label(colors.danger, problem);
                false
            }
            None => {
                ui.weak("Not checked since the last change. Select \"Check packages again\".");
                false
            }
        }
    }

    fn activity(&self, ui: &mut Ui, activity: &Activity, commands: &mut Commands) {
        let colors = theme::palette(ui);
        ui.add_space(6.0);
        ui.horizontal(|ui| match &activity.outcome {
            None => {
                ui.spinner();
                ui.strong(format!("Installing {}", activity.title));
                ui.weak(format!("{} s", activity.started.elapsed().as_secs()));
                ui.ctx().request_repaint_after(Duration::from_secs(1));
            }
            Some(outcome) => {
                let (color, text) = describe_outcome(outcome, colors);
                ui.strong(&activity.title);
                ui.colored_label(color, text);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        commands.push(Command::DismissActivity);
                    }
                });
            }
        });
        match &activity.outcome {
            None => {
                ui.weak(
                    "Windows may ask for permission. ReWin does not stop an installer once it has \
                     started, because that could leave it half installed.",
                );
                if let Some(note) = long_install_note(activity.started.elapsed()) {
                    ui.weak(note);
                }
            }
            Some(Outcome::Failed { message } | Outcome::Unverified { message }) => {
                ui.label(message);
            }
            Some(_) => {
                if let Some(feature) = self.services.catalog.feature(&activity.feature_id) {
                    for alternative in &feature.alternatives {
                        if alternative.package_id.as_ref() == Some(&activity.package_id) {
                            self.setup_steps(ui, alternative, commands);
                        }
                    }
                }
            }
        }
        ScrollArea::vertical()
            .id_salt("activity output")
            .max_height(130.0)
            .auto_shrink([false, true])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for (at, line) in &activity.lines {
                    ui.monospace(format!("{:>4} s  {line}", at.as_secs()));
                }
            });
        ui.add_space(4.0);
    }

    fn setup_steps(&self, ui: &mut Ui, alternative: &Alternative, commands: &mut Commands) {
        let steps = self
            .setup
            .get(&alternative.id)
            .map_or(&[][..], Vec::as_slice);
        if steps.is_empty() {
            return;
        }
        let title = format!(
            "Finish setting up {} (optional, once installed)",
            alternative.name
        );
        field(ui, &title, |ui| {
            for step in steps {
                setup_step(ui, step, commands);
            }
            ui.weak("ReWin checks these again when you come back to this window.");
            if ui.button("Check steps again").clicked() {
                commands.push(Command::CheckSteps);
            }
        });
    }

    fn history(&self, ui: &mut Ui, commands: &mut Commands) {
        ui.heading("History");
        ui.label("Every change ReWin has attempted on this PC, newest first.");
        match &self.history {
            Err(problem) => {
                let danger = theme::palette(ui).danger;
                ui.colored_label(danger, format!("The history could not be read: {problem}"));
            }
            Ok(history) => {
                if history.records.is_empty() {
                    ui.add_space(12.0);
                    ui.weak("No changes yet.");
                } else {
                    ui.horizontal(|ui| {
                        if ui.button("Save report...").clicked() {
                            commands.push(Command::SaveReport);
                        }
                        if ui.button("Copy summary").clicked() {
                            commands.push(Command::CopySummary);
                        }
                    });
                }
                for record in history.records.iter().rev() {
                    history_card(ui, record, commands);
                }
                if history.unreadable_lines > 0 {
                    ui.weak(format!(
                        "{} damaged line(s) in the history file were skipped.",
                        history.unreadable_lines
                    ));
                }
            }
        }
    }

    fn about(&self, ui: &mut Ui, commands: &mut Commands) {
        let system: &SystemInfo = &self.services.system;
        ui.heading("About ReWin");
        ui.label(
            "ReWin orchestrates. You decide. Choose the Windows features you want an alternative \
             for, review the proposed changes, and decide when to apply them.",
        );
        section(ui, "This app", |ui| {
            field(ui, "Version", |ui| {
                ui.label(env!("CARGO_PKG_VERSION"));
            });
            field(ui, "License", |ui| {
                ui.label("MIT. The apps in the catalog have their own licenses and are not affiliated with ReWin.");
            });
            field(ui, "Privacy", |ui| {
                ui.label("No account and no telemetry. ReWin goes online only through winget, when you open your plan or install something.");
            });
            field(ui, "History file", |ui| {
                ui.monospace(self.services.history.path().display().to_string());
            });
        });
        section(ui, "This PC", |ui| {
            field(ui, "Windows", |ui| {
                ui.label(system.describe());
            });
            field(ui, "Windows Package Manager", |ui| {
                ui.label(if system.winget_available {
                    "Found"
                } else {
                    "Not found"
                });
            });
        });
        settings_button(ui, SettingsPage::InstalledApps, commands);
    }
}

fn alternative_details(
    ui: &mut Ui,
    feature: &Feature,
    alternative: &Alternative,
    commands: &mut Commands,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(&alternative.name).size(17.0).strong());
        alternative_badges(ui, alternative);
    });
    ui.label(feature.windows_component.relationship.describe());
    bullets(ui, &alternative.notes);
    field(ui, "License", |ui| {
        ui.label(&alternative.license_spdx);
        if let Some(note) = &alternative.license_note {
            ui.label(note);
        }
    });
    field(ui, "Requirements", |ui| {
        let architectures: Vec<&str> = alternative
            .supported_windows
            .architectures
            .iter()
            .map(|a| a.label())
            .collect();
        ui.label(format!(
            "Windows build {} or later, {}. Catalog entry last reviewed {}.",
            alternative.supported_windows.min_build,
            architectures.join(" and "),
            alternative.last_reviewed
        ));
    });
    ui.horizontal_wrapped(|ui| {
        for (label, url) in [
            ("Website", &alternative.project_url),
            ("Source code", &alternative.repository_url),
            ("License text", &alternative.license_url),
        ] {
            if ui.link(label).on_hover_text(url.as_str()).clicked() {
                commands.push(Command::Open(Target::Website(url.clone())));
            }
        }
    });
}

fn setup_step(ui: &mut Ui, step: &StepView, commands: &mut Commands) {
    let colors = theme::palette(ui);
    let (badge_text, color, detail) = match &step.status {
        StepStatus::Done => ("Done", colors.good, None),
        StepStatus::Open { current } => ("Optional", colors.accent, Some(current)),
        StepStatus::Unknown { reason } => ("Check yourself", colors.caution, Some(reason)),
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(&step.title);
        badge(ui, badge_text, color);
    });
    if let Some(detail) = detail {
        ui.weak(detail);
    }
    if step.status == StepStatus::Done {
        return;
    }
    if let Some(first) = &step.first {
        ui.label(first);
    }
    let label = match &step.target {
        Target::DefaultAppsFor(app) => format!("Open Settings: Default apps for {}", app.name),
        Target::Settings(page) => format!("Open Settings: {}", page.label()),
        Target::Website(url) => format!("Open {url}"),
    };
    if ui.button(label).clicked() {
        commands.push(Command::Open(step.target.clone()));
    }
}

fn settings_button(ui: &mut Ui, page: SettingsPage, commands: &mut Commands) {
    if ui
        .button(format!("Open Settings: {}", page.label()))
        .clicked()
    {
        commands.push(Command::Open(Target::Settings(page)));
    }
}

fn history_card(ui: &mut Ui, record: &Record, commands: &mut Commands) {
    let (color, text) = describe_outcome(&record.outcome, theme::palette(ui));
    theme::card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Install {} {}", record.name, record.version));
            ui.colored_label(color, text);
        });
        let time = record.started_at.replace('T', " ").replace('Z', " UTC");
        ui.weak(format!("{time}, package {}", record.package_id));
        if !record.options.is_empty() {
            ui.label(format!("Installer options: {}.", record.options.join("; ")));
        }
        if let Outcome::Failed { message } | Outcome::Unverified { message } = &record.outcome {
            ui.label(message);
        }
        if record.outcome == Outcome::Started {
            ui.label(format!(
                "ReWin has no result for this change. It may have been closed or interrupted. \
                 Check Installed apps to see whether {} is installed.",
                record.name
            ));
        }
        if !matches!(record.outcome, Outcome::Failed { .. }) {
            ui.label(rollback_instructions(&record.name, &record.package_id));
            ui.push_id(&record.id, |ui| {
                settings_button(ui, SettingsPage::InstalledApps, commands);
            });
        }
    });
}

fn describe_outcome(outcome: &Outcome, colors: &theme::Palette) -> (Color32, &'static str) {
    let color = match outcome {
        Outcome::Succeeded => colors.good,
        Outcome::Started | Outcome::RestartRequired | Outcome::Unverified { .. } => colors.caution,
        Outcome::Failed { .. } => colors.danger,
    };
    (color, outcome.label())
}

fn confirmation_dialog(ui: &Ui, review: &Review, commands: &mut Commands) {
    let confirmation = &review.confirmation;
    let step = confirmation.step();
    let height = ui.ctx().content_rect().height();
    let response = dialog(ui, "confirm change").show(ui.ctx(), |ui| {
        ui.set_width(580.0);
        ui.heading(format!("Install {}?", step.alternative_name));
        ScrollArea::vertical()
            .max_height((height - 220.0).max(160.0))
            .show(ui, |ui| {
                field(ui, "Affects", |ui| {
                    ui.label(format!(
                        "{}. {} is not removed or turned off.",
                        step.feature_name, step.windows_component
                    ));
                });
                field(ui, "What ReWin will do", |ui| {
                    ui.label(format!(
                        "Download and install {} {} by running:",
                        step.alternative_name,
                        confirmation.version()
                    ));
                    ui.monospace(confirmation.command_preview());
                });
                if !step.options.is_empty() {
                    field(ui, "Installer options", |ui| {
                        let (on, off) = (step.options.labels_on(), step.options.labels_off());
                        for (state, labels) in [("Turned on", on), ("Left off", off)] {
                            if !labels.is_empty() {
                                ui.label(format!("{state}: {}.", labels.join("; ")));
                            }
                        }
                    });
                }
                field(ui, "Package and source", |ui| {
                    ui.label(format!(
                        "{} from the winget community source. Project: {}",
                        step.package_id, step.repository_url
                    ));
                });
                field(ui, "Administrator rights", |ui| {
                    ui.label(step.elevation.describe());
                });
                field(ui, "What to expect", |ui| {
                    ui.horizontal(|ui| risk_badge(ui, step.risk));
                    bullets(ui, &step.impact);
                });
                field(ui, "Undoing it", |ui| {
                    ui.label(rollback_instructions(
                        &step.alternative_name,
                        &step.package_id,
                    ));
                });
            });
        ui.separator();
        let mut acknowledged = review.acknowledged;
        if ui
            .checkbox(
                &mut acknowledged,
                "I have read this and want to make this change",
            )
            .changed()
        {
            commands.push(Command::Acknowledge(acknowledged));
        }
        ui.horizontal(|ui| {
            if primary_button(ui, review.acknowledged, "Install now").clicked() {
                commands.push(Command::Approve);
            }
            if ui.button("Cancel").clicked() {
                commands.push(Command::CancelReview);
            }
        });
    });
    if response.should_close() {
        commands.push(Command::CancelReview);
    }
}

fn close_dialog(ui: &Ui, commands: &mut Commands) {
    let response = dialog(ui, "close while installing").show(ui.ctx(), |ui| {
        ui.set_width(440.0);
        ui.heading("An installation is still running");
        ui.label(
            "If you close ReWin now, the installer may keep running, but ReWin cannot show or \
             record its result.",
        );
        ui.horizontal(|ui| {
            if primary_button(ui, true, "Keep ReWin open").clicked() {
                commands.push(Command::KeepOpen);
            }
            if ui.button("Close anyway").clicked() {
                commands.push(Command::CloseAnyway);
            }
        });
    });
    if response.should_close() {
        commands.push(Command::KeepOpen);
    }
}

fn dialog(ui: &Ui, id: &str) -> Modal {
    let frame = egui::Frame::popup(ui.style()).inner_margin(20);
    Modal::new(Id::unique(id)).frame(frame)
}

fn section(ui: &mut Ui, title: &str, contents: impl FnOnce(&mut Ui)) {
    ui.add_space(6.0);
    theme::card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.weak(title);
        contents(ui);
    });
}

fn field(ui: &mut Ui, label: &str, contents: impl FnOnce(&mut Ui)) {
    ui.add_space(2.0);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.label(RichText::new(label).small().weak());
        contents(ui);
    });
}

fn bullets(ui: &mut Ui, lines: &[String]) {
    for line in lines {
        ui.label(format!("•  {line}"));
    }
}

fn primary_button(ui: &mut Ui, enabled: bool, label: &str) -> egui::Response {
    let colors = theme::palette(ui);
    let text = if ui.visuals().dark_mode {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    let button = if enabled {
        Button::new(RichText::new(label).color(text)).fill(colors.accent)
    } else {
        Button::new(label)
    };
    ui.add_enabled(enabled, button)
}

fn badge(ui: &mut Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.14))
        .corner_radius(4)
        .inner_margin(Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().color(color));
        });
}

fn risk_badge(ui: &mut Ui, risk: Risk) {
    let colors = theme::palette(ui);
    let color = match risk {
        Risk::Low => colors.good,
        Risk::Medium => colors.caution,
        Risk::High => colors.danger,
    };
    badge(ui, risk.label(), color);
}

fn alternative_badges(ui: &mut Ui, alternative: &Alternative) {
    let colors = theme::palette(ui);
    let license = match alternative.software_type {
        SoftwareType::OpenSource => colors.good,
        _ => colors.caution,
    };
    badge(ui, alternative.software_type.label(), license);
    risk_badge(ui, alternative.risk);
    if alternative.status == Status::ResearchOnly {
        badge(ui, "Research only", colors.caution);
    }
}

/// Some installers stay silent for minutes, so say why the wait is long.
fn long_install_note(elapsed: Duration) -> Option<&'static str> {
    (elapsed >= LONG_INSTALL).then_some("Still running. Some installers take several minutes.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_install_note_appears_only_after_a_minute() {
        assert_eq!(long_install_note(Duration::from_secs(59)), None);
        assert!(long_install_note(Duration::from_secs(60)).is_some());
    }
}
