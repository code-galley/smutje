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

use std::collections::HashMap;

use egui::{Color32, FontId, Label, Stroke, TextFormat, Ui, text::LayoutJob};
use smutje_editor::{Language, highlight_line};

use crate::chat_stream::ItemKey;
use crate::theme::{self, Colors, Role, Weight, space};
use crate::ui::primitives;

/// The most fence lines a single job will lay out (T-03-06).
const MAX_FENCE_LINES: usize = 2_000;

/// The most characters of one fence line a job will lay out (T-03-06).
const MAX_FENCE_CHARS: usize = 4_000;

/// A cache larger than this is cleared before inserting.
///
/// A bounded cache is the difference between a long session and a leak.
const MAX_CACHE_ENTRIES: usize = 512;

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

/// The language a fence's info string names.
///
/// `Language::from_path` takes a `Path` and a fence has no path, so the info
/// string's first token maps here; anything unknown is the plain highlighter,
/// which never panics.
fn language_for(lang: &str) -> Language {
    match lang.trim().to_ascii_lowercase().as_str() {
        "rust" | "rs" => Language::Rust,
        "ts" | "tsx" | "js" | "jsx" | "javascript" | "typescript" => Language::TypeScript,
        "py" | "python" => Language::Python,
        "go" => Language::Go,
        "c" | "cpp" | "h" => Language::C,
        _ => Language::Other,
    }
}

/// A fence's lines as one syntax-coloured job.
///
/// The line count and each line are capped ([`MAX_FENCE_LINES`],
/// [`MAX_FENCE_CHARS`]) before layout, so a hostile message cannot stall a
/// frame (T-03-06). `in_block_comment` is carried from one `highlight_line`
/// call into the next, so a comment that spans lines keeps its colour.
#[must_use]
pub fn fence_job(
    text: &str,
    lang: &str,
    colors: &Colors,
    font: &FontId,
    line_height: f32,
) -> LayoutJob {
    let language = language_for(lang);
    let mut job = LayoutJob::default();
    let mut in_block_comment = false;
    for (line_index, raw) in text.lines().enumerate() {
        if line_index >= MAX_FENCE_LINES {
            break;
        }
        let line = truncate_chars(raw, MAX_FENCE_CHARS);
        let line = line.as_ref();
        let (spans, next) = highlight_line(language, line, in_block_comment);
        in_block_comment = next;
        let char_count = line.chars().count();
        let mut cursor = 0usize;
        for span in &spans {
            let start = span.range.start.min(char_count);
            let end = span.range.end.min(char_count);
            if start > cursor {
                append_colored(
                    &mut job,
                    line,
                    cursor..start,
                    colors.text,
                    font,
                    line_height,
                );
            }
            if end > start {
                append_colored(
                    &mut job,
                    line,
                    start..end,
                    theme::syntax_color(span.kind, colors),
                    font,
                    line_height,
                );
            }
            cursor = cursor.max(end);
        }
        if cursor < char_count {
            append_colored(
                &mut job,
                line,
                cursor..char_count,
                colors.text,
                font,
                line_height,
            );
        }
        job.append(
            "\n",
            0.0,
            plain_format(font.clone(), colors.text, line_height),
        );
    }
    job
}

/// Appends one character range of a line in `color`.
fn append_colored(
    job: &mut LayoutJob,
    line: &str,
    range: std::ops::Range<usize>,
    color: Color32,
    font: &FontId,
    line_height: f32,
) {
    let text = crate::editor_util::char_slice(line, range);
    if !text.is_empty() {
        job.append(&text, 0.0, plain_format(font.clone(), color, line_height));
    }
}

/// A run format with no background, underline or slant.
fn plain_format(font_id: FontId, color: Color32, line_height: f32) -> TextFormat {
    TextFormat {
        font_id,
        line_height: Some(line_height),
        color,
        ..TextFormat::default()
    }
}

