// SPDX-License-Identifier: AGPL-3.0-or-later
//! Language detection and syntax highlighting.
//!
//! Two highlighters exist:
//!
//! - [`highlight_line`] is a small deterministic fallback that needs no native
//!   dependencies, so it works on wasm and before a grammar is loaded.
//! - [`TreeSitterHighlighter`] (feature `tree-sitter`, native only) parses the
//!   whole document with tree-sitter and classifies nodes by kind. It currently
//!   supports Rust.
//!
//! Spans are character offsets relative to the start of each line, which keeps
//! them independent of the buffer's rope offsets.

use std::path::Path;

/// Language of a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    /// Rust.
    Rust,
    /// TypeScript, JavaScript, and their variants.
    TypeScript,
    /// Python.
    Python,
    /// Go.
    Go,
    /// C (and C headers).
    C,
    /// Anything without a dedicated highlighter.
    Other,
}

impl Language {
    /// Detects the language from a file extension.
    pub fn from_path(path: &Path) -> Self {
        let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
            return Self::Other;
        };
        match extension.to_ascii_lowercase().as_str() {
            "rs" => Self::Rust,
            "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts" => Self::TypeScript,
            "py" | "pyi" => Self::Python,
            "go" => Self::Go,
            "c" | "h" => Self::C,
            _ => Self::Other,
        }
    }

    /// Returns a stable display name, used in errors and status messages.
    pub fn name(self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::TypeScript => "TypeScript",
            Self::Python => "Python",
            Self::Go => "Go",
            Self::C => "C",
            Self::Other => "Other",
        }
    }
}

/// How a span is coloured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HighlightKind {
    /// A language keyword.
    Keyword,
    /// A string or character literal.
    String,
    /// A numeric literal.
    Number,
    /// A comment.
    Comment,
    /// A type name.
    Type,
    /// A function or method name.
    Function,
    /// A field or property name.
    Property,
    /// An operator.
    Operator,
    /// Punctuation.
    Punctuation,
    /// A plain variable or identifier.
    Variable,
}

/// One highlighted range within a line, in line-relative character offsets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighlightSpan {
    /// Range inside the line, in characters.
    pub range: std::ops::Range<usize>,
    /// What the span is.
    pub kind: HighlightKind,
}

/// All highlight spans of one line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineHighlights {
    /// Spans in reading order.
    pub spans: Vec<HighlightSpan>,
}

