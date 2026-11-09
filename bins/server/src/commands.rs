// SPDX-License-Identifier: AGPL-3.0-or-later
//! Slash-command expansion for user messages.
//!
//! Commands are loaded from OpenCode command files by `smutje-config`. A message
//! whose first token is `/name` is replaced by the command template with
//! `$ARGUMENTS` substituted. Unknown commands are left untouched so ordinary
//! text starting with a slash still works.

use std::path::Path;

use smutje_config::{ConfigLoader, expand_command};

/// Expands a slash command, if the message starts with a known one.
#[must_use]
pub fn expand_slash_command(workspace: &Path, text: &str) -> Option<String> {
    let trimmed = text.trim_start();
    let rest = trimmed.strip_prefix('/')?;
    let name = rest.split_whitespace().next()?;
    if name.is_empty() {
        return None;
    }
    let arguments = rest[name.len()..].trim();

    let config = ConfigLoader::new(workspace).load().ok()?;
    let command = config.commands.get(name)?;
    Some(expand_command(&command.template, arguments))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn unknown_commands_are_left_alone() {
        let temp = tempfile::tempdir().unwrap();
        assert!(expand_slash_command(temp.path(), "/nope do it").is_none());
        assert!(expand_slash_command(temp.path(), "just text").is_none());
        assert!(expand_slash_command(temp.path(), "/").is_none());
    }

    #[test]
    fn markdown_commands_expand_arguments() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join(".opencode/command")).unwrap();
        fs::write(
            temp.path().join(".opencode/command/review.md"),
            "---\ndescription: Review code\n---\nReview $ARGUMENTS carefully.",
        )
        .unwrap();
        let expanded = expand_slash_command(temp.path(), "/review src/lib.rs").unwrap();
        assert_eq!(expanded, "Review src/lib.rs carefully.");
    }
}
