// SPDX-License-Identifier: AGPL-3.0-or-later
//! Markdown for agent prose, hand-rolled (D-42).
//!
//! The documented subset is line-oriented: paragraphs, lists, inline code,
//! fenced code with an info string, links and blockquotes. Everything else —
//! tables, images, HTML blocks, footnotes, horizontal rules, reference-link
//! definitions — is [`Block::Pre`], painted verbatim.
//!
//! **`parse` is total.** Every input line lands in exactly one block, and the
//! default arm is `Pre`, which is how "an unsupported block never disappears"
//! is implemented rather than hoped for. The parser only ever slices the input
//! at `char_indices` boundaries, so non-ASCII text cannot split a codepoint and
//! panic a frame (T-03-05); it never allocates a `String` for a span, so every
//! [`Span`] borrows the caller's text.
//!
//! ATX headings are a deliberate superset of the documented subset: agent
//! prose uses `###` constantly, and painting `### Foo` literally reads as a
//! bug. The criterion is a floor, not a ceiling.

// The parser and its model have no non-test caller until this plan's painter
// task wires them into the transcript (`ui_session::paint_item`); that task
// removes this allowance.
#![allow(
    dead_code,
    reason = "wired into the transcript by this plan's painter task"
)]

/// The marker a list item carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListMarker {
    /// A `-` or `*` bullet.
    Bullet,
    /// An ordered item, keeping the number the source wrote.
    Ordered(u32),
}

