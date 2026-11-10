// SPDX-License-Identifier: AGPL-3.0-or-later
//! Base64 helpers shared by the terminal wire protocol.

use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD},
};

use crate::TerminalError;

/// Encodes bytes as standard base64 with padding.
#[must_use]
pub fn encode_base64(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

/// Decodes standard base64, accepting both padded and unpadded input.
///
/// Protocol frames document padding as optional, so both spellings are
/// accepted. Anything else is reported as [`TerminalError::Base64`].
pub fn decode_base64(text: &str) -> Result<Vec<u8>, TerminalError> {
    STANDARD
        .decode(text)
        .or_else(|_| STANDARD_NO_PAD.decode(text))
        .map_err(|error| TerminalError::Base64(error.to_string()))
}
