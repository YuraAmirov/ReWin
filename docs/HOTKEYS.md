# First steps and hotkeys

What to do after ReWin installs an app. These are the defaults of a new installation. If you used the
app before, your own settings may differ.

**How this was checked:** against each project's source code or official documents for the version
shown. It has **not** yet been checked on a real installation. If something differs on your PC, please
open an issue with the app version.

None of these apps removes a Windows feature.

A hotkey works only while its app is running. If an app does not start with Windows, open it from the
Start menu first.

## ShareX 22.5.0

| To | Press |
|---|---|
| Capture a region | Ctrl+Print Screen |
| Capture the full screen | Print Screen |
| Capture the active window | Alt+Print Screen |
| Record the screen | Shift+Print Screen |
| Record a GIF | Ctrl+Shift+Print Screen |

- By default a capture is copied to the clipboard and saved on your PC. It is not uploaded.
- Change the keys in **Hotkey settings...**.
- If Print Screen opens Snipping Tool instead, change that in Windows **Settings > Accessibility >
  Keyboard**.

Source: [hotkeys](https://github.com/ShareX/ShareX/blob/v22.5.0/ShareX/HotkeyManager.cs#L223-L231),
[after capture](https://github.com/ShareX/ShareX/blob/v22.5.0/ShareX/TaskSettings.cs#L56)

## Ditto 3.25.113.0

1. Press **Ctrl+`** (the key above Tab on a US keyboard), or click the Ditto icon near the clock.
2. Select an item and press **Enter** to paste it. **Shift+Enter** pastes it as plain text.

Change the key in **Options > Keyboard Shortcuts > Activate Ditto**.

Source: [quick start](https://github.com/sabrogden/Ditto/blob/3.25.113.0/ReadMe.md#L17-L22),
[plain text](https://github.com/sabrogden/Ditto/blob/3.25.113.0/src/ActionEnums.cpp#L470-L477)

## EarTrumpet 2.3.0.0

- Click the EarTrumpet icon near the clock to set the volume of each app. Windows may hide the icon
  behind the **^** arrow.
- No hotkey is set. To add one, open EarTrumpet's **Settings > General > Shortcuts** and set **Open
  Taskbar flyout**.

Source: [shortcut settings](https://github.com/File-New-Project/EarTrumpet/blob/2.3.0.0/EarTrumpet/UI/ViewModels/EarTrumpetShortcutsPageViewModel.cs#L7-L22)

## Flow Launcher 2.1.4

- Press **Alt+Space** and start typing. While Flow Launcher runs, this key no longer opens a window's
  menu.
- Change the key in **Settings > Hotkeys > Open Flow Launcher**.

Source: [default hotkey](https://github.com/Flow-Launcher/Flow.Launcher/blob/v2.1.4/Flow.Launcher.Infrastructure/UserSettings/Settings.cs#L41)

## Files 4.4.0

| To | Press |
|---|---|
| Open a new tab | Ctrl+T |
| Type a folder path | Ctrl+L or Alt+D |

Change the keys in **Settings > Actions**.

Source: [new tab](https://github.com/files-community/Files/blob/v4.4/src/Files.App/Actions/Navigation/NewTabAction.cs#L18-L27),
[path bar](https://github.com/files-community/Files/blob/v4.4/src/Files.App/Actions/Global/EditPathAction.cs#L21-L25),
[actions](https://files.community/docs/customize-settings/actions)

## Notepad++ 8.9.9.1

**Ctrl+N** starts a new file and **Ctrl+O** opens one. Change keys in **Settings > Shortcut
Mapper...**.

Source: [defaults](https://github.com/notepad-plus-plus/notepad-plus-plus/blob/v8.9.9.1/PowerEditor/src/Parameters.cpp#L103-L109)

## ImageGlass 10.1.0.1221

**Ctrl+O** opens an image. The **Right** and **Left** arrows show the next and previous image. Change
keys in **Settings > Keyboard > Menu hotkeys**.

Source: [defaults](https://github.com/d2phap/ImageGlass/blob/10.1.0.1221/source/ImageGlass.Lib/Common/ServiceProviders/AppAPIs/AppAPIProvider_Hotkeys.cs#L55-L78)

## VLC media player 3.0.24

| To | Press |
|---|---|
| Open a file | Ctrl+O |
| Play or pause | Space |
| Next or previous item in the playlist | N or P |

Change keys in **Tools > Preferences > Hotkeys**.

Source: [playback keys](https://github.com/videolan/vlc/blob/3.0.24/src/libvlc-module.c#L2356-L2363),
[menu](https://github.com/videolan/vlc/blob/3.0.24/modules/gui/qt/menus.cpp#L360-L361)

## SumatraPDF 3.6.1

**Ctrl+O** opens a document. **N** and **P** go to the next and previous page. **Page Down** and
**Page Up** scroll.

Source: [defaults](https://github.com/sumatrapdfreader/sumatrapdf/blob/3.6.1rel/src/Accelerators.cpp#L185-L213)

## 7-Zip 26.07

Right-click an archive, open the **7-Zip** menu, and choose **Extract Here**. If you don't see
**7-Zip**, choose **Show more options** first.

Source: [menu text](https://github.com/ip7z/7zip/blob/26.07/CPP/7zip/UI/Explorer/resource2.rc#L11-L12),
[submenu default](https://github.com/ip7z/7zip/blob/26.07/CPP/7zip/UI/Common/ZipRegistry.cpp#L592)

## WezTerm 20240203-110809-5046fc22

- Open **WezTerm** from the Start menu. **Ctrl+Shift+T** opens a new tab.
- To start in a folder, right-click it and choose **Open WezTerm here**. It may be under **Show more
  options**.
- Change keys in the `keys` section of `.wezterm.lua` in your user folder.

Source: [installer](https://github.com/wez/wezterm/blob/20240203-110809-5046fc22/ci/windows-installer.iss#L57-L75),
[default keys](https://github.com/wez/wezterm/blob/20240203-110809-5046fc22/docs/config/default-keys.md),
[configuration](https://github.com/wez/wezterm/blob/20240203-110809-5046fc22/docs/config/keys.md)
