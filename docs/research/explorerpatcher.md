# Research: ExplorerPatcher

Checked 2027-01-02 against upstream sources. ReWin has **not** installed or tested it.

**Decision: stays research only, risk high.**

## What it changes

- Its installer writes a `dxgi.dll` into the Windows folder and the Start menu host folder, so that it
  loads inside Explorer
  ([source](https://github.com/valinet/ExplorerPatcher/blob/26100.9711.71.3/ep_setup/ep_setup.c#L1408-L1441)).
- It uses downloaded or cached Microsoft symbols for some functions
  ([wiki](https://github.com/valinet/ExplorerPatcher/wiki/Symbols)).
- The installer asks for administrator rights and restarts Explorer
  ([README](https://github.com/valinet/ExplorerPatcher/blob/master/README.md#how-to)).

Adding a file to the Windows folder to change the shell is close to what `AGENTS.md` rules out
("patching system binaries"). Decide that question before any further work.

## Maintenance

Latest stable release: 26100.9711.71.3, 20 November 2026
([release](https://github.com/valinet/ExplorerPatcher/releases/tag/26100.9711.71.3)). License:
[GPL-2.0](https://github.com/valinet/ExplorerPatcher/blob/26100.9711.71.3/LICENSE).

## What a Windows update can break

- The same release fixes taskbar crash loops on some builds and falls back to the Windows taskbar when
  it is not compatible.
- In 2024 the project told users to uninstall it before updating to Windows 11 24H2
  ([release notes](https://github.com/valinet/ExplorerPatcher/releases/tag/22621.4317.67.1_b93337a)).
- The project warns that `explorer.exe` will not start if the DLL is present but security software
  blocks it from loading, and says not to install it on PCs with SentinelOne.

## Recovery and uninstall

For a black screen, from the project's
[FAQ](https://github.com/valinet/ExplorerPatcher/wiki/Frequently-asked-questions#help-my-screen-is-black):

1. Press **Ctrl+Shift+Esc** to open Task Manager.
2. Choose **Run new task** and enter `explorer.exe`.
3. Hold **Ctrl+Alt+Shift** while pressing Enter, until the taskbar appears. Explorer then starts
   without ExplorerPatcher.

Then uninstall it from its **Properties** window, from Installed apps, or with
`ep_setup.exe /uninstall`
([README](https://github.com/valinet/ExplorerPatcher/blob/master/README.md#uninstalling)).

## Not verified

- A current Microsoft compatibility hold that names ExplorerPatcher.
