// SPDX-License-Identifier: AGPL-3.0-or-later
//! The bundled JetBrains Mono NL faces and the families that carry them.
//!
//! `docs/ui-design.md` §2.2 asks for JetBrains Mono at 400, 500 and 700.
//! egui 0.37's [`egui::FontId`] has no weight field, so weight is carried by
//! [`egui::FontFamily::Name`]: one named family per weight, each led by its own
//! face and followed by the *complete* proportional fallback chain, so a bold
//! run containing CJK, an emoji or a symbol still reaches the system provider
//! (native) or the browser rasterizer (web) instead of showing tofu.
//!
//! Only the regular face leads `Proportional` and `Monospace`. Prepending every
//! face to one family would render the whole UI in whichever face ended up
//! first — all four NL faces cover the same 1363 codepoints, so the chain would
//! never advance past the head.
//!
//! The faces are compiled in rather than read at runtime: the browser target
//! has no filesystem, and `include_bytes!` is the precedent already set by the
//! app icon in `main.rs`. The licence text ships beside them in
//! `assets/fonts/OFL.txt`.

use std::sync::Arc;

use egui::{FontData, FontDefinitions, FontFamily};

/// Face key for JetBrains Mono NL Regular (400).
pub const REGULAR: &str = "jbm-nl-regular";
/// Face key for JetBrains Mono NL Medium (500).
pub const MEDIUM: &str = "jbm-nl-medium";
/// Face key for JetBrains Mono NL Bold (700).
pub const BOLD: &str = "jbm-nl-bold";
/// Face key for JetBrains Mono NL Italic.
pub const ITALIC: &str = "jbm-nl-italic";

/// The family the regular face leads: exactly the built-in proportional chain.
pub const REGULAR_FAMILY: &str = "jb-mono-regular";
/// The family that carries the 500 face.
pub const MEDIUM_FAMILY: &str = "jb-mono-medium";
/// The family that carries the 700 face.
pub const BOLD_FAMILY: &str = "jb-mono-bold";
/// The family that carries the italic face.
pub const ITALIC_FAMILY: &str = "jb-mono-italic";

/// egui's own dense monospace face, kept as the first fallback behind ours.
const HACK: &str = "Hack";

const REGULAR_BYTES: &[u8] = include_bytes!("../../../../assets/fonts/JetBrainsMonoNL-Regular.ttf");
const MEDIUM_BYTES: &[u8] = include_bytes!("../../../../assets/fonts/JetBrainsMonoNL-Medium.ttf");
const BOLD_BYTES: &[u8] = include_bytes!("../../../../assets/fonts/JetBrainsMonoNL-Bold.ttf");
const ITALIC_BYTES: &[u8] = include_bytes!("../../../../assets/fonts/JetBrainsMonoNL-Italic.ttf");

fn face(bytes: &'static [u8]) -> Arc<FontData> {
    Arc::new(FontData::from_static(bytes))
}

/// The font definitions the client installs once, at startup.
///
/// Starts from [`FontDefinitions::default`] so `Hack`, `Ubuntu-Light` and the
/// icon faces stay available; the four bundled faces are then layered in front
/// of them. This is a pure function so a test (or the bold-run measurement in
/// [`crate::theme`]) can build the same stack without an [`egui::Context`].
#[must_use]
pub fn font_definitions() -> FontDefinitions {
    let mut definitions = FontDefinitions::default();
    definitions
        .font_data
        .insert(REGULAR.to_owned(), face(REGULAR_BYTES));
    definitions
        .font_data
        .insert(MEDIUM.to_owned(), face(MEDIUM_BYTES));
    definitions
        .font_data
        .insert(BOLD.to_owned(), face(BOLD_BYTES));
    definitions
        .font_data
        .insert(ITALIC.to_owned(), face(ITALIC_BYTES));

    // Regular alone leads both built-in families. Hack keeps the slot behind it
    // that the pre-bundled builds gave it: `↻` and a few box-drawing glyphs are
    // covered by Hack and by no NL face.
    let proportional = definitions
        .families
        .entry(FontFamily::Proportional)
        .or_default();
    if !proportional.iter().any(|name| name == HACK) {
        proportional.insert(0, HACK.to_owned());
    }
    proportional.insert(0, REGULAR.to_owned());
    definitions
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, REGULAR.to_owned());

    // Each named family repeats the whole chain behind its own face, because a
    // `FontFamily::Name` chain does not inherit from `Proportional`.
    let tail = definitions
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    for (family, lead) in [
        (REGULAR_FAMILY, REGULAR),
        (MEDIUM_FAMILY, MEDIUM),
        (BOLD_FAMILY, BOLD),
        (ITALIC_FAMILY, ITALIC),
    ] {
        let mut chain = tail.clone();
        if lead != REGULAR {
            chain.insert(0, lead.to_owned());
        }
        definitions
            .families
            .insert(FontFamily::Name(family.into()), chain);
    }

    definitions
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain(definitions: &FontDefinitions, family: &FontFamily) -> Vec<String> {
        definitions
            .families
            .get(family)
            .cloned()
            .unwrap_or_default()
    }

    /// All four faces are compiled in and reachable by name.
    #[test]
    fn the_font_definitions_install_four_faces() {
        let definitions = font_definitions();
        for face in [REGULAR, MEDIUM, BOLD, ITALIC] {
            assert!(
                definitions.font_data.contains_key(face),
                "{face} is missing from font_data"
            );
        }
        assert_eq!(
            definitions.families.len(),
            FontDefinitions::default().families.len() + 4,
            "expected four extra named families"
        );
    }

    /// Regular — and only Regular — leads the two built-in families.
    #[test]
    fn regular_alone_leads_the_builtin_families() {
        let definitions = font_definitions();
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            let chain = chain(&definitions, &family);
            assert_eq!(
                chain.first().map(String::as_str),
                Some(REGULAR),
                "{family:?} does not lead with the regular face"
            );
            let hack = chain.iter().position(|name| name == HACK);
            assert_eq!(
                hack,
                Some(1),
                "{family:?} does not keep Hack directly behind the regular face: {chain:?}"
            );
        }
    }

    /// Every named family repeats the full fallback tail behind its own face.
    #[test]
    fn named_weight_families_repeat_the_fallback_tail() {
        let definitions = font_definitions();
        let tail = chain(&definitions, &FontFamily::Proportional);
        for (family, lead) in [
            (REGULAR_FAMILY, REGULAR),
            (MEDIUM_FAMILY, MEDIUM),
            (BOLD_FAMILY, BOLD),
            (ITALIC_FAMILY, ITALIC),
        ] {
            let chain = chain(&definitions, &FontFamily::Name(family.into()));
            assert_eq!(
                chain.first().map(String::as_str),
                Some(lead),
                "{family} does not lead with its own face: {chain:?}"
            );
            for fallback in tail.iter().filter(|name| name.as_str() != REGULAR) {
                assert!(
                    chain.contains(fallback),
                    "{family} drops the fallback {fallback}: {chain:?}"
                );
            }
            assert_eq!(
                chain.len(),
                tail.len() + usize::from(lead != REGULAR),
                "{family} has an unexpected chain length: {chain:?}"
            );
        }
    }
}
