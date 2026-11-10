// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shared widget helpers, diff rendering, and a small syntax highlighter.
//!
//! `egui_extras`' syntect highlighter needs a native regex engine and is not a
//! safe choice for the wasm build, so this module ships a deterministic
//! keyword/string/number highlighter instead. It is intentionally simple: the
//! goal is code that is easy to scan, not semantic highlighting.

use egui::text::LayoutJob;
use egui::{Color32, FontId, Frame, Label, RichText, Stroke, TextFormat, TextStyle, Ui, vec2};
use smutje_protocol::{MessageRole, Platform, SessionStatus};

use crate::theme::{self, Colors, space};

/// Maximum lines rendered for a source file.
const MAX_CODE_LINES: usize = 4_000;
/// Maximum lines rendered for a diff.
const MAX_DIFF_LINES: usize = 3_000;

/// Uppercase section label.
pub fn section(ui: &mut Ui, text: &str, colors: &Colors) {
    ui.label(
        RichText::new(text.to_uppercase())
            .small()
            .strong()
            .color(colors.muted),
    );
    // Small breathing room between a section header and the field beneath it.
    ui.add_space(space::XXS);
}

/// Muted explanatory text.
pub fn hint(ui: &mut Ui, text: &str, colors: &Colors) {
    ui.label(RichText::new(text).small().color(colors.muted));
}

/// The circular Smutje emblem, embedded at compile time.
///
/// The source is square, so an exact square size never stretches it. Linear
/// filtering keeps the downscaled emblem smooth on both desktop and the web.
pub fn emblem(ui: &mut Ui, size: f32) {
    ui.add(
        egui::Image::new(egui::include_image!(
            "../../../assets/branding/smutje-emblem.png"
        ))
        .fit_to_exact_size(vec2(size, size))
        .texture_options(egui::TextureOptions::LINEAR),
    );
}

/// Navy/cream/rust swatches used as a subtle brand strip.
pub fn brand_strip(ui: &mut Ui, colors: &Colors) {
    ui.horizontal(|ui| {
        for swatch in [
            crate::theme::BRAND_NAVY,
            crate::theme::BRAND_CREAM,
            crate::theme::BRAND_RUST,
        ] {
            let (rect, _) = ui.allocate_exact_size(vec2(20.0, 6.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 2.0, swatch);
            ui.painter().rect_stroke(
                rect,
                2.0,
                Stroke::new(1.0, colors.border),
                egui::StrokeKind::Inside,
            );
        }
    });
}

/// A small framed label.
pub fn chip(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(3)
        .inner_margin(theme::margin_xy(space::XS, space::XXS))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().strong().color(fg));
        });
}

/// A status dot with a label.
pub fn dot(ui: &mut Ui, color: Color32, label: &str, colors: &Colors) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("●").small().color(color));
        ui.label(RichText::new(label).small().color(colors.text));
    });
}

/// Coloured status chip for a session.
pub fn status_chip(ui: &mut Ui, status: SessionStatus, colors: &Colors) {
    let (label, color) = session_status_style(status, colors);
    chip(ui, label, color, colors.surface_alt);
}

/// Label and colour for a session status.
#[must_use]
pub fn session_status_style(status: SessionStatus, colors: &Colors) -> (&'static str, Color32) {
    match status {
        SessionStatus::Active => ("WORKING", colors.accent),
        SessionStatus::Idle => ("IDLE", colors.muted),
        SessionStatus::WaitingForPermission => ("PERMISSION", colors.warn),
        SessionStatus::Migrating => ("MIGRATING", colors.info),
        SessionStatus::Archived => ("ARCHIVED", colors.muted),
    }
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

/// Primary action button.
pub fn primary_button(text: impl Into<String>, colors: &Colors) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.into()).color(colors.bg).strong())
        .fill(colors.accent)
        .stroke(Stroke::NONE)
        .corner_radius(3)
}

/// Secondary action button.
pub fn secondary_button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.into())).corner_radius(3)
}

/// Destructive action button.
pub fn danger_button(text: impl Into<String>, colors: &Colors) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.into()).color(colors.danger))
        .fill(colors.surface_alt)
        .stroke(Stroke::new(1.0, colors.danger))
        .corner_radius(3)
}

