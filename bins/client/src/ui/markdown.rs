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
    let _ = text;
    Vec::new()
}

/// A slice of `text` that cannot panic.
///
/// Every offset the parser produces is a character boundary, so `get` always
/// succeeds; the fallback exists so a future bug loses a span instead of
/// aborting the frame (T-03-05).
fn slice<'a>(text: &'a str, start: usize, end: usize) -> &'a str {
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