/// One run of inline text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Span<'a> {
    /// Unadorned text.
    Text(&'a str),
    /// Inline code between backticks.
    Code(&'a str),
    /// `**strong**`.
    Strong(Vec<Span<'a>>),
    /// `*emphasis*`.
    Emphasis(Vec<Span<'a>>),
    /// `[text](dest)`.
    Link {
        /// The link's visible text.
        text: Vec<Span<'a>>,
        /// The destination, kept as written.
        dest: &'a str,
    },
}

/// One block of a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block<'a> {
    /// A blank-line-separated paragraph; soft breaks are single spaces.
    Paragraph(Vec<Span<'a>>),
    /// An ATX heading, `level` being its `#` count.
    Heading {
        /// Heading level, 1 through 6.
        level: usize,
        /// The heading's inline text.
        spans: Vec<Span<'a>>,
    },
    /// A list item, indented by `depth` (two spaces per level).
    ListItem {
        /// Nesting depth from the source indentation.
        depth: usize,
        /// The item's marker.
        marker: ListMarker,
        /// The item's inline text.
        spans: Vec<Span<'a>>,
    },
    /// A blockquote's joined lines.
    Quote(Vec<Span<'a>>),
    /// A fenced code block with its info string and raw lines.
    Code {
        /// The first token after the fence, empty when absent.
        lang: &'a str,
        /// The fence's content lines, fence excluded.
        lines: Vec<&'a str>,
    },
    /// The total fallback: raw lines, byte-identical to the source.
    Pre(Vec<&'a str>),
}

/// Splits `text` into blocks.
///
/// Total by construction: see the module docs. The parse is re-derived on every
/// call because [`Block`] borrows the text; the painter caches the shaped
/// layout jobs instead.
#[must_use]
pub fn parse(text: &str) -> Vec<Block<'_>> {
    let lines: Vec<&str> = text
        .lines()
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();
    let mut blocks: Vec<Block<'_>> = Vec::new();
    let mut paragraph: Vec<Span<'_>> = Vec::new();
    let mut paragraph_lines = 0usize;
    let mut pre: Vec<&str> = Vec::new();
    let mut index = 0usize;

    while index < lines.len() {
        let Some(line) = lines.get(index).copied() else {
            break;
        };
        let trimmed = line.trim_start();

        if line.trim().is_empty() {
            flush_paragraph(&mut blocks, &mut paragraph, &mut paragraph_lines);
            flush_pre(&mut blocks, &mut pre);
            index += 1;
            continue;
        }

        // A fence consumes its own marker lines, so it is checked before any
        // single-line construct. An unclosed fence still emits what it read.
        if let Some((fence_char, run, info)) = fence_open(trimmed) {
            flush_paragraph(&mut blocks, &mut paragraph, &mut paragraph_lines);
            flush_pre(&mut blocks, &mut pre);
            index += 1;
            let mut code_lines = Vec::new();
            while index < lines.len() {
                let Some(candidate) = lines.get(index).copied() else {
                    break;
                };
                if fence_close(candidate.trim_start(), fence_char, run) {
                    index += 1;
                    break;
                }
                code_lines.push(candidate);
                index += 1;
            }
            blocks.push(Block::Code {
                lang: info,
                lines: code_lines,
            });
            continue;
        }

        // The fallback arm, first among the single-line constructs: a run of
        // consecutive unsupported lines is one `Pre`, and the lines are kept
        // byte-identical to the source.
        if is_pre_start(trimmed) {
            flush_paragraph(&mut blocks, &mut paragraph, &mut paragraph_lines);
            pre.push(line);
            index += 1;
            continue;
        }
        flush_pre(&mut blocks, &mut pre);

        if let Some((level, rest)) = heading(trimmed) {
            flush_paragraph(&mut blocks, &mut paragraph, &mut paragraph_lines);
            blocks.push(Block::Heading {
                level,
                spans: parse_inline(rest),
            });
            index += 1;
            continue;
        }

        if trimmed.starts_with('>') {
            flush_paragraph(&mut blocks, &mut paragraph, &mut paragraph_lines);
            let mut spans = Vec::new();
            let mut started = false;
            while index < lines.len() {
                let Some(candidate) = lines.get(index).copied() else {
                    break;
                };
                let candidate = candidate.trim_start();
                let Some(after) = candidate.strip_prefix('>') else {
                    break;
                };
                let content = after.strip_prefix(' ').unwrap_or(after);
                if started {
                    spans.push(Span::Text(" "));
                }
                spans.extend(parse_inline(content));
                started = true;
                index += 1;
            }
            blocks.push(Block::Quote(spans));
            continue;
        }

        if let Some((depth, marker, content)) = list_item(line) {
            flush_paragraph(&mut blocks, &mut paragraph, &mut paragraph_lines);
            if depth > 2 {
                // Nested lists deeper than two levels are one of the honest
                // hard parts; `Pre` keeps the text instead of guessing.
                blocks.push(Block::Pre(vec![line]));
            } else {
                blocks.push(Block::ListItem {
                    depth,
                    marker,
                    spans: parse_inline(content),
                });
            }
            index += 1;
            continue;
        }

        // Everything else continues the open paragraph. A soft line break
        // joins with a single space; the layout does the wrapping.
        if paragraph_lines > 0 {
            paragraph.push(Span::Text(" "));
        }
        paragraph.extend(parse_inline(line));
        paragraph_lines += 1;
        index += 1;
    }

    flush_paragraph(&mut blocks, &mut paragraph, &mut paragraph_lines);
    flush_pre(&mut blocks, &mut pre);
    blocks
}

/// Emits the open paragraph, if there is one.
fn flush_paragraph<'a>(
    blocks: &mut Vec<Block<'a>>,
    paragraph: &mut Vec<Span<'a>>,
    paragraph_lines: &mut usize,
) {
    if *paragraph_lines > 0 {
        blocks.push(Block::Paragraph(std::mem::take(paragraph)));
        *paragraph_lines = 0;
    }
}

/// Emits the open `Pre` run, if there is one.
fn flush_pre<'a>(blocks: &mut Vec<Block<'a>>, pre: &mut Vec<&'a str>) {
    if !pre.is_empty() {
        blocks.push(Block::Pre(std::mem::take(pre)));
    }
}

/// The fence's character, its run length, and its info string's first token.
fn fence_open(line: &str) -> Option<(char, usize, &str)> {
    let fence_char = match char_at(line, 0)? {
        c @ ('`' | '~') => c,
        _ => return None,
    };
    let run = line.chars().take_while(|c| *c == fence_char).count();
    if run < 3 {
        return None;
    }
    let after = line.get(run..)?;
    let info = after.split_whitespace().next().unwrap_or("");
    Some((fence_char, run, info))
}

/// Whether `line` closes a fence opened with `run` characters.
fn fence_close(line: &str, fence_char: char, run: usize) -> bool {
    line.chars().take_while(|c| *c == fence_char).count() >= run.max(3)
}

/// An ATX heading's level and its inline text.
fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.chars().take_while(|c| *c == '#').count();
    if level == 0 || level > 6 {
        return None;
    }
    let rest = line.get(level..)?.strip_prefix(' ')?;
    Some((level, rest.trim_end()))
}

/// Whether a line opens the preformatted fallback.
fn is_pre_start(trimmed: &str) -> bool {
    trimmed.starts_with('|')
        || trimmed.starts_with("![")
        || trimmed.starts_with('<')
        || trimmed.starts_with("[^")
        || is_horizontal_rule(trimmed)
        || is_reference_definition(trimmed)
}

/// Three or more `-`, `*` or `_` alone on the line, spaces allowed between.
fn is_horizontal_rule(trimmed: &str) -> bool {
    let mut marks = 0usize;
    for ch in trimmed.chars() {
        match ch {
            '-' | '*' | '_' => marks += 1,
            ' ' | '\t' => {}
            _ => return false,
        }
    }
    marks >= 3
}

/// A `[label]: destination` reference-link definition.
fn is_reference_definition(trimmed: &str) -> bool {
    let Some(rest) = trimmed.strip_prefix('[') else {
        return false;
    };
    if rest.starts_with('^') {
        return false;
    }
    rest.find(']')
        .and_then(|close| rest.get(close + 1..))
        .is_some_and(|after| after.starts_with(':'))
}

/// A list item's depth, marker and inline text.
fn list_item(line: &str) -> Option<(usize, ListMarker, &str)> {
    let mut indent = 0usize;
    let mut offset = 0usize;
    for (position, ch) in line.char_indices() {
        match ch {
            ' ' => indent += 1,
            '\t' => indent += 2,
            _ => {
                offset = position;
                break;
            }
        }
    }
    let rest = line.get(offset..)?;
    let (marker, consumed) = if rest.starts_with("- ") || rest.starts_with("* ") {
        (ListMarker::Bullet, 2)
    } else {
        let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 {
            return None;
        }
        rest.get(digits..)?.strip_prefix(". ")?;
        let number = rest.get(..digits)?.parse().unwrap_or(1);
        (ListMarker::Ordered(number), digits + 2)
    };
    Some((indent / 2, marker, rest.get(consumed..)?))
}

/// Parses one line of inline markup.
fn parse_inline(text: &str) -> Vec<Span<'_>> {
    scan_inline(text, true)
}

