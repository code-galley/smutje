// SPDX-License-Identifier: AGPL-3.0-or-later
//! Token estimation and conversation compaction budget.

use smutje_protocol::{Message, Part};
use smutje_providers::estimate_tokens;

/// Approximate per-message overhead (role markers, separators).
pub const MESSAGE_OVERHEAD: u64 = 4;

/// How much of the context window a turn may use before compacting.
#[derive(Debug, Clone, Copy)]
pub struct ContextBudget {
    /// Model context window in tokens.
    pub context_window: u64,
    /// Tokens reserved for the model's reply.
    pub reserve_output: u64,
    /// Fraction of the usable window at which compaction starts.
    pub threshold: f32,
    /// Number of most recent messages that are never summarised.
    pub keep_recent: usize,
}

impl ContextBudget {
    /// Builds a budget for a model.
    #[must_use]
    pub fn new(context_window: u64, max_output_tokens: u64, threshold: f32) -> Self {
        let reserve_output = max_output_tokens
            .min(context_window.saturating_div(4))
            .max(1_024);
        Self {
            context_window,
            reserve_output,
            threshold: threshold.clamp(0.1, 0.95),
            keep_recent: 8,
        }
    }

    /// Tokens available for prompts after reserving the reply.
    #[must_use]
    pub fn usable_tokens(&self) -> u64 {
        self.context_window.saturating_sub(self.reserve_output)
    }

    /// Compaction threshold in tokens.
    #[must_use]
    pub fn compact_at(&self) -> u64 {
        (self.usable_tokens() as f64 * f64::from(self.threshold)) as u64
    }

    /// Whether a conversation should be compacted before the next call.
    #[must_use]
    pub fn should_compact(&self, system: &str, messages: &[Message]) -> bool {
        estimate_system_tokens(system) + estimate_messages_tokens(messages) > self.compact_at()
    }

    /// Splits a conversation into (older messages to summarise, recent tail).
    #[must_use]
    pub fn split_for_compaction<'a>(
        &self,
        messages: &'a [Message],
    ) -> (&'a [Message], &'a [Message]) {
        // Always keep at least the latest message, and never summarise
        // everything: a request without a user message is meaningless.
        let keep = self
            .keep_recent
            .min(messages.len().saturating_sub(1))
            .max(usize::from(!messages.is_empty()))
            .min(messages.len());
        let split = messages.len() - keep;
        messages.split_at(split)
    }
}

/// Estimates the tokens of a system prompt.
#[must_use]
pub fn estimate_system_tokens(system: &str) -> u64 {
    estimate_tokens(system).saturating_add(MESSAGE_OVERHEAD)
}

/// Estimates the tokens of a conversation.
#[must_use]
pub fn estimate_messages_tokens(messages: &[Message]) -> u64 {
    messages
        .iter()
        .map(|message| {
            let mut total = MESSAGE_OVERHEAD + estimate_tokens(&format!("{:?}", message.role));
            for part in &message.parts {
                total = total.saturating_add(match part {
                    Part::Text { text, .. } | Part::Reasoning { text, .. } => estimate_tokens(text),
                    Part::ToolCall { tool, input, .. } => {
                        estimate_tokens(tool).saturating_add(estimate_tokens(&input.to_string()))
                    }
                    Part::ToolResult { output, .. } => estimate_tokens(output),
                    Part::FileDiff { patch, .. } => estimate_tokens(patch),
                });
            }
            total
        })
        .sum()
}

/// Renders older messages into a transcript for summarisation.
#[must_use]
pub fn transcript(messages: &[Message]) -> String {
    let mut out = String::new();
    for message in messages {
        out.push_str(&format!("{:?}: ", message.role));
        for part in &message.parts {
            match part {
                Part::Text { text, .. } => out.push_str(text),
                Part::Reasoning { .. } => {}
                Part::ToolCall { tool, input, .. } => {
                    out.push_str(&format!("[tool {tool}({input})]"));
                }
                Part::ToolResult { output, .. } => {
                    out.push_str(&format!("[tool result: {output}]"));
                }
                Part::FileDiff { path, .. } => {
                    out.push_str(&format!("[diff of {path}]"));
                }
            }
            out.push('\n');
        }
    }
    out
}

/// Prompt used to summarise older conversation history.
pub const SUMMARY_PROMPT: &str = "You are compacting a coding session. Summarise the \
conversation below for your future self. Keep: the user's goal, decisions made, files \
read or changed, commands run, tool results that still matter, and open questions. Drop \
chatter. Be concise but complete. Do not call tools.";

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use smutje_protocol::{MessageId, MessageRole, PartId, SessionId};

    use super::*;

    fn message(text: &str) -> Message {
        Message {
            id: MessageId::from_uuid(uuid::Uuid::new_v4()),
            session_id: SessionId::from_uuid(uuid::Uuid::new_v4()),
            role: MessageRole::User,
            parts: vec![Part::Text {
                id: PartId::from_uuid(uuid::Uuid::new_v4()),
                text: text.into(),
            }],
            author: None,
            created_at: Utc::now(),
        }
    }

    #[test]
    fn budget_triggers_on_large_conversations() {
        let budget = ContextBudget::new(10_000, 1_000, 0.8);
        assert!(budget.compact_at() < budget.usable_tokens());
        assert!(!budget.should_compact("short", &[message("hello")]));
        assert!(budget.should_compact("system", &[message(&"x".repeat(60_000))]));
    }

    #[test]
    fn split_keeps_the_recent_tail() {
        let budget = ContextBudget::new(100_000, 1_000, 0.8);
        let messages: Vec<_> = (0..10).map(|i| message(&i.to_string())).collect();
        let (older, recent) = budget.split_for_compaction(&messages);
        assert_eq!(older.len(), 2);
        assert_eq!(recent.len(), 8);

        let (older, recent) = budget.split_for_compaction(&messages[..3]);
        assert_eq!(older.len(), 1);
        assert_eq!(recent.len(), 2);

        let single = vec![message("only")];
        let (older, recent) = budget.split_for_compaction(&single);
        assert!(older.is_empty());
        assert_eq!(recent.len(), 1);
    }

    #[test]
    fn transcript_includes_tools() {
        let mut m = message("check the file");
        m.parts.push(Part::ToolCall {
            id: PartId::from_uuid(uuid::Uuid::new_v4()),
            call_id: "c1".into(),
            tool: "read".into(),
            input: serde_json::json!({"path": "a.txt"}),
        });
        let text = transcript(&[m]);
        assert!(text.contains("check the file"));
        assert!(text.contains("read"));
    }
}
