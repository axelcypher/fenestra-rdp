//! Automatic updates after Latinum's shared concept (Tessera's updater is the model).
//!
//! Fenestra asks GitHub for its releases 60 seconds after the start and then every
//! `interval-hours` ([`crate::config::UpdateSettings`]). A newer release is announced once; it is
//! downloaded only after you confirm, checked against its size and its SHA-256 line in
//! [`CHECKSUM_FILE`], and then replaces the running program ([`replace`]): Fenestra ships as a zip
//! without an installer, so it puts the new `fenestra.exe` in place of its own and starts it.
//! A file Fenestra downloads itself carries no mark of the web, so Windows does not ask again
//! before starting it.
//!
//! The repository is private: GitHub answers requests without sign-in with 404. Fenestra sends
//! the token of the Credential Manager entry [`CREDENTIAL`] (shared by the Latinum applications)
//! to `api.github.com` only, and downloads the files of a release through the API
//! ([`ASSET_API_PREFIX`], answered with a redirect to GitHub's storage that is followed without
//! the token, [`is_storage_redirect`]).
//!
//! This module holds the parts without network and window: version numbers, which release is
//! offered ([`select_release`]), the checksum file ([`expected_sha256`]), the requests
//! ([`http`]), the updater thread ([`updater`]) and the replacement of the program ([`replace`]).

pub mod http;
pub mod replace;
pub mod updater;

use std::cmp::Ordering;
use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::UpdateChannel;

/// The GitHub repository the releases come from.
pub const REPOSITORY: &str = "axelcypher/fenestra-rdp";
/// The GitHub API address of the releases (newest first).
pub const RELEASES_API_URL: &str = "https://api.github.com/repos/axelcypher/fenestra-rdp/releases?per_page=30";
/// The web page of the releases.
pub const RELEASES_PAGE: &str = "https://github.com/axelcypher/fenestra-rdp/releases";
/// The page of one release starts with this.
pub const RELEASE_PAGE_PREFIX: &str = "https://github.com/axelcypher/fenestra-rdp/releases/";
/// The download address of every file of a release starts with this.
pub const DOWNLOAD_PREFIX: &str = "https://github.com/axelcypher/fenestra-rdp/releases/download/";
/// The API address of a file of a release is this followed by its number (`GET` with
/// `Accept: application/octet-stream` answers with a redirect to the file).
pub const ASSET_API_PREFIX: &str = "https://api.github.com/repos/axelcypher/fenestra-rdp/releases/assets/";
/// The hosts GitHub redirects the download of a file of a release to.
pub const STORAGE_HOSTS: [&str; 3] =
    ["objects.githubusercontent.com", "release-assets.githubusercontent.com", "github-releases.githubusercontent.com"];
/// The Credential Manager entry whose password is the token for the private repository: a
/// generic entry shared by the Latinum applications (the user name does not matter).
pub const CREDENTIAL: &str = "latinum/github/releases";
/// How to store the token by hand. Without a value after `/pass`, `cmdkey` asks for it, so it is
/// neither on the command line nor in the shell's history.
pub const CREDENTIAL_COMMAND: &str = "cmdkey /generic:latinum/github/releases /user:latinum /pass";
/// The checksum file of a release.
pub const CHECKSUM_FILE: &str = "SHA256SUMS.txt";
/// Shortest accepted `interval-hours`.
pub const MIN_INTERVAL_HOURS: u32 = 1;
/// Longest accepted `interval-hours` (30 days).
pub const MAX_INTERVAL_HOURS: u32 = 720;
/// Largest answer of the releases API accepted.
pub const MAX_API_SIZE: usize = 4 * 1024 * 1024;
/// Largest checksum file accepted.
pub const MAX_CHECKSUM_SIZE: usize = 64 * 1024;
/// Largest program accepted (0.1.0 has about 6 MiB).
pub const MAX_PROGRAM_SIZE: usize = 128 * 1024 * 1024;
/// Release notes longer than this are cut (they are shown in a dialog).
pub const MAX_NOTES_LEN: usize = 8 * 1024;
/// The first automatic check comes this long after the start.
pub const STARTUP_DELAY: Duration = Duration::from_secs(60);
/// Deadline of a check (one request).
pub const CHECK_DEADLINE: Duration = Duration::from_secs(90);
/// Deadline of the download of the program (both requests together).
pub const DOWNLOAD_DEADLINE: Duration = Duration::from_secs(15 * 60);

/// The check interval in seconds, clamped to the accepted range.
pub fn interval_secs(hours: u32) -> u64 {
    u64::from(hours.clamp(MIN_INTERVAL_HOURS, MAX_INTERVAL_HOURS)) * 3600
}

