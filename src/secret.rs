//! A password in memory: never shown by `Debug`, wiped when it is dropped.

use std::fmt;

use zeroize::Zeroize;

/// The largest password the Windows Credential Manager stores: its blob holds at most 2 560 bytes
/// (`CRED_MAX_CREDENTIAL_BLOB_SIZE`), that is 1 280 UTF-16 code units.
pub const MAX_UTF16_UNITS: usize = 1280;

/// A secret text, such as the password of a connection.
///
/// The text is wiped when the value is dropped or [`Secret::wipe`] is called. `Debug` prints only
/// whether it is empty, so that a secret never ends up in a log or an error message.
#[derive(Default, Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    /// A secret with room for a typical password, so that typing it into a text field rarely
    /// moves the text to a new allocation (an old allocation cannot be wiped any more).
    pub fn with_capacity() -> Self {
        Self(String::with_capacity(256))
    }

    /// Wraps `text`.
    pub const fn new(text: String) -> Self {
        Self(text)
    }

    /// The text, for the one place that needs it (the arguments sent to FreeRDP, the Credential
    /// Manager).
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// The text for a password field of the user interface.
    pub const fn text_mut(&mut self) -> &mut String {
        &mut self.0
    }

    /// Whether the text is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The text as the Credential Manager stores it: UTF-16LE.
    pub fn utf16le(&self) -> Vec<u8> {
        self.0.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    /// Reads a value stored as UTF-16LE; `None` when it is not valid UTF-16.
    pub fn from_utf16le(bytes: &[u8]) -> Option<Self> {
        if !bytes.len().is_multiple_of(2) {
            return None;
        }
        let mut units: Vec<u16> = bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        let text = String::from_utf16(&units).ok();
        units.zeroize();
        text.map(Self)
    }

    /// Overwrites the text with zeros and empties it.
    pub fn wipe(&mut self) {
        self.0.zeroize();
    }

    /// Why the text cannot be a password Fenestra hands to FreeRDP; `None` when it can.
    ///
    /// FreeRDP reads its arguments line by line (`/args-from:stdin`): a line break or another
    /// control character would end or change the argument.
    pub fn problem(&self) -> Option<&'static str> {
        if self.0.chars().any(char::is_control) {
            Some("Das Passwort enthält einen Zeilenumbruch oder ein Steuerzeichen.")
        } else if self.0.encode_utf16().count() > MAX_UTF16_UNITS {
            Some("Das Passwort ist länger, als die Anmeldeinformationsverwaltung speichern kann.")
        } else {
            None
        }
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() { f.write_str("Secret(empty)") } else { f.write_str("Secret(***)") }
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.wipe();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_never_shows_the_text() {
        let s = Secret::new("hunter2".to_owned());
        assert_eq!(format!("{s:?}"), "Secret(***)");
        assert_eq!(format!("{:?}", Secret::default()), "Secret(empty)");
    }

    #[test]
    fn utf16le_round_trips() {
        let s = Secret::new("pässwörd€".to_owned());
        let bytes = s.utf16le();
        assert_eq!(bytes.len(), 2 * "pässwörd€".encode_utf16().count());
        assert_eq!(Secret::from_utf16le(&bytes).as_ref().map(Secret::expose), Some("pässwörd€"));
        assert!(Secret::from_utf16le(&[0x41]).is_none());
        // A lone surrogate is not text.
        assert!(Secret::from_utf16le(&[0x00, 0xd8]).is_none());
    }

    #[test]
    fn wipe_empties_the_text() {
        let mut s = Secret::new("geheim".to_owned());
        s.wipe();
        assert!(s.is_empty());
    }

    #[test]
    fn control_characters_and_overlong_passwords_are_refused() {
        assert!(Secret::new("a\nb".to_owned()).problem().is_some());
        assert!(Secret::new("a\rb".to_owned()).problem().is_some());
        assert!(Secret::new("a\u{1a}b".to_owned()).problem().is_some());
        assert!(Secret::new("x".repeat(MAX_UTF16_UNITS + 1)).problem().is_some());
        assert!(Secret::new("x".repeat(MAX_UTF16_UNITS)).problem().is_none());
        assert!(Secret::new("Leer zeichen & Sonder!\"§$%".to_owned()).problem().is_none());
    }
}
