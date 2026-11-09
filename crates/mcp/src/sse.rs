// SPDX-License-Identifier: AGPL-3.0-or-later
//! Incremental Server-Sent Events parser.
//!
//! The parser accepts text in arbitrarily sized chunks, which is what
//! [`reqwest`]'s byte stream delivers, and emits the `data` payload of every
//! complete event. Fields other than `data` (including comments) are ignored.

/// Incremental SSE parser that keeps partial lines between chunks.
#[derive(Debug, Default)]
pub struct SseParser {
    buffer: String,
    data: Vec<String>,
}

impl SseParser {
    /// Creates an empty parser.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds a chunk of text and returns the `data` payloads of complete events.
    ///
    /// Multi-line `data:` fields are joined with `\n`, as the SSE specification
    /// requires for JSON-RPC bodies split by the server.
    pub fn push(&mut self, chunk: &str) -> Vec<String> {
        self.buffer.push_str(chunk);

        let mut events = Vec::new();
        while let Some(position) = self.buffer.find('\n') {
            let mut line = self.buffer[..position].to_owned();
            self.buffer.drain(..=position);
            if line.ends_with('\r') {
                line.pop();
            }
            self.process_line(&line, &mut events);
        }
        events
    }

    /// Flushes any event that was not terminated by a blank line before EOF.
    pub fn finish(&mut self) -> Option<String> {
        if !self.buffer.is_empty() {
            let line = std::mem::take(&mut self.buffer);
            let line = line.strip_suffix('\r').unwrap_or(&line).to_owned();
            let mut events = Vec::new();
            self.process_line(&line, &mut events);
            if let Some(event) = events.pop() {
                return Some(event);
            }
        }
        if self.data.is_empty() {
            None
        } else {
            Some(std::mem::take(&mut self.data).join("\n"))
        }
    }

    fn process_line(&mut self, line: &str, events: &mut Vec<String>) {
        if line.is_empty() {
            if !self.data.is_empty() {
                events.push(self.data.join("\n"));
                self.data.clear();
            }
            return;
        }
        if line.starts_with(':') {
            return;
        }
        let (field, value) = match line.split_once(':') {
            Some((field, value)) => (field, value.strip_prefix(' ').unwrap_or(value)),
            None => (line, ""),
        };
        if field == "data" {
            self.data.push(value.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_single_event_split_across_chunks() {
        let mut parser = SseParser::new();
        assert!(parser.push("data: {\"id\":").is_empty());
        assert!(parser.push("1}\n").is_empty());
        assert_eq!(parser.push("\n"), vec!["{\"id\":1}".to_owned()]);
    }

    #[test]
    fn handles_crlf_line_endings() {
        let mut parser = SseParser::new();
        assert_eq!(parser.push("data: hello\r\n\r\n"), vec!["hello".to_owned()]);
    }

    #[test]
    fn joins_multi_line_data() {
        let mut parser = SseParser::new();
        let events = parser.push("data: first\ndata: second\n\n");
        assert_eq!(events, vec!["first\nsecond".to_owned()]);
    }

    #[test]
    fn ignores_comments_and_other_fields() {
        let mut parser = SseParser::new();
        let events = parser.push(": ping\nevent: message\nid: 3\ndata: payload\n\n");
        assert_eq!(events, vec!["payload".to_owned()]);
    }

    #[test]
    fn emits_multiple_events_from_one_chunk() {
        let mut parser = SseParser::new();
        let events = parser.push("data: one\n\ndata: two\n\n");
        assert_eq!(events, vec!["one".to_owned(), "two".to_owned()]);
    }

    #[test]
    fn handles_arbitrary_byte_splits() {
        let body = "data: {\"jsonrpc\":\"2.0\"}\r\n\r\n";
        let mut parser = SseParser::new();
        let mut events = Vec::new();
        for character in body.chars() {
            events.extend(parser.push(&character.to_string()));
        }
        assert_eq!(events, vec!["{\"jsonrpc\":\"2.0\"}".to_owned()]);
    }

    #[test]
    fn finish_flushes_unterminated_data() {
        let mut parser = SseParser::new();
        assert!(parser.push("data: tail").is_empty());
        assert_eq!(parser.finish(), Some("tail".to_owned()));
    }
}