/// A version number `major.minor.patch[-prerelease][+build]` (semantic versioning; build
/// metadata is ignored, a leading `v` is accepted).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    /// The prerelease identifiers (`rc.1` → `["rc", "1"]`; empty for a release).
    pub pre: Vec<String>,
}

impl Version {
    /// Parses `1.2.3`, `v1.2.3-rc.1` or `1.2.3+build`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let invalid = || format!("„{text}“ ist keine Versionsnummer (major.minor.patch).");
        let t = text.trim();
        let t = t.strip_prefix('v').unwrap_or(t);
        let t = t.split_once('+').map_or(t, |(v, _)| v);
        let (core, pre) = t.split_once('-').map_or((t, None), |(c, p)| (c, Some(p)));
        let mut parts = core.split('.');
        let mut number = || -> Result<u64, String> {
            let p = parts.next().ok_or_else(invalid)?;
            if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) || (p.len() > 1 && p.starts_with('0')) {
                return Err(invalid());
            }
            p.parse().map_err(|_| invalid())
        };
        let (major, minor, patch) = (number()?, number()?, number()?);
        if parts.next().is_some() {
            return Err(invalid());
        }
        let pre: Vec<String> = match pre {
            None => Vec::new(),
            Some(p) => {
                let ids: Vec<String> = p.split('.').map(str::to_owned).collect();
                if ids.iter().any(|i| i.is_empty() || !i.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) {
                    return Err(invalid());
                }
                ids
            }
        };
        Ok(Self { major, minor, patch, pre })
    }

    /// The running version (`CARGO_PKG_VERSION`).
    pub fn running() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Self { major: 0, minor: 0, patch: 0, pre: Vec::new() })
    }

    /// Whether this is a prerelease (`1.2.3-rc.1`).
    pub fn is_prerelease(&self) -> bool {
        !self.pre.is_empty()
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if !self.pre.is_empty() {
            write!(f, "-{}", self.pre.join("."))?;
        }
        Ok(())
    }
}

/// Order of two prerelease identifiers: numbers numerically and below text, text by ASCII.
fn compare_identifier(a: &str, b: &str) -> Ordering {
    match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(x), Ok(y)) => x.cmp(&y),
        (Ok(_), Err(_)) => Ordering::Less,
        (Err(_), Ok(_)) => Ordering::Greater,
        (Err(_), Err(_)) => a.cmp(b),
    }
}

impl Ord for Version {
    /// Semantic versioning precedence: a prerelease is older than its release.
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch).cmp(&(other.major, other.minor, other.patch)).then_with(|| {
            match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => {
                    for (a, b) in self.pre.iter().zip(&other.pre) {
                        let o = compare_identifier(a, b);
                        if o != Ordering::Equal {
                            return o;
                        }
                    }
                    self.pre.len().cmp(&other.pre.len())
                }
            }
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The name of the program of a version among the files of its release
/// (`Fenestra-0.2.0-windows-x64.exe`; the package workflow puts it next to the zip).
pub fn program_name(version: &str) -> String {
    format!("Fenestra-{version}-windows-x64.exe")
}

/// The download address of the file `file` of the release tagged `tag`.
pub fn download_url(tag: &str, file: &str) -> String {
    format!("{DOWNLOAD_PREFIX}{tag}/{file}")
}

/// The parts of an `https://` address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpsUrl {
    pub host: String,
    /// 443 unless given.
    pub port: u16,
    /// Path with query, starting with `/`.
    pub path: String,
}

/// Splits an `https://host[:port]/path` address. Other schemes, user names and fragments are
/// rejected.
pub fn parse_https_url(url: &str) -> Result<HttpsUrl, String> {
    let invalid = || format!("„{url}“ ist keine gültige Adresse.");
    let rest = url.strip_prefix("https://").ok_or_else(|| format!("„{url}“ ist keine https://-Adresse."))?;
    let (authority, path) = rest.find('/').map_or((rest, "/"), |i| (&rest[..i], &rest[i..]));
    if authority.contains('@') || path.contains('#') || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(invalid());
    }
    let (host, port) = authority.split_once(':').map_or((authority, None), |(h, p)| (h, Some(p)));
    let port = match port {
        None => 443,
        Some(p) => p.parse::<u16>().ok().filter(|p| *p != 0).ok_or_else(invalid)?,
    };
    if host.is_empty() || host.contains(['[', ']']) {
        return Err(invalid());
    }
    Ok(HttpsUrl { host: host.to_ascii_lowercase(), port, path: path.to_owned() })
}

