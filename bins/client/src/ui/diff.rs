// SPDX-License-Identifier: AGPL-3.0-or-later
//! The one unified-diff row model (D-32).
//!
//! `docs/ui-design.md` §3 gives the tool card its diff body and §4.8 gives the
//! phone diff review the same numbered rows, so this module owns both halves:
//! [`parse`] turns a patch into [`DiffRow`]s and [`show`] paints them. The tool
//! card, the session diff tab, the editor hunk view (plan 05) and the gallery
//! consume it; nothing else parses a patch.
//!
//! The row model is closed at five kinds. `\ No newline at end of file` and the
//! compact placeholder are unnumbered [`DiffKind::Context`] rows, not a sixth
//! kind, because neither is a diff line: the text itself says what they are.

use std::ops::Range;

use egui::{Color32, FontId, Label, Stroke, TextFormat, TextStyle, Ui, text::LayoutJob};

use crate::theme::{self, Colors, space};

/// How many rows a patch is allowed to paint.
///
/// The cap bounds both work and memory on a patch a server or agent produced;
/// [`show_patch`] paints the number of input lines the parser did not reach.
pub const MAX_DIFF_LINES: usize = 3_000;

/// One row of a unified diff, ready to paint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffRow {
    /// What this row is.
    pub kind: DiffKind,
    /// The old-file line number, when the row has one.
    pub old_no: Option<u32>,
    /// The new-file line number, when the row has one.
    pub new_no: Option<u32>,
    /// The row's body, with its one-character prefix removed.
    pub text: String,
}

/// The five kinds a diff row can be (D-32 closes the list).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind {
    /// An unchanged line, or an unnumbered marker such as the no-newline note.
    Context,
    /// A line added by the new file.
    Add,
    /// A line removed from the old file.
    Del,
    /// A `@@ -a,b +c,d @@` hunk header.
    Hunk,
    /// A file header or other patch metadata outside any hunk.
    File,
}

/// Parses a unified patch into its numbered rows.
///
/// The exported signature D-32 fixes. The parser stops after
/// [`MAX_DIFF_LINES`] rows; [`parse_with_remainder`] reports what it left.
#[must_use]
pub fn parse(patch: &str) -> Vec<DiffRow> {
    parse_with_remainder(patch).0
}