/// One left-to-right scan, borrowing every returned slice from `text`.
///
/// `rich` enables strong, emphasis and links; the one-level inner scan runs
/// with `rich = false`, so nesting cannot recurse past one level.
fn scan_inline<'a>(text: &'a str, rich: bool) -> Vec<Span<'a>> {
    let mut spans: Vec<Span<'a>> = Vec::new();
    let mut plain_start = 0usize;
    let mut index = 0usize;

    while index < text.len() {
        let Some(ch) = char_at(text, index) else {
            break;
        };

        if ch == '\\'
            && let Some(escaped) = char_at(text, index + 1)
        {
            push_text(&mut spans, text, plain_start, index);
            let end = index + 1 + escaped.len_utf8();
            spans.push(Span::Text(slice(text, index + 1, end)));
            index = end;
            plain_start = index;
            continue;
        }

        if ch == '`'
            && let Some(close) = find_from(text, index + 1, "`")
        {
            push_text(&mut spans, text, plain_start, index);
            spans.push(Span::Code(slice(text, index + 1, close)));
            index = close + 1;
            plain_start = index;
            continue;
        }

        if rich && (ch == '*' || ch == '_') {
            let delim = if ch == '*' { "**" } else { "__" };
            if text
                .get(index..)
                .is_some_and(|rest| rest.starts_with(delim))
            {
                if let Some(close) = strong_close(text, index, ch, delim) {
                    push_text(&mut spans, text, plain_start, index);
                    spans.push(Span::Strong(scan_inline(
                        slice(text, index + 2, close),
                        false,
                    )));
                    index = close + 2;
                    plain_start = index;
                    continue;
                }
                // An unmatched double delimiter stays literal.
                index += 2;
                continue;
            }
            if let Some(close) = emphasis_close(text, index, ch) {
                push_text(&mut spans, text, plain_start, index);
                spans.push(Span::Emphasis(scan_inline(
                    slice(text, index + 1, close),
                    false,
                )));
                index = close + 1;
                plain_start = index;
                continue;
            }
        }

        if rich
            && ch == '['
            && let Some((end, inner, dest)) = link_at(text, index)
        {
            push_text(&mut spans, text, plain_start, index);
            spans.push(Span::Link { text: inner, dest });
            index = end;
            plain_start = index;
            continue;
        }

        index += ch.len_utf8();
    }

    push_text(&mut spans, text, plain_start, text.len());
    spans
}

