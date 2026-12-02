//! The requests of the updater: what is sent, to whom, and with which token.
//!
//! The client itself is WinHTTP on Windows ([`crate::platform::http_client`]). It never follows a
//! redirect: the updater does that itself ([`super::updater`]), so the token never reaches another
//! host than [`TOKEN_HOST`].

use std::time::Duration;

use zeroize::Zeroizing;

use crate::secret::Secret;

/// The only host a token is sent to (GitHub's API).
pub const TOKEN_HOST: &str = "api.github.com";
/// Longest token accepted (GitHub's tokens have 40 to 93 characters).
const MAX_TOKEN_LEN: usize = 1024;

/// A GitHub token from the Credential Manager. It holds only visible ASCII characters (it goes
/// into a header), is wiped when dropped and never shown by `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(Secret);

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(…)")
    }
}

impl Token {
    /// The token in `text` (surrounding white space is removed), or `None` if it is empty, too
    /// long or holds anything but visible ASCII characters.
    pub fn parse(text: &str) -> Option<Self> {
        let t = text.trim();
        (!t.is_empty() && t.len() <= MAX_TOKEN_LEN && t.bytes().all(|b| b.is_ascii_graphic()))
            .then(|| Self(Secret::new(t.to_owned())))
    }

    /// The token in the password of a Credential Manager entry: UTF-16LE (as `cmdkey` and Windows
    /// store it) or UTF-8.
    pub fn from_credential_blob(blob: &[u8]) -> Option<Self> {
        if blob.len().is_multiple_of(2)
            && let Some(text) = Secret::from_utf16le(blob)
            && let Some(token) = Self::parse(text.expose())
        {
            return Some(token);
        }
        Self::parse(std::str::from_utf8(blob).ok()?)
    }

    /// The token itself, for the `Authorization` header only.
    pub fn expose(&self) -> &str {
        self.0.expose()
    }
}

/// A `GET` request.
#[derive(Debug, Clone, Default)]
pub struct HttpRequest {
    /// An `https://` address.
    pub url: String,
    /// `If-None-Match`: the `ETag` of the last answer (a 304 does not count against the limit).
    pub etag: Option<String>,
    /// `Accept`.
    pub accept: Option<&'static str>,
    /// The token, sent as `Authorization: Bearer` (only to [`TOKEN_HOST`]).
    pub token: Option<Token>,
    /// Largest body read; a larger one is an error.
    pub max_size: usize,
    /// The whole request must end within this.
    pub deadline: Duration,
}

/// An answer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HttpResponse {
    pub status: u16,
    /// The `ETag` header.
    pub etag: Option<String>,
    /// The `Location` header of a redirect.
    pub location: Option<String>,
    /// The body of a 200 (empty otherwise).
    pub body: Vec<u8>,
}

