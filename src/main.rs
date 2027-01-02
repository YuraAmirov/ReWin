#![windows_subsystem = "windows"]

use std::{
    fs::{self, File, OpenOptions},
    path::Path,
    sync::{Arc, Mutex},
};

use eframe::egui;
use rewin::{
    app::{ReWinApp, Services},
    catalog::Catalog,
    history::History,
    platform::{self, LiveSettings, SystemInfo},
    winget::Winget,
};

const MAX_LOG_BYTES: u64 = 1024 * 1024;

fn main() {
    if let Err(problem) = run() {
        tracing::error!(%problem, "ReWin could not start");
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("ReWin could not start")
            .set_description(problem)
            .show();
    }
}

fn run() -> Result<(), String> {
    let data_dir = platform::data_dir()
        .ok_or("Windows did not provide a folder for app data (LOCALAPPDATA is not set).")?;
    // Logging is optional, so a failure here does not stop the app.
    if let Ok(file) = open_log(&data_dir) {
        tracing_subscriber::fmt()
            .with_writer(Mutex::new(file))
            .with_ansi(false)
            .with_max_level(tracing::Level::INFO)
            .init();
    }
    let system = SystemInfo::detect();
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        ?system,
        "ReWin started"
    );

    let services = Services {
        catalog: Catalog::embedded().map_err(|error| error.to_string())?,
        system,
        packages: Arc::new(Winget::detect()),
        windows: Arc::new(LiveSettings),
        history: History::new(data_dir.join("history.jsonl")),
        open: Box::new(platform::open),
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ReWin")
            .with_inner_size([1080.0, 760.0])
            .with_min_inner_size([760.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native(
        "ReWin",
        options,
        Box::new(|context| Ok(Box::new(ReWinApp::new(&context.egui_ctx, services)))),
    )
    .map_err(|error| error.to_string())
}

fn open_log(data_dir: &Path) -> std::io::Result<File> {
    fs::create_dir_all(data_dir)?;
    let path = data_dir.join("rewin.log");
    let too_large = fs::metadata(&path).is_ok_and(|m| m.len() > MAX_LOG_BYTES);
    OpenOptions::new()
        .create(true)
        .write(true)
        .append(!too_large)
        .truncate(too_large)
        .open(path)
}
