//! The passwords of the profiles in the Windows Credential Manager.
//!
//! Each password is a generic credential named `fenestra/<user>@<host>` (host in lower case),
//! stored for this user on this computer, with the user name of the profile and the password as
//! UTF-16LE. The name depends on user and host only, so that two profiles for the same account
//! share it and renaming a profile keeps it.
//!
//! These entries are typed in by the user in Fenestra. They are not Latinum's Vault entries
//! (`apps/…`), which Castellan writes.

use std::sync::Arc;

use zeroize::Zeroizing;

use crate::config::Profile;
use crate::secret::Secret;

/// The prefix of Fenestra's entries.
pub const PREFIX: &str = "fenestra/";

/// The name of the entry that holds the password of `profile`.
pub fn target(profile: &Profile) -> String {
    format!("{PREFIX}{}@{}", profile.username.trim(), profile.host.trim().to_lowercase())
}

/// Why the Credential Manager could not do something.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Anmeldeinformationsverwaltung: {0}")]
pub struct CredentialError(pub String);

/// The Credential Manager, or one in memory (tests, development on other systems).
pub trait CredentialStore: Send + Sync + std::fmt::Debug {
    /// The password stored as `target`; `None` when there is none (or it is empty).
    fn read(&self, target: &str) -> Result<Option<Secret>, CredentialError> {
        match self.read_raw(target)? {
            None => Ok(None),
            Some(blob) => match Secret::from_utf16le(&blob) {
                Some(s) if !s.is_empty() => Ok(Some(s)),
                Some(_) => Ok(None),
                None => Err(CredentialError(format!("{target} enthält keinen gültigen Text."))),
            },
        }
    }
    /// The password stored as `target` as the bytes the entry holds (UTF-16LE when Windows or
    /// Fenestra wrote it, UTF-8 when another program did); `None` when there is none or it is
    /// empty. The bytes are wiped when they are dropped.
    fn read_raw(&self, target: &str) -> Result<Option<Zeroizing<Vec<u8>>>, CredentialError>;
    /// Stores `secret` as `target` with the user name `username`, replacing an existing entry.
    fn write(&self, target: &str, username: &str, secret: &Secret) -> Result<(), CredentialError>;
    /// Removes `target`; a missing entry is no error.
    fn delete(&self, target: &str) -> Result<(), CredentialError>;
    /// Whether a password is stored as `target`.
    fn exists(&self, target: &str) -> Result<bool, CredentialError> {
        self.read(target).map(|s| s.is_some())
    }
}

/// The store Fenestra uses on this system: the Windows Credential Manager, elsewhere one in memory.
pub fn system_store() -> Arc<dyn CredentialStore> {
    #[cfg(windows)]
    {
        Arc::new(windows::WindowsStore)
    }
    #[cfg(not(windows))]
    {
        Arc::new(MemoryStore::default())
    }
}

/// Whether two entry names name the same entry: the Credential Manager ignores case.
pub fn same_target(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// What saving the settings of a profile means for its stored password.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PasswordChange {
    /// The entry the profile used before (it was saved with a stored password).
    pub old: Option<String>,
    /// Whether another profile still uses the old entry; then it stays.
    pub old_shared: bool,
    /// The entry and user name of the profile after saving; `None` when it no longer keeps a
    /// password (*Jedes Mal fragen*).
    pub new: Option<(String, String)>,
    /// Whether a new password was typed.
    pub typed: bool,
    /// Whether the user asked to remove the stored password.
    pub forget: bool,
}

/// One step on the Credential Manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Store the typed password as `target`.
    Write { target: String, username: String },
    /// Copy the password of `from` to `to`, unless `to` holds one already.
    Copy { from: String, to: String, username: String },
    /// Remove `target`.
    Delete { target: String },
}