/// Whether `url` is the API address of a file of a release of [`REPOSITORY`]
/// ([`ASSET_API_PREFIX`] and a number).
pub fn is_asset_api_url(url: &str) -> bool {
    url.strip_prefix(ASSET_API_PREFIX)
        .is_some_and(|id| (1..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether `url` is an address GitHub may redirect the download of a file of a release to:
/// `https://` on one of the [`STORAGE_HOSTS`], port 443, without a user name.
pub fn is_storage_redirect(url: &str) -> bool {
    parse_https_url(url).is_ok_and(|u| u.port == 443 && STORAGE_HOSTS.contains(&u.host.as_str()))
}

/// Whether `url` is a page of the releases of [`REPOSITORY`] (the only addresses Fenestra opens
/// in the browser).
pub fn is_release_page(url: &str) -> bool {
    (url == RELEASES_PAGE || url.starts_with(RELEASE_PAGE_PREFIX))
        && !url.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"')
}

/// A release that is newer than the running version.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReleaseInfo {
    /// The version (`0.2.0`).
    pub version: String,
    /// The tag (`v0.2.0`).
    pub tag: String,
    /// The title of the release.
    pub name: String,
    /// The release notes (Markdown, cut to [`MAX_NOTES_LEN`]).
    pub notes: String,
    /// The release's web page.
    pub page: String,
    /// When it was published (ISO 8601, as GitHub reports it).
    pub published_at: Option<String>,
    /// Whether GitHub marks it as a prerelease or the version has a prerelease label.
    pub prerelease: bool,
    /// The program's file name ([`program_name`]).
    pub program: String,
    /// Its download address.
    pub program_url: String,
    /// Its size in bytes, as GitHub reports it.
    pub program_size: u64,
    /// Its API address ([`ASSET_API_PREFIX`]): the updater downloads from there.
    pub program_asset: String,
    /// The download address of [`CHECKSUM_FILE`].
    pub checksums_url: String,
    /// The API address of [`CHECKSUM_FILE`].
    pub checksums_asset: String,
}

impl ReleaseInfo {
    /// Whether the release names exactly what [`select_release`] accepts: a normalized version,
    /// its tag `v<version>`, the program [`program_name`] and the checksum file at
    /// [`download_url`] of that tag and at two different API addresses of the repository, and a
    /// page of the repository. A release read back from `update.json` (which every program of
    /// the user can write) is used only then.
    ///
    /// The API addresses are numbers and cannot be tied to the tag here; the checksum file binds
    /// them: it must list a checksum for exactly this program's name, and the download must match
    /// it, so another file of the repository's releases is never put in place of Fenestra.
    pub fn is_genuine(&self) -> bool {
        Version::parse(&self.version).is_ok_and(|v| v.to_string() == self.version)
            && self.tag == format!("v{}", self.version)
            && self.program == program_name(&self.version)
            && self.program_url == download_url(&self.tag, &self.program)
            && self.checksums_url == download_url(&self.tag, CHECKSUM_FILE)
            && is_asset_api_url(&self.program_asset)
            && is_asset_api_url(&self.checksums_asset)
            && self.program_asset != self.checksums_asset
            && (1..=MAX_PROGRAM_SIZE as u64).contains(&self.program_size)
            && is_release_page(&self.page)
    }

    /// Whether the release is still offered to `current` on `channel`.
    pub fn offered(&self, current: &Version, channel: UpdateChannel) -> bool {
        Version::parse(&self.version).is_ok_and(|v| v > *current)
            && (channel == UpdateChannel::Prerelease || !self.prerelease)
    }
}

/// A release in the GitHub API's answer (only the fields Fenestra reads).
#[derive(Debug, Deserialize)]
struct ApiRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Debug, Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
    /// The API address (downloads go there).
    #[serde(default)]
    url: String,
    #[serde(default)]
    size: u64,
}

/// Cuts `text` to at most `max` bytes at a character boundary.
fn cut(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

/// The newest release of the GitHub API's list (`GET /repos/{repo}/releases`) that `channel`
/// offers and that is newer than `current`, or `None`.
///
/// Drafts are skipped; the stable channel skips releases GitHub marks as prereleases and versions
/// with a prerelease label. A release counts only with its tag `v<version>`, the program
/// [`program_name`] and [`CHECKSUM_FILE`], both at [`DOWNLOAD_PREFIX`] of that tag and with an API
/// address of the repository (a release whose files are still being uploaded is offered at the
/// next check).
pub fn select_release(json: &[u8], channel: UpdateChannel, current: &Version) -> Result<Option<ReleaseInfo>, String> {
    let releases: Vec<ApiRelease> =
        serde_json::from_slice(json).map_err(|e| format!("Unerwartete Antwort von GitHub: {e}"))?;
    let mut best: Option<(Version, ReleaseInfo)> = None;
    for r in releases {
        if r.draft {
            continue;
        }
        // Exactly `v<version>`, as is_genuine expects (not `vv1.0.0`, `1.0.0` or `v1.0.0+build`).
        let Ok(version) = Version::parse(&r.tag_name) else { continue };
        if r.tag_name != format!("v{version}") {
            continue;
        }
        if channel == UpdateChannel::Stable && (r.prerelease || version.is_prerelease()) {
            continue;
        }
        if version <= *current || best.as_ref().is_some_and(|(b, _)| version <= *b) {
            continue;
        }
        let name = version.to_string();
        let program = program_name(&name);
        let asset = |file: &str| {
            let url = download_url(&r.tag_name, file);
            r.assets.iter().find(|a| a.name == file && a.browser_download_url == url && is_asset_api_url(&a.url))
        };
        let (Some(exe), Some(sums)) = (asset(&program), asset(CHECKSUM_FILE)) else { continue };
        if exe.size == 0 || exe.size > MAX_PROGRAM_SIZE as u64 {
            continue;
        }
        let info = ReleaseInfo {
            version: name,
            tag: r.tag_name.clone(),
            name: r.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| format!("Fenestra {version}")),
            notes: cut(r.body.as_deref().unwrap_or("").trim(), MAX_NOTES_LEN),
            page: if is_release_page(&r.html_url) { r.html_url.clone() } else { RELEASES_PAGE.to_owned() },
            published_at: r.published_at.clone(),
            prerelease: r.prerelease || version.is_prerelease(),
            program,
            program_url: exe.browser_download_url.clone(),
            program_size: exe.size,
            program_asset: exe.url.clone(),
            checksums_url: sums.browser_download_url.clone(),
            checksums_asset: sums.url.clone(),
        };
        best = Some((version, info));
    }
    Ok(best.map(|(_, info)| info))
}

/// The SHA-256 checksum the checksum file lists for `file` (lower case hex), or `None`.
///
/// The format is `sha256sum`'s: `<64 hex digits> <space><space or *><file name>` per line.
pub fn expected_sha256(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, rest) = line.trim().split_once(char::is_whitespace)?;
        let name = rest.trim_start().trim_start_matches('*').trim();
        (name == file && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
    })
}

