//! The configuration: the connection profiles and the general settings, kept in one TOML file
//! (`%APPDATA%\Fenestra\config.toml`).
//!
//! Passwords are never part of it. A profile only says whether its password lies in the Windows
//! Credential Manager ([`PasswordMode::Stored`]) or whether FreeRDP asks for it.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The default RDP port.
pub const DEFAULT_PORT: u16 = 3389;

/// The smallest window size (width, height) Fenestra gives FreeRDP for `/w:` and `/h:`.
pub const MIN_SIZE: (u32, u32) = (480, 320);

/// The largest width or height FreeRDP is given.
pub const MAX_SIZE: u32 = 16384;

/// Everything Fenestra keeps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Config {
    /// The path of `freerdp-sdl3.exe`; empty: next to Fenestra or in `PATH`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub freerdp: Option<PathBuf>,
    /// Whether the main window is minimized while a connection is open.
    pub minimize_on_connect: bool,
    /// Whether the main window lets the blurred desktop shine through (Windows 11 22H2 and later);
    /// off: `#161616` (a way out where the glass disturbs).
    pub transparent_background: bool,
    /// Automatic updates (`[update]`).
    pub update: UpdateSettings,
    /// The connections, in the order they are listed.
    pub profiles: Vec<Profile>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            freerdp: None,
            minimize_on_connect: true,
            transparent_background: true,
            update: UpdateSettings::default(),
            profiles: Vec::new(),
        }
    }
}

/// Which releases the updater offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UpdateChannel {
    /// Releases only.
    #[default]
    Stable,
    /// Releases and prereleases (`0.3.0-rc.1`). Test builds are never offered.
    Prerelease,
}

/// `[update]`: Fenestra looks for a new release on GitHub shortly after the start and then every
/// `interval-hours` (see [`crate::update`]). Nothing is downloaded before you confirm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct UpdateSettings {
    /// Look automatically; *Jetzt prüfen* works also when this is off.
    pub enabled: bool,
    /// Which releases are offered.
    pub channel: UpdateChannel,
    /// Hours between two checks (1 to 720; other values are clamped).
    pub interval_hours: u32,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self { enabled: true, channel: UpdateChannel::Stable, interval_hours: 6 }
    }
}

/// One connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Profile {
    /// The name shown in the list; unique (ignoring case).
    pub name: String,
    /// The computer: a host name, an IPv4 address or an IPv6 address (without brackets).
    pub host: String,
    /// The port; `None`: 3389.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    /// The user name (`user`, `user@domain` or `DOMAIN\user`); empty: FreeRDP asks.
    pub username: String,
    /// The domain; empty: none.
    pub domain: String,
    /// Where the password comes from.
    pub password: PasswordMode,
    /// What happens with the server's certificate.
    pub certificate: CertificateMode,
    /// Screen, monitors and window.
    pub display: Display,
    /// Local devices in the session.
    pub resources: Resources,
    /// The toolbar during the connection.
    pub toolbar: ToolbarMode,
    /// More FreeRDP arguments, one per entry (for example `/gfx:AVC444`).
    pub extra_args: Vec<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: String::new(),
            host: String::new(),
            port: None,
            username: String::new(),
            domain: String::new(),
            password: PasswordMode::Stored,
            certificate: CertificateMode::Ask,
            display: Display::default(),
            resources: Resources::default(),
            toolbar: ToolbarMode::AutoHide,
            extra_args: Vec::new(),
        }
    }
}

impl Profile {
    /// The port that applies.
    pub fn port(&self) -> u16 {
        self.port.unwrap_or(DEFAULT_PORT)
    }

    /// `user@host` (or `host` without a user name), with the port when it is not 3389.
    pub fn summary(&self) -> String {
        let host = if self.port() == DEFAULT_PORT {
            self.host.clone()
        } else if self.host.contains(':') {
            format!("[{}]:{}", self.host, self.port())
        } else {
            format!("{}:{}", self.host, self.port())
        };
        if self.username.is_empty() { host } else { format!("{} @ {}", self.username, host) }
    }
}

/// Where the password of a profile comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PasswordMode {
    /// From the Windows Credential Manager; Fenestra asks once when it is missing.
    #[default]
    Stored,
    /// FreeRDP asks at every connection.
    Ask,
}