/// `line` when it is short, otherwise its first `max` characters.
fn truncate_chars(line: &str, max: usize) -> std::borrow::Cow<'_, str> {
    if line.chars().count() <= max {
        std::borrow::Cow::Borrowed(line)
    } else {
        std::borrow::Cow::Owned(line.chars().take(max).collect())
    }
}

/// One laid-out job per block, keyed by everything a job depends on.
///
/// `Block<'a>` borrows the session's text, so a parsed block list cannot live
/// in egui memory; only the shaped result can. Every block in the painter ends
/// in exactly one `Label` with one `LayoutJob`, so the cache stores one job per
/// block index and the vector is valid only for the text its key names.
///
/// Four fields beyond the item are load-bearing, and each was a real stale-render
/// bug before it was added:
///
/// - `text_len` **and `text_hash`** — a message can be *replaced* at equal byte
///   length (`MessageUpdated`, and `apply_history` on refresh), so length alone
///   served the previous job forever. The hash makes a same-length replacement a
///   miss.
/// - `width` — the available width drives every wrap.
/// - `scale` — the body-size preference rebuilds every `FontId` in the job
///   without changing the text, the width or the theme, so a cache keyed on
///   those three would keep painting at the old size after the slider moves.
/// - `dark` — the palette decides the syntax colours and the body ink.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    item: ItemKey,
    text_len: usize,
    text_hash: u64,
    width: u32,
    scale: u32,
    dark: bool,
}

