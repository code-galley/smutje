// SPDX-License-Identifier: AGPL-3.0-or-later
//! LSP stdio framing: `Content-Length` headers around JSON bodies.

/// Encodes one JSON-RPC message body with the LSP `Content-Length` header.
pub(crate) fn encode_frame(body: &[u8]) -> Vec<u8> {
    let header = format!("Content-Length: {}\r\n\r\n", body.len());
    let mut frame = Vec::with_capacity(header.len() + body.len());
    frame.extend_from_slice(header.as_bytes());
    frame.extend_from_slice(body);
    frame
}

/// Errors produced while decoding frames.
#[derive(Debug, thiserror::Error)]
pub(crate) enum FrameError {
    #[error("invalid frame header: {0}")]
    Header(String),
    #[error("frame header is missing Content-Length")]
    MissingContentLength,
    #[error("frame body is too large: {0} bytes")]
    TooLarge(usize),
}

const MAX_FRAME_BYTES: usize = 64 * 1024 * 1024;

/// Incremental decoder for LSP frames.
///
/// Chunks may split headers or bodies at any byte boundary, including inside a
/// multi-byte UTF-8 sequence.
#[derive(Debug, Default)]
pub(crate) struct FrameDecoder {
    buffer: Vec<u8>,
}

impl FrameDecoder {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn push(&mut self, bytes: &[u8]) -> Result<Vec<Vec<u8>>, FrameError> {
        self.buffer.extend_from_slice(bytes);

        let mut frames = Vec::new();
        while let Some(header_end) = find_header_end(&self.buffer) {
            let header = std::str::from_utf8(&self.buffer[..header_end])
                .map_err(|error| FrameError::Header(error.to_string()))?;
            let length = parse_content_length(header)?;
            if length > MAX_FRAME_BYTES {
                return Err(FrameError::TooLarge(length));
            }

            let body_start = header_end + 4;
            let Some(body_end) = body_start.checked_add(length) else {
                return Err(FrameError::TooLarge(length));
            };
            if self.buffer.len() < body_end {
                break;
            }

            frames.push(self.buffer[body_start..body_end].to_vec());
            self.buffer.drain(..body_end);
        }

        Ok(frames)
    }
}

fn find_header_end(buffer: &[u8]) -> Option<usize> {
    buffer.windows(4).position(|window| window == b"\r\n\r\n")
}

fn parse_content_length(header: &str) -> Result<usize, FrameError> {
    let mut length = None;

    for line in header.split("\r\n") {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        if name.trim().eq_ignore_ascii_case("content-length") {
            let parsed = value.trim().parse::<usize>().map_err(|_| {
                FrameError::Header(format!("invalid Content-Length: {}", value.trim()))
            })?;
            length = Some(parsed);
        }
    }

    length.ok_or(FrameError::MissingContentLength)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_length_counts_utf8_bytes() {
        let body = r#"{"s":"héllo 🙂","ok":true}"#.as_bytes();
        let frame = encode_frame(body);
        let header = format!("Content-Length: {}\r\n\r\n", body.len());

        assert!(frame.starts_with(header.as_bytes()));
        assert_eq!(frame.len(), header.len() + body.len());
    }

    #[test]
    fn decodes_across_every_single_split() {
        let body = r#"{"jsonrpc":"2.0","method":"x","params":{"s":"héllo 🙂"}}"#.as_bytes();
        let frame = encode_frame(body);

        for split in 0..=frame.len() {
            let mut decoder = FrameDecoder::new();
            let mut frames = decoder.push(&frame[..split]).unwrap();
            frames.extend(decoder.push(&frame[split..]).unwrap());

            assert_eq!(frames.len(), 1, "split at {split}");
            assert_eq!(frames[0].as_slice(), body, "split at {split}");
        }
    }

    #[test]
    fn decodes_multiple_frames_and_header_splits() {
        let first = br#"{"id":1}"#;
        let second = br#"{"id":2}"#;
        let mut stream = encode_frame(first);
        stream.extend_from_slice(b"Content-Type: application/vscode-jsonrpc\r\n");
        stream.extend_from_slice(&encode_frame(second));

        let mut decoder = FrameDecoder::new();
        let mut frames = Vec::new();
        for chunk in stream.chunks(3) {
            frames.extend(decoder.push(chunk).unwrap());
        }

        assert_eq!(frames, vec![first.to_vec(), second.to_vec()]);
    }

    #[test]
    fn rejects_missing_content_length() {
        let mut decoder = FrameDecoder::new();
        let error = decoder.push(b"Content-Type: json\r\n\r\n{}").unwrap_err();
        assert!(matches!(error, FrameError::MissingContentLength));
    }
}
