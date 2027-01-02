# Catalog

Each file in `features` describes one Windows feature and its alternatives. The files are data only.
ReWin rejects unknown fields, unknown actions and anything that looks like a command.

## Add or change an entry

1. Copy an existing file in `features` and edit it.
2. For a new file, add its name to `EMBEDDED` in [src/catalog.rs](../src/catalog.rs).
3. Check the facts below at their source. Do not copy them from memory or from another catalog.
4. Set `last_reviewed` to the day you checked.
5. Run `cargo test`, then `cargo test winget -- --ignored --nocapture`.

## What to check

| Field | Where to look |
|---|---|
| `package_id` | `winget show --id <id> --exact --source winget`. The publisher and download address must belong to the project. |
| `license_spdx`, `license_note` | The license file in the project's repository. The winget and GitHub labels are sometimes wrong. |
| `software_type` | `open_source`, `freeware`, `source_available` or `proprietary`. A public repository does not make a project open source. |
| `elevation` | `Scope` and `ElevationRequirement` in the package's [winget manifest](https://github.com/microsoft/winget-pkgs). Use `possible` if they do not say. |
| `notes` | What the user will notice, what stays under Windows' control, and what the installer changes by default. Read the installer script or package files: look for startup entries, Explorer menus, shortcuts and PATH changes. |
| `install_options` | Extras the installer turns on by default. Each needs a fixed argument in [src/install_options.rs](../src/install_options.rs). |
| `setup_steps` | Optional steps after installing: `default_app`, `clipboard_history_off`, `print_screen_key` or `search_settings`. |
| `registered_name` | The app's value under `Software\RegisteredApplications`. Use `null` if it has none. |

`supported_windows` is the range ReWin offers the app on. It is not a claim that every version in the
range was tested.

## Rules

- Use `research_only` with no actions for anything that changes the Windows shell or is untested.
- `removal_supported` must be `false`, because ReWin cannot remove Windows components.
- Never call a feature "fully replaced".