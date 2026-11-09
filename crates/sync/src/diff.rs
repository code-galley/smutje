// SPDX-License-Identifier: AGPL-3.0-or-later
//! Parsing of `jj diff --git` output.
//!
//! jj emits `git diff` sections but does not quote paths that contain spaces
//! (unlike Git), so path extraction prefers the `---`/`+++`/`rename to` lines
//! and only falls back to the `diff --git` header for mode-only changes.

use crate::{ChangeStatus, FileDiff};

/// Parse the output of `jj diff --git` into one [`FileDiff`] per file.
pub(crate) fn parse_git_diff(text: &str) -> Vec<FileDiff> {
    let mut files = Vec::new();
    let mut section = String::new();

    for line in text.lines() {
        if line.starts_with("diff --git ") {
            if !section.is_empty() {
                files.push(parse_section(&section));
            }
            section.clear();
        }
        if !section.is_empty() {
            section.push('\n');
        }
        section.push_str(line);
    }
    if !section.is_empty() {
        files.push(parse_section(&section));
    }
    files
}

fn parse_section(section: &str) -> FileDiff {
    let mut lines = section.lines();
    let header = lines.next().unwrap_or_default();

    let mut new_file = false;
    let mut deleted_file = false;
    let mut renamed = false;
    let mut copied = false;
    let mut rename_to: Option<String> = None;
    let mut copy_to: Option<String> = None;
    let mut minus_path: Option<String> = None;
    let mut plus_path: Option<String> = None;
    let mut binary = false;
    let mut binary_marker: Option<&str> = None;
    let mut in_hunk = false;
    let mut has_hunk = false;
    let mut additions: u32 = 0;
    let mut deletions: u32 = 0;

    for line in lines {
        if !in_hunk && line.starts_with("new file mode ") {
            new_file = true;
        } else if !in_hunk && line.starts_with("deleted file mode ") {
            deleted_file = true;
        } else if !in_hunk && line.starts_with("rename from ") {
            renamed = true;
        } else if !in_hunk && line.starts_with("rename to ") {
            renamed = true;
            rename_to = Some(unquote_git_path(
                line.trim_start_matches("rename to ").trim(),
            ));
        } else if !in_hunk && line.starts_with("copy from ") {
            copied = true;
        } else if !in_hunk && line.starts_with("copy to ") {
            copied = true;
            copy_to = Some(unquote_git_path(line.trim_start_matches("copy to ").trim()));
        } else if !in_hunk && line.starts_with("--- ") {
            minus_path = diff_line_path(line.trim_start_matches("--- "));
        } else if !in_hunk && line.starts_with("+++ ") {
            plus_path = diff_line_path(line.trim_start_matches("+++ "));
        } else if line.starts_with("@@") {
            in_hunk = true;
            has_hunk = true;
        } else if !in_hunk && line.starts_with("Binary files ") {
            binary = true;
            binary_marker = Some("Binary files differ");
        } else if !in_hunk && line.starts_with("GIT binary patch") {
            binary = true;
            binary_marker = Some("GIT binary patch");
        } else if in_hunk {
            if line.starts_with('+') {
                // A line whose content starts with `++` shows up as `+++...`;
                // because headers are only recognised outside hunks, it is
                // counted here correctly.
                additions = additions.saturating_add(1);
            } else if line.starts_with('-') {
                deletions = deletions.saturating_add(1);
            }
        }
    }

    let (header_from, header_to) = parse_header_paths(header);
    let path = rename_to
        .or(copy_to)
        .or(plus_path)
        .or(minus_path)
        .or(header_to)
        .or(header_from)
        .unwrap_or_default();

    let status = if new_file {
        ChangeStatus::Added
    } else if deleted_file {
        ChangeStatus::Deleted
    } else if renamed {
        ChangeStatus::Renamed
    } else if copied {
        ChangeStatus::Copied
    } else if has_hunk || additions > 0 || deletions > 0 {
        ChangeStatus::Modified
    } else {
        ChangeStatus::Unknown
    };

    let patch = match binary_marker {
        Some(marker) => marker.to_string(),
        None => section.to_string(),
    };

    FileDiff {
        path,
        status,
        patch,
        additions,
        deletions,
        binary,
    }
}