impl PasswordChange {
    /// The steps: first those that add (they can be undone), then those that remove.
    ///
    /// * A typed password is stored at the new entry.
    /// * Otherwise, when user or host changed, the password moves to the new entry (copied, and
    ///   the old entry removed unless another profile uses it).
    /// * The old entry is removed when the profile no longer uses it (new entry, *Entfernen*,
    ///   *Jedes Mal fragen*) and no other profile does. Names differing only in case are the
    ///   same entry.
    pub fn plan(&self) -> Vec<Step> {
        let mut steps = Vec::new();
        let still_used = match (&self.old, &self.new) {
            (Some(old), Some((new, _))) => same_target(old, new) && !self.forget,
            _ => false,
        };
        if let Some((new, username)) = &self.new {
            if self.typed {
                steps.push(Step::Write { target: new.clone(), username: username.clone() });
            } else if let Some(old) = &self.old
                && !self.forget
                && !same_target(old, new)
            {
                steps.push(Step::Copy { from: old.clone(), to: new.clone(), username: username.clone() });
            }
        }
        if let Some(old) = &self.old {
            let replaced_in_place = self.typed && self.new.as_ref().is_some_and(|(new, _)| same_target(old, new));
            if !self.old_shared && !still_used && !replaced_in_place {
                steps.push(Step::Delete { target: old.clone() });
            }
        }
        steps
    }
}

/// How to take back an adding step.
enum Undo {
    Delete(String),
    Restore(String, String, Secret),
}

fn undo_all(store: &dyn CredentialStore, undo: Vec<Undo>) {
    for step in undo.into_iter().rev() {
        let _ = match step {
            Undo::Delete(target) => store.delete(&target),
            Undo::Restore(target, username, secret) => store.write(&target, &username, &secret),
        };
    }
}

/// Carries out `steps` around `commit` (saving the configuration).
///
/// The adding steps come first; if one of them or `commit` fails, what they changed is undone
/// and the error returned, so a failed save leaves the Credential Manager as it was. The
/// removing steps follow only after `commit` succeeded; as the configuration is saved by then,
/// their failures come back as a warning.
pub fn apply(
    store: &dyn CredentialStore,
    steps: &[Step],
    typed: &Secret,
    commit: impl FnOnce() -> Result<(), String>,
) -> Result<Option<String>, String> {
    let mut undo = Vec::new();
    let mut add = || -> Result<(), CredentialError> {
        for step in steps {
            match step {
                Step::Write { target, username } => {
                    let before = store.read(target)?;
                    store.write(target, username, typed)?;
                    undo.push(match before {
                        Some(old) => Undo::Restore(target.clone(), username.clone(), old),
                        None => Undo::Delete(target.clone()),
                    });
                }
                Step::Copy { from, to, username } => {
                    if store.exists(to)? {
                        continue;
                    }
                    if let Some(secret) = store.read(from)? {
                        store.write(to, username, &secret)?;
                        undo.push(Undo::Delete(to.clone()));
                    }
                }
                Step::Delete { .. } => {}
            }
        }
        Ok(())
    };
    if let Err(e) = add() {
        undo_all(store, undo);
        return Err(e.to_string());
    }
    if let Err(e) = commit() {
        undo_all(store, undo);
        return Err(e);
    }
    let failed: Vec<String> = steps
        .iter()
        .filter_map(|step| match step {
            Step::Delete { target } => store.delete(target).err().map(|e| format!("{target}: {e}")),
            _ => None,
        })
        .collect();
    Ok((!failed.is_empty()).then(|| format!("Gespeichert, aber nicht entfernt: {}", failed.join("; "))))
}

/// A store in memory.
#[derive(Debug, Default)]
pub struct MemoryStore {
    entries: std::sync::Mutex<std::collections::BTreeMap<String, (String, Secret)>>,
}

impl MemoryStore {
    fn lock(&self) -> std::sync::MutexGuard<'_, std::collections::BTreeMap<String, (String, Secret)>> {
        self.entries.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The names of the stored entries (tests).
    pub fn targets(&self) -> Vec<String> {
        self.lock().keys().cloned().collect()
    }
}

impl CredentialStore for MemoryStore {
    fn read_raw(&self, target: &str) -> Result<Option<Zeroizing<Vec<u8>>>, CredentialError> {
        Ok(self
            .lock()
            .get(&target.to_lowercase())
            .filter(|(_, s)| !s.is_empty())
            .map(|(_, s)| Zeroizing::new(s.utf16le())))
    }

    fn write(&self, target: &str, username: &str, secret: &Secret) -> Result<(), CredentialError> {
        self.lock().insert(target.to_lowercase(), (username.to_owned(), secret.clone()));
        Ok(())
    }

    fn delete(&self, target: &str) -> Result<(), CredentialError> {
        self.lock().remove(&target.to_lowercase());
        Ok(())
    }
}