/// A full-width row that highlights on hover and selection.
pub fn clickable_row<R>(
    ui: &mut Ui,
    height: f32,
    selected: bool,
    colors: &Colors,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> (egui::Response, R) {
    let width = ui.available_width().max(1.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), egui::Sense::click());
    let fill = if selected {
        colors.accent_weak
    } else if response.hovered() {
        colors.surface_alt
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 3.0, fill);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(space::SM, space::XXS)))
            .layout(egui::Layout::top_down(egui::Align::LEFT)),
    );
    let inner = add_contents(&mut child);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    (response, inner)
}

/// Prominent error banner.
pub fn error_banner(ui: &mut Ui, colors: &Colors, text: &str) {
    egui::Frame::new()
        .fill(colors.surface_alt)
        .stroke(Stroke::new(1.0, colors.danger))
        .corner_radius(3)
        .inner_margin(theme::margin(space::SM))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("!").strong().color(colors.danger));
                ui.label(RichText::new(text).small().color(colors.text));
            });
        });
}

/// Informational banner.
pub fn notice_banner(ui: &mut Ui, colors: &Colors, text: &str) {
    egui::Frame::new()
        .fill(colors.surface_alt)
        .stroke(Stroke::new(1.0, colors.info))
        .corner_radius(3)
        .inner_margin(theme::margin(space::SM))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().color(colors.text));
        });
}

/// Keyboard hint such as `⌘K`.
pub fn keycap(ui: &mut Ui, text: &str, colors: &Colors) {
    egui::Frame::new()
        .fill(colors.surface_alt)
        .stroke(Stroke::new(1.0, colors.border))
        .corner_radius(3)
        .inner_margin(theme::margin_xy(space::XS, space::XXS))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().color(colors.muted));
        });
}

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

/// A parsed unified-diff line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    /// Old line number.
    pub old: Option<u32>,
    /// New line number.
    pub new: Option<u32>,
    /// Prefix character (`+`, `-`, ` `, `@`).
    pub sign: char,
    /// Line body without the prefix.
    pub text: String,
    /// Semantic kind.
    pub kind: DiffKind,
}

/// Kind of a diff line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind {
    /// `diff --git`, `---`, `+++`, or metadata.
    File,
    /// `@@ ... @@` hunk header.
    Hunk,
    /// Added line.
    Add,
    /// Removed line.
    Del,
    /// Unchanged context.
    Context,
    /// Annotation such as "No newline at end of file".
    Note,
}

/// Parses a unified diff into numbered lines.
#[must_use]
pub fn parse_unified(patch: &str) -> Vec<DiffLine> {
    let mut lines = Vec::new();
    let mut old = 0_u32;
    let mut new = 0_u32;

    for raw in patch.lines() {
        if raw.starts_with("@@") {
            if let Some((start_old, start_new)) = parse_hunk_header(raw) {
                old = start_old.saturating_sub(1);
                new = start_new.saturating_sub(1);
            }
            lines.push(DiffLine {
                old: None,
                new: None,
                sign: '@',
                text: raw.to_owned(),
                kind: DiffKind::Hunk,
            });
        } else if raw.starts_with("diff ")
            || raw.starts_with("index ")
            || raw.starts_with("new file mode")
            || raw.starts_with("deleted file mode")
            || raw.starts_with("--- ")
            || raw.starts_with("+++ ")
        {
            lines.push(DiffLine {
                old: None,
                new: None,
                sign: ' ',
                text: raw.to_owned(),
                kind: DiffKind::File,
            });
        } else if let Some(text) = raw.strip_prefix('+') {
            new = new.saturating_add(1);
            lines.push(DiffLine {
                old: None,
                new: Some(new),
                sign: '+',
                text: text.to_owned(),
                kind: DiffKind::Add,
            });
        } else if let Some(text) = raw.strip_prefix('-') {
            old = old.saturating_add(1);
            lines.push(DiffLine {
                old: Some(old),
                new: None,
                sign: '-',
                text: text.to_owned(),
                kind: DiffKind::Del,
            });
        } else if let Some(text) = raw.strip_prefix(' ') {
            old = old.saturating_add(1);
            new = new.saturating_add(1);
            lines.push(DiffLine {
                old: Some(old),
                new: Some(new),
                sign: ' ',
                text: text.to_owned(),
                kind: DiffKind::Context,
            });
        } else if raw.starts_with('\\') {
            lines.push(DiffLine {
                old: None,
                new: None,
                sign: '\\',
                text: raw.to_owned(),
                kind: DiffKind::Note,
            });
        } else {
            lines.push(DiffLine {
                old: None,
                new: None,
                sign: ' ',
                text: raw.to_owned(),
                kind: DiffKind::Context,
            });
        }
    }

    lines
}