/// Extract a path from a `--- a/path` / `+++ b/path` line.
fn diff_line_path(raw: &str) -> Option<String> {
    let raw = raw.split('\t').next().unwrap_or(raw).trim();
    let path = strip_git_prefix(&unquote_git_path(raw));
    if path.is_empty() || path == "/dev/null" {
        None
    } else {
        Some(path)
    }
}

fn strip_git_prefix(path: &str) -> String {
    path.strip_prefix("a/")
        .or_else(|| path.strip_prefix("b/"))
        .unwrap_or(path)
        .to_string()
}

/// Parse the two paths from `diff --git a/... b/...`.
///
/// Handles both Git's quoted form and jj's unquoted form with spaces. The
/// latter is ambiguous in general, so candidates are accepted only when the
/// left and right paths are equal after stripping their `a/`/`b/` prefixes.
fn parse_header_paths(header: &str) -> (Option<String>, Option<String>) {
    let Some(rest) = header.strip_prefix("diff --git ") else {
        return (None, None);
    };

    if rest.starts_with('"') {
        let tokens = split_quoted_tokens(rest);
        if tokens.len() >= 2 {
            return (
                Some(strip_git_prefix(&tokens[0])),
                Some(strip_git_prefix(&tokens[1])),
            );
        }
    }

    // jj writes `a/space name.txt b/space name.txt`. Try every ` b/` split and
    // keep the one where both halves describe the same path.
    for (index, _) in rest.match_indices(" b/") {
        let left = strip_git_prefix(&rest[..index]);
        let right = strip_git_prefix(&rest[index + 1..]);
        if left == right && !left.is_empty() {
            return (Some(left), Some(right));
        }
    }

    // Last resort: the first space separates the two paths.
    if let Some((left, right)) = rest.split_once(' ') {
        let left = strip_git_prefix(&unquote_git_path(left));
        let right = strip_git_prefix(&unquote_git_path(right));
        let left = (!left.is_empty()).then_some(left);
        let right = (!right.is_empty()).then_some(right);
        return (left, right);
    }

    let single = strip_git_prefix(&unquote_git_path(rest));
    if single.is_empty() {
        (None, None)
    } else {
        (Some(single.clone()), Some(single))
    }
}

/// Split a quoted Git path pair (`"a/x y" "b/x y"`).
fn split_quoted_tokens(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = input.char_indices().peekable();

    while let Some((start, ch)) = chars.next() {
        if ch.is_whitespace() {
            continue;
        }
        if ch == '"' {
            let mut escaped = false;
            for (index, next) in chars.by_ref() {
                if escaped {
                    escaped = false;
                } else if next == '\\' {
                    escaped = true;
                } else if next == '"' {
                    tokens.push(unquote_git_path(&input[start..=index]));
                    break;
                }
            }
        } else {
            let mut end = input.len();
            for (index, next) in chars.by_ref() {
                if next.is_whitespace() {
                    end = index;
                    break;
                }
            }
            tokens.push(input[start..end].to_string());
        }
    }

    tokens
}

