# Automating the "Optional next steps"

Status: phases 0 to 2 are done. Phase 3, checking on a real PC, is still open.

## Goal

After an install, the user should finish the setup with as few clicks as Windows allows. ReWin should
show which steps are already done, and must never say a step is done without checking.

## What Windows allows

Seven steps exist today: five for default apps, one for clipboard history and one for Print Screen.

| Step | Read the current state | Change it from ReWin | Plan |
|---|---|---|---|
| Default apps (7-Zip, ImageGlass, Notepad++, SumatraPDF, VLC) | Yes, with [`AssocQueryString`][query] | **No.** [Microsoft requires][defaults] the change to go through Windows' own UI, and the UCPD driver blocks apps that try. | Guide |
| Clipboard history (Ditto) | Yes, with [`Clipboard.IsHistoryEnabled`][clipboard] | No documented way found, only an undocumented registry value | Guide |
| Print Screen key (ShareX) | Only through an undocumented registry value | **Yes, during the install.** ShareX's installer has an option for it. | Automate |

"Guide" means that ReWin opens the exact Settings page, waits for the user's change, and marks the
step done when Windows reports it.

Writing the undocumented registry values is left out. AGENTS.md allows registry changes only when
they are documented.

## What installers change by default

ReWin's first version did not mention these changes. They come from reading each project's installer
files, and a real install still has to confirm them.

| App | Default change | ReWin now |
|---|---|---|
| ShareX | The six options below | Off, unless the user turns them on |
| Ditto | Starts with Windows | Off, unless the user turns it on |
| Ditto | Starts right after installing | Says so |
| EarTrumpet | Starts with Windows | Says so |
| VLC | Desktop shortcut, registration for media files and discs | Says so |
| WezTerm | File Explorer menu entry, system PATH, always needs administrator rights | Says so |
| Notepad++, 7-Zip | File Explorer menu entries. Notepad++ also adds an updater. | Says so |
| SumatraPDF | PDF previews in File Explorer | Says so |

Nothing similar was found for Flow Launcher, Files and ImageGlass.

ShareX's [installer script][sharex] has six options with no `unchecked` flag, so a silent install turns
them all on:

- run ShareX when Windows starts
- stop Print Screen from opening Snipping Tool
- add an "Upload with ShareX" entry to the Explorer menu
- add a "Send to" shortcut
- add a desktop shortcut
- turn on browser extension support

## Design

Two small additions cover everything. Neither needs a new kind of system change, so the approval,
executor and history flow stays as it is.

### 1. Installer options

The user picks options before confirming, and the confirmation lists them.

- The catalog names an option, for example `sharex_start_with_windows`. It never contains arguments.
- `InstallOption` is a Rust enum that maps each name to fixed installer arguments.
- `winget::install_args` adds them through winget's `--custom` flag, which adds to the package's own
  arguments. ShareX and Ditto use Inno Setup's [`/TASKS`][inno], which turns off every option it does not
  name. Options added in later versions therefore stay off too.
- History records the chosen options. Older history lines must still load.

### 2. Guided steps

```text
catalog (data)            setup (behavior)              platform (Windows)
SetupStepSpec   ------->  trait SetupStep   ------->    trait WindowsSettings
 default_app               DefaultAppStep                default_app(file_type)
 clipboard_history_off     ClipboardHistoryOffStep       registered_app(name)
 print_screen_key          PrintScreenKeyStep            clipboard_history_enabled()
```

```rust
trait SetupStep {
    fn title(&self) -> String;
    fn status(&self, windows: &dyn WindowsSettings) -> StepStatus;
    fn target(&self, windows: &dyn WindowsSettings) -> Target;
}

pub enum StepStatus {
    Done,
    Open { current: String }, // for example "Now: .pdf opens in Microsoft Edge."
    Unknown { reason: String },
}
```

This is the object-oriented part, and it is limited to where it helps:

- **Traits for behavior.** Each kind of step is one struct in one file. The interface only knows
  `SetupStep`, so a new kind needs no interface changes.
- **An enum for catalog data.** The compiler then points out every place that a new kind must be handled.
- **`WindowsSettings` for Windows calls.** Tests use a fake, as they already do for `PackageManager`.
- **No plugin system, inheritance or generic workflow engine.** Three kinds of step do not justify them.

To add a step to another app, edit its catalog file. To add a new kind, add one enum variant, one file
and its tests.

### What the user sees

A **Finish setting up** list replaces "Optional next steps, which you do yourself".

- Each step shows Done, what it is set to now, or why ReWin cannot tell.
- One button opens the exact page, such as VLC's own default apps page, when the app has registered one.
  Otherwise it opens the general page, and the text says which file type to look for.
- ReWin checks again when its window regains focus, and only while the list is visible.
- Nothing opens by itself. Every step stays optional.

## Work

### Phase 0: correct what ReWin says

- [x] Read the installer of all 11 installable apps for changes made by default
- [x] Correct the ShareX notes, and any others that are incomplete
- [x] Add "record installer side effects" to the catalog guide

### Phase 1: installer options

- [x] Add `InstallOption`, the catalog field, the choices in the plan, and the confirmation text
- [x] Confirm in winget's source that `--custom` adds to the package's own switches and does not replace them
- [x] Test that only fixed arguments can reach winget, and that old history still loads

### Phase 2: guided steps

- [x] Add `setup` and `WindowsSettings`, and move the catalog to schema version 2
- [x] Find the app's name in `RegisteredApplications` when needed, and escape it in the link
- [x] Build the **Finish setting up** list and remove `follow_ups`
- [x] Test done, open and unknown steps, plus an app that is not registered

### Phase 3: check on a real PC

- [ ] Install each affected app in a VM, and compare the result with what ReWin said
- [ ] Install ShareX and Ditto with their options off, and check that they stay off
- [ ] Open each app's default apps page, change a default, and see ReWin mark it done

## Risks

| Risk | Response |
|---|---|
| 7-Zip and Notepad++ may have no default apps page. No registration was found in their source. | Use the general page. Confirm in phase 3. |
| ImageGlass's winget package declares no file types. The app registers itself from its own settings. | Tell the user to turn it on in ImageGlass first. |
| ShareX renames an installer option | The option would then have no effect. Recheck the script at each catalog review. |
| Microsoft changes a Settings link | The button would open the wrong page. Try each link before a release. |

## Decisions

Agreed on 2026-12-27:

1. **No installer option starts ticked,** because ReWin must never preselect a change.
2. **Default apps and clipboard history are guided.** Default apps have no alternative. A clipboard switch
   would need an exception to the registry rule in AGENTS.md, and could break with a Windows update.

[query]: https://learn.microsoft.com/en-us/windows/win32/api/shlwapi/nf-shlwapi-assocquerystringw
[defaults]: https://learn.microsoft.com/en-us/windows/apps/develop/windows-integration/default-apps-platform#security-considerations-for-the-app-defaults-platform
[clipboard]: https://learn.microsoft.com/en-us/uwp/api/windows.applicationmodel.datatransfer.clipboard.ishistoryenabled
[inno]: https://jrsoftware.org/ishelp/topic_setupcmdline.htm
[sharex]: https://github.com/ShareX/ShareX/blob/v22.5.0/ShareX.Setup/InnoSetup/ShareX-setup.iss