fn parse_hunk_header(line: &str) -> Option<(u32, u32)> {
    let mut parts = line.split_whitespace();
    let _marker = parts.next()?;
    let old = parts.next()?.strip_prefix('-')?;
    let new = parts.next()?.strip_prefix('+')?;
    Some((range_start(old), range_start(new)))
}

fn range_start(range: &str) -> u32 {
    range
        .split(',')
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

/// Collapses long runs of unchanged context when compact diffs are enabled.
#[must_use]
pub fn compact_context(lines: Vec<DiffLine>) -> Vec<DiffLine> {
    let mut out = Vec::with_capacity(lines.len());
    let mut index = 0;
    while index < lines.len() {
        if lines[index].kind != DiffKind::Context {
            out.push(lines[index].clone());
            index += 1;
            continue;
        }

        let start = index;
        while index < lines.len() && lines[index].kind == DiffKind::Context {
            index += 1;
        }
        let run = &lines[start..index];
        if run.len() > 6 {
            out.extend(run.iter().take(2).cloned());
            out.push(DiffLine {
                old: None,
                new: None,
                sign: '…',
                text: format!("{} unchanged lines", run.len() - 4),
                kind: DiffKind::Note,
            });
            out.extend(run.iter().skip(run.len() - 2).cloned());
        } else {
            out.extend(run.iter().cloned());
        }
    }
    out
}

/// Renders a unified diff with line numbers and `+`/`-` markers.
pub fn render_diff(ui: &mut Ui, patch: &str, compact: bool, colors: &Colors) {
    let lines = parse_unified(patch);
    let lines = if compact {
        compact_context(lines)
    } else {
        lines
    };
    let font = mono_font(ui);
    let mut job = LayoutJob::default();
    job.wrap.max_width = (ui.available_width() - space::SM * 2.0).max(120.0);

    for line in lines.iter().take(MAX_DIFF_LINES) {
        let (color, background) = match line.kind {
            DiffKind::Add => (colors.add, colors.add_bg),
            DiffKind::Del => (colors.del, colors.del_bg),
            DiffKind::Hunk => (colors.info, Color32::TRANSPARENT),
            DiffKind::File => (colors.muted, Color32::TRANSPARENT),
            DiffKind::Note => (colors.muted, Color32::TRANSPARENT),
            DiffKind::Context => (colors.text, Color32::TRANSPARENT),
        };
        let old = line.old.map(|value| value.to_string()).unwrap_or_default();
        let new = line.new.map(|value| value.to_string()).unwrap_or_default();
        let prefix = format!("{old:>4} {new:>4} {} ", line.sign);
        job.append(
            &prefix,
            0.0,
            format_text(font.clone(), colors.muted, background, false),
        );
        job.append(
            &format!("{}\n", line.text),
            0.0,
            format_text(font.clone(), color, background, line.kind == DiffKind::Note),
        );
    }

    if lines.len() > MAX_DIFF_LINES {
        job.append(
            &format!(
                "... {} more diff lines\n",
                lines.len().saturating_sub(MAX_DIFF_LINES)
            ),
            0.0,
            format_text(font, colors.muted, Color32::TRANSPARENT, true),
        );
    }

    Frame::new()
        .fill(colors.surface_alt)
        .stroke(Stroke::new(1.0, colors.border))
        .corner_radius(3)
        .inner_margin(theme::margin(space::SM))
        .show(ui, |ui| {
            ui.add(Label::new(job).selectable(true));
        });
}

/// Renders a source file with line numbers and lightweight highlighting.
pub fn render_code(ui: &mut Ui, path: &str, content: &str, colors: &Colors) {
    let language = Language::from_path(path);
    let font = mono_font(ui);
    let mut job = LayoutJob::default();
    job.wrap.max_width = (ui.available_width() - space::SM * 2.0).max(120.0);

    let total_lines = content.lines().count();
    for (index, line) in content.lines().take(MAX_CODE_LINES).enumerate() {
        job.append(
            &format!("{:>5} ", index + 1),
            0.0,
            format_text(font.clone(), colors.muted, Color32::TRANSPARENT, false),
        );
        highlight_line(&mut job, line, language, colors, &font);
        job.append(
            "\n",
            0.0,
            format_text(font.clone(), colors.text, Color32::TRANSPARENT, false),
        );
    }

    if total_lines > MAX_CODE_LINES {
        job.append(
            &format!(
                "... {} more lines (view truncated)\n",
                total_lines.saturating_sub(MAX_CODE_LINES)
            ),
            0.0,
            format_text(font, colors.muted, Color32::TRANSPARENT, true),
        );
    }

    Frame::new()
        .fill(colors.surface_alt)
        .stroke(Stroke::new(1.0, colors.border))
        .corner_radius(3)
        .inner_margin(theme::margin(space::SM))
        .show(ui, |ui| {
            ui.add(Label::new(job).selectable(true));
        });
}

fn mono_font(ui: &Ui) -> FontId {
    ui.style()
        .text_styles
        .get(&TextStyle::Monospace)
        .cloned()
        .unwrap_or_else(|| FontId::monospace(12.0))
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Language {
    Rust,
    TypeScript,
    Python,
    Go,
    Json,
    Toml,
    Yaml,
    Shell,
    C,
    Css,
    Html,
    Sql,
    Markdown,
    Other,
}

impl Language {
    fn from_path(path: &str) -> Self {
        let extension = path
            .rsplit_once('.')
            .map(|(_, extension)| extension.to_ascii_lowercase())
            .unwrap_or_default();
        match extension.as_str() {
            "rs" => Self::Rust,
            "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => Self::TypeScript,
            "py" => Self::Python,
            "go" => Self::Go,
            "json" | "jsonc" => Self::Json,
            "toml" => Self::Toml,
            "yaml" | "yml" => Self::Yaml,
            "sh" | "bash" | "zsh" | "fish" => Self::Shell,
            "c" | "h" | "cc" | "cpp" | "cxx" | "hpp" => Self::C,
            "css" | "scss" | "less" => Self::Css,
            "html" | "htm" | "svg" => Self::Html,
            "sql" => Self::Sql,
            "md" | "markdown" => Self::Markdown,
            _ => Self::Other,
        }
    }

    fn keywords(self) -> &'static [&'static str] {
        match self {
            Self::Rust => &[
                "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else",
                "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match",
                "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct",
                "super", "trait", "true", "type", "unsafe", "use", "where", "while",
            ],
            Self::TypeScript => &[
                "as",
                "async",
                "await",
                "break",
                "case",
                "catch",
                "class",
                "const",
                "continue",
                "default",
                "delete",
                "do",
                "else",
                "enum",
                "export",
                "extends",
                "false",
                "finally",
                "for",
                "from",
                "function",
                "if",
                "implements",
                "import",
                "in",
                "interface",
                "let",
                "new",
                "null",
                "of",
                "return",
                "static",
                "super",
                "switch",
                "this",
                "throw",
                "true",
                "try",
                "type",
                "typeof",
                "undefined",
                "var",
                "void",
                "while",
                "yield",
            ],
            Self::Python => &[
                "and", "as", "async", "await", "break", "class", "continue", "def", "del", "elif",
                "else", "except", "False", "finally", "for", "from", "global", "if", "import",
                "in", "is", "lambda", "None", "not", "or", "pass", "raise", "return", "True",
                "try", "while", "with", "yield",
            ],
            Self::Go => &[
                "break",
                "case",
                "chan",
                "const",
                "continue",
                "default",
                "defer",
                "else",
                "fallthrough",
                "false",
                "for",
                "func",
                "go",
                "goto",
                "if",
                "import",
                "interface",
                "map",
                "nil",
                "package",
                "range",
                "return",
                "select",
                "struct",
                "switch",
                "true",
                "type",
                "var",
            ],
            Self::Json => &["true", "false", "null"],
            Self::Toml => &["true", "false"],
            Self::Yaml => &["true", "false", "null"],
            Self::Shell => &[
                "case", "do", "done", "elif", "else", "esac", "fi", "for", "function", "if", "in",
                "local", "return", "then", "while",
            ],
            Self::C => &[
                "auto", "break", "case", "char", "const", "continue", "default", "do", "double",
                "else", "enum", "extern", "float", "for", "goto", "if", "int", "long", "return",
                "short", "signed", "sizeof", "static", "struct", "switch", "typedef", "union",
                "unsigned", "void", "volatile", "while",
            ],
            Self::Css | Self::Html | Self::Sql | Self::Markdown | Self::Other => &[],
        }
    }

    fn hash_comments(self) -> bool {
        matches!(self, Self::Python | Self::Toml | Self::Yaml | Self::Shell)
    }

    fn slash_comments(self) -> bool {
        matches!(
            self,
            Self::Rust | Self::TypeScript | Self::Go | Self::C | Self::Css
        )
    }

    fn dash_comments(self) -> bool {
        matches!(self, Self::Sql)
    }
}

fn highlight_line(
    job: &mut LayoutJob,
    line: &str,
    language: Language,
    colors: &Colors,
    font: &FontId,
) {
    let mut index = 0;
    while index < line.len() {
        let Some(rest) = line.get(index..) else {
            break;
        };
        let Some(character) = rest.chars().next() else {
            break;
        };

        if (language.slash_comments() && rest.starts_with("//"))
            || (language.hash_comments() && rest.starts_with('#'))
            || (language.dash_comments() && rest.starts_with("--"))
            || rest.starts_with("/*")
        {
            job.append(
                rest,
                0.0,
                format_text(font.clone(), colors.muted, Color32::TRANSPARENT, true),
            );
            return;
        }

        if character == '"' || character == '\'' || character == '`' {
            let end = string_end(rest, character);
            let text = rest.get(..end).unwrap_or(rest);
            let is_key = language == Language::Json
                && rest
                    .get(end..)
                    .is_some_and(|remaining| remaining.trim_start().starts_with(':'));
            let color = if is_key { colors.info } else { colors.add };
            job.append(
                text,
                0.0,
                format_text(font.clone(), color, Color32::TRANSPARENT, false),
            );
            index += text.len();
            continue;
        }

        if character.is_ascii_digit() {
            let end = rest
                .char_indices()
                .find(|(_, c)| !(c.is_ascii_hexdigit() || matches!(c, '.' | '_' | 'x' | 'X')))
                .map_or(rest.len(), |(position, _)| position);
            let text = rest.get(..end).unwrap_or(rest);
            job.append(
                text,
                0.0,
                format_text(font.clone(), colors.warn, Color32::TRANSPARENT, false),
            );
            index += text.len();
            continue;
        }

        if character.is_alphabetic() || character == '_' {
            let end = rest
                .char_indices()
                .find(|(_, c)| !(c.is_alphanumeric() || *c == '_'))
                .map_or(rest.len(), |(position, _)| position);
            let word = rest.get(..end).unwrap_or(rest);
            let color = if language.keywords().contains(&word) {
                colors.accent
            } else {
                colors.text
            };
            job.append(
                word,
                0.0,
                format_text(font.clone(), color, Color32::TRANSPARENT, false),
            );
            index += word.len();
            continue;
        }

        // Plain punctuation: keep it quiet so structure reads at a glance.
        let end = rest
            .char_indices()
            .skip(1)
            .find(|(_, c)| {
                c.is_ascii_digit()
                    || c.is_alphabetic()
                    || *c == '_'
                    || matches!(*c, '"' | '\'' | '`')
            })
            .map_or(rest.len(), |(position, _)| position);
        let text = rest.get(..end).unwrap_or(rest);
        job.append(
            text,
            0.0,
            format_text(font.clone(), colors.muted, Color32::TRANSPARENT, false),
        );
        index += text.len();
    }
}

fn string_end(text: &str, quote: char) -> usize {
    let mut escaped = false;
    for (position, character) in text.char_indices().skip(1) {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
        } else if character == quote {
            return position + character.len_utf8();
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_line_numbers_follow_hunks() {
        let patch = "@@ -10,2 +20,3 @@\n context\n-old\n+new\n+extra";
        let lines = parse_unified(patch);
        assert_eq!(lines[0].kind, DiffKind::Hunk);
        assert_eq!(lines[1].old, Some(10));
        assert_eq!(lines[1].new, Some(20));
        assert_eq!(lines[2].kind, DiffKind::Del);
        assert_eq!(lines[2].old, Some(11));
        assert_eq!(lines[3].new, Some(21));
        assert_eq!(lines[4].new, Some(22));
    }

    #[test]
    fn compact_diffs_collapse_long_context() {
        let mut patch = String::from("@@ -1 +1 @@\n");
        for _ in 0..10 {
            patch.push_str(" context\n");
        }
        patch.push_str("+added\n");
        let compact = compact_context(parse_unified(&patch));
        assert!(compact.iter().any(|line| line.kind == DiffKind::Note));
        assert_eq!(compact.last().map(|line| line.sign), Some('+'));
    }

    #[test]
    fn shortening_counts_characters() {
        assert_eq!(shorten("abcdef", 3), "ab…");
        assert_eq!(shorten("abc", 3), "abc");
    }
}
