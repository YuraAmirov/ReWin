# Research: Open-Shell

Checked 2027-01-02 against upstream sources. ReWin has **not** installed or tested it.

**Decision: stays research only, risk high.**

## What it changes

- Replaces the Start menu by loading its own library, which installs a message hook in Explorer
  ([source](https://github.com/Open-Shell/Open-Shell-Menu/blob/v4.4.198/Src/StartMenu/StartMenu.cpp#L38-L101)).
- The installer selects the Start menu, Classic Explorer and its updater by default
  ([source](https://github.com/Open-Shell/Open-Shell-Menu/blob/v4.4.198/Src/Setup/Setup.wxs#L57-L121)).
- winget package `Open-Shell.Open-Shell-Menu` installs for all users, so expect an administrator
  prompt ([manifest](https://github.com/microsoft/winget-pkgs/tree/master/manifests/o/Open-Shell/Open-Shell-Menu)).

## Maintenance

Latest stable release: 4.4.198, 12 May 2026
([release](https://github.com/Open-Shell/Open-Shell-Menu/releases/tag/v4.4.198)). License:
[MIT](https://github.com/Open-Shell/Open-Shell-Menu/blob/v4.4.198/LICENSE).

## What a Windows update can break

- 4.4.198 fixed open and save dialogs that got stuck after a Windows 11 update
  ([release notes](https://github.com/Open-Shell/Open-Shell-Menu/releases/tag/v4.4.198)).
- A later change fixes an Explorer crash in 4.4.198 when exiting with the menu open
  ([commit](https://github.com/Open-Shell/Open-Shell-Menu/commit/844da62e2c11bed094db04db69f5e0a3a84bfdfd)).

## Recovery and uninstall

From the project's
[FAQ](https://github.com/Open-Shell/Open-Shell-Menu/wiki/FAQ#what-is-the-safest-way-to-uninstall-open-shell):
right-click Start and choose **Exit**, hide the Open-Shell Explorer toolbar, close Explorer windows,
then uninstall it from Installed apps (Windows 11) or Programs and Features. A restart may be needed.

## Not verified

- A recovery procedure for a black screen.
- A Microsoft compatibility hold that names Open-Shell.

## Before ReWin could offer it

Test install, a Windows update, and uninstall on a virtual machine, including Arm64 if supported.
