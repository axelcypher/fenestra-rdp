//! Finding and asking `freerdp-sdl3.exe`: where it is, which version it has, which monitors it
//! sees.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::monitors::{self, Monitor};

/// The file name of the SDL3 client.
pub const PROGRAM: &str = if cfg!(windows) { "freerdp-sdl3.exe" } else { "sdl3-freerdp" };

/// The first FreeRDP version that reads its arguments from stdin (`/args-from:stdin`).
pub const MIN_VERSION: (u32, u32) = (3, 0);

/// How long a query (`/version`, `/list:monitor`) may take.
const QUERY_TIMEOUT: Duration = Duration::from_secs(10);

/// Starts a hidden child process (no console window on Windows).
pub fn command(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    hide_console(&mut cmd);
    cmd
}

/// `CREATE_NO_WINDOW`: FreeRDP is a console program; without it a console window would open.
#[cfg(windows)]
fn hide_console(cmd: &mut Command) {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console(_cmd: &mut Command) {}

/// A started FreeRDP: what the watcher needs of the process.
pub trait Process: Send {
    /// The process id.
    fn id(&self) -> u32;
    /// `Some(code)` once the process has ended (`code` is `None` when it has none, such as after
    /// a signal elsewhere than on Windows), `None` while it runs.
    fn try_wait(&mut self) -> io::Result<Option<Option<i32>>>;
    /// Stops the process; an ended process counts as stopped.
    fn kill(&mut self) -> io::Result<()>;
}

impl Process for Child {
    fn id(&self) -> u32 {
        Child::id(self)
    }

    fn try_wait(&mut self) -> io::Result<Option<Option<i32>>> {
        Ok(Child::try_wait(self)?.map(|status| status.code()))
    }

    fn kill(&mut self) -> io::Result<()> {
        Child::kill(self)
    }
}

/// A started FreeRDP with its standard streams.
pub struct Started {
    pub process: Box<dyn Process>,
    pub stdin: Box<dyn Write + Send>,
    pub stdout: Box<dyn Read + Send>,
    pub stderr: Box<dyn Read + Send>,
}

impl std::fmt::Debug for Started {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Started").field("pid", &self.process.id()).finish_non_exhaustive()
    }
}

/// Starts `program args` for a session: without a console window, with its standard streams
/// piped, and with `platform::FREERDP_ENV` in its environment when `fallback`
/// (`platform::MonitorFallback::adds_variable`) and the environment does not set it already. On
/// Windows the process carries Fenestra's identity in the taskbar from its start
/// (`platform::spawn_as_fenestra`, only on Windows), so no window of FreeRDP ever gets a taskbar
/// button of its own; `std::process::Command` cannot hand that over.
pub fn start(program: &Path, args: &[&str], fallback: bool) -> io::Result<Started> {
    #[cfg(windows)]
    {
        crate::platform::spawn_as_fenestra(program, args, fallback)
    }
    #[cfg(not(windows))]
    {
        let mut cmd = command(program);
        let (name, value) = crate::platform::FREERDP_ENV;
        if fallback && std::env::var_os(name).is_none() {
            cmd.env(name, value);
        }
        let mut child = cmd.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let missing = || io::Error::other("a standard stream of the child is missing");
        let stdin = child.stdin.take().ok_or_else(missing)?;
        let stdout = child.stdout.take().ok_or_else(missing)?;
        let stderr = child.stderr.take().ok_or_else(missing)?;
        Ok(Started {
            process: Box::new(child),
            stdin: Box::new(stdin),
            stdout: Box::new(stdout),
            stderr: Box::new(stderr),
        })
    }
}

/// The program Fenestra starts: the configured path, else `freerdp-sdl3.exe` next to Fenestra,
/// else the first one in `PATH`. `None` when none of them exists.
pub fn find(configured: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = configured.filter(|p| !p.as_os_str().is_empty()) {
        return path.is_file().then(|| path.to_owned());
    }
    let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join(PROGRAM)));
    if let Some(path) = beside.filter(|p| p.is_file()) {
        return Some(path);
    }
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).map(|d| d.join(PROGRAM)).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .find(|p| p.is_file())
}

/// Runs `program args` without a window and returns what it printed (stdout and stderr), or why
/// it failed. It is ended after ten seconds.
pub fn query(program: &Path, args: &[&str]) -> Result<String, String> {
    let mut child = command(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{} lässt sich nicht starten: {e}", program.display()))?;
    let mut out = child.stdout.take();
    let mut err = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(o) = out.as_mut() {
            let _ = o.read_to_string(&mut text);
        }
        let mut more = String::new();
        if let Some(e) = err.as_mut() {
            let _ = e.read_to_string(&mut more);
        }
        text.push_str(&more);
        text
    });
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() > QUERY_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{} hat nicht rechtzeitig geantwortet.", program.display()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(e.to_string()),
        }
    }
    reader.join().map_err(|_| "Die Ausgabe von FreeRDP ließ sich nicht lesen.".to_owned())
}

/// The version FreeRDP prints for `/version`: `This is FreeRDP version 3.26.1 (…)`.
pub fn parse_version(output: &str) -> Option<(u32, u32, u32)> {
    let rest = output.split("FreeRDP version ").nth(1)?;
    let word = rest.split_whitespace().next()?;
    let mut parts = word.split(['.', '-', '+']).map(|p| p.parse::<u32>().ok());
    Some((parts.next()??, parts.next()??, parts.next().flatten().unwrap_or(0)))
}

/// The version of `program`, or why it is unknown.
pub fn version(program: &Path) -> Result<(u32, u32, u32), String> {
    let out = query(program, &["/version"])?;
    parse_version(&out).ok_or_else(|| "FreeRDP nennt keine Version.".to_owned())
}

/// Whether `version` reads its arguments from stdin.
pub fn supports_stdin(version: (u32, u32, u32)) -> bool {
    (version.0, version.1) >= MIN_VERSION
}

/// The monitors as FreeRDP numbers them.
pub fn list_monitors(program: &Path) -> Result<Vec<Monitor>, String> {
    let out = query(program, &["/list:monitor"])?;
    let found = monitors::parse(&out);
    if found.is_empty() { Err("FreeRDP hat keine Monitore gemeldet.".to_owned()) } else { Ok(found) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(parse_version("This is FreeRDP version 3.26.1 (3.26.1-2009-g123)"), Some((3, 26, 1)));
        assert_eq!(parse_version("This is FreeRDP version 3.0-dev (git n/a)"), Some((3, 0, 0)));
        assert_eq!(parse_version("nothing"), None);
        assert!(supports_stdin((3, 26, 1)));
        assert!(!supports_stdin((2, 11, 7)));
    }

    #[test]
    fn a_configured_path_that_does_not_exist_is_not_replaced() {
        assert_eq!(find(Some(Path::new("/does/not/exist/freerdp-sdl3.exe"))), None);
    }

    #[cfg(unix)]
    #[test]
    fn query_returns_the_output_and_stops_a_hanging_program() {
        let out = query(Path::new("/bin/sh"), &["-c", "echo out; echo err >&2"]).unwrap();
        assert!(out.contains("out") && out.contains("err"));
        assert!(query(Path::new("/does/not/exist"), &[]).is_err());
    }
}
