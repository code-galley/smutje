// SPDX-License-Identifier: AGPL-3.0-or-later
//! Pure formatting helpers shared by the screens (D-34, FOUND-11).
//!
//! These are `components.rs`'s pure half, moved here rather than duplicated:
//! a screen imports a formatter from `ui::text`, the retired module keeps no
//! second copy, and nothing needs a render pass to be tested. `shorten` counts
//! characters, not bytes, and its test travels with it.
//!
//! The one palette dependency is [`Colors`] for the session status colour, which
//! is the same `&Colors` every `ui/` component already takes.

use egui::Color32;
use smutje_protocol::{MessageRole, PermissionDecision, Platform, SessionStatus};

use crate::theme::Colors;

/// Formats a token count compactly.
#[must_use]
pub fn format_tokens(tokens: u64) -> String {
    if tokens >= 1_000_000 {
        format!("{:.1}m", tokens as f64 / 1_000_000.0)
    } else if tokens >= 1_000 {
        format!("{:.1}k", tokens as f64 / 1_000.0)
    } else {
        tokens.to_string()
    }
}

/// Formats a cost in USD.
#[must_use]
pub fn format_cost(cost: Option<f64>) -> String {
    match cost {
        Some(cost) if cost < 0.01 => format!("${cost:.4}"),
        Some(cost) => format!("${cost:.3}"),
        None => "$—".to_owned(),
    }
}

/// Formats a byte count.
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MiB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

/// Shortens text to at most `max` characters, ending in an ellipsis.
#[must_use]
pub fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max || max == 0 {
        return text.to_owned();
    }
    let mut shortened: String = text.chars().take(max.saturating_sub(1)).collect();
    shortened.push('…');
    shortened
}

/// Returns the first non-empty line of a block of text.
#[must_use]
pub fn first_line(text: &str) -> &str {
    text.lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
}

/// The first `width` characters of a jj change id.
///
/// A change id is an opaque handle, not a sentence, so a truncated one carries
/// no ellipsis: the header prints the design's four characters (`kxqz`) and the
/// jj log prints ten. One helper, one width argument, so the two cannot
/// disagree about what the same change is called. Counting characters, not
/// bytes, is the whole reason this is not a slice.
#[must_use]
pub fn short_change(change_id: &str, width: usize) -> String {
    change_id.chars().take(width).collect()
}

/// Human readable role label.
#[must_use]
pub fn role_label(role: MessageRole) -> &'static str {
    match role {
        MessageRole::User => "YOU",
        MessageRole::Assistant => "AGENT",
        MessageRole::System => "SYSTEM",
        MessageRole::Tool => "TOOL",
    }
}

/// Human readable platform name for a device row.
#[must_use]
pub fn platform_name(platform: Platform) -> &'static str {
    match platform {
        Platform::Linux => "Linux",
        Platform::Macos => "macOS",
        Platform::Windows => "Windows",
        Platform::Android => "Android",
        Platform::Ios => "iOS",
        Platform::Web => "Web",
        Platform::Server => "Server",
        Platform::Unknown => "Unknown",
    }
}

/// Label and colour for a session status.
#[must_use]
pub fn session_status_style(status: SessionStatus, colors: &Colors) -> (&'static str, Color32) {
    match status {
        SessionStatus::Active => ("WORKING", colors.accent),
        SessionStatus::Idle => ("IDLE", colors.text_muted),
        SessionStatus::WaitingForPermission => ("PERMISSION", colors.warning),
        SessionStatus::Migrating => ("MIGRATING", colors.info),
        SessionStatus::Archived => ("ARCHIVED", colors.text_muted),
    }
}

/// The one label table for a permission decision (SESSION-04).
///
/// The prompt's buttons, its status line and the session screen's settled card
/// all read this function, so a decision can never be called one thing on a
/// button and another in the line that reports it. The four strings the session
/// card already shipped are kept verbatim so no user-visible copy changes.
#[must_use]
pub fn permission_decision_label(decision: PermissionDecision) -> &'static str {
    match decision {
        PermissionDecision::AllowOnce => "Allow once",
        PermissionDecision::AllowSession => "For this session",
        PermissionDecision::AllowAlways => "Always for project",
        PermissionDecision::DenyOnce => "Deny once",
        PermissionDecision::DenySession => "Deny this session",
        PermissionDecision::DenyAlways => "Deny always",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortening_counts_characters() {
        assert_eq!(shorten("abcdef", 3), "ab…");
        assert_eq!(shorten("abc", 3), "abc");
    }

    #[test]
    fn formats_tokens_compactly() {
        assert_eq!(format_tokens(999), "999");
        assert_eq!(format_tokens(1_500), "1.5k");
        assert_eq!(format_tokens(2_400_000), "2.4m");
    }

    #[test]
    fn a_short_change_counts_characters() {
        assert_eq!(short_change("kxqzvmplwxyz", 4), "kxqz");
        assert_eq!(short_change("kxqz", 4), "kxqz");
        assert_eq!(
            short_change("中文变更标识", 2),
            "中文",
            "a truncation must never split a codepoint"
        );
        assert_eq!(short_change("abc", 0), "");
    }

    #[test]
    fn the_jj_log_and_the_header_agree_on_the_prefix() {
        let id = "kxqzvmplwxyz";
        assert!(
            short_change(id, 10).starts_with(&short_change(id, 4)),
            "the header's four-character prefix must be the jj log's ten-character prefix"
        );
    }

    /// One table, six honest labels: no empty button and no two decisions the
    /// user cannot tell apart.
    #[test]
    fn every_permission_decision_has_a_distinct_label() {
        let decisions = [
            PermissionDecision::AllowOnce,
            PermissionDecision::AllowSession,
            PermissionDecision::AllowAlways,
            PermissionDecision::DenyOnce,
            PermissionDecision::DenySession,
            PermissionDecision::DenyAlways,
        ];
        let mut labels = std::collections::BTreeSet::new();
        for decision in decisions {
            let label = permission_decision_label(decision);
            assert!(!label.is_empty(), "{decision:?} must have a label");
            assert!(
                labels.insert(label),
                "{decision:?}'s label {label:?} is used by another decision"
            );
        }
        assert_eq!(labels.len(), decisions.len());
    }
}