/// FNV-1a over the text's bytes: cheap, allocation-free, and enough to tell two
/// same-length strings apart in a cache key.
fn text_hash(text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The jobs of every block of one (item, text, width, theme) combination.
///
/// `dark` is in [`Key`] because the cache lives in `egui::Context` memory and
/// survives a theme switch, while every job carries `Colors`; without it, a
/// switch to light would keep painting dark syntax colours until the text
/// changed.
#[derive(Clone, Default)]
pub struct Cache {
    entries: HashMap<Key, Vec<LayoutJob>>,
    #[cfg(test)]
    pub hits: u32,
    #[cfg(test)]
    pub misses: u32,
}

impl Cache {
    /// The jobs stored for `key`, when still valid.
    fn get(&self, key: &Key) -> Option<&[LayoutJob]> {
        self.entries.get(key).map(Vec::as_slice)
    }

    /// Stores `jobs`, clearing the map first when it is at its cap.
    fn put(&mut self, key: Key, jobs: Vec<LayoutJob>) {
        if self.entries.len() >= MAX_CACHE_ENTRIES {
            self.entries.clear();
        }
        self.entries.insert(key, jobs);
    }
}

/// The context slot the markdown cache lives in.
///
/// `ItemKey::Part(PartId)` is unique per part, so a job keyed by it cannot be
/// served to another item; the key covers the session-switch case without an
/// invalidation rule.
fn cache_id() -> egui::Id {
    egui::Id::unique("smutje-markdown-cache")
}

/// The cache's hit and miss counters, for the tests that prove it is read.
#[cfg(test)]
pub fn cache_stats(ctx: &egui::Context) -> Option<(u32, u32)> {
    ctx.data(|data| {
        data.get_temp::<Cache>(cache_id())
            .map(|cache| (cache.hits, cache.misses))
    })
}

/// Paints `text` as markdown under `key`.
///
/// The parse is re-derived each frame — it is cheap and linear, and
/// `Block<'a>` borrows the state — while the layout jobs are what cost real
/// time (galley shaping), and they are what the cache keeps. Caching the parse
/// would need an owned block model, i.e. a second representation of the same
/// text.
pub fn show_text(ui: &mut Ui, key: ItemKey, text: &str, colors: &Colors) {
    let blocks = parse(text);
    let width = ui.available_width().round().max(0.0) as u32;
    let lookup = Key {
        item: key,
        text_len: text.len(),
        text_hash: text_hash(text),
        width,
        scale: (theme::type_scale(ui.ctx()).base() * 10.0).round() as u32,
        dark: theme::is_dark(colors),
    };

    let cached = ui.ctx().data_mut(|data| {
        let cache = data.get_temp_mut_or_default::<Cache>(cache_id());
        match cache.get(&lookup) {
            Some(jobs) => {
                let jobs = jobs.to_vec();
                #[cfg(test)]
                {
                    cache.hits += 1;
                }
                Some(jobs)
            }
            None => {
                #[cfg(test)]
                {
                    cache.misses += 1;
                }
                None
            }
        }
    });

    if let Some(mut jobs) = cached {
        show_cached(ui, &blocks, colors, &mut jobs);
        return;
    }

    let mut jobs = Vec::new();
    show_cached(ui, &blocks, colors, &mut jobs);
    ui.ctx().data_mut(|data| {
        data.get_temp_mut_or_default::<Cache>(cache_id())
            .put(lookup, jobs);
    });
}

/// The only painter: one `Label`/`LayoutJob` per block.
///
/// `jobs` is grown to `blocks.len()`; entries at or past the length it came in
/// with are built from the block (a fresh text). A caller wanting no cache
/// passes `&mut Vec::new()`.
pub fn show_cached(ui: &mut Ui, blocks: &[Block<'_>], colors: &Colors, jobs: &mut Vec<LayoutJob>) {
    let known = jobs.len();
    if known < blocks.len() {
        jobs.resize_with(blocks.len(), LayoutJob::default);
    }

    for (index, block) in blocks.iter().enumerate() {
        if index >= known
            && let Some(job) = jobs.get_mut(index)
        {
            *job = build_job(ui, block, colors);
        }
        let Some(job) = jobs.get(index).cloned() else {
            continue;
        };
        paint_block(ui, block, colors, job);
    }
}

/// Paints one block from its shaped job.
fn paint_block(ui: &mut Ui, block: &Block<'_>, colors: &Colors, job: LayoutJob) {
    let scale = theme::type_scale(ui.ctx());
    match block {
        Block::Paragraph(_) | Block::Heading { .. } => {
            ui.add(Label::new(job).selectable(true).wrap());
        }
        Block::ListItem { depth, marker, .. } => {
            ui.horizontal_top(|ui| {
                if *depth > 0 {
                    ui.add_space(*depth as f32 * space::P16);
                }
                let marker_text = match marker {
                    ListMarker::Bullet => "•".to_owned(),
                    ListMarker::Ordered(number) => format!("{number}."),
                };
                ui.add(
                    Label::new(
                        scale
                            .text(Weight::Regular, Role::Meta)
                            .rich(marker_text)
                            .color(colors.text_muted),
                    )
                    .selectable(false),
                );
                ui.add(Label::new(job).selectable(true).wrap());
            });
        }
        Block::Quote(_) => {
            let response = egui::Frame::new()
                .fill(colors.bg_raised)
                .inner_margin(theme::margin(space::P8))
                .show(ui, |ui| {
                    ui.add(Label::new(job).selectable(true).wrap());
                });
            primitives::inset_bar(ui, response.response.rect, colors.border, 2.0);
        }
        Block::Code { .. } | Block::Pre(_) => {
            egui::Frame::new()
                .fill(colors.bg_raised)
                .stroke(Stroke::new(1.0, colors.border))
                .corner_radius(theme::radius::CHIP)
                .inner_margin(theme::margin(space::P8))
                .show(ui, |ui| {
                    ui.add(Label::new(job).selectable(true));
                });
        }
    }
}

/// Builds a block's one job.
fn build_job(ui: &Ui, block: &Block<'_>, colors: &Colors) -> LayoutJob {
    match block {
        Block::Paragraph(spans) => {
            inline_job(ui, spans, colors, Weight::Regular, Role::Body, colors.text)
        }
        Block::Heading { level, spans } => {
            let role = match level {
                1 => Role::PageTitle,
                2 => Role::DialogTitle,
                _ => Role::Body,
            };
            inline_job(ui, spans, colors, Weight::Bold, role, colors.text)
        }
        Block::ListItem { spans, .. } => {
            inline_job(ui, spans, colors, Weight::Regular, Role::Body, colors.text)
        }
        Block::Quote(spans) => inline_job(
            ui,
            spans,
            colors,
            Weight::Regular,
            Role::Body,
            colors.text_muted,
        ),
        Block::Code { lang, lines } => {
            let (font, line_height) = mono_style(ui);
            fence_job(&lines.join("\n"), lang, colors, &font, line_height)
        }
        Block::Pre(lines) => {
            // The same caps the fence path applies: every table row lands here,
            // so an unbounded join would let one hostile message lay out
            // thousands of lines in a single job (T-03-06).
            let (font, line_height) = mono_style(ui);
            let mut shown = String::new();
            for line in lines.iter().take(MAX_FENCE_LINES) {
                if !shown.is_empty() {
                    shown.push('\n');
                }
                shown.push_str(&truncate_chars(line, MAX_FENCE_CHARS));
            }
            let mut job = LayoutJob::default();
            job.append(
                &shown,
                0.0,
                plain_format(font, colors.text_muted, line_height),
            );
            job
        }
    }
}

/// One job from a block's inline spans.
///
/// Adjacent sections with identical formats are merged by `LayoutJob::append`,
/// so a paragraph does not grow one section per character.
fn inline_job(
    ui: &Ui,
    spans: &[Span<'_>],
    colors: &Colors,
    weight: Weight,
    role: Role,
    base_color: Color32,
) -> LayoutJob {
    let scale = theme::type_scale(ui.ctx());
    let base = scale.text(weight, role);
    let mut job = LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    append_spans(
        &mut job,
        spans,
        colors,
        scale,
        role,
        SectionStyle {
            font_id: base.font_id(),
            color: base_color,
            background: Color32::TRANSPARENT,
            underline: Stroke::NONE,
            line_height: base.line_height(),
        },
    );
    job
}

/// The run format a span is appended at.
#[derive(Clone)]
struct SectionStyle {
    font_id: FontId,
    color: Color32,
    background: Color32,
    underline: Stroke,
    line_height: f32,
}

impl SectionStyle {
    fn format(&self) -> TextFormat {
        TextFormat {
            font_id: self.font_id.clone(),
            line_height: Some(self.line_height),
            color: self.color,
            background: self.background,
            underline: self.underline,
            ..TextFormat::default()
        }
    }
}

/// Appends spans, switching the run format for each span kind.
///
/// Strong and emphasis resolve their face from the scale (the bundled bold and
/// italic families), never from `TextFormat::italics`, which is a tessellator
/// shear (D-09).
fn append_spans(
    job: &mut LayoutJob,
    spans: &[Span<'_>],
    colors: &Colors,
    scale: theme::TypeScale,
    role: Role,
    style: SectionStyle,
) {
    for span in spans {
        match span {
            Span::Text(text) => job.append(text, 0.0, style.format()),
            Span::Code(text) => {
                let code = scale.text(Weight::Regular, Role::Code);
                job.append(
                    text,
                    0.0,
                    SectionStyle {
                        font_id: code.font_id(),
                        color: colors.text,
                        background: colors.bg_raised,
                        underline: Stroke::NONE,
                        line_height: style.line_height,
                    }
                    .format(),
                );
            }
            Span::Strong(inner) => append_spans(
                job,
                inner,
                colors,
                scale,
                role,
                SectionStyle {
                    font_id: scale.text(Weight::Bold, role).font_id(),
                    ..style.clone()
                },
            ),
            Span::Emphasis(inner) => append_spans(
                job,
                inner,
                colors,
                scale,
                role,
                SectionStyle {
                    font_id: scale.italic(role).font_id(),
                    ..style.clone()
                },
            ),
            Span::Link { text, .. } => append_spans(
                job,
                text,
                colors,
                scale,
                role,
                SectionStyle {
                    color: colors.info,
                    underline: Stroke::new(1.0, colors.info),
                    ..style.clone()
                },
            ),
        }
    }
}

/// The monospace face and line height the active scale chose.
fn mono_style(ui: &Ui) -> (FontId, f32) {
    let text = theme::type_scale(ui.ctx()).text(Weight::Regular, Role::Code);
    (text.font_id(), text.line_height())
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

    use std::collections::HashSet;

    use egui::vec2;
    use smutje_protocol::PartId;
    use uuid::Uuid;

    use crate::theme::ThemeChoice;
    use crate::ui::test_harness::Harness;

    fn key(n: u128) -> ItemKey {
        ItemKey::Part(PartId::from_uuid(Uuid::from_u128(n)))
    }

    /// The automated half of "fenced code with syntax colour": `Capture` sees
    /// only galley text, so the colours are read from the job's sections.
    #[test]
    fn a_fence_paints_at_least_two_colours() {
        let colors = theme::dark();
        let font = FontId::monospace(12.0);
        let job = fence_job("let x = 1; // note", "rust", &colors, &font, 20.0);
        let colours: HashSet<Color32> = job
            .sections
            .iter()
            .map(|section| section.format.color)
            .collect();
        assert!(
            colours.len() >= 2,
            "a Rust line with a comment must paint at least two colours, got {colours:?}"
        );
    }

    /// `LayoutJob::append` merges adjacent identical formats; this pins the
    /// key's four parts: text length, width and theme each miss, the same key
    /// hits.
    #[test]
    fn the_cache_misses_after_the_text_grows_the_width_changes_or_the_theme_flips() {
        let mut cache = Cache::default();
        let at = |text_len, width, dark| Key {
            item: key(1),
            text_len,
            text_hash: 0,
            width,
            scale: 130,
            dark,
        };
        cache.put(at(10, 900, true), vec![LayoutJob::default()]);
        assert!(
            cache.get(&at(11, 900, true)).is_none(),
            "text length is not in the key"
        );
        assert!(
            cache.get(&at(10, 901, true)).is_none(),
            "width is not in the key"
        );
        assert!(
            cache.get(&at(10, 900, false)).is_none(),
            "theme is not in the key"
        );
        assert!(
            cache.get(&at(10, 900, true)).is_some(),
            "the same key must hit"
        );
    }

    /// The two key dimensions the code review found missing: a message
    /// *replaced* at equal byte length, and the body-size preference changing
    /// every embedded `FontId` without touching text, width or theme. Both
    /// served a stale job before `text_hash` and `scale` joined the key.
    #[test]
    fn a_same_length_replacement_or_a_scale_change_misses_the_cache() {
        let mut cache = Cache::default();
        let at = |text_hash: u64, scale: u32| Key {
            item: key(1),
            text_len: 10,
            text_hash,
            width: 900,
            scale,
            dark: true,
        };
        cache.put(at(0xaaaa, 130), vec![LayoutJob::default()]);

        assert!(
            cache.get(&at(0xbbbb, 130)).is_none(),
            "a same-length replacement served the old job"
        );
        assert!(
            cache.get(&at(0xaaaa, 150)).is_none(),
            "a body-size change served the old job"
        );
        assert!(
            cache.get(&at(0xaaaa, 130)).is_some(),
            "the same key must still hit"
        );

        assert_ne!(
            text_hash("abcdefghij"),
            text_hash("abcdefghik"),
            "the hash must distinguish equal-length strings that differ by one byte"
        );
    }

    #[test]
    fn the_cache_is_bounded() {
        let mut cache = Cache::default();
        for text_len in 0..MAX_CACHE_ENTRIES + 1 {
            cache.put(
                Key {
                    item: key(1),
                    text_len,
                    text_hash: 0,
                    width: 0,
                    scale: 130,
                    dark: true,
                },
                Vec::new(),
            );
        }
        assert!(
            cache.entries.len() <= MAX_CACHE_ENTRIES,
            "the cache grew to {} entries",
            cache.entries.len()
        );
    }

    /// The assertion a raw dump would fail (Pitfall 3): the markup must be
    /// gone, not merely painted.
    #[test]
    fn a_rendered_paragraph_drops_its_markup() {
        let capture = Harness::render_with(vec2(800.0, 600.0), ThemeChoice::Dark, |ui| {
            let colors = theme::colors(ui.ctx());
            show_text(ui, key(1), "**bold** and `code`", &colors);
        });
        assert!(
            capture
                .texts
                .iter()
                .any(|text| text.contains("bold and code")),
            "the rendered text is missing: {:?}",
            capture.texts
        );
        assert!(
            !capture.texts.iter().any(|text| text.contains("**")),
            "the markup was dumped instead of rendered: {:?}",
            capture.texts
        );
    }

    /// The fallback half: an unsupported block keeps its source, pipes included.
    #[test]
    fn an_unsupported_block_keeps_its_pipes() {
        let capture = Harness::render_with(vec2(800.0, 600.0), ThemeChoice::Dark, |ui| {
            let colors = theme::colors(ui.ctx());
            show_text(ui, key(1), "| a | b |\n", &colors);
        });
        assert!(
            capture.texts.iter().any(|text| text.contains("| a | b |")),
            "the fallback lost its pipes: {:?}",
            capture.texts
        );
    }

    /// The check that fails if the cache is bypassed: every rendering
    /// assertion above still passes when `show_text` never consults the cache.
    #[test]
    fn show_text_reads_the_cache_on_the_second_call() {
        let mut stats = None;
        Harness::render_with(vec2(800.0, 600.0), ThemeChoice::Dark, |ui| {
            let colors = theme::colors(ui.ctx());
            show_text(ui, key(1), "same text", &colors);
            show_text(ui, key(1), "same text", &colors);
            stats = cache_stats(ui.ctx());
        });
        let (hits, misses) = stats.expect("the cache lives in egui memory");
        assert_eq!(misses, 1, "one miss expected, {misses} seen (hits {hits})");
        assert!(hits >= 1, "the cache was never read (hits {hits})");
    }

    /// `render_with` is `settle` — three passes — so a correct cache reports
    /// hits on passes 2 and 3; the property here is that the longer text
    /// cannot reuse the shorter job, i.e. two misses.
    #[test]
    fn a_grown_text_misses_the_cache() {
        let mut stats = None;
        Harness::render_with(vec2(800.0, 600.0), ThemeChoice::Dark, |ui| {
            let colors = theme::colors(ui.ctx());
            show_text(ui, key(1), "same", &colors);
            show_text(ui, key(1), "same!", &colors);
            stats = cache_stats(ui.ctx());
        });
        let (hits, misses) = stats.expect("the cache lives in egui memory");
        assert_eq!(
            misses, 2,
            "a longer text must miss the shorter job, {misses} misses (hits {hits})"
        );
    }

    /// Without `dark` in the key this reports one miss, and in the running
    /// client it would paint dark syntax colours after a switch to light.
    #[test]
    fn a_theme_change_misses_the_cache() {
        let mut stats = None;
        Harness::render_with(vec2(800.0, 600.0), ThemeChoice::Dark, |ui| {
            show_text(ui, key(1), "same", &theme::dark());
            theme::apply(
                ui.ctx(),
                ThemeChoice::Light,
                15.0,
                theme::AccentSwatch::default(),
            );
            show_text(ui, key(1), "same", &theme::light());
            stats = cache_stats(ui.ctx());
        });
        let (hits, misses) = stats.expect("the cache lives in egui memory");
        assert_eq!(
            misses, 2,
            "a theme flip must miss, {misses} misses (hits {hits})"
        );
    }
}
