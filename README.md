# ReWin

**Your Windows. Your rules.**

ReWin is an open-source Windows customization orchestrator. It shows what a Windows feature does,
suggests an alternative, and installs that alternative only after you review and confirm the change.

ReWin is not a debloater or an optimizer. It never selects, installs or removes anything by itself.

> **Status: early development.** There is no release yet. See the [plan](docs/PLAN.md).

## What it does

- Lists 13 Windows features with an alternative for each. 11 of the alternatives can be installed.
- Shows the license, risk, administrator rights and rollback limits before you decide.
- Installs one app at a time through Windows Package Manager (`winget`).
- Leaves the extras in ShareX's and Ditto's installers off unless you turn them on.
- Opens the right Windows Settings page for optional steps, such as default apps, and shows when they are done.
- Keeps a history of every change on your PC. You can save it as a report, or copy a short summary
  for a bug report.
- Exports and imports your choices. Importing never installs anything.

ReWin has no account and no telemetry. It goes online only through `winget`, when you open your plan
or install something. It cannot disable or remove Windows components.

After installing an app, see [first steps and hotkeys](docs/HOTKEYS.md).

## Build and run

You need Windows 11 x64, [Rust](https://rustup.rs), and Visual Studio Build Tools with the
**Desktop development with C++** workload.

```powershell
cargo run --release
```

## Test

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all
```

These tests use a fake package manager and change nothing on your PC. Four more are opt-in:

```powershell
# Check the catalog and the install arguments against the real winget. Installs nothing.
cargo test winget -- --ignored --nocapture

# Read this PC's default apps and clipboard setting. Changes nothing.
cargo test live_settings -- --ignored --nocapture

# Save pictures of the main screens to target\screenshots.
cargo test screenshots -- --ignored
```

## How it is built

| Module | Role |
|---|---|
| `catalog` | Loads and checks the entries in [catalog/features](catalog/README.md) |
| `planner` | Turns choices into a plan, and a confirmation into a single-use approval |
| `install_options` | The installer extras a user can turn on, and their fixed arguments |
| `setup` | Optional steps after an install, one file for each kind |
| `executor` | Runs one approved change and records the result |
| `winget` | The only code that starts a process |
| `platform` | Reading Windows' state, and opening links and Settings pages |
| `app` | The interface |

The executor accepts only an approval that comes from the confirmation dialog. An approval cannot be
copied, and running it uses it up.

## Your data

ReWin writes two files, both in `%LOCALAPPDATA%\ReWin`: `history.jsonl` and `rewin.log`. Delete the
folder to remove them.

## License

ReWin is available under the [MIT License](LICENSE). The apps in its catalog have their own licenses.
ReWin is not affiliated with them or with Microsoft. The Rust crates and fonts built into ReWin are
listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).