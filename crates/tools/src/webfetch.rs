// SPDX-License-Identifier: AGPL-3.0-or-later
//! `webfetch` tool: fetch a URL and return readable text.

use std::time::Duration;

use reqwest::header::CONTENT_TYPE;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Tool, ToolContext, ToolError, ToolOutput, parse_input};

/// Fetches an HTTP(S) URL.
pub struct WebFetchTool;

#[derive(Deserialize)]
struct WebFetchInput {
    url: String,
    format: Option<String>,
}

const MAX_BODY_BYTES: usize = 1_000_000;
const MAX_TEXT_BYTES: usize = 100_000;
const TIMEOUT: Duration = Duration::from_secs(30);

#[async_trait::async_trait]
impl Tool for WebFetchTool {
    fn name(&self) -> &str {
        "webfetch"
    }

    fn description(&self) -> &str {
        "Fetch a URL over HTTP(S) and return its contents, converting HTML to text."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "url": { "type": "string", "description": "HTTP or HTTPS URL to fetch." },
                "format": {
                    "type": "string",
                    "enum": ["text", "html", "markdown"],
                    "description": "Optional output format. HTML is converted to plain text."
                }
            },
            "required": ["url"]
        })
    }

    async fn execute(&self, _ctx: &ToolContext, input: Value) -> Result<ToolOutput, ToolError> {
        let input: WebFetchInput = parse_input(input)?;
        let url = reqwest::Url::parse(&input.url)
            .map_err(|error| ToolError::InvalidInput(format!("invalid url: {error}")))?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(ToolError::InvalidInput(
                "only http and https URLs are supported".to_owned(),
            ));
        }

        let client = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .user_agent("smutje/0.1")
            .build()
            .map_err(|error| ToolError::Http(error.to_string()))?;

        let mut response = client
            .get(url.clone())
            .send()
            .await
            .map_err(|error| ToolError::Http(error.to_string()))?;

        if !response.status().is_success() {
            return Err(ToolError::Http(format!(
                "HTTP {} for {url}",
                response.status()
            )));
        }

        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned();

        let mut body = Vec::new();
        let mut truncated = false;
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| ToolError::Http(error.to_string()))?
        {
            let remaining = MAX_BODY_BYTES.saturating_sub(body.len());
            if chunk.len() > remaining {
                body.extend_from_slice(&chunk[..remaining]);
                truncated = true;
                break;
            }
            body.extend_from_slice(&chunk);
        }

        let raw = String::from_utf8_lossy(&body);
        let wants_html = input.format.as_deref() == Some("html")
            || (input.format.is_none() && content_type.to_ascii_lowercase().contains("text/html"));
        let text = if wants_html {
            html_to_text(&raw)
        } else {
            raw.into_owned()
        };
        let (text, text_truncated) = truncate_utf8(text, MAX_TEXT_BYTES);

        Ok(ToolOutput {
            output: text,
            is_error: false,
            metadata: Some(json!({
                "url": url.as_str(),
                "content_type": content_type,
                "truncated": truncated || text_truncated,
            })),
        })
    }
}

fn truncate_utf8(mut text: String, max_bytes: usize) -> (String, bool) {
    if text.len() <= max_bytes {
        return (text, false);
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    (text, true)
}

fn html_to_text(html: &str) -> String {
    let without_scripts = strip_element(&strip_element(html, "script"), "style");
    let mut text = String::with_capacity(without_scripts.len());
    let mut in_tag = false;
    let mut last_was_space = false;

    for character in without_scripts.chars() {
        match character {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                if !last_was_space {
                    text.push(' ');
                    last_was_space = true;
                }
            }
            _ if in_tag => {}
            _ if character.is_whitespace() => {
                if !last_was_space {
                    text.push(' ');
                    last_was_space = true;
                }
            }
            _ => {
                text.push(character);
                last_was_space = false;
            }
        }
    }

    decode_entities(&text)
}

fn strip_element(html: &str, tag: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut output = String::new();
    let mut position = 0;

    while let Some(start_offset) = lower[position..].find(&open) {
        let start = position + start_offset;
        output.push_str(&html[position..start]);
        if let Some(end_offset) = lower[start..].find(&close) {
            position = start + end_offset + close.len();
        } else {
            position = html.len();
            break;
        }
    }
    output.push_str(&html[position..]);
    output
}

fn decode_entities(text: &str) -> String {
    text.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_html_to_plain_text() {
        let html = "<html><head><style>b{}</style><script>x()</script></head>\
                    <body><h1>Hello &amp; welcome</h1><p>Some   text.</p></body></html>";
        let text = html_to_text(html);
        assert_eq!(text.trim(), "Hello & welcome Some text.");
    }

    #[test]
    fn truncates_on_char_boundary() {
        let (text, truncated) = truncate_utf8("héllo".to_owned(), 2);
        assert!(truncated);
        assert!(text.len() <= 2);
    }
}