#[cfg(windows)]
mod windows {
    use ::windows::Win32::Foundation::ERROR_NOT_FOUND;
    use ::windows::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
    };
    use ::windows::core::{PCWSTR, PWSTR};

    use zeroize::Zeroizing;

    use super::{CredentialError, CredentialStore};
    use crate::secret::Secret;

    /// The Windows Credential Manager of the user.
    #[derive(Debug)]
    pub(super) struct WindowsStore;

    /// `text` as a NUL-terminated UTF-16 string.
    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    impl CredentialStore for WindowsStore {
        fn read_raw(&self, target: &str) -> Result<Option<Zeroizing<Vec<u8>>>, CredentialError> {
            let name = wide(target);
            let mut credential: *mut CREDENTIALW = std::ptr::null_mut();
            // SAFETY: `name` is NUL-terminated and lives during the call; on success `credential`
            // points to memory owned by the system, freed with `CredFree` below.
            match unsafe { CredReadW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None, &raw mut credential) } {
                Ok(()) => {
                    // SAFETY: `CredReadW` succeeded, so `credential` is valid until `CredFree`;
                    // the blob has `CredentialBlobSize` bytes (or is null when empty). It is
                    // copied, then wiped before it is freed.
                    let copy = unsafe {
                        let c = &*credential;
                        let blob: &mut [u8] = if c.CredentialBlob.is_null() || c.CredentialBlobSize == 0 {
                            &mut []
                        } else {
                            std::slice::from_raw_parts_mut(c.CredentialBlob, c.CredentialBlobSize as usize)
                        };
                        let copy = Zeroizing::new(blob.to_vec());
                        for b in blob.iter_mut() {
                            std::ptr::write_volatile(b, 0);
                        }
                        CredFree(credential.cast_const().cast());
                        copy
                    };
                    Ok((!copy.is_empty()).then_some(copy))
                }
                Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => Ok(None),
                Err(e) => Err(CredentialError(e.message())),
            }
        }

        fn write(&self, target: &str, username: &str, secret: &Secret) -> Result<(), CredentialError> {
            let mut name = wide(target);
            let mut user = wide(username);
            let mut comment = wide("Fenestra (FreeRDP)");
            let mut blob = secret.utf16le();
            let size = u32::try_from(blob.len()).map_err(|_| CredentialError("Das Passwort ist zu lang.".into()))?;
            let credential = CREDENTIALW {
                Type: CRED_TYPE_GENERIC,
                TargetName: PWSTR(name.as_mut_ptr()),
                Comment: PWSTR(comment.as_mut_ptr()),
                CredentialBlobSize: size,
                CredentialBlob: blob.as_mut_ptr(),
                Persist: CRED_PERSIST_LOCAL_MACHINE,
                UserName: PWSTR(user.as_mut_ptr()),
                ..CREDENTIALW::default()
            };
            // SAFETY: every pointer in `credential` points to a live, NUL-terminated buffer of
            // this function (the blob has `size` bytes); `CredWriteW` copies them and keeps no
            // reference.
            let result = unsafe { CredWriteW(&raw const credential, 0) };
            for b in &mut blob {
                // SAFETY: `b` is a valid, aligned byte of `blob`.
                unsafe { std::ptr::write_volatile(b, 0) };
            }
            result.map_err(|e| CredentialError(e.message()))
        }

        fn delete(&self, target: &str) -> Result<(), CredentialError> {
            let name = wide(target);
            // SAFETY: `name` is NUL-terminated and lives during the call.
            match unsafe { CredDeleteW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None) } {
                Ok(()) => Ok(()),
                Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => Ok(()),
                Err(e) => Err(CredentialError(e.message())),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_target_names_user_and_host() {
        let p =
            Profile { username: " user@example.com ".into(), host: "PC.Example.Internal".into(), ..Profile::default() };
        assert_eq!(target(&p), "fenestra/user@example.com@pc.example.internal");
    }

    #[test]
    fn memory_store_reads_writes_and_deletes() {
        let s = MemoryStore::default();
        assert!(s.read("fenestra/a@b").unwrap().is_none());
        s.write("fenestra/a@b", "a", &Secret::new("pw".into())).unwrap();
        assert_eq!(s.read("fenestra/a@b").unwrap().unwrap().expose(), "pw");
        assert!(s.exists("FENESTRA/a@b").unwrap(), "names ignore case like in Windows");
        s.delete("fenestra/a@b").unwrap();
        s.delete("fenestra/a@b").unwrap();
        assert!(!s.exists("fenestra/a@b").unwrap());
        s.write("fenestra/e@b", "e", &Secret::default()).unwrap();
        assert!(!s.exists("fenestra/e@b").unwrap(), "an empty value counts as missing");
    }

    const PW: &str = "pw";

    fn store_with(entries: &[(&str, &str)]) -> MemoryStore {
        let s = MemoryStore::default();
        for (target, pw) in entries {
            s.write(target, "u", &Secret::new((*pw).into())).unwrap();
        }
        s
    }

    fn read(s: &MemoryStore, target: &str) -> Option<String> {
        s.read(target).unwrap().map(|p| p.expose().to_owned())
    }

    fn change(old: Option<&str>, new: Option<&str>, typed: bool, forget: bool) -> PasswordChange {
        PasswordChange {
            old: old.map(str::to_owned),
            old_shared: false,
            new: new.map(|n| (n.to_owned(), "u".to_owned())),
            typed,
            forget,
        }
    }

    fn save(s: &MemoryStore, c: &PasswordChange, typed: &str) -> Result<Option<String>, String> {
        apply(s, &c.plan(), &Secret::new(typed.into()), || Ok(()))
    }

    #[test]
    fn a_new_profile_stores_the_typed_password() {
        let s = MemoryStore::default();
        save(&s, &change(None, Some("fenestra/u@a"), true, false), "neu").unwrap();
        assert_eq!(read(&s, "fenestra/u@a").as_deref(), Some("neu"));
    }

    #[test]
    fn a_new_user_or_host_moves_the_password() {
        let s = store_with(&[("fenestra/u@old", PW)]);
        save(&s, &change(Some("fenestra/u@old"), Some("fenestra/u@new"), false, false), "").unwrap();
        assert_eq!(s.targets(), ["fenestra/u@new"]);
        assert_eq!(read(&s, "fenestra/u@new").as_deref(), Some(PW));
        // With a typed password the new one is stored and the old entry goes.
        let s = store_with(&[("fenestra/u@old", PW)]);
        save(&s, &change(Some("fenestra/u@old"), Some("fenestra/u@new"), true, false), "neu").unwrap();
        assert_eq!(s.targets(), ["fenestra/u@new"]);
        assert_eq!(read(&s, "fenestra/u@new").as_deref(), Some("neu"));
    }

    /// I1-M2: only the case of the user changed, and a new password was typed.
    #[test]
    fn a_change_of_case_only_keeps_the_entry() {
        let s = store_with(&[("fenestra/User@a", PW)]);
        let c = change(Some("fenestra/User@a"), Some("fenestra/user@a"), true, false);
        assert_eq!(c.plan(), [Step::Write { target: "fenestra/user@a".into(), username: "u".into() }]);
        save(&s, &c, "neu").unwrap();
        assert_eq!(read(&s, "fenestra/user@a").as_deref(), Some("neu"));
        // Without a typed password nothing happens.
        let c = change(Some("fenestra/User@a"), Some("fenestra/user@a"), false, false);
        assert!(c.plan().is_empty());
        save(&s, &c, "").unwrap();
        assert_eq!(read(&s, "fenestra/user@a").as_deref(), Some("neu"));
    }

    #[test]
    fn a_shared_entry_is_copied_and_never_removed() {
        let mut c = change(Some("fenestra/u@old"), Some("fenestra/u@new"), false, false);
        c.old_shared = true;
        let s = store_with(&[("fenestra/u@old", PW)]);
        save(&s, &c, "").unwrap();
        assert_eq!(s.targets(), ["fenestra/u@new", "fenestra/u@old"]);
        for (new, forget) in [(Some("fenestra/u@old"), true), (None, false)] {
            let mut c = change(Some("fenestra/u@old"), new, false, forget);
            c.old_shared = true;
            assert!(c.plan().is_empty(), "{c:?}");
        }
    }

    /// I1-N1: *Entfernen* and *Jedes Mal fragen* remove an entry no other profile uses.
    #[test]
    fn removing_or_asking_every_time_deletes_the_entry() {
        for c in [
            change(Some("fenestra/u@a"), Some("fenestra/u@a"), false, true),
            change(Some("fenestra/u@a"), None, false, false),
        ] {
            let s = store_with(&[("fenestra/u@a", PW)]);
            save(&s, &c, "").unwrap();
            assert!(s.targets().is_empty(), "{c:?}");
        }
        // *Entfernen* with a new user: nothing is copied, the old entry goes.
        let s = store_with(&[("fenestra/u@old", PW)]);
        save(&s, &change(Some("fenestra/u@old"), Some("fenestra/u@new"), false, true), "").unwrap();
        assert!(s.targets().is_empty());
    }

    /// I2-N3: a typed password wins over *Entfernen*; a new profile has nothing to remove.
    #[test]
    fn a_typed_password_wins_and_a_new_profile_removes_nothing() {
        let c = PasswordChange {
            old: Some("fenestra/u@a".into()),
            old_shared: false,
            new: Some(("fenestra/u@a".into(), "u".into())),
            typed: true,
            forget: true,
        };
        assert_eq!(c.plan(), [Step::Write { target: "fenestra/u@a".into(), username: "u".into() }]);
        let c = PasswordChange { old: None, typed: false, ..c };
        assert!(c.plan().is_empty());
    }

    /// I1-M1: a failed save of the configuration leaves the Credential Manager as it was.
    #[test]
    fn a_failed_save_undoes_everything() {
        let failing = || Err("Datei gesperrt".to_owned());
        // Moved: the copy is taken back, the old entry was never removed.
        let s = store_with(&[("fenestra/u@old", PW)]);
        let c = change(Some("fenestra/u@old"), Some("fenestra/u@new"), false, false);
        assert_eq!(apply(&s, &c.plan(), &Secret::default(), failing), Err("Datei gesperrt".into()));
        assert_eq!(s.targets(), ["fenestra/u@old"]);
        // Replaced in place: the old password comes back.
        let s = store_with(&[("fenestra/u@a", PW)]);
        let c = change(Some("fenestra/u@a"), Some("fenestra/u@a"), true, false);
        assert!(apply(&s, &c.plan(), &Secret::new("neu".into()), failing).is_err());
        assert_eq!(read(&s, "fenestra/u@a").as_deref(), Some(PW));
        // A new profile: the written entry is removed again.
        let s = MemoryStore::default();
        assert!(
            apply(&s, &change(None, Some("fenestra/u@a"), true, false).plan(), &Secret::new("neu".into()), failing)
                .is_err()
        );
        assert!(s.targets().is_empty());
    }

    /// A store that refuses to delete.
    #[derive(Debug, Default)]
    struct NoDelete(MemoryStore);

    impl CredentialStore for NoDelete {
        fn read_raw(&self, target: &str) -> Result<Option<Zeroizing<Vec<u8>>>, CredentialError> {
            self.0.read_raw(target)
        }
        fn write(&self, target: &str, username: &str, secret: &Secret) -> Result<(), CredentialError> {
            self.0.write(target, username, secret)
        }
        fn delete(&self, _target: &str) -> Result<(), CredentialError> {
            Err(CredentialError("Zugriff verweigert".into()))
        }
    }

    #[test]
    fn a_failed_removal_after_saving_is_a_warning() {
        let s = NoDelete::default();
        s.write("fenestra/u@old", "u", &Secret::new(PW.into())).unwrap();
        let c = change(Some("fenestra/u@old"), Some("fenestra/u@new"), false, false);
        let warning = apply(&s, &c.plan(), &Secret::default(), || Ok(())).unwrap();
        assert!(warning.is_some_and(|w| w.contains("fenestra/u@old")));
        assert!(s.exists("fenestra/u@new").unwrap());
    }

    #[test]
    fn an_existing_password_at_the_new_entry_is_kept() {
        let s = store_with(&[("fenestra/u@old", PW), ("fenestra/u@new", "other")]);
        save(&s, &change(Some("fenestra/u@old"), Some("fenestra/u@new"), false, false), "").unwrap();
        assert_eq!(s.targets(), ["fenestra/u@new"]);
        assert_eq!(read(&s, "fenestra/u@new").as_deref(), Some("other"));
    }
}