/// Parses a patch and reports how many input lines were left unread.
///
/// The second element is a `usize` only while the parser stops at
/// [`MAX_DIFF_LINES`], and `None` when it reached the end or returned early on
/// a binary header. It counts **input lines the parser actually stopped
/// before**, so compaction of the returned rows can never change it — which is
/// what stops [`show_patch`] painting a spurious "more lines" note on the
/// default compacted path.
#[must_use]
pub fn parse_with_remainder(patch: &str) -> (Vec<DiffRow>, Option<usize>) {
    let mut rows: Vec<DiffRow> = Vec::new();
    let mut old_no = 0_u32;
    let mut new_no = 0_u32;
    let mut old_left = 0_u32;
    let mut new_left = 0_u32;
    let mut in_hunk = false;
    let mut lines = patch.lines();

    while let Some(raw) = lines.next() {
        // One input line always produces at most one row, so the cap is hit
        // before the next line is consumed and the remainder is exact.
        if rows.len() >= MAX_DIFF_LINES {
            return (rows, Some(1 + lines.count()));
        }

        // `\ No newline at end of file` annotates the previous row and never
        // carries a line number, whether or not the hunk's counts are spent.
        if raw.starts_with('\\') {
            rows.push(un_numbered(raw));
            continue;
        }

        // `diff ` and a git binary-patch marker cannot be hunk body lines: a
        // body line always carries a ` `, `+` or `-` prefix. Resetting here
        // keeps a malformed hunk from swallowing the next file's header.
        if raw.starts_with("diff ") || raw.starts_with("GIT binary patch") {
            in_hunk = false;
            rows.push(file_row(raw));
            continue;
        }

        if raw.starts_with("@@") {
            match hunk_header(raw) {
                Some((old_start, old_count, new_start, new_count)) => {
                    old_no = old_start;
                    new_no = new_start;
                    old_left = old_count;
                    new_left = new_count;
                    // A zero-count hunk (e.g. `@@ -1,0 +1,0 @@`) claims no
                    // body lines, so it is over the moment it is read.
                    in_hunk = old_count > 0 || new_count > 0;
                }
                None => {
                    // A malformed header must not borrow the previous file's
                    // cursors; drop the hunk state and show the raw line.
                    in_hunk = false;
                    old_left = 0;
                    new_left = 0;
                }
            }
            rows.push(DiffRow {
                kind: DiffKind::Hunk,
                old_no: None,
                new_no: None,
                text: raw.to_owned(),
            });
            continue;
        }

        if raw.starts_with("Binary files ") || raw.starts_with("Binary file ") {
            // One row and stop: a binary patch has no hunks to claim.
            rows.push(file_row(raw));
            return (rows, None);
        }

        if in_hunk {
            // Inside a hunk the first character alone decides, which is what
            // keeps `-- foo` (a deletion of `- foo`) from reading as `--- `.
            let mut rest = raw.chars();
            match rest.next() {
                Some('+') => {
                    rows.push(DiffRow {
                        kind: DiffKind::Add,
                        old_no: None,
                        new_no: Some(new_no),
                        text: rest.as_str().to_owned(),
                    });
                    new_no = new_no.saturating_add(1);
                    new_left = new_left.saturating_sub(1);
                }
                Some('-') => {
                    rows.push(DiffRow {
                        kind: DiffKind::Del,
                        old_no: Some(old_no),
                        new_no: None,
                        text: rest.as_str().to_owned(),
                    });
                    old_no = old_no.saturating_add(1);
                    old_left = old_left.saturating_sub(1);
                }
                Some(' ') => {
                    rows.push(DiffRow {
                        kind: DiffKind::Context,
                        old_no: Some(old_no),
                        new_no: Some(new_no),
                        text: rest.as_str().to_owned(),
                    });
                    old_no = old_no.saturating_add(1);
                    new_no = new_no.saturating_add(1);
                    old_left = old_left.saturating_sub(1);
                    new_left = new_left.saturating_sub(1);
                }
                _ => {
                    // No diff prefix inside a hunk is malformed; show it
                    // unnumbered so it cannot advance a counter.
                    rows.push(un_numbered(raw));
                }
            }
            if old_left == 0 && new_left == 0 {
                in_hunk = false;
            }
            continue;
        }

        // Outside a hunk every remaining line is file metadata: `--- `/`+++ `,
        // an extended git header, `/dev/null`, or a stray line. Painting them
        // as unnumbered rows is what keeps them out of the numbered gutter.
        rows.push(file_row(raw));
    }

    (rows, None)
}

/// Collapses long runs of unchanged context for display.
///
/// A run of more than six numbered [`DiffKind::Context`] rows becomes its first
/// two, one unnumbered `N unchanged lines` row, then its last two. An
/// unnumbered context row is never part of a run, so the placeholder can never
/// feed itself.
#[must_use]
pub fn compact(rows: Vec<DiffRow>) -> Vec<DiffRow> {
    fn is_context(row: &DiffRow) -> bool {
        row.kind == DiffKind::Context && row.old_no.is_some() && row.new_no.is_some()
    }

    let mut out = Vec::with_capacity(rows.len());
    let mut index = 0;
    while index < rows.len() {
        if !is_context(&rows[index]) {
            out.push(rows[index].clone());
            index += 1;
            continue;
        }

        let start = index;
        while index < rows.len() && is_context(&rows[index]) {
            index += 1;
        }
        let run = &rows[start..index];
        if run.len() > 6 {
            out.extend(run.iter().take(2).cloned());
            out.push(DiffRow {
                kind: DiffKind::Context,
                old_no: None,
                new_no: None,
                text: format!("{} unchanged lines", run.len() - 4),
            });
            out.extend(run.iter().skip(run.len() - 2).cloned());
        } else {
            out.extend(run.iter().cloned());
        }
    }
    out
}

/// Counts added and removed rows.
///
/// The tool card's `+N`/`−M` header reads this over the same rows its body
/// paints, so the two cannot disagree.
#[must_use]
pub fn counts(rows: &[DiffRow]) -> (u32, u32) {
    let mut added = 0_u32;
    let mut removed = 0_u32;
    for row in rows {
        match row.kind {
            DiffKind::Add => added = added.saturating_add(1),
            DiffKind::Del => removed = removed.saturating_add(1),
            _ => {}
        }
    }
    (added, removed)
}