/// What happens with the server's certificate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CertificateMode {
    /// FreeRDP asks for an unknown or changed certificate.
    #[default]
    Ask,
    /// Trusted at the first connection, asked when it changes (`/cert:tofu`).
    Tofu,
    /// Every certificate is accepted (`/cert:ignore`): no protection against a man in the middle.
    Ignore,
}

/// Screen, monitors and window of a profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Display {
    /// Full screen or window.
    pub mode: DisplayMode,
    /// The monitors (FreeRDP's numbers, see `/list:monitor`); empty: the monitor FreeRDP picks.
    pub monitors: Vec<u32>,
    /// One session over all chosen monitors (`/multimon`).
    pub span: bool,
    /// The width of the session in pixels; `None`: FreeRDP's default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// The height of the session in pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// Where the window starts (`/window-position`), in screen pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
    /// The session follows the size of the window (`/dynamic-resolution`).
    pub dynamic_resolution: bool,
    /// The session is scaled to the window instead (`/smart-sizing`).
    pub smart_sizing: bool,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            mode: DisplayMode::Fullscreen,
            monitors: Vec::new(),
            span: false,
            width: None,
            height: None,
            position: None,
            dynamic_resolution: true,
            smart_sizing: false,
        }
    }
}

/// Full screen or window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DisplayMode {
    /// Full screen (`/f`).
    #[default]
    Fullscreen,
    /// A window.
    Window,
}

/// A point on the screen in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

/// Local devices in the session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Resources {
    /// The clipboard is shared.
    pub clipboard: bool,
    /// Where the sound of the session plays.
    pub audio: Audio,
    /// The local microphone is available in the session.
    pub microphone: bool,
    /// The personal folder is available as a drive (`/home-drive`).
    pub home_drive: bool,
    /// Further local folders as drives.
    pub drives: Vec<Drive>,
}

impl Default for Resources {
    fn default() -> Self {
        Self { clipboard: true, audio: Audio::Local, microphone: false, home_drive: false, drives: Vec::new() }
    }
}

/// Where the sound of the session plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Audio {
    /// On this computer (`/sound`).
    #[default]
    Local,
    /// On the remote computer (`/audio-mode:1`).
    Remote,
    /// Nowhere (`/audio-mode:2`).
    Off,
}

/// A local folder shared as a drive.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Drive {
    /// The name of the drive in the session.
    pub name: String,
    /// The local folder.
    pub path: String,
}

/// The toolbar during a connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolbarMode {
    /// It shrinks to a small handle at the top edge and opens under the pointer.
    #[default]
    AutoHide,
    /// It stays open.
    Pinned,
    /// No toolbar.
    Off,
}

/// Why the configuration could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{path} kann nicht gelesen werden: {source}")]
    Read { path: PathBuf, source: std::io::Error },
    #[error("{path} ist keine gültige Konfiguration: {message}")]
    Parse { path: PathBuf, message: String },
    #[error("{path} kann nicht geschrieben werden: {source}")]
    Write { path: PathBuf, source: std::io::Error },
    #[error("die Konfiguration kann nicht in TOML umgewandelt werden: {0}")]
    Serialize(String),
    #[error(
        "{path} wurde inzwischen außerhalb dieses Fensters geändert (etwa von einem zweiten Fenestra). \
         Fenestra speichert nicht darüber; bitte Fenestra neu starten."
    )]
    Changed { path: PathBuf },
}

/// What the file held when Fenestra read or last wrote it (`None`: there was no file). A save
/// compares it with the file, so that two Fenestra windows do not overwrite each other.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stamp(Option<String>);

/// The text of `path`; `None` when there is no file.
fn read_text(path: &Path) -> Result<Option<String>, ConfigError> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(ConfigError::Read { path: path.to_owned(), source }),
    }
}

/// The folder of Fenestra's files: `%APPDATA%\Fenestra` (elsewhere `$XDG_CONFIG_HOME/fenestra`,
/// for development builds).
pub fn config_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("APPDATA").filter(|v| !v.is_empty()).map(|d| PathBuf::from(d).join("Fenestra"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").filter(|v| !v.is_empty()).map(|h| PathBuf::from(h).join(".config")))
            .map(|d| d.join("fenestra"))
    }
}

