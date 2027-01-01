//! Runs one approved change and records what happened.

use crate::{
    history::{History, Outcome, Record},
    planner::ApprovedInstall,
    winget::{InstallResult, PackageManager},
};

/// Consumes the approval, so running the same change again needs a new confirmation.
pub fn execute(
    approved: ApprovedInstall,
    packages: &dyn PackageManager,
    history: &History,
    on_output: &mut dyn FnMut(String),
) -> Outcome {
    let mut record = Record::started(&approved);
    if let Err(error) = history.append(&record) {
        return Outcome::Failed {
            message: format!(
                "Nothing was changed, because ReWin could not write to its history file: {error}"
            ),
        };
    }
    let id = &approved.step().package_id;
    tracing::info!(package = %id, version = %approved.version(), "install started");

    let outcome =
        match packages.install(id, approved.version(), &approved.step().options, on_output) {
            InstallResult::Failed(message) => Outcome::Failed { message },
            InstallResult::RestartRequired => Outcome::RestartRequired,
            InstallResult::Completed => match packages.is_installed(id) {
                Ok(true) => Outcome::Succeeded,
                Ok(false) => Outcome::Unverified {
                    message: "winget reported success but does not list the app as installed."
                        .to_owned(),
                },
                Err(problem) => Outcome::Unverified {
                    message: format!(
                        "winget reported success, but the check afterwards failed: {problem}"
                    ),
                },
            },
        };
    tracing::info!(package = %id, ?outcome, "install finished");

    record.outcome = outcome.clone();
    if let Err(error) = history.append(&record) {
        tracing::error!(%error, "could not record the outcome");
        on_output(format!(
            "ReWin could not save this result to its history: {error}"
        ));
    }
    outcome
}