/// Row index ranges, one per hunk, each starting at its `Hunk` row.
///
/// Each range runs from a `Hunk` row (inclusive) to the next `Hunk` row or the
/// end of `rows`. Rows before the first `Hunk` (file headers) belong to no
/// range, so the ranges plus those leading rows account for every row exactly
/// once. The editor's hunk view (D-33) slices `rows` by these ranges, so its
/// per-hunk body and counts come from the same parse as the unified painter.
///
/// The editor's hunk view is the consumer; until it lands (Task 2 of this
/// plan) the bin target has no caller, so the dead-code allowance matches
/// `show`'s.
#[allow(dead_code)]
#[must_use]
pub fn hunk_ranges(rows: &[DiffRow]) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut start: Option<usize> = None;
    for (index, row) in rows.iter().enumerate() {
        if row.kind == DiffKind::Hunk
            && let Some(previous) = start.replace(index)
        {
            ranges.push(previous..index);
        }
    }
    if let Some(start) = start {
        ranges.push(start..rows.len());
    }
    ranges
}

/// Paints pre-parsed rows.
///
/// Callers that hand this rows supply no remainder, so no "more lines" note is
/// painted; the editor's hunk preview uses this path. Use [`show_patch`] when
/// the patch text is at hand and the truncation note matters.
///
/// D-32 fixes this signature, and the editor's hunk view (plan 05) is the
/// consumer that owns rows already; this plan's five call sites all take the
/// text path through [`show_patch`], so the row entry point has no caller yet.
#[allow(dead_code)]
pub fn show(ui: &mut Ui, rows: &[DiffRow], colors: &Colors) {
    show_parsed(ui, rows, None, colors);
}

/// Paints rows, with an optional count of input lines the parser left.
///
/// `remainder` is only painted when it is `Some(n)` with `n > 0`, so an
/// exhausted or early-returned parse shows nothing extra.
pub fn show_parsed(ui: &mut Ui, rows: &[DiffRow], remainder: Option<usize>, colors: &Colors) {
    let font = mono_font(ui);
    let mut job = LayoutJob::default();
    job.wrap.max_width = (ui.available_width() - space::P8 * 2.0).max(120.0);

    for row in rows {
        let (color, background, italics) = row_style(row, colors);
        let old = row
            .old_no
            .map(|value| value.to_string())
            .unwrap_or_default();
        let new = row
            .new_no
            .map(|value| value.to_string())
            .unwrap_or_default();
        let prefix = format!("{old:>4} {new:>4} {} ", prefix(row.kind));
        job.append(
            &prefix,
            0.0,
            format_text(font.clone(), colors.text_muted, background, false),
        );
        job.append(
            &format!("{}\n", row.text),
            0.0,
            format_text(font.clone(), color, background, italics),
        );
    }

    if let Some(remaining) = remainder.filter(|count| *count > 0) {
        job.append(
            &format!("... {remaining} more diff lines\n"),
            0.0,
            format_text(font, colors.text_muted, Color32::TRANSPARENT, true),
        );
    }

    egui::Frame::new()
        .fill(colors.bg_raised)
        .stroke(Stroke::new(1.0, colors.border))
        .corner_radius(3)
        .inner_margin(theme::margin(space::P8))
        .show(ui, |ui| {
            ui.add(Label::new(job).selectable(true));
        });
}

/// Parses `patch` once and paints it, optionally compacted.
///
/// `compact_rows` collapses the rows only — the remainder comes from the
/// parser, so the truncation note is unaffected by compaction.
pub fn show_patch(ui: &mut Ui, patch: &str, compact_rows: bool, colors: &Colors) {
    let (rows, remainder) = parse_with_remainder(patch);
    let rows = if compact_rows { compact(rows) } else { rows };
    show_parsed(ui, &rows, remainder, colors);
}

