# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). The section of a version is the text of its GitHub release.

## [Unreleased]

## [0.2.1] - 2026-12-12

### Changed

- The app icon is drawn without its dark tile: white lines on a transparent background, with the
  same margin as in all Latinum apps.
- The window, the taskbar and the FreeRDP windows show the icon on a transparent background.

## [0.2.0] - 2026-12-12

First published release; 0.1.0 existed only as a test build.

### Added

- Setting *Translucent window background* (*General → Appearance*, `transparent-background`, on by
  default); off: an opaque dark background.
- Updates from GitHub: Fenestra looks for a new version at the configured interval (off, releases
  or also pre-releases), announces it once and installs it after confirmation (checksum, replace
  `fenestra.exe`, restart). Access through the read token `latinum/github/releases` from the
  Windows Credential Manager.
- Connection list with Connect, Edit, Duplicate and Remove.
- Settings per connection: host and port, user and domain, password (stored or asked every
  time), certificate, full screen or window, monitors (queried from FreeRDP), span all monitors,
  size, window position, adjust resolution, scaling, clipboard, sound, microphone, home folder,
  further drives, toolbar and further arguments; preview of the command line without the
  password.
- Import of a line from the previous `.bat`.
- Passwords in the Windows Credential Manager (`fenestra/<user>@<host>`); FreeRDP receives them
  through standard input, never through the command line.
- Toolbar above the session: full screen, minimise, capture input, reconnect, settings, pin,
  disconnect; hides itself automatically.
- Plain-language messages on how a connection ended, with FreeRDP's log (passwords in it masked).
- `--connect <name>` for shortcuts.
- Protection against two instances of Fenestra running at the same time: changes another
  instance has made to the configuration in the meantime are not overwritten.

### Changed

- New look following the shared design system *Latinum Glas*: a dark veil over the blurred desktop
  (Windows 11 22H2 and later), white as the only accent, line icons instead of the symbol font, a
  custom title bar, new buttons, switches, drop-down lists and banners on all pages, in all
  dialogs and in the toolbar. New app icon (a window within a window).
- Fenestra stays dark even when Windows is set to light mode.

### Fixed

- The buttons of a connection in the list (Connect, Edit, menu) did not respond: the area for the
  double-click lay on top of them. A double-click on the name now also connects, and a
  double-click on "Connect" no longer disconnects right away.
- "Connected" was shown immediately, even when the host was unreachable: Fenestra took FreeRDP's
  dialogs for the session. Fenestra now checks before every start (also on "Reconnect") whether
  the host answers, counts only the session window as connected and only then minimises itself.
- The toolbar's "Full screen" button did not switch between full screen and window: FreeRDP read
  the toggle key only after it had already been released. The keys are now sent with a short
  pause and only while the session is in the foreground.
- During a connection the taskbar showed a separate button for FreeRDP. FreeRDP's windows are now
  grouped under Fenestra's button from the start, carry Fenestra's icon and are called
  "<connection> - Fenestra" instead of "FreeRDP: <host>". Unpin a previously pinned Fenestra and
  pin it again.
- A double-click on "Full screen" or "Input" in the toolbar switched straight back; now only the
  first click counts.
- In full screen on a particular monitor the connection aborted before starting ("virtual desktop
  width must be 200 <= 64"): FreeRDP had measured the monitor as 64×64 pixels. The cause is still
  open; Fenestra works around the error under certain conditions: for connections in full screen,
  across several monitors, on the work area or as RemoteApp it turns on FreeRDP's fallback
  measurement (`FREERDP_WLROOTS_HACK=1`) when all monitors run at 100 % (only there does it
  measure accurately) and the variable is not already set. It takes effect from FreeRDP 3.24,
  reliably only from 3.34. The connection log names the version, the DPI of the monitors and the
  decision. In addition, Fenestra leaves FreeRDP's measuring window alone.