/// Decode Git's C-style path quoting. Unquoted input is returned unchanged.
pub(crate) fn unquote_git_path(raw: &str) -> String {
    let raw = raw.trim();
    if raw.len() < 2 || !raw.starts_with('"') || !raw.ends_with('"') {
        return raw.to_string();
    }

    let inner = &raw.as_bytes()[1..raw.len() - 1];
    let mut out = Vec::with_capacity(inner.len());
    let mut index = 0;

    while index < inner.len() {
        let byte = inner[index];
        index += 1;
        if byte != b'\\' {
            out.push(byte);
            continue;
        }
        let Some(escaped) = inner.get(index).copied() else {
            break;
        };
        index += 1;
        match escaped {
            b'n' => out.push(b'\n'),
            b't' => out.push(b'\t'),
            b'r' => out.push(b'\r'),
            b'a' => out.push(0x07),
            b'b' => out.push(0x08),
            b'f' => out.push(0x0c),
            b'v' => out.push(0x0b),
            b'\\' => out.push(b'\\'),
            b'"' => out.push(b'"'),
            b'0'..=b'7' => {
                let mut value = u32::from(escaped - b'0');
                for _ in 0..2 {
                    match inner.get(index).copied() {
                        Some(next @ b'0'..=b'7') => {
                            value = value * 8 + u32::from(next - b'0');
                            index += 1;
                        }
                        _ => break,
                    }
                }
                out.push(value as u8);
            }
            other => out.push(other),
        }
    }

    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modified_file_counts_and_path() {
        let diff = "\
diff --git a/src/main.rs b/src/main.rs
index 1111111111..2222222222 100644
--- a/src/main.rs
+++ b/src/main.rs
@@ -1,3 +1,3 @@
 fn main() {
-    old();
+    new();
 }
";
        let files = parse_git_diff(diff);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "src/main.rs");
        assert_eq!(files[0].status, ChangeStatus::Modified);
        assert_eq!(files[0].additions, 1);
        assert_eq!(files[0].deletions, 1);
        assert!(!files[0].binary);
    }

    #[test]
    fn parses_quoted_spaces_in_git_paths() {
        let diff = "\
diff --git \"a/space name.txt\" \"b/space name.txt\"
new file mode 100644
index 0000000000..1111111111
--- /dev/null
+++ \"b/space name.txt\"
@@ -0,0 +1 @@
+hello
";
        let files = parse_git_diff(diff);
        assert_eq!(files[0].path, "space name.txt");
        assert_eq!(files[0].status, ChangeStatus::Added);
        assert_eq!(files[0].additions, 1);
    }

    #[test]
    fn parses_unquoted_spaces_like_jj_emits() {
        let diff = "\
diff --git a/space name.txt b/space name.txt
new file mode 100644
index 0000000000..1111111111
--- /dev/null
+++ b/space name.txt
@@ -0,0 +1 @@
+hello
";
        let files = parse_git_diff(diff);
        assert_eq!(files[0].path, "space name.txt");
    }

    #[test]
    fn parses_rename_with_quoted_paths() {
        let diff = "\
diff --git \"a/old name.txt\" \"b/new name.txt\"
similarity index 100%
rename from \"old name.txt\"
rename to \"new name.txt\"
";
        let files = parse_git_diff(diff);
        assert_eq!(files[0].status, ChangeStatus::Renamed);
        assert_eq!(files[0].path, "new name.txt");
        assert_eq!(files[0].additions, 0);
        assert_eq!(files[0].deletions, 0);
    }

    #[test]
    fn detects_binary_marker() {
        let diff = "\
diff --git a/blob.bin b/blob.bin
new file mode 100644
index 0000000000..1111111111
Binary files /dev/null and b/blob.bin differ
";
        let files = parse_git_diff(diff);
        assert!(files[0].binary);
        assert_eq!(files[0].patch, "Binary files differ");
        assert_eq!(files[0].status, ChangeStatus::Added);
    }

    #[test]
    fn mode_only_change_is_unknown() {
        let diff = "\
diff --git a/script.sh b/script.sh
old mode 100644
new mode 100755
";
        let files = parse_git_diff(diff);
        assert_eq!(files[0].status, ChangeStatus::Unknown);
        assert_eq!(files[0].path, "script.sh");
    }

    #[test]
    fn added_lines_that_look_like_headers_are_counted() {
        let diff = "\
diff --git a/a.txt b/a.txt
--- a/a.txt
+++ b/a.txt
@@ -1 +1,2 @@
 keep
++++not a header
";
        let files = parse_git_diff(diff);
        assert_eq!(files[0].additions, 1);
        assert_eq!(files[0].deletions, 0);
    }

    #[test]
    fn deleted_file_uses_minus_path() {
        let diff = "\
diff --git a/gone.txt b/gone.txt
deleted file mode 100644
--- a/gone.txt
+++ /dev/null
@@ -1 +0,0 @@
-bye
";
        let files = parse_git_diff(diff);
        assert_eq!(files[0].status, ChangeStatus::Deleted);
        assert_eq!(files[0].path, "gone.txt");
        assert_eq!(files[0].deletions, 1);
    }

    #[test]
    fn unquotes_octal_and_common_escapes() {
        assert_eq!(unquote_git_path("\"a/\\303\\251.txt\""), "a/é.txt");
        assert_eq!(unquote_git_path("\"a/tab\\there\""), "a/tab\there");
        assert_eq!(unquote_git_path("plain/path.txt"), "plain/path.txt");
    }
}
