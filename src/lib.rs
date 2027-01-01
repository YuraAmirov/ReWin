//! ReWin: an open-source Windows customization orchestrator.
//!
//! `catalog` describes, `planner` proposes, the user confirms in `app`, and `executor` acts
//! through `winget`. `setup` guides the optional steps that only Windows itself can apply. See `AGENTS.md` for the safety rules behind this split.

#[cfg(not(windows))]
compile_error!("ReWin runs on Windows only.");

pub mod app;
pub mod catalog;
pub mod executor;
pub mod history;
pub mod install_options;
pub mod planner;
pub mod platform;
pub mod profile;
pub mod setup;
pub mod winget;
