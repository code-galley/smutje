// SPDX-License-Identifier: AGPL-3.0-or-later
//! Minimal `file://` URI conversion without a URL crate.
//!
//! LSP identifies documents by URI. Only the `file` scheme is needed here, so a
//! small percent-encoding codec keeps the dependency tree lean.

use std::path::{Path, PathBuf};

/// Converts a path to a `file://` URI.
///
/// Relative paths are resolved against the process working directory. Reserved
/// characters, spaces and non-ASCII bytes are percent-encoded.
#[must_use]
pub fn path_to_uri(path: &Path) -> String {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        match std::env::current_dir() {
            Ok(cwd) => cwd.join(path),
            Err(_) => path.to_path_buf(),
        }
    };

    let bytes = path_bytes(&absolute);
    let encoded = percent_encode(&bytes, b"/:");

    if encoded.starts_with('/') {
        format!("file://{encoded}")
    } else {
        format!("file:///{encoded}")
    }
}

/// Converts a `file://` URI to a path.
///
/// Returns `None` for other schemes. Percent-encoded bytes are decoded, so
/// spaces, `#` and non-ASCII file names round-trip through [`path_to_uri`].
#[must_use]
pub fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost/").map_or_else(
        || rest.to_owned(),
        |without_host| format!("/{without_host}"),
    );
    let decoded = percent_decode(&rest);

    #[cfg(unix)]
    {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;
        Some(PathBuf::from(OsString::from_vec(decoded)))
    }

    #[cfg(not(unix))]
    {
        let mut text = String::from_utf8_lossy(&decoded).into_owned();
        if text.len() >= 3
            && text.as_bytes()[0] == b'/'
            && text.as_bytes()[2] == b':'
            && text.as_bytes()[1].is_ascii_alphabetic()
        {
            text.remove(0);
        }
        Some(PathBuf::from(text))
    }
}

#[cfg(unix)]
fn path_bytes(path: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes().to_vec()
}

#[cfg(not(unix))]
fn path_bytes(path: &Path) -> Vec<u8> {
    path.to_string_lossy().replace('\\', "/").into_bytes()
}

fn percent_encode(bytes: &[u8], safe: &[u8]) -> String {
    let mut encoded = String::with_capacity(bytes.len());
    for &byte in bytes {
        if byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'.' | b'_' | b'~')
            || safe.contains(&byte)
        {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

fn percent_decode(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(high), Some(low)) =
                (hex_value(bytes[index + 1]), hex_value(bytes[index + 2]))
        {
            decoded.push(high * 16 + low);
            index += 3;
            continue;
        }
        decoded.push(bytes[index]);
        index += 1;
    }

    decoded
}

const fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn round_trips_plain_spaces_unicode_and_hash() {
        let paths = [
            PathBuf::from("/tmp/plain.rs"),
            PathBuf::from("/tmp/a b/ü#x.rs"),
            PathBuf::from("/tmp/100%.rs"),
        ];

        for path in paths {
            let uri = path_to_uri(&path);
            assert!(uri.starts_with("file:///"), "unexpected URI: {uri}");
            assert_eq!(uri_to_path(&uri).as_deref(), Some(path.as_path()));
        }
    }

    #[cfg(unix)]
    #[test]
    fn encodes_reserved_characters() {
        let uri = path_to_uri(Path::new("/tmp/a b/ü#x.rs"));
        assert!(uri.contains("%20"), "space should be encoded: {uri}");
        assert!(uri.contains("%C3%BC"), "unicode should be encoded: {uri}");
        assert!(uri.contains("%23"), "# should be encoded: {uri}");
        assert!(!uri.contains(' '));
    }

    #[cfg(unix)]
    #[test]
    fn decodes_percent_encoded_paths() {
        assert_eq!(
            uri_to_path("file:///tmp/a%20b/%C3%BC%23c.rs").unwrap(),
            PathBuf::from("/tmp/a b/ü#c.rs")
        );
    }

    #[test]
    fn rejects_other_schemes() {
        assert!(uri_to_path("https://example.com/a.rs").is_none());
        assert!(uri_to_path("untitled:Untitled-1").is_none());
    }
}