/// The closing offset of a `**`/`__` pair, when one is properly flanked.
fn strong_close(text: &str, index: usize, ch: char, delim: &str) -> Option<usize> {
    if !opening_ok(text, index, ch, 2) {
        return None;
    }
    let close = find_from(text, index + 2, delim)?;
    closing_ok(text, close, ch, 2).then_some(close)
}

/// The closing offset of a `*`/`_` pair, when one is properly flanked.
fn emphasis_close(text: &str, index: usize, ch: char) -> Option<usize> {
    if !opening_ok(text, index, ch, 1) {
        return None;
    }
    let needle = if ch == '*' { "*" } else { "_" };
    let close = find_from(text, index + 1, needle)?;
    (close > index + 1 && closing_ok(text, close, ch, 1)).then_some(close)
}

/// Whether an opening delimiter is followed by content.
///
/// An underscore must also not start inside a word, so `snake_case` stays
/// plain text instead of becoming emphasis.
fn opening_ok(text: &str, index: usize, ch: char, len: usize) -> bool {
    let Some(next) = char_at(text, index + len) else {
        return false;
    };
    if next.is_whitespace() {
        return false;
    }
    if ch == '_'
        && let Some(previous) = prev_char(text, index)
        && previous.is_alphanumeric()
    {
        return false;
    }
    true
}

/// Whether a closing delimiter is preceded by content.
fn closing_ok(text: &str, index: usize, ch: char, len: usize) -> bool {
    let Some(previous) = prev_char(text, index) else {
        return false;
    };
    if previous.is_whitespace() {
        return false;
    }
    if ch == '_'
        && let Some(next) = char_at(text, index + len)
        && next.is_alphanumeric()
    {
        return false;
    }
    true
}

/// A link's end offset, its text spans and its destination.
fn link_at<'a>(text: &'a str, index: usize) -> Option<(usize, Vec<Span<'a>>, &'a str)> {
    let rest = text.get(index..)?.strip_prefix('[')?;
    let close = index + 1 + rest.find(']')?;
    text.get(close + 1..)?.strip_prefix('(')?;
    let dest_start = close + 2;
    let dest_end = find_from(text, dest_start, ")")?;
    let inner = scan_inline(slice(text, index + 1, close), false);
    let dest = slice(text, dest_start, dest_end);
    Some((dest_end + 1, inner, dest))
}

/// Pushes one plain run, when it is non-empty.
fn push_text<'a>(spans: &mut Vec<Span<'a>>, text: &'a str, start: usize, end: usize) {
    if start < end {
        spans.push(Span::Text(slice(text, start, end)));
    }
}

/// A slice of `text` that cannot panic.
///
/// Every offset the parser produces is a character boundary, so `get` always
/// succeeds; the fallback exists so a future bug loses a span instead of
/// aborting the frame (T-03-05).
fn slice(text: &str, start: usize, end: usize) -> &str {
    text.get(start..end).unwrap_or("")
}