/// An HTTPS client that never follows redirects. `progress` is told the bytes of the body read so
/// far and its size, once known.
pub trait Http: Send {
    fn get(
        &mut self,
        request: &HttpRequest,
        progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<HttpResponse, String>;
}

/// The client on systems without one (development builds on Linux).
#[derive(Debug, Default)]
pub struct Unsupported;

impl Http for Unsupported {
    fn get(&mut self, _: &HttpRequest, _: &mut dyn FnMut(u64, Option<u64>)) -> Result<HttpResponse, String> {
        Err("Updates gibt es nur unter Windows.".into())
    }
}

/// The error for an answer longer than [`HttpRequest::max_size`].
pub fn too_large(max_size: usize) -> String {
    format!("Die Antwort ist größer als erwartet (mehr als {max_size} Bytes).")
}

/// The request headers of `request` (CRLF-terminated lines) for a request to `host`. A token is
/// refused for any other host than [`TOKEN_HOST`], and a value with a control character (an
/// `ETag` with a line break would start another header) is refused. The text holds the token:
/// it is reserved in one piece (no copies left behind by growing) and wiped when dropped.
pub fn request_headers(request: &HttpRequest, host: &str) -> Result<Zeroizing<String>, String> {
    let token_len = request.token.as_ref().map_or(0, |t| t.expose().len());
    let etag_len = request.etag.as_ref().map_or(0, String::len);
    let mut headers = Zeroizing::new(String::with_capacity(256 + token_len + etag_len));
    let mut add = |name: &str, value: &[&str]| {
        if value.iter().any(|part| part.chars().any(char::is_control)) {
            return Err(format!("Ungültiger Wert für die Kopfzeile {name}."));
        }
        headers.push_str(name);
        headers.push_str(": ");
        value.iter().for_each(|part| headers.push_str(part));
        headers.push_str("\r\n");
        Ok(())
    };
    if let Some(etag) = &request.etag {
        add("If-None-Match", &[etag])?;
    }
    if let Some(accept) = request.accept {
        add("Accept", &[accept])?;
    }
    if host == TOKEN_HOST {
        add("X-GitHub-Api-Version", &["2022-11-28"])?;
    }
    if let Some(token) = &request.token {
        if host != TOKEN_HOST {
            return Err(format!("Ein Token geht nur an {TOKEN_HOST}."));
        }
        add("Authorization", &["Bearer ", token.expose()])?;
    }
    Ok(headers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_read_from_credential_passwords() {
        let utf16: Vec<u8> = "github_pat_11ABC\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(
            Token::from_credential_blob(&utf16).map(|t| t.expose().to_owned()).as_deref(),
            Some("github_pat_11ABC")
        );
        assert_eq!(
            Token::from_credential_blob(b"ghp_utf8").map(|t| t.expose().to_owned()).as_deref(),
            Some("ghp_utf8")
        );
        // An even number of UTF-8 bytes that is no UTF-16 token is read as UTF-8.
        assert_eq!(Token::from_credential_blob(b"ghp_ab").map(|t| t.expose().to_owned()).as_deref(), Some("ghp_ab"));
        for bad in [&b""[..], b"   ", b"two words", b"line\r\nbreak", b"\xff\xfe\xfd"] {
            assert_eq!(Token::from_credential_blob(bad), None, "{bad:?}");
        }
        assert_eq!(Token::parse(&"x".repeat(1025)), None);
        assert_eq!(format!("{:?}", Token::parse("ghp_secret")), "Some(Token(…))");
    }

    fn api_request(token: bool) -> HttpRequest {
        HttpRequest {
            url: crate::update::RELEASES_API_URL.into(),
            etag: Some("W/\"abc\"".into()),
            accept: Some("application/vnd.github+json"),
            token: token.then(|| Token::parse("ghp_secret")).flatten(),
            ..HttpRequest::default()
        }
    }

    #[test]
    fn a_token_only_goes_to_githubs_api() {
        let headers = request_headers(&api_request(true), TOKEN_HOST).unwrap();
        assert!(headers.contains("Authorization: Bearer ghp_secret\r\n"), "{}", *headers);
        assert!(headers.contains("If-None-Match: W/\"abc\"\r\n"), "{}", *headers);
        assert!(headers.contains("X-GitHub-Api-Version: 2022-11-28\r\n"), "{}", *headers);
        assert!(request_headers(&api_request(true), "objects.githubusercontent.com").is_err());
        let anonymous = request_headers(&api_request(false), TOKEN_HOST).unwrap();
        assert!(!anonymous.contains("Authorization"), "{}", *anonymous);
        let storage = request_headers(&HttpRequest::default(), "objects.githubusercontent.com").unwrap();
        assert!(storage.is_empty(), "{}", *storage);
    }

    #[test]
    fn headers_cannot_be_injected() {
        let mut r = api_request(false);
        r.etag = Some("\"x\"\r\nAuthorization: Bearer stolen".into());
        assert!(request_headers(&r, TOKEN_HOST).is_err());
    }
}