/// The SHA-256 checksum of `data` in lower case hex.
pub fn sha256_hex(data: &[u8]) -> String {
    use sha2::Digest as _;
    sha2::Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// Explains why GitHub's API refused a request for `what` (status 401, 403, 404 or 429),
/// depending on whether a token from the Credential Manager was sent; `None` for other answers.
pub fn refused(status: u16, signed_in: bool, what: &str) -> Option<String> {
    Some(match status {
        401 if signed_in => {
            format!("GitHub lehnt das Token unter {CREDENTIAL} ab (Status 401): Es ist ungültig oder abgelaufen.")
        }
        401 => format!(
            "GitHub verlangt eine Anmeldung (Status 401): Ein Token mit Lesezugriff gehört in die \
             Anmeldeinformationsverwaltung unter {CREDENTIAL}."
        ),
        403 | 429 if signed_in => format!(
            "GitHub lehnt die Anfrage ab (Status {status}): Das Limit an Anfragen je Stunde ist erreicht, oder das \
             Token unter {CREDENTIAL} darf {REPOSITORY} nicht lesen."
        ),
        403 | 429 => {
            format!("GitHub lehnt die Anfrage ab (Status {status}): Das Limit an Anfragen je Stunde ist erreicht.")
        }
        404 if signed_in => format!(
            "GitHub zeigt {what} nicht (Status 404): Das Token unter {CREDENTIAL} hat keinen Zugriff auf {REPOSITORY}."
        ),
        404 => format!(
            "Das Repository ist privat: Token in der Anmeldeinformationsverwaltung unter {CREDENTIAL} hinterlegen \
             (Status 404)."
        ),
        _ => return None,
    })
}

/// The error for a redirect within GitHub's API: the repository was renamed or moved. It is not
/// followed, because the releases at another address would not pass this copy's checks.
pub fn moved(status: u16) -> String {
    format!(
        "GitHub leitet die Anfrage um (Status {status}): {REPOSITORY} wurde umbenannt oder verschoben. Die neue \
         Version gibt es auf der Release-Seite."
    )
}

/// How long ago `then` was at `now` (Unix times), in words: „vor 5 Minuten“.
pub fn ago(then: u64, now: u64) -> String {
    let secs = now.saturating_sub(then);
    let (n, one, many) = match secs {
        0..60 => return "gerade eben".to_owned(),
        60..3600 => (secs / 60, "Minute", "Minuten"),
        3600..86_400 => (secs / 3600, "Stunde", "Stunden"),
        _ => (secs / 86_400, "Tag", "Tagen"),
    };
    format!("vor {n} {}", if n == 1 { one } else { many })
}

#[cfg(test)]
mod tests;
