# Development plan

This turns [AGENTS.md](../AGENTS.md) into tracked work. AGENTS.md sets the rules, and this file
records progress. Update it in the same change as the code.

## Milestones

### 1. Interface and catalog: done

- [x] Desktop app with navigation, in light and dark themes
- [x] Catalog of 13 Windows features, checked when it loads
- [x] Search, category filter and detail pages
- [x] Windows version and architecture detection

### 2. Planner: done

- [x] Explicit choices, with nothing preselected
- [x] Plan with risk, prerequisites, administrator rights and rollback limits
- [x] Separate confirmation for each change

### 3. Installation through winget: code done, needs a real install

- [x] Read-only check of package ID, version and installed state before confirmation
- [x] Direct process start with fixed arguments and the confirmed version
- [x] Live output, plain-language errors and a check after installing
- [x] Local history, written before and after each change
- [ ] **Install each of the 11 installable apps on a test PC or VM, and note the results here**

### 4. User-controlled configuration: started

- [x] Buttons that open the right Windows Settings page, and show when a step is done
- [x] Export and import of choices
- [x] Research supported Windows APIs for the optional next steps
- [x] Automate or guide those steps, see [the design](AUTOMATION.md)
- [ ] Check the steps and installer options with real installs
- [ ] Hotkey instructions for each app

### 5. Disable or uninstall: not started

- [ ] Pick one narrow Windows capability and document its supported API, versions and rollback
- [ ] Uninstall of apps that ReWin installed, using the history as evidence

## Before the first release

- [ ] Code signing certificate, so that Windows SmartScreen can identify the publisher
- [ ] App icon and version information in the executable
- [ ] Third-party notices for the bundled Rust crates and fonts
- [ ] Code of conduct with a contact address
- [ ] Private vulnerability reporting turned on in the GitHub repository settings
- [ ] Test with a screen reader and at high display scaling

## Decisions

| Decision | Reason |
|---|---|
| One crate with modules, not four crates | AGENTS.md asks to split only when boundaries become real. Rust's module privacy already protects the approval type. |
| Each change is confirmed and run on its own | A batch would let one confirmation cover several changes. |
| The catalog is compiled into the app | Nobody can edit it on disk to point at a different package. |
| ReWin never accepts license or source terms | winget then fails, and ReWin explains how to read and accept the terms in a terminal. |
| A running install cannot be cancelled | Stopping an installer part-way can leave a broken app. |
| Only DirectX 12 is compiled in | Intel's Vulkan driver 30.0.101.2079 crashed the app at startup. |
| Open-Shell and ExplorerPatcher are research only | They change the Windows shell, and ReWin has not tested them. |
| EarTrumpet is labelled source available | Its license excludes three named companies, so it does not meet the usual definition of open source. |