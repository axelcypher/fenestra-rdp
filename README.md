# Fenestra

Lightweight launcher for [FreeRDP](https://www.freerdp.com/) (`freerdp-sdl3.exe`) on Windows:
saved connections instead of `.bat` files, a settings dialog and a small toolbar during the
connection. Part of the Latinum family (Tessera, Castellan, Cavea, Scry) and in the same design.

Passwords are never stored in the configuration and never on a command line, but in the
Windows Credential Manager.

## Setup

1. Extract the zip folder, for example to `F:\Tools\Fenestra`.
2. Start `fenestra.exe`. If `freerdp-sdl3.exe` sits next to it or is on the `PATH`, Fenestra finds
   it on its own; otherwise enter the path under **Allgemein** (General). Fenestra needs FreeRDP 3
   or newer (tested with 3.26).
3. **Aus .bat importieren** (Import from .bat): paste the line from your existing `.bat`, for example
   `start .\freerdp-sdl3.exe /monitors:2 /f /w:1915 /h:1000 /window-position:1920x0 /v:pc.example.internal /u:user@example.com`.
   Fenestra takes over the host, user, monitors, size, position and the remaining switches;
   anything unknown ends up under *Weitere Argumente* (Additional arguments), and a password
   (`/p:`, also for a gateway or proxy) is never taken over.
4. **Verbinden** (Connect) (or double-click the connection): The first time, Fenestra asks once
   for the password and stores it in the Credential Manager (entry
   `fenestra/<benutzer>@<rechner>`). Before starting, Fenestra checks whether the host responds;
   „verbunden“ (connected) is shown only once the session window is open.

## During the connection

The toolbar sits at the top centre above the session. It shows the name and duration of the
connection and has buttons for full screen, minimise, grab or release keyboard and mouse,
reconnect, settings, pin and disconnect. When not pinned, it shrinks to a narrow handle shortly
after the mouse leaves it and opens again when the pointer touches the handle. It appears only
while the session is in the foreground and never takes the keyboard away from the session.

The toolbar sends full screen and grab as FreeRDP's keyboard shortcuts (right Shift + Enter
or + G). If you changed these shortcuts in `sdl-freerdp.json`, use your own keys for them.

Only Fenestra appears in the taskbar: FreeRDP's windows are grouped under Fenestra's button from
the start, carry Fenestra's icon and are named after the connection („Arbeit - Fenestra“, or
your own `/t:` from the additional arguments). If you pinned Fenestra before this version, unpin
the old entry and pin Fenestra again (Fenestra now has its own taskbar identity).

Configurable per connection: hide the toolbar automatically, always show it, or turn it off.

## Signature

`fenestra.exe` is signed with the Latinum certificate, a self-issued certificate for all
Latinum apps. So that Windows knows the publisher „Latinum“ and no longer asks about an
unknown publisher, you trust it once, in a PowerShell **as Administrator** in the extracted
folder (that is where `latinum-codesign.cer` is):

```powershell
Import-Certificate -FilePath .\latinum-codesign.cer -CertStoreLocation Cert:\LocalMachine\Root
Import-Certificate -FilePath .\latinum-codesign.cer -CertStoreLocation Cert:\LocalMachine\TrustedPublisher
```

What this allows: the PC then trusts programs signed with this certificate. It is only good for
signing programs (its sole purpose is code signing; it is not a CA certificate that could issue
certificates for websites; `packaging/sign.ps1` signs with no other). Anyone holding the private
key could sign programs that this PC trusts; it is therefore kept only on the maintainer's PC
and as a secret of the Latinum repositories. To undo: delete the certificate „Latinum“ in
`certlm.msc` under *Vertrauenswürdige Stammzertifizierungsstellen* (Trusted Root Certification
Authorities) and *Vertrauenswürdige Herausgeber* (Trusted Publishers).

SmartScreen may still hold up a file downloaded in the browser once more, because it only knows
purchased certificates with a reputation; updates that Fenestra downloads itself are not affected.

## Desktop shortcut

`fenestra.exe --connect "Arbeitsplatz"` connects immediately; when the connection ends normally,
Fenestra closes again. The ready-made line is in the connection's settings under
*Erweitert → Verknüpfung* (Advanced → Shortcut).

## Password

* **Gespeichert** (Saved, default): Fenestra reads it from the Credential Manager when
  connecting and passes it to FreeRDP via standard input (`/args-from:stdin`), not via the
  command line, which other programs could see.
* **Jedes Mal fragen** (Ask every time): Fenestra stores nothing; FreeRDP asks itself. When
  saving, Fenestra removes a previously stored password if no other connection uses it.
* If the server reports a failed logon, Fenestra offers *Passwort ändern* (Change password).

## Updates

Fenestra asks GitHub for a new version every 6 hours (configurable under *Allgemein*: off,
releases only or also pre-releases; interval from hourly to weekly). A new version is announced
once at the top of the list and then stays as the button *Update X.Y.Z* in the list header.
Nothing is downloaded until you confirm: Fenestra verifies the checksum, replaces
`fenestra.exe` and restarts (all connections must be disconnected for this).

The repository is private. Fenestra therefore needs the read token
`latinum/github/releases` in the Credential Manager; Castellan creates it. By hand
(prompts for the token, so it does not end up on the command line):

```bat
cmdkey /generic:latinum/github/releases /user:latinum /pass
```

## Configuration

`%APPDATA%\Fenestra\config.toml`, written by Fenestra and readable by hand:

```toml
minimize-on-connect = true
transparent-background = true   # Glas: der Desktop scheint verschwommen durch (ab Windows 11 22H2)

[update]
enabled = true
channel = "stable"         # oder "prerelease"
interval-hours = 6

[[profiles]]
name = "Arbeitsplatz"
host = "pc.example.internal"
username = "user@example.com"
password = "stored"        # oder "ask"
certificate = "ask"        # "tofu" oder "ignore"
toolbar = "auto-hide"      # "pinned" oder "off"
extra-args = ["/gfx:AVC444"]

[profiles.display]
mode = "fullscreen"        # oder "window"
monitors = [2]
width = 1915
height = 1000
position = { x = 1920, y = 0 }
dynamic-resolution = true

[profiles.resources]
clipboard = true
audio = "local"            # "remote" oder "off"
```

## Development

Rust 2024 (MSRV 1.89) with eframe/egui. Structure and decisions:
[docs/architecture.md](docs/architecture.md), releases: [docs/releasing.md](docs/releasing.md),
reviews: [docs/reviews/README.md](docs/reviews/README.md), working rules: [CLAUDE.md](CLAUDE.md).