/// Highlights a single line without a parser.
///
/// `in_block_comment` is the carry-over state from the previous line. The
/// second return value is the carry-over for the next line. The scanner handles
/// line comments, block comments, quoted strings and char literals, numbers,
/// keywords, and identifier heuristics; it does not understand multi-line
/// strings, raw string literals, nested comments, or macros. It never panics and
/// always advances, so it is safe on arbitrary input.
pub fn highlight_line(
    language: Language,
    line: &str,
    in_block_comment: bool,
) -> (Vec<HighlightSpan>, bool) {
    let chars: Vec<char> = line.chars().collect();
    let len = chars.len();
    let mut spans = Vec::new();
    let mut index = 0;
    let mut in_block = in_block_comment;

    while index < len {
        // Continue a block comment from a previous line.
        if in_block {
            let start = index;
            let mut closed = false;
            while index < len {
                if chars[index] == '*' && chars.get(index + 1) == Some(&'/') {
                    index += 2;
                    closed = true;
                    break;
                }
                index += 1;
            }
            spans.push(span(start..index, HighlightKind::Comment));
            in_block = !closed;
            if !closed {
                break;
            }
            continue;
        }

        let ch = chars[index];
        if ch.is_whitespace() {
            index += 1;
            continue;
        }

        // Line and block comments.
        if language == Language::Python {
            if ch == '#' {
                spans.push(span(index..len, HighlightKind::Comment));
                break;
            }
        } else if ch == '/' {
            match chars.get(index + 1) {
                Some('/') => {
                    spans.push(span(index..len, HighlightKind::Comment));
                    break;
                }
                Some('*') => {
                    in_block = true;
                    continue;
                }
                _ => {}
            }
        }

        // Strings and character literals.
        if let Some(end) = string_end(language, &chars, index) {
            spans.push(span(index..end, HighlightKind::String));
            index = end;
            continue;
        }

        // Numeric literals.
        if ch.is_ascii_digit()
            || (ch == '.'
                && chars
                    .get(index + 1)
                    .is_some_and(|next| next.is_ascii_digit()))
        {
            let start = index;
            index += 1;
            while index < len {
                let current = chars[index];
                let number_char = current.is_ascii_alphanumeric()
                    || current == '_'
                    || (current == '.'
                        && chars
                            .get(index + 1)
                            .is_some_and(|next| next.is_ascii_digit()));
                if !number_char {
                    break;
                }
                index += 1;
            }
            spans.push(span(start..index, HighlightKind::Number));
            continue;
        }

        // Identifiers, keywords, and identifier heuristics.
        if ch.is_alphabetic() || ch == '_' {
            let start = index;
            while index < len && (chars[index].is_alphanumeric() || chars[index] == '_') {
                index += 1;
            }
            let word: String = chars[start..index].iter().collect();
            let kind = if is_keyword(language, &word) {
                HighlightKind::Keyword
            } else if next_non_space(&chars, index) == Some('(') {
                HighlightKind::Function
            } else if word.chars().next().is_some_and(char::is_uppercase) {
                HighlightKind::Type
            } else if prev_non_space(&chars, start) == Some('.') {
                HighlightKind::Property
            } else {
                HighlightKind::Variable
            };
            spans.push(span(start..index, kind));
            continue;
        }

        if is_punctuation(ch) {
            spans.push(span(index..index + 1, HighlightKind::Punctuation));
            index += 1;
            continue;
        }
        if is_operator(ch) {
            spans.push(span(index..index + 1, HighlightKind::Operator));
            index += 1;
            continue;
        }

        index += 1;
    }

    (spans, in_block)
}

fn span(range: std::ops::Range<usize>, kind: HighlightKind) -> HighlightSpan {
    HighlightSpan { range, kind }
}

/// Returns the end of a string or char literal starting at `index`, if any.
fn string_end(language: Language, chars: &[char], index: usize) -> Option<usize> {
    let ch = chars[index];
    if !is_string_delimiter(language, ch) {
        return None;
    }

    // Rust reuses `'` for lifetimes, so only treat it as a char literal when a
    // closing quote appears where one would be for `'a'` or `'\n'`.
    if ch == '\'' && language == Language::Rust {
        if chars.get(index + 1) == Some(&'\\') {
            return if chars.get(index + 3) == Some(&'\'') {
                Some(index + 4)
            } else {
                None
            };
        }
        if chars.get(index + 2) == Some(&'\'') {
            return Some(index + 3);
        }
        return None;
    }

    let mut cursor = index + 1;
    while cursor < chars.len() {
        if chars[cursor] == '\\' {
            cursor += 2;
            continue;
        }
        if chars[cursor] == ch {
            return Some(cursor + 1);
        }
        cursor += 1;
    }
    Some(chars.len())
}

fn is_string_delimiter(language: Language, ch: char) -> bool {
    match language {
        Language::Rust => ch == '"' || ch == '\'',
        Language::TypeScript => ch == '"' || ch == '\'' || ch == '`',
        Language::Python => ch == '"' || ch == '\'',
        Language::Go => ch == '"' || ch == '\'' || ch == '`',
        Language::C => ch == '"' || ch == '\'',
        Language::Other => ch == '"',
    }
}

fn next_non_space(chars: &[char], mut index: usize) -> Option<char> {
    while index < chars.len() {
        if !chars[index].is_whitespace() {
            return Some(chars[index]);
        }
        index += 1;
    }
    None
}

fn prev_non_space(chars: &[char], mut index: usize) -> Option<char> {
    while index > 0 {
        index -= 1;
        if !chars[index].is_whitespace() {
            return Some(chars[index]);
        }
    }
    None
}

fn is_punctuation(ch: char) -> bool {
    matches!(
        ch,
        '(' | ')' | '{' | '}' | '[' | ']' | ';' | ',' | ':' | '.' | '#' | '@' | '?' | '\''
    )
}

