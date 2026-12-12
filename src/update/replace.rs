//! Puts a downloaded program in place of the running one.
//!
//! Windows does not delete a running program, but it renames one: the running `fenestra.exe`
//! becomes `fenestra.exe.old`, and the new one, written next to it as `fenestra.exe.new` and
//! checked again, becomes `fenestra.exe`. The new process removes the old file when it starts
//! ([`clean_up_later`]). All three names are in the program's folder, so every rename stays on
//! one volume. The other files of the zip (`README.md`, `LICENSE`) stay as they are.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// `program` with `.<suffix>` appended to its file name (`fenestra.exe.old`).
pub fn sibling(program: &Path, suffix: &str) -> PathBuf {
    let mut name = program.file_name().map(std::ffi::OsStr::to_os_string).unwrap_or_default();
    name.push(".");
    name.push(suffix);
    program.with_file_name(name)
}

/// Removes `path`; a missing file is no error.
fn remove_file(path: &Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// Writes `data` as the new `program` and puts it in place of the running one, if what lands on
/// the disk has the checksum `sha256` (lower case hex). On an error the running program stays
/// where it was (or is put back) and no new file is left behind.
pub fn replace_program(program: &Path, data: &[u8], sha256: &str) -> Result<(), String> {
    let dir = program.parent().map_or_else(|| ".".to_owned(), |d| d.display().to_string());
    let cannot_write = |e: std::io::Error| {
        format!("Fenestra kann in {dir} nicht schreiben ({e}). Die neue Version gibt es auf der Release-Seite.")
    };
    let new = sibling(program, "new");
    let old = sibling(program, "old");
    remove_file(&new).map_err(cannot_write)?;
    let written = OpenOptions::new().write(true).create_new(true).open(&new).and_then(|mut file| {
        file.write_all(data)?;
        file.sync_all()
    });
    let fail = |message: String| {
        let _ = fs::remove_file(&new);
        Err(message)
    };
    if let Err(e) = written {
        return fail(cannot_write(e));
    }
    // What is on the disk must be what was checked: nothing else may have written it meanwhile.
    match fs::read(&new) {
        Ok(on_disk) if super::sha256_hex(&on_disk) == sha256 => {}
        Ok(_) => return fail("Die geschriebene Datei passt nicht zur Prüfsumme; Fenestra wurde nicht ersetzt.".into()),
        Err(e) => return fail(cannot_write(e)),
    }
    if let Err(e) = remove_file(&old) {
        return fail(format!(
            "{} lässt sich nicht entfernen ({e}). Läuft die vorige Version noch? Dann Fenestra neu starten und es \
             noch einmal versuchen.",
            old.display()
        ));
    }
    if let Err(e) = rename_retrying(program, &old) {
        return fail(cannot_write(e));
    }
    if let Err(e) = rename_retrying(&new, program) {
        let back = rename_retrying(&old, program);
        return fail(match back {
            Ok(()) => cannot_write(e),
            Err(b) => format!(
                "Die neue Version ließ sich nicht an ihren Platz legen ({e}) und die alte nicht zurück ({b}). Fenestra \
                 liegt jetzt als {}; bitte wieder in {} umbenennen.",
                old.display(),
                program.display()
            ),
        });
    }
    Ok(())
}

/// Renames `from` to `to`, up to five times within a second: a virus scanner may hold a file it
/// just saw for a moment.
fn rename_retrying(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut attempt = 1;
    loop {
        match fs::rename(from, to) {
            Err(_) if attempt < 5 => {
                attempt += 1;
                std::thread::sleep(Duration::from_millis(200));
            }
            result => return result,
        }
    }
}

/// Removes the old program an update left behind; `false` while it cannot be removed yet.
pub fn clean_up(program: &Path) -> bool {
    remove_file(&sibling(program, "old")).is_ok()
}

/// Tries [`clean_up`] for up to 30 seconds in the background: the old process ends only after
/// it started this one.
pub fn clean_up_later(program: PathBuf) {
    if !sibling(&program, "old").exists() {
        return;
    }
    let _ = std::thread::Builder::new().name("fenestra-cleanup".into()).spawn(move || {
        for _ in 0..60 {
            if clean_up(&program) {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::sha256_hex;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fenestra-replace-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_new_program_takes_the_place_of_the_old_one() {
        let dir = folder("ok");
        let program = dir.join("fenestra.exe");
        fs::write(&program, b"old").unwrap();
        replace_program(&program, b"new", &sha256_hex(b"new")).unwrap();
        assert_eq!(fs::read(&program).unwrap(), b"new");
        assert_eq!(fs::read(sibling(&program, "old")).unwrap(), b"old");
        assert!(!sibling(&program, "new").exists());
        // The next update removes what the last one left.
        replace_program(&program, b"newer", &sha256_hex(b"newer")).unwrap();
        assert_eq!(fs::read(&program).unwrap(), b"newer");
        assert_eq!(fs::read(sibling(&program, "old")).unwrap(), b"new");
        assert!(clean_up(&program));
        assert!(!sibling(&program, "old").exists());
        assert!(clean_up(&program), "nothing left to remove is fine");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_wrong_checksum_replaces_nothing() {
        let dir = folder("bad");
        let program = dir.join("fenestra.exe");
        fs::write(&program, b"old").unwrap();
        fs::write(sibling(&program, "new"), b"left over").unwrap();
        let e = replace_program(&program, b"new", &sha256_hex(b"other")).unwrap_err();
        assert!(e.contains("Prüfsumme"), "{e}");
        assert_eq!(fs::read(&program).unwrap(), b"old");
        assert!(!sibling(&program, "new").exists());
        assert!(!sibling(&program, "old").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_explained() {
        let program = std::env::temp_dir().join("fenestra-replace-missing").join("no").join("fenestra.exe");
        let e = replace_program(&program, b"new", &sha256_hex(b"new")).unwrap_err();
        assert!(e.contains("nicht schreiben") && e.contains("Release-Seite"), "{e}");
    }
}
