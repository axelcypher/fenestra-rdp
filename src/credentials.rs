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
    fn read(&self, target: &str) -> Result<Option<Secret>, CredentialError>;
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

/// Moves the password when the user or host of a profile changed: from `old` to `new`, unless
/// a password is already stored as `new`. Returns whether something was moved.
pub fn rename(store: &dyn CredentialStore, old: &str, new: &str, username: &str) -> Result<bool, CredentialError> {
    if old == new || store.exists(new)? {
        return Ok(false);
    }
    let Some(secret) = store.read(old)? else { return Ok(false) };
    store.write(new, username, &secret)?;
    store.delete(old)?;
    Ok(true)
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
    fn read(&self, target: &str) -> Result<Option<Secret>, CredentialError> {
        Ok(self.lock().get(&target.to_lowercase()).map(|(_, s)| s.clone()).filter(|s| !s.is_empty()))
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
        fn read(&self, target: &str) -> Result<Option<Secret>, CredentialError> {
            let name = wide(target);
            let mut credential: *mut CREDENTIALW = std::ptr::null_mut();
            // SAFETY: `name` is NUL-terminated and lives during the call; on success `credential`
            // points to memory owned by the system, freed with `CredFree` below.
            match unsafe { CredReadW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None, &raw mut credential) } {
                Ok(()) => {
                    // SAFETY: `CredReadW` succeeded, so `credential` is valid until `CredFree`;
                    // the blob has `CredentialBlobSize` bytes (or is null when empty). It is
                    // copied, then wiped before it is freed.
                    let secret = unsafe {
                        let c = &*credential;
                        let blob: &mut [u8] = if c.CredentialBlob.is_null() || c.CredentialBlobSize == 0 {
                            &mut []
                        } else {
                            std::slice::from_raw_parts_mut(c.CredentialBlob, c.CredentialBlobSize as usize)
                        };
                        let secret = Secret::from_utf16le(blob);
                        for b in blob.iter_mut() {
                            std::ptr::write_volatile(b, 0);
                        }
                        CredFree(credential.cast_const().cast());
                        secret
                    };
                    match secret {
                        Some(s) if !s.is_empty() => Ok(Some(s)),
                        Some(_) => Ok(None),
                        None => Err(CredentialError(format!("{target} enthält keinen gültigen Text."))),
                    }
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

    #[test]
    fn rename_moves_the_password_once() {
        let s = MemoryStore::default();
        s.write("fenestra/a@old", "a", &Secret::new("pw".into())).unwrap();
        assert!(rename(&s, "fenestra/a@old", "fenestra/a@new", "a").unwrap());
        assert_eq!(s.targets(), ["fenestra/a@new"]);
        assert!(!rename(&s, "fenestra/a@old", "fenestra/a@new", "a").unwrap());
        // An existing password at the new name is kept.
        s.write("fenestra/a@old", "a", &Secret::new("other".into())).unwrap();
        assert!(!rename(&s, "fenestra/a@old", "fenestra/a@new", "a").unwrap());
        assert_eq!(s.read("fenestra/a@new").unwrap().unwrap().expose(), "pw");
    }
}