/// Parses the `@@ -a,b +c,d @@` header into its four numbers.
///
/// A missing `,count` defaults to `1` (GNU's one-line hunk) and `,0` is legal
/// (an empty hunk). Any non-numeric section fails the whole header.
#[must_use]
fn hunk_header(line: &str) -> Option<(u32, u32, u32, u32)> {
    let rest = line.strip_prefix("@@")?;
    let mut parts = rest.split_whitespace();
    let old = parts.next()?.strip_prefix('-')?;
    let new = parts.next()?.strip_prefix('+')?;
    let (old_start, old_count) = parse_range(old)?;
    let (new_start, new_count) = parse_range(new)?;
    Some((old_start, old_count, new_start, new_count))
}

/// Parses `start[,count]` into `(start, count)`, defaulting the count to `1`.
#[must_use]
fn parse_range(range: &str) -> Option<(u32, u32)> {
    let (start, count) = match range.split_once(',') {
        Some((start, count)) => (start, count),
        None => (range, "1"),
    };
    Some((start.parse().ok()?, count.parse().ok()?))
}

/// A file-metadata row with no line numbers.
fn file_row(raw: &str) -> DiffRow {
    DiffRow {
        kind: DiffKind::File,
        old_no: None,
        new_no: None,
        text: raw.to_owned(),
    }
}

/// An unnumbered context row: a marker or a malformed body line.
fn un_numbered(raw: &str) -> DiffRow {
    DiffRow {
        kind: DiffKind::Context,
        old_no: None,
        new_no: None,
        text: raw.to_owned(),
    }
}

/// The sign shown before a row's body.
fn prefix(kind: DiffKind) -> char {
    match kind {
        DiffKind::Add => '+',
        DiffKind::Del => '-',
        DiffKind::Hunk => '@',
        DiffKind::File | DiffKind::Context => ' ',
    }
}

/// The ink, background and slant for a row.
///
/// A numbered context row takes the body ink; an unnumbered one is a note, so
/// it is muted and italic like the markers it used to be its own kind for.
fn row_style(row: &DiffRow, colors: &Colors) -> (Color32, Color32, bool) {
    match row.kind {
        DiffKind::Add => (colors.success_fg, colors.success_bg, false),
        DiffKind::Del => (colors.danger_fg, colors.danger_bg, false),
        DiffKind::Hunk => (colors.info, Color32::TRANSPARENT, false),
        DiffKind::File => (colors.text_muted, Color32::TRANSPARENT, false),
        DiffKind::Context => {
            if row.old_no.is_some() && row.new_no.is_some() {
                (colors.text, Color32::TRANSPARENT, false)
            } else {
                (colors.text_muted, Color32::TRANSPARENT, true)
            }
        }
    }
}

/// The monospace face the active scale chose.
fn mono_font(ui: &Ui) -> FontId {
    ui.style()
        .text_styles
        .get(&TextStyle::Monospace)
        .cloned()
        .unwrap_or_else(|| FontId::monospace(12.0))
}