fn is_operator(ch: char) -> bool {
    matches!(
        ch,
        '+' | '-' | '*' | '/' | '%' | '=' | '<' | '>' | '!' | '&' | '|' | '^' | '~' | '\\'
    )
}

/// Returns whether `word` is a keyword in `language`.
fn is_keyword(language: Language, word: &str) -> bool {
    let keywords: &[&str] = match language {
        Language::Rust => &[
            "as", "async", "await", "box", "break", "const", "continue", "crate", "dyn", "else",
            "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match",
            "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct",
            "super", "trait", "true", "type", "unsafe", "use", "where", "while", "yield",
        ],
        Language::TypeScript => &[
            "abstract",
            "as",
            "async",
            "await",
            "break",
            "case",
            "catch",
            "class",
            "const",
            "continue",
            "debugger",
            "declare",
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
            "instanceof",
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
            "typeof",
            "undefined",
            "var",
            "void",
            "while",
            "yield",
        ],
        Language::Python => &[
            "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class",
            "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global",
            "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise",
            "return", "try", "while", "with", "yield",
        ],
        Language::Go => &[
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
        Language::C => &[
            "auto", "break", "case", "char", "const", "continue", "default", "do", "double",
            "else", "enum", "extern", "float", "for", "goto", "if", "inline", "int", "long",
            "register", "restrict", "return", "short", "signed", "sizeof", "static", "struct",
            "switch", "typedef", "union", "unsigned", "void", "volatile", "while",
        ],
        Language::Other => &["return", "if", "else", "for", "while"],
    };
    keywords.contains(&word)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(spans: &[HighlightSpan]) -> Vec<HighlightKind> {
        spans.iter().map(|span| span.kind).collect()
    }

    fn text(line: &str, span: &HighlightSpan) -> String {
        line.chars()
            .skip(span.range.start)
            .take(span.range.end - span.range.start)
            .collect()
    }

    #[test]
    fn detects_languages() {
        assert_eq!(
            Language::from_path(Path::new("a/b/main.rs")),
            Language::Rust
        );
        assert_eq!(Language::from_path(Path::new("x.TS")), Language::TypeScript);
        assert_eq!(
            Language::from_path(Path::new("x.tsx")),
            Language::TypeScript
        );
        assert_eq!(Language::from_path(Path::new("x.py")), Language::Python);
        assert_eq!(Language::from_path(Path::new("x.go")), Language::Go);
        assert_eq!(Language::from_path(Path::new("x.h")), Language::C);
        assert_eq!(Language::from_path(Path::new("x.txt")), Language::Other);
        assert_eq!(Language::from_path(Path::new("Makefile")), Language::Other);
    }

    #[test]
    fn highlights_rust_keywords_strings_and_comments() {
        let line = "let s = \"hi\"; // note";
        let (spans, continues) = highlight_line(Language::Rust, line, false);
        assert!(!continues);

        let kinds = kinds(&spans);
        assert!(kinds.contains(&HighlightKind::Keyword));
        assert!(kinds.contains(&HighlightKind::String));
        assert!(kinds.contains(&HighlightKind::Comment));

        let string = spans
            .iter()
            .find(|span| span.kind == HighlightKind::String)
            .expect("string span");
        assert_eq!(text(line, string), "\"hi\"");
        let comment = spans
            .iter()
            .find(|span| span.kind == HighlightKind::Comment)
            .expect("comment span");
        assert_eq!(text(line, comment), "// note");

        let keyword = spans
            .iter()
            .find(|span| span.kind == HighlightKind::Keyword)
            .expect("keyword span");
        assert_eq!(text(line, keyword), "let");
    }

    #[test]
    fn classifies_functions_properties_operators_and_numbers() {
        let line = "let total = value.count + 42;";
        let (spans, _) = highlight_line(Language::Rust, line, false);
        let kinds = kinds(&spans);
        assert!(kinds.contains(&HighlightKind::Keyword));
        assert!(kinds.contains(&HighlightKind::Number));
        assert!(kinds.contains(&HighlightKind::Property));
        assert!(kinds.contains(&HighlightKind::Operator));
        assert!(kinds.contains(&HighlightKind::Punctuation));

        let property = spans
            .iter()
            .find(|span| span.kind == HighlightKind::Property)
            .expect("property span");
        assert_eq!(text(line, property), "count");

        let (spans, _) = highlight_line(Language::Rust, "main();", false);
        let function = spans
            .iter()
            .find(|span| span.kind == HighlightKind::Function)
            .expect("function span");
        assert_eq!(text("main();", function), "main");
    }

    #[test]
    fn block_comment_carry_over() {
        let (spans, continues) = highlight_line(Language::Rust, "/* open", false);
        assert!(continues);
        assert_eq!(kinds(&spans), vec![HighlightKind::Comment]);

        let line = "still */ let x = 1;";
        let (spans, continues) = highlight_line(Language::Rust, line, true);
        assert!(!continues);
        assert_eq!(spans[0].kind, HighlightKind::Comment);
        assert_eq!(text(line, &spans[0]), "still */");
        assert!(kinds(&spans).contains(&HighlightKind::Keyword));
        assert!(kinds(&spans).contains(&HighlightKind::Number));
    }

    #[test]
    fn python_uses_hash_comments() {
        let line = "def greet():  # hi";
        let (spans, continues) = highlight_line(Language::Python, line, false);
        assert!(!continues);
        let kinds = kinds(&spans);
        assert!(kinds.contains(&HighlightKind::Keyword));
        assert!(kinds.contains(&HighlightKind::Function));
        let comment = spans
            .iter()
            .find(|span| span.kind == HighlightKind::Comment)
            .expect("comment span");
        assert_eq!(text(line, comment), "# hi");
    }

    #[test]
    fn char_literals_and_escapes() {
        let line = "let c = '\\n'; let d = 'x';";
        let (spans, _) = highlight_line(Language::Rust, line, false);
        let strings: Vec<String> = spans
            .iter()
            .filter(|span| span.kind == HighlightKind::String)
            .map(|span| text(line, span))
            .collect();
        assert_eq!(strings, vec!["'\\n'", "'x'"]);
    }

    #[test]
    fn arbitrary_input_never_panics() {
        for line in [
            "",
            "\"unterminated",
            "/*",
            "'",
            "1.2.3.4",
            "let 🦀 = \"🦀\";",
            "//",
            "@#$%^&*",
        ] {
            let (spans, _) = highlight_line(Language::Rust, line, false);
            let line_len = line.chars().count();
            for span in spans {
                assert!(span.range.start <= span.range.end);
                assert!(span.range.end <= line_len);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Tree-sitter highlighter (native only)
// ---------------------------------------------------------------------------

/// Per-line byte bounds.
#[cfg(feature = "tree-sitter")]
#[derive(Debug, Clone, Copy)]
struct LineBounds {
    start_byte: usize,
    end_byte: usize,
}

/// Tree-sitter based highlighter.
///
/// Rust is the only grammar wired up initially; other languages return
/// [`crate::EditorError::UnsupportedLanguage`] so callers fall back to
/// [`highlight_line`].
#[cfg(feature = "tree-sitter")]
pub struct TreeSitterHighlighter {
    language: Language,
    parser: tree_sitter::Parser,
}

#[cfg(feature = "tree-sitter")]
impl TreeSitterHighlighter {
    /// Creates a highlighter for `language`.
    pub fn new(language: Language) -> Result<Self, crate::EditorError> {
        let mut parser = tree_sitter::Parser::new();
        match language {
            Language::Rust => {
                parser
                    .set_language(&tree_sitter_rust::LANGUAGE.into())
                    .map_err(|_| crate::EditorError::Grammar)?;
            }
            other => return Err(crate::EditorError::UnsupportedLanguage(other.name())),
        }
        Ok(Self { language, parser })
    }

    /// Returns the language this highlighter was built for.
    pub fn language(&self) -> Language {
        self.language
    }

    /// Highlights every line of `text`.
    ///
    /// The returned vector has one entry per line (a trailing newline creates a
    /// final empty line). If tree-sitter fails to parse, the deterministic
    /// fallback is used so highlighting never disappears.
    pub fn highlight(&mut self, text: &str) -> Vec<LineHighlights> {
        let lines = line_bounds(text);
        let mut output = vec![LineHighlights::default(); lines.len()];

        let Some(tree) = self.parser.parse(text, None) else {
            return fallback_highlights(self.language, text, lines.len());
        };

        let mut context = HighlightContext {
            text,
            lines: &lines,
            output: &mut output,
        };
        visit_node(tree.root_node(), &mut context);

        for line in &mut output {
            line.spans.sort_by_key(|span| span.range.start);
        }
        output
    }
}

#[cfg(feature = "tree-sitter")]
struct HighlightContext<'a> {
    text: &'a str,
    lines: &'a [LineBounds],
    output: &'a mut Vec<LineHighlights>,
}

#[cfg(feature = "tree-sitter")]
fn visit_node(node: tree_sitter::Node<'_>, context: &mut HighlightContext<'_>) {
    if let Some(kind) = leaf_kind(node, context.text) {
        push_range(node.start_byte(), node.end_byte(), kind, context);
        return;
    }

    let mut cursor = node.walk();
    let children: Vec<tree_sitter::Node<'_>> = node.children(&mut cursor).collect();
    for child in children {
        visit_node(child, context);
    }
}

#[cfg(feature = "tree-sitter")]
fn leaf_kind(node: tree_sitter::Node<'_>, text: &str) -> Option<HighlightKind> {
    let kind = node.kind();
    match kind {
        "line_comment" | "block_comment" | "doc_comment" => Some(HighlightKind::Comment),
        "string_literal"
        | "raw_string_literal"
        | "char_literal"
        | "byte_string_literal"
        | "escape_sequence" => Some(HighlightKind::String),
        "integer_literal" | "float_literal" => Some(HighlightKind::Number),
        "type_identifier" | "primitive_type" => Some(HighlightKind::Type),
        "field_identifier" | "shorthand_field_identifier" => Some(HighlightKind::Property),
        "identifier" => {
            let word = node.utf8_text(text.as_bytes()).ok()?;
            Some(if is_keyword(Language::Rust, word) {
                HighlightKind::Keyword
            } else if is_function_name(node) {
                HighlightKind::Function
            } else {
                HighlightKind::Variable
            })
        }
        "self" | "super" | "crate" | "mutable_specifier" | "boolean_literal" => {
            Some(HighlightKind::Keyword)
        }
        _ => {
            if node.is_named() {
                None
            } else if is_keyword(Language::Rust, kind) {
                Some(HighlightKind::Keyword)
            } else if is_operator_str(kind) {
                Some(HighlightKind::Operator)
            } else if is_punctuation_str(kind) {
                Some(HighlightKind::Punctuation)
            } else {
                None
            }
        }
    }
}

#[cfg(feature = "tree-sitter")]
fn is_function_name(node: tree_sitter::Node<'_>) -> bool {
    node.parent().is_some_and(|parent| {
        parent.kind() == "function_item"
            && parent
                .child_by_field_name("name")
                .is_some_and(|name| name.id() == node.id())
    })
}

#[cfg(feature = "tree-sitter")]
fn is_operator_str(kind: &str) -> bool {
    matches!(
        kind,
        "=" | "=="
            | "!="
            | "<"
            | ">"
            | "<="
            | ">="
            | "+"
            | "-"
            | "*"
            | "/"
            | "%"
            | "&&"
            | "||"
            | "!"
            | "&"
            | "|"
            | "^"
            | "<<"
            | ">>"
            | "+="
            | "-="
            | "*="
            | "/="
            | "%="
            | "&="
            | "|="
            | "^="
            | "<<="
            | ">>="
            | "->"
            | "=>"
    )
}

#[cfg(feature = "tree-sitter")]
fn is_punctuation_str(kind: &str) -> bool {
    matches!(
        kind,
        "(" | ")" | "{" | "}" | "[" | "]" | "," | ";" | ":" | "::" | "." | "#" | "?" | "@"
    )
}

#[cfg(feature = "tree-sitter")]
fn push_range(
    start_byte: usize,
    end_byte: usize,
    kind: HighlightKind,
    context: &mut HighlightContext<'_>,
) {
    if start_byte >= end_byte {
        return;
    }

    let text = context.text;
    let mut line_index = context
        .lines
        .partition_point(|line| line.end_byte < start_byte);
    while line_index < context.lines.len() {
        let line = context.lines[line_index];
        if line.start_byte >= end_byte {
            break;
        }
        let start = start_byte.max(line.start_byte);
        let end = end_byte.min(line.end_byte);
        if end > start {
            // Spans are line-relative character offsets, so the line's own
            // character start is deliberately not added here.
            let start_char = text[line.start_byte..start].chars().count();
            let end_char = text[line.start_byte..end].chars().count();
            context.output[line_index].spans.push(HighlightSpan {
                range: start_char..end_char,
                kind,
            });
        }
        line_index += 1;
    }
}

#[cfg(feature = "tree-sitter")]
fn line_bounds(text: &str) -> Vec<LineBounds> {
    let mut lines = Vec::new();
    let mut start_byte = 0;
    let mut previous_cr = false;

    for (byte_index, ch) in text.char_indices() {
        if ch == '\n' {
            let end_byte = if previous_cr {
                byte_index - 1
            } else {
                byte_index
            };
            lines.push(LineBounds {
                start_byte,
                end_byte,
            });
            start_byte = byte_index + 1;
            previous_cr = false;
        } else {
            previous_cr = ch == '\r';
        }
    }

    lines.push(LineBounds {
        start_byte,
        end_byte: text.len(),
    });
    lines
}

#[cfg(feature = "tree-sitter")]
fn fallback_highlights(language: Language, text: &str, count: usize) -> Vec<LineHighlights> {
    let mut output = Vec::with_capacity(count);
    let mut in_block = false;
    for line in text.split('\n').take(count) {
        let (spans, carries) = highlight_line(language, line, in_block);
        in_block = carries;
        output.push(LineHighlights { spans });
    }
    while output.len() < count {
        output.push(LineHighlights::default());
    }
    output
}

#[cfg(all(test, feature = "tree-sitter"))]
mod tree_sitter_tests {
    use super::*;

    fn span_text(line: &str, span: &HighlightSpan) -> String {
        line.chars()
            .skip(span.range.start)
            .take(span.range.end - span.range.start)
            .collect()
    }

    #[test]
    fn highlights_rust_whole_document() {
        let source = "fn main() {\n    let s = \"x\";\n}\n";
        let mut highlighter = TreeSitterHighlighter::new(Language::Rust).expect("rust grammar");
        let lines = highlighter.highlight(source);
        assert_eq!(lines.len(), 4);

        let first = source.lines().next().unwrap_or_default();
        let first_kinds: Vec<HighlightKind> = lines[0].spans.iter().map(|s| s.kind).collect();
        assert!(first_kinds.contains(&HighlightKind::Keyword));
        assert!(first_kinds.contains(&HighlightKind::Function));

        let function_name = lines[0]
            .spans
            .iter()
            .find(|span| span.kind == HighlightKind::Function)
            .expect("function name span");
        assert_eq!(span_text(first, function_name), "main");

        let second = source.lines().nth(1).unwrap_or_default();
        let string = lines[1]
            .spans
            .iter()
            .find(|span| span.kind == HighlightKind::String)
            .expect("string span");
        assert_eq!(span_text(second, string), "\"x\"");
        assert!(
            lines[1]
                .spans
                .iter()
                .any(|span| span.kind == HighlightKind::Keyword)
        );
    }

    #[test]
    fn unsupported_language_is_an_error() {
        let error = TreeSitterHighlighter::new(Language::Python).err();
        assert!(matches!(
            error,
            Some(crate::EditorError::UnsupportedLanguage("Python"))
        ));
    }

    #[test]
    fn reports_language() {
        let highlighter = TreeSitterHighlighter::new(Language::Rust).expect("rust grammar");
        assert_eq!(highlighter.language(), Language::Rust);
    }
}