/// The character at a byte offset, when one starts there.
fn char_at(text: &str, index: usize) -> Option<char> {
    text.get(index..)?.chars().next()
}

/// The character before a byte offset, when one ends there.
fn prev_char(text: &str, index: usize) -> Option<char> {
    text.get(..index)?.chars().next_back()
}

/// The first occurrence of `needle` at or after `from`.
fn find_from(text: &str, from: usize, needle: &str) -> Option<usize> {
    text.get(from..)?.find(needle).map(|offset| from + offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The block text with its markup re-serialised, for the no-loss property.
    fn flatten(blocks: &[Block<'_>]) -> String {
        let mut out = String::new();
        for (index, block) in blocks.iter().enumerate() {
            if index > 0 {
                out.push('\n');
            }
            match block {
                Block::Paragraph(spans) => flatten_spans(spans, &mut out),
                Block::Heading { level, spans } => {
                    out.push_str(&"#".repeat(*level));
                    out.push(' ');
                    flatten_spans(spans, &mut out);
                }
                Block::ListItem {
                    depth,
                    marker,
                    spans,
                } => {
                    out.push_str(&"  ".repeat(*depth));
                    match marker {
                        ListMarker::Bullet => out.push_str("- "),
                        ListMarker::Ordered(number) => {
                            out.push_str(&format!("{number}. "));
                        }
                    }
                    flatten_spans(spans, &mut out);
                }
                Block::Quote(spans) => {
                    out.push_str("> ");
                    flatten_spans(spans, &mut out);
                }
                Block::Code { lang, lines } => {
                    out.push_str("```");
                    out.push_str(lang);
                    out.push('\n');
                    out.push_str(&lines.join("\n"));
                    out.push_str("\n```");
                }
                Block::Pre(lines) => out.push_str(&lines.join("\n")),
            }
        }
        out
    }

    fn flatten_spans(spans: &[Span<'_>], out: &mut String) {
        for span in spans {
            match span {
                Span::Text(text) | Span::Code(text) => out.push_str(text),
                Span::Strong(inner) => {
                    out.push_str("**");
                    flatten_spans(inner, out);
                    out.push_str("**");
                }
                Span::Emphasis(inner) => {
                    out.push('*');
                    flatten_spans(inner, out);
                    out.push('*');
                }
                Span::Link { text, dest } => {
                    out.push('[');
                    flatten_spans(text, out);
                    out.push_str("](");
                    out.push_str(dest);
                    out.push(')');
                }
            }
        }
    }

    #[test]
    fn blank_separated_lines_form_one_paragraph_and_join_with_a_space() {
        let blocks = parse("first line\nsecond line\n\nnew paragraph");
        assert_eq!(
            blocks,
            vec![
                Block::Paragraph(vec![
                    Span::Text("first line"),
                    Span::Text(" "),
                    Span::Text("second line"),
                ]),
                Block::Paragraph(vec![Span::Text("new paragraph")]),
            ]
        );
    }

    #[test]
    fn dash_star_and_ordered_lines_become_list_items_with_their_markers() {
        let blocks = parse("- one\n* two\n1. three");
        assert_eq!(
            blocks,
            vec![
                Block::ListItem {
                    depth: 0,
                    marker: ListMarker::Bullet,
                    spans: vec![Span::Text("one")],
                },
                Block::ListItem {
                    depth: 0,
                    marker: ListMarker::Bullet,
                    spans: vec![Span::Text("two")],
                },
                Block::ListItem {
                    depth: 0,
                    marker: ListMarker::Ordered(1),
                    spans: vec![Span::Text("three")],
                },
            ]
        );
    }

    #[test]
    fn indentation_two_spaces_per_level_and_deeper_than_two_degrades_to_pre() {
        let blocks = parse("  - nested\n    - deep\n      - too deep");
        assert_eq!(
            blocks,
            vec![
                Block::ListItem {
                    depth: 1,
                    marker: ListMarker::Bullet,
                    spans: vec![Span::Text("nested")],
                },
                Block::ListItem {
                    depth: 2,
                    marker: ListMarker::Bullet,
                    spans: vec![Span::Text("deep")],
                },
                Block::Pre(vec!["      - too deep"]),
            ]
        );
    }

    #[test]
    fn consecutive_quote_lines_join_into_one_block() {
        let blocks = parse("> one\n> two");
        assert_eq!(
            blocks,
            vec![Block::Quote(vec![
                Span::Text("one"),
                Span::Text(" "),
                Span::Text("two"),
            ])]
        );
    }

    #[test]
    fn a_fence_captures_its_info_string_and_lines() {
        let blocks = parse("```rust\nfn main() {}\nlet x = 1;\n```");
        assert_eq!(
            blocks,
            vec![Block::Code {
                lang: "rust",
                lines: vec!["fn main() {}", "let x = 1;"],
            }]
        );
    }

    #[test]
    fn an_unclosed_fence_still_yields_code_with_the_lines_it_has() {
        let blocks = parse("```\nabc\n");
        assert_eq!(
            blocks,
            vec![Block::Code {
                lang: "",
                lines: vec!["abc"],
            }]
        );
    }

    #[test]
    fn atx_headings_carry_their_level_and_inline_text() {
        assert_eq!(
            parse("### Title"),
            vec![Block::Heading {
                level: 3,
                spans: vec![Span::Text("Title")],
            }]
        );
        assert_eq!(
            parse("# "),
            vec![Block::Heading {
                level: 1,
                spans: Vec::new(),
            }]
        );
    }

    #[test]
    fn a_table_image_html_footnote_rule_and_reference_definition_all_become_pre() {
        for line in [
            "| a | b |",
            "![alt](x.png)",
            "<div>",
            "[^1]: note",
            "---",
            "[label]: https://example.com",
        ] {
            assert_eq!(
                parse(line),
                vec![Block::Pre(vec![line])],
                "{line:?} must fall back to one Pre block"
            );
        }
        let table = parse("| a | b |\n|---|---|\n| 1 | 2 |");
        assert_eq!(
            table,
            vec![Block::Pre(vec!["| a | b |", "|---|---|", "| 1 | 2 |"])]
        );
    }

    #[test]
    fn inline_code_strong_emphasis_and_links_parse_into_spans() {
        assert_eq!(
            parse("**bold** and `code` and *em*"),
            vec![Block::Paragraph(vec![
                Span::Strong(vec![Span::Text("bold")]),
                Span::Text(" and "),
                Span::Code("code"),
                Span::Text(" and "),
                Span::Emphasis(vec![Span::Text("em")]),
            ])]
        );
        assert_eq!(
            parse("[text](https://x)"),
            vec![Block::Paragraph(vec![Span::Link {
                text: vec![Span::Text("text")],
                dest: "https://x",
            }])]
        );
    }

    #[test]
    fn a_backslash_escape_and_an_unclosed_delimiter_stay_literal() {
        assert_eq!(flatten(&parse("\\*not emphasis\\*")), "*not emphasis*");
        assert_eq!(
            parse("**unclosed"),
            vec![Block::Paragraph(vec![Span::Text("**unclosed")])]
        );
    }

    #[test]
    fn no_input_line_is_lost() {
        let cases = [
            "",
            "\n\n\n",
            "a\r\nb\r\n",
            "\ta\t",
            "**unclosed",
            "```rust\nfn x() {}\n",
            "中文 **粗体** 行",
            "# ",
            "| a | b |\n|---|---|\n| 1 | 2 |",
            "\\*not emphasis\\*",
        ];
        for input in cases {
            let flattened = flatten(&parse(input));
            for line in input.lines() {
                if line.trim().is_empty() {
                    continue;
                }
                // A backslash is the single character the inline scanner
                // removes by design (an escape), so the needle drops it; every
                // other character must survive into the block text.
                let needle = line.replace('\\', "");
                assert!(
                    flattened.contains(&needle),
                    "input {input:?}: line {line:?} is missing from flattened text {flattened:?}"
                );
            }
        }
    }
}
