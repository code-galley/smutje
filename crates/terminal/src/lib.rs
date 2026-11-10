// SPDX-License-Identifier: AGPL-3.0-or-later
//! VT emulation and PTY sessions inside the project sandbox.
//!
//! The screen model and byte codec compile for `wasm32`, so controllers can
//! render terminal output without any native process code. The PTY wrapper is
//! native-only and is used by the executor to host a shell in the sandbox.

mod buffer;
mod codec;
#[cfg(not(target_arch = "wasm32"))]
mod pty;
mod screen;

pub use buffer::{DEFAULT_CAPACITY, TerminalBuffer};
pub use codec::{decode_base64, encode_base64};
#[cfg(not(target_arch = "wasm32"))]
pub use pty::{PtySpec, PtyTerminal};
pub use screen::{CellStyle, TerminalScreen};

/// Errors produced by terminal parsing, PTY handling, and byte framing.
#[derive(Debug, thiserror::Error)]
pub enum TerminalError {
    /// A PTY could not be created or its child could not be spawned.
    #[error("failed to spawn PTY: {0}")]
    Spawn(String),

    /// An I/O operation on the PTY failed.
    #[error("PTY I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// The PTY writer or reader has been closed.
    #[error("PTY is closed")]
    Closed,

    /// The PTY could not be resized.
    #[error("failed to resize PTY: {0}")]
    Resize(String),

    /// The PTY child could not be killed.
    #[error("failed to kill PTY child: {0}")]
    Kill(String),

    /// A base64 string could not be decoded.
    #[error("invalid base64: {0}")]
    Base64(String),
}

#[cfg(test)]
mod tests {
    use smutje_protocol::TerminalServerMessage;

    use super::*;

    #[test]
    fn base64_round_trips_non_utf8_bytes() {
        let bytes = [0_u8, 159, 146, 150, 255, b'h', b'i'];
        let encoded = encode_base64(&bytes);
        assert_eq!(decode_base64(&encoded).unwrap(), bytes);
    }

    #[test]
    fn base64_decodes_without_padding() {
        assert_eq!(decode_base64("aGk").unwrap(), b"hi");
        assert!(decode_base64("not base64!").is_err());
    }

    #[test]
    fn terminal_output_frame_round_trips() {
        let bytes = b"\x1b[31mhello\x1b[0m";
        let frame = TerminalServerMessage::Output {
            data: encode_base64(bytes),
        };
        let json = serde_json::to_string(&frame).unwrap();
        let decoded: TerminalServerMessage = serde_json::from_str(&json).unwrap();
        match decoded {
            TerminalServerMessage::Output { data } => {
                assert_eq!(decode_base64(&data).unwrap(), bytes);
            }
            other => panic!("unexpected frame: {other:?}"),
        }
    }
}
