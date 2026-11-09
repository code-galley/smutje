// SPDX-License-Identifier: AGPL-3.0-or-later
//! Incremental server-sent events decoder.
//!
//! The decoder accepts bytes in arbitrary chunks, tolerates CRLF line endings,
//! joins multiple `data:` fields with a newline, and ignores comments. It is
//! deliberately independent of HTTP so it can be unit tested without network.

/// One dispatched server-sent event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SseEvent {
    /// Value of the `event:` field, when present.
    pub event: Option<String>,
    /// Joined `data:` field payload.
    pub data: String,
}

/// A streaming server-sent-events decoder.
#[derive(Debug, Default)]
pub struct SseDecoder {
    buffer: Vec<u8>,
    pending_event: Option<String>,
    data_lines: Vec<String>,
}

impl SseDecoder {
    /// Creates an empty decoder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds bytes into the decoder and returns every event completed by them.
    pub fn push(&mut self, chunk: &[u8]) -> Vec<SseEvent> {
        self.buffer.extend_from_slice(chunk);
        let mut events = Vec::new();
        while let Some(position) = self.buffer.iter().position(|byte| *byte == b'\n') {
            let mut line: Vec<u8> = self.buffer.drain(..=position).collect();
            line.pop();
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            let line = String::from_utf8_lossy(&line).into_owned();
            self.process_line(&line, &mut events);
        }
        events
    }

    /// Flushes buffered bytes at end of stream.
    pub fn finish(&mut self) -> Vec<SseEvent> {
        let mut events = Vec::new();
        if !self.buffer.is_empty() {
            let mut line = std::mem::take(&mut self.buffer);
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            let line = String::from_utf8_lossy(&line).into_owned();
            self.process_line(&line, &mut events);
        }
        self.dispatch(&mut events);
        events
    }

    fn process_line(&mut self, line: &str, events: &mut Vec<SseEvent>) {
        if line.is_empty() {
            self.dispatch(events);
            return;
        }
        if line.starts_with(':') {
            return;
        }
        let (field, value) = match line.split_once(':') {
            Some((field, value)) => (field, value.strip_prefix(' ').unwrap_or(value)),
            None => (line, ""),
        };
        match field {
            "event" => self.pending_event = Some(value.to_string()),
            "data" => self.data_lines.push(value.to_string()),
            _ => {}
        }
    }

    fn dispatch(&mut self, events: &mut Vec<SseEvent>) {
        if self.data_lines.is_empty() && self.pending_event.is_none() {
            return;
        }
        events.push(SseEvent {
            event: self.pending_event.take(),
            data: std::mem::take(&mut self.data_lines).join("\n"),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed_in_chunks(chunks: &[&[u8]]) -> Vec<SseEvent> {
        let mut decoder = SseDecoder::new();
        let mut events = Vec::new();
        for chunk in chunks {
            events.extend(decoder.push(chunk));
        }
        events.extend(decoder.finish());
        events
    }

    #[test]
    fn decodes_simple_event() {
        let events = feed_in_chunks(&[b"event: message_start\ndata: {\"a\":1}\n\n"]);
        assert_eq!(
            events,
            vec![SseEvent {
                event: Some("message_start".to_string()),
                data: "{\"a\":1}".to_string(),
            }]
        );
    }

    #[test]
    fn handles_crlf_and_spaces() {
        let events = feed_in_chunks(&[b"data: hello\r\n\r\ndata:world\r\n\r\n"]);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].data, "hello");
        assert_eq!(events[0].event, None);
        assert_eq!(events[1].data, "world");
    }

    #[test]
    fn ignores_comments() {
        let events = feed_in_chunks(&[b": keep-alive\n\ndata: value\n\n"]);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data, "value");
    }

    #[test]
    fn joins_multiline_data() {
        let events = feed_in_chunks(&[b"data: line one\ndata: line two\n\n"]);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data, "line one\nline two");
    }

    #[test]
    fn decodes_arbitrary_byte_splits() {
        let payload = b"event: chunk\ndata: {\"text\":\"h\xc3\xa9llo\"}\r\n\r\n";
        for split in 1..payload.len() {
            let (left, right) = payload.split_at(split);
            let events = feed_in_chunks(&[left, right]);
            assert_eq!(events.len(), 1, "split at {split}");
            assert_eq!(events[0].event.as_deref(), Some("chunk"));
            assert_eq!(events[0].data, "{\"text\":\"héllo\"}");
        }
    }

    #[test]
    fn handles_byte_at_a_time() {
        let payload = b"data: abc\n\n";
        let chunks: Vec<&[u8]> = payload.chunks(1).collect();
        let events = feed_in_chunks(&chunks);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data, "abc");
    }

    #[test]
    fn exposes_done_sentinel_as_data() {
        let events = feed_in_chunks(&[b"data: [DONE]\n\n"]);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data, "[DONE]");
    }

    #[test]
    fn flushes_unterminated_final_event() {
        let events = feed_in_chunks(&[b"data: last"]);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data, "last");
    }
}