/// The path of the configuration file.
pub fn config_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("config.toml"))
}

/// The comment at the top of the file.
const HEADER: &str = "# Fenestra: Verbindungen zu FreeRDP.\n\
# Passwörter stehen nie in dieser Datei, sondern in der Windows-Anmeldeinformationsverwaltung\n\
# (Einträge \"fenestra/<benutzer>@<adresse>\").\n\n";

impl Config {
    /// Reads `path`; a missing file is an empty configuration.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        Self::load_stamped(path).map(|(config, _)| config)
    }

    /// Like [`Self::load`], with what the file held, for [`Self::save_checked`].
    pub fn load_stamped(path: &Path) -> Result<(Self, Stamp), ConfigError> {
        let text = read_text(path)?;
        let config = match &text {
            Some(t) => Self::parse(t).map_err(|message| ConfigError::Parse { path: path.to_owned(), message })?,
            None => Self::default(),
        };
        Ok((config, Stamp(text)))
    }

    /// Reads a configuration from TOML.
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.message().to_owned())
    }

    /// The configuration as TOML, with the header comment.
    pub fn to_toml(&self) -> Result<String, ConfigError> {
        let body = toml::to_string_pretty(self).map_err(|e| ConfigError::Serialize(e.to_string()))?;
        Ok(format!("{HEADER}{body}"))
    }

    /// Writes the configuration to `path`: first to a temporary file next to it, then moved over
    /// the old file, so that a crash never leaves half a file.
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        self.write(path).map(|_| ())
    }

    /// Like [`Self::save`], but only when the file still holds what `stamp` says (nobody else
    /// changed it since); returns the stamp of the written file.
    pub fn save_checked(&self, path: &Path, stamp: &Stamp) -> Result<Stamp, ConfigError> {
        if read_text(path)? != stamp.0 {
            return Err(ConfigError::Changed { path: path.to_owned() });
        }
        self.write(path).map(|text| Stamp(Some(text)))
    }

    fn write(&self, path: &Path) -> Result<String, ConfigError> {
        let text = self.to_toml()?;
        let write_err = |source| ConfigError::Write { path: path.to_owned(), source };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(write_err)?;
        }
        let tmp = path.with_extension("toml.tmp");
        let mut file = std::fs::File::create(&tmp).map_err(write_err)?;
        file.write_all(text.as_bytes()).map_err(write_err)?;
        file.sync_all().map_err(write_err)?;
        drop(file);
        std::fs::rename(&tmp, path).map_err(write_err)?;
        Ok(text)
    }

    /// The profile named `name` (ignoring case).
    pub fn profile(&self, name: &str) -> Option<&Profile> {
        let name = name.to_lowercase();
        self.profiles.iter().find(|p| p.name.to_lowercase() == name)
    }

    /// A name for a new profile that no other profile has: `base`, else `base (2)`, `base (3)` …
    pub fn free_name(&self, base: &str) -> String {
        let base = if base.trim().is_empty() { "Verbindung" } else { base.trim() };
        if self.profile(base).is_none() {
            return base.to_owned();
        }
        (2..).map(|n| format!("{base} ({n})")).find(|n| self.profile(n).is_none()).unwrap_or_else(|| base.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Config {
        Config {
            freerdp: Some(PathBuf::from(r"F:\Tools\FreeRDP\freerdp-sdl3.exe")),
            minimize_on_connect: false,
            transparent_background: false,
            update: UpdateSettings { enabled: false, channel: UpdateChannel::Prerelease, interval_hours: 24 },
            profiles: vec![Profile {
                name: "Arbeit".into(),
                host: "pc.example.internal".into(),
                port: Some(3390),
                username: "user@example.com".into(),
                display: Display {
                    monitors: vec![2],
                    width: Some(1915),
                    height: Some(1000),
                    position: Some(Position { x: 1920, y: 0 }),
                    ..Display::default()
                },
                resources: Resources {
                    drives: vec![Drive { name: "Daten".into(), path: r"D:\Daten".into() }],
                    ..Resources::default()
                },
                extra_args: vec!["/gfx:AVC444".into()],
                ..Profile::default()
            }],
        }
    }

    #[test]
    fn toml_round_trips() {
        let config = sample();
        let text = config.to_toml().unwrap();
        assert!(text.starts_with("# Fenestra"));
        assert_eq!(Config::parse(&text).unwrap(), config);
    }

    #[test]
    fn missing_keys_take_their_defaults() {
        let config = Config::parse("[[profiles]]\nname = \"a\"\nhost = \"h\"\n").unwrap();
        assert!(config.minimize_on_connect);
        assert!(config.transparent_background);
        assert_eq!(config.update, UpdateSettings::default());
        let p = &config.profiles[0];
        assert_eq!(p.password, PasswordMode::Stored);
        assert_eq!(p.display.mode, DisplayMode::Fullscreen);
        assert!(p.resources.clipboard);
        assert_eq!(p.port(), DEFAULT_PORT);
    }

    #[test]
    fn keys_are_written_with_hyphens_like_in_tessera() {
        let text = sample().to_toml().unwrap();
        for key in [
            "minimize-on-connect",
            "transparent-background",
            "extra-args",
            "dynamic-resolution",
            "smart-sizing",
            "home-drive",
            "interval-hours",
        ] {
            assert!(text.contains(key), "{key} missing in:\n{text}");
        }
        assert!(!text.contains("extra_args"));
        let config = Config::parse(
            "minimize-on-connect = false\n[[profiles]]\nname = \"a\"\nextra-args = [\"/gfx\"]\n\
             [profiles.display]\ndynamic-resolution = false\n[profiles.resources]\nhome-drive = true\n",
        )
        .unwrap();
        assert!(!config.minimize_on_connect);
        assert_eq!(config.profiles[0].extra_args, ["/gfx"]);
        assert!(!config.profiles[0].display.dynamic_resolution);
        assert!(config.profiles[0].resources.home_drive);
    }

    #[test]
    fn unknown_keys_of_a_newer_version_are_ignored() {
        let config = Config::parse("future = 1\n[[profiles]]\nname = \"a\"\nshiny = true\n").unwrap();
        assert_eq!(config.profiles.len(), 1);
    }

    #[test]
    fn a_broken_file_is_an_error_not_an_empty_configuration() {
        let dir = std::env::temp_dir().join(format!("fenestra-config-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "profiles = 5").unwrap();
        assert!(matches!(Config::load(&path), Err(ConfigError::Parse { .. })));
        std::fs::remove_file(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), Config::default());
        sample().save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), sample());
        assert!(!path.with_extension("toml.tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// I1-N8: a second Fenestra changed the file meanwhile.
    #[test]
    fn a_save_does_not_overwrite_changes_made_meanwhile() {
        let dir = std::env::temp_dir().join(format!("fenestra-stamp-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let _ = std::fs::remove_file(&path);
        let (mut mine, stamp) = Config::load_stamped(&path).unwrap();
        let stamp = sample().save_checked(&path, &stamp).unwrap();
        // The other window writes.
        let mut other = Config::load(&path).unwrap();
        other.minimize_on_connect = true;
        other.save(&path).unwrap();
        mine.minimize_on_connect = false;
        assert!(matches!(mine.save_checked(&path, &stamp), Err(ConfigError::Changed { .. })));
        assert!(Config::load(&path).unwrap().minimize_on_connect, "the other change is kept");
        // With the current stamp it saves.
        let (_, fresh) = Config::load_stamped(&path).unwrap();
        mine.save_checked(&path, &fresh).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn summary_shows_user_host_and_a_port_other_than_3389() {
        let mut p = Profile { host: "h".into(), ..Profile::default() };
        assert_eq!(p.summary(), "h");
        p.username = "u".into();
        p.port = Some(3390);
        assert_eq!(p.summary(), "u @ h:3390");
        p.host = "fe80::1".into();
        assert_eq!(p.summary(), "u @ [fe80::1]:3390");
    }

    #[test]
    fn free_names_count_up() {
        let mut config = Config::default();
        assert_eq!(config.free_name(""), "Verbindung");
        config.profiles.push(Profile { name: "Verbindung".into(), ..Profile::default() });
        assert_eq!(config.free_name("verbindung"), "verbindung (2)");
        config.profiles.push(Profile { name: "Verbindung (2)".into(), ..Profile::default() });
        assert_eq!(config.free_name("Verbindung"), "Verbindung (3)");
    }
}