/// A run format at the diff's fixed 1.35 line height.
fn format_text(font_id: FontId, color: Color32, background: Color32, italics: bool) -> TextFormat {
    let line_height = (font_id.size * 1.35).round();
    TextFormat {
        font_id,
        line_height: Some(line_height),
        color,
        background,
        italics,
        ..TextFormat::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hunk body line whose content begins with `-- ` renders as `--- `, and
    /// must still read as a deletion rather than a file header.
    #[test]
    fn a_hunk_body_line_that_looks_like_a_header_is_a_deletion() {
        let rows = parse("@@ -1,4 +1,4 @@\n a\n-- b\n- c\n d\n");
        let row = rows
            .iter()
            .find(|row| row.text == "- b")
            .expect("the `-- b` body line must be present");
        assert_eq!(
            row.kind,
            DiffKind::Del,
            "a body line beginning `-- ` is a deletion, not a file header: {rows:?}"
        );
    }

    /// Line numbers restart at each file's own hunk header; a second file with
    /// no `@@` must not continue the first file's counters.
    #[test]
    fn hunk_counters_reset_at_each_file() {
        let rows = parse(
            "diff --git a/one b/one\n--- a/one\n+++ b/one\n@@ -1,1 +1,1 @@\n-old\n+new\ndiff --git a/two b/two\n--- a/two\n+++ b/two\n+orphan\n",
        );
        let second = rows
            .iter()
            .position(|row| row.text.starts_with("diff --git a/two"))
            .expect("the second file header must be present");
        for row in &rows[second..] {
            assert!(
                row.old_no.is_none() && row.new_no.is_none(),
                "file two must not borrow file one's counters: {row:?}"
            );
        }
        assert!(
            rows.iter()
                .any(|row| row.old_no == Some(1) && row.new_no.is_none()),
            "file one's deletion must still be numbered: {rows:?}"
        );
    }

    /// The no-newline marker is an unnumbered context row and consumes no count.
    #[test]
    fn a_no_newline_marker_is_unnumbered() {
        let rows = parse("@@ -1 +1 @@\n-a\n\\ No newline at end of file\n+b\n");
        let marker = rows
            .iter()
            .find(|row| row.text == "\\ No newline at end of file")
            .expect("the marker row must be present");
        assert_eq!(marker.kind, DiffKind::Context);
        assert_eq!(marker.old_no, None, "the marker has no old line number");
        assert_eq!(marker.new_no, None, "the marker has no new line number");
        let added = rows
            .iter()
            .find(|row| row.kind == DiffKind::Add)
            .expect("the addition must be present");
        assert_eq!(
            added.new_no,
            Some(1),
            "the marker must not advance the new-file counter"
        );
    }

    /// `@@ -1 +1 @@` omits both counts, so both default to one.
    #[test]
    fn a_one_line_hunk_parses() {
        let rows = parse("@@ -1 +1 @@\n-a\n+b\n");
        let deleted = rows
            .iter()
            .find(|row| row.kind == DiffKind::Del)
            .expect("the deletion must be present");
        let added = rows
            .iter()
            .find(|row| row.kind == DiffKind::Add)
            .expect("the addition must be present");
        assert_eq!((deleted.old_no, deleted.new_no), (Some(1), None));
        assert_eq!((added.old_no, added.new_no), (None, Some(1)));
    }

    /// `@@ -1,0 +1,0 @@` is an empty hunk: the header is the only row.
    #[test]
    fn a_zero_count_hunk_parses() {
        let rows = parse("@@ -1,0 +1,0 @@\n");
        assert_eq!(rows.len(), 1, "a zero-count hunk has no body: {rows:?}");
        assert_eq!(rows[0].kind, DiffKind::Hunk);
    }

    /// `str::lines` strips `\r\n`, so a CRLF patch must paint no carriage return.
    #[test]
    fn a_crlf_patch_keeps_no_carriage_return() {
        let patch = ["@@ -1,2 +1,2 @@", " a", "-b", "+c"].join("\r\n");
        let rows = parse(&patch);
        assert!(
            rows.iter().all(|row| !row.text.ends_with('\r')),
            "a CRLF patch must not leave a carriage return in any row: {rows:?}"
        );
    }

    /// A binary patch claims no hunks: one row for the marker, and the trailing
    /// `@@` never becomes a `Hunk`.
    ///
    /// The `diff --git` header above the marker is its own `File` row, so the
    /// assertion is on what follows the header: exactly one more row, the
    /// binary marker, and no hunk.
    #[test]
    fn a_binary_patch_emits_one_file_row() {
        let rows = parse("diff --git a/x b/x\nBinary files a/x and b/x differ\n@@ -1 +1 @@\n+a\n");
        assert!(
            rows.iter().all(|row| row.kind != DiffKind::Hunk),
            "a binary patch must not claim a hunk: {rows:?}"
        );
        let after_header = &rows[1..];
        assert_eq!(
            after_header.len(),
            1,
            "the binary marker is the only row after the git header: {rows:?}"
        );
        assert_eq!(after_header[0].kind, DiffKind::File);
        assert_eq!(after_header[0].text, "Binary files a/x and b/x differ");
    }

    /// Extended git headers are file metadata, never grey numbered context.
    #[test]
    fn extended_git_headers_are_file_rows() {
        let rows = parse(
            "rename from old.rs\nold mode 100644\nsimilarity index 90%\nnew file mode 100644\ndeleted file mode 100644\ncopy to new.rs\nnew mode 100755\nindex abc..def 100644\n",
        );
        assert_eq!(rows.len(), 8, "one row per metadata line: {rows:?}");
        for row in &rows {
            assert_eq!(
                row.kind,
                DiffKind::File,
                "an extended header is a file row, not context: {row:?}"
            );
        }
    }

    /// The counts read the same rows the body paints.
    #[test]
    fn counts_match_the_rows() {
        let rows = parse(
            "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,2 +1,3 @@\n keep\n-gone\n+new\n+also\n",
        );
        assert_eq!(counts(&rows), (2, 1));
    }

    /// The per-hunk ranges are a partition of the rows after the file headers.
    #[test]
    fn hunk_ranges_cover_every_row_once() {
        let rows = parse(
            "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,3 +1,3 @@\n a\n-b\n+B\n c\n@@ -10,3 +10,3 @@\n j\n-k\n+K\n l\n",
        );
        let ranges = hunk_ranges(&rows);
        assert_eq!(ranges.len(), 2, "one range per Hunk row: {rows:?}");
        for (index, range) in ranges.iter().enumerate() {
            assert_eq!(
                rows[range.start].kind,
                DiffKind::Hunk,
                "range {index} must start on a Hunk row: {rows:?}"
            );
            assert!(range.start < range.end, "range {index} must not be empty");
            if let Some(next) = ranges.get(index + 1) {
                assert!(
                    range.end <= next.start,
                    "ranges must not overlap: {ranges:?}"
                );
            }
        }
        let leading = ranges.first().map_or(0, |range| range.start);
        assert_eq!(
            rows[..leading]
                .iter()
                .filter(|row| row.kind == DiffKind::Hunk)
                .count(),
            0,
            "rows before the first range are file headers, not hunks: {rows:?}"
        );
        let covered: usize = leading
            + ranges
                .iter()
                .map(|range| range.end - range.start)
                .sum::<usize>();
        assert_eq!(
            covered,
            rows.len(),
            "the leading header rows plus the ranges must account for every row: {rows:?}"
        );
    }

    /// Compaction collapses long context runs but never eats a marker row.
    #[test]
    fn compaction_never_eats_a_marker_row() {
        let mut patch = String::from("@@ -1,16 +1,16 @@\n");
        for _ in 0..8 {
            patch.push_str(" context\n");
        }
        patch.push_str("\\ No newline at end of file\n");
        for _ in 0..8 {
            patch.push_str(" context\n");
        }
        let compacted = compact(parse(&patch));
        assert!(
            compacted
                .iter()
                .any(|row| row.text == "\\ No newline at end of file"),
            "the marker row must survive compaction: {compacted:?}"
        );
        assert!(
            compacted
                .iter()
                .filter(|row| row.text.ends_with("unchanged lines"))
                .count()
                == 2,
            "both long runs must collapse around the marker: {compacted:?}"
        );
    }

    /// The remainder counts input lines the parser dropped, and compaction
    /// cannot inflate it.
    #[test]
    fn the_remainder_is_what_the_parser_dropped() {
        let mut big = format!("@@ -1,{} +1,{} @@\n", MAX_DIFF_LINES, MAX_DIFF_LINES);
        for _ in 0..MAX_DIFF_LINES + 6 {
            big.push_str(" context\n");
        }
        let (rows, remainder) = parse_with_remainder(&big);
        assert_eq!(
            remainder,
            Some(7),
            "a patch of MAX_DIFF_LINES + 7 input lines leaves 7 unread"
        );
        let compacted = compact(rows);
        assert!(
            compacted.len() < MAX_DIFF_LINES,
            "compaction must shrink the rows: {}",
            compacted.len()
        );
        assert_eq!(
            remainder,
            Some(7),
            "the remainder comes from the parser, not the displayed rows"
        );

        let mut exact = format!("@@ -1,{} +1,{} @@\n", MAX_DIFF_LINES, MAX_DIFF_LINES);
        for _ in 0..MAX_DIFF_LINES - 1 {
            exact.push_str(" context\n");
        }
        assert_eq!(
            parse_with_remainder(&exact).1,
            None,
            "a patch of exactly MAX_DIFF_LINES input lines drops nothing"
        );

        assert_eq!(
            parse_with_remainder("diff --git a/x b/x\nBinary files a/x and b/x differ\n").1,
            None,
            "a binary early return drops nothing"
        );
    }
}
