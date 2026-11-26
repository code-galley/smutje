// SPDX-License-Identifier: AGPL-3.0-or-later
//! The shared widget set from `docs/ui-design.md` §3.
//!
//! Every component here is a plain data struct plus a `show` method: it takes
//! what it draws and the active [`Colors`](crate::theme::Colors) and paints
//! into a [`Ui`](egui::Ui). None of them reach into application state, so the
//! same component serves the session view, the agent chat, the editor, and the
//! phone layouts, and the gallery can draw all of them from fixtures.
//!
//! Pure logic (label and colour selection, truncation, counting) lives in
//! `#[must_use]` helpers next to each component so it can be unit tested
//! without a render pass.
//!
//! Callers reach components through their module (`ui::tool_card::ToolCard`);
//! only [`Gallery`] is re-exported, because the shell opens it by name.

pub mod chat_sidebar;
pub mod composer;
pub(crate) mod cook;
pub mod diff;
pub mod executor_option;
pub mod gallery;
pub mod jj_log_item;
pub mod markdown;
pub mod mcp;
pub mod message;
pub mod mode_toggle;
pub mod permission_prompt;
pub mod primitives;
pub mod progress_steps;
pub mod shell_block;
pub mod sidebar;
pub mod status_bar;
pub mod tabs;
pub mod task_card;
pub mod text;
pub mod thinking_block;
pub mod todo_list;
pub mod tool_card;
pub mod tool_line;
pub mod top_bar;

#[cfg(test)]
pub(crate) mod fixtures;
#[cfg(test)]
pub(crate) mod screen_tests;
#[cfg(test)]
pub(crate) mod test_harness;

pub use gallery::Gallery;

/// Source-scan tests that keep the widget set on the design's tokens.
///
/// Plans 01-05 and 01-06 add their own scans to this module and share
/// [`rs_files_under`], so the walk is written once rather than per scan.
///
/// Invariant for every scan here: the needle is built with `concat!` from
/// fragments, never written whole — this module lives inside the tree it
/// walks, so a whole needle would count itself and no compliant tree could
/// ever pass.
#[cfg(test)]
mod discipline {
    use std::path::{Path, PathBuf};

    /// Every `.rs` file under `dir`, sorted so a failure names files in a
    /// stable order.
    pub(crate) fn rs_files_under(dir: &Path) -> Vec<PathBuf> {
        let mut files = Vec::new();
        let Ok(entries) = std::fs::read_dir(dir) else {
            return files;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                files.extend(rs_files_under(&path));
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
        files.sort();
        files
    }

    /// The thirteen §2.3 rung needles, each split so this file carries none
    /// of them whole.
    fn rung_needles() -> [(&'static str, &'static str); 13] {
        [
            ("P2", concat!("space::", "P2")),
            ("P4", concat!("space::", "P4")),
            ("P6", concat!("space::", "P6")),
            ("P8", concat!("space::", "P8")),
            ("P10", concat!("space::", "P10")),
            ("P12", concat!("space::", "P12")),
            ("P14", concat!("space::", "P14")),
            ("P16", concat!("space::", "P16")),
            ("P20", concat!("space::", "P20")),
            ("P24", concat!("space::", "P24")),
            ("P32", concat!("space::", "P32")),
            ("P40", concat!("space::", "P40")),
            ("P48", concat!("space::", "P48")),
        ]
    }

    /// Whether `source` names this rung, requiring a non-digit after the
    /// number.
    ///
    /// `P2` is a prefix of `P20` and `P24`, and
    /// `P4` of `P40`/`P48`, so a plain substring count
    /// stays green after the last `P2` or `P4` call site disappears. A `;`,
    /// `)`, `,`, `.`, whitespace or end of line all satisfy the boundary.
    fn names_rung(source: &str, needle: &str) -> bool {
        source.match_indices(needle).any(|(index, _)| {
            !source[index + needle.len()..]
                .chars()
                .next()
                .is_some_and(|next| next.is_ascii_digit())
        })
    }

    /// The six retired semantic spacing names, each split so this file
    /// carries none of them whole.
    fn legacy_space_needles() -> [&'static str; 6] {
        [
            concat!("space::", "XXS"),
            concat!("space::", "XS"),
            concat!("space::", "SM"),
            concat!("space::", "MD"),
            concat!("space::", "LG"),
            concat!("space::", "XL"),
        ]
    }

    /// The colour-only weight token, written in fragments.
    ///
    /// This module lives inside the directory it walks, so a whole literal
    /// would count itself and the test could never pass on a compliant tree.
    fn strong_needle() -> String {
        concat!(".str", "ong()").to_owned()
    }

    /// FOUND-03: no `RichText` weight shortcut remains anywhere under `ui/`.
    #[test]
    fn no_strong_in_ui() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("ui");
        let needle = strong_needle();

        let scan_source = std::fs::read_to_string(dir.join("mod.rs")).expect("read ui/mod.rs");
        assert_eq!(
            scan_source.matches(&needle).count(),
            0,
            "the scan's own source must not contain the needle it searches for"
        );

        let mut offenders = Vec::new();
        for file in rs_files_under(&dir) {
            let source = std::fs::read_to_string(&file).expect("read ui source");
            for (index, line) in source.lines().enumerate() {
                if line.contains(&needle) {
                    offenders.push(format!("{}:{}: {}", file.display(), index + 1, line.trim()));
                }
            }
        }
        assert!(
            offenders.is_empty(),
            "the ui/ widget set must express emphasis as a weight, not a colour:\n{}",
            offenders.join("\n")
        );
    }

    /// The raw-`Color32` needle, split so this file does not carry the
    /// whole string. Matching the call with its paren keeps the
    /// four-channel constructors from counting twice against this needle.
    fn from_rgb_needle() -> &'static str {
        concat!("Color32::from_", "rgb(")
    }

    /// The white-literal needle, split for the same reason.
    fn white_needle() -> &'static str {
        concat!("Color32::", "WHITE")
    }

    /// The forbidden four-channel / alpha / grey constructors, each split
    /// into three fragments so this scan source carries none of them whole.
    fn forbidden_alpha_needles() -> [&'static str; 4] {
        [
            concat!("from_", "rgba_", "premultiplied"),
            concat!("from_", "rgba_", "unmultiplied"),
            concat!("from_", "black_", "alpha"),
            concat!("from_", "gray"),
        ]
    }

    /// Whether the src-relative path is inside the theme module — the
    /// place palettes are built, so raw `Color32` constructors belong here.
    ///
    /// The classifier works on the FIRST PATH COMPONENT, not a substring:
    /// `theme.rs` and `theme/fonts.rs` qualify; `ui/theme/helpers.rs` does
    /// not. A bare `starts_with("theme/")` would reject `theme.rs` itself
    /// and make the scan impossible to pass.
    fn is_theme_module(rel: &str) -> bool {
        rel == "theme.rs" || rel.starts_with("theme/")
    }

    /// Whether the src-relative path may construct a raw `Color32`.
    ///
    /// The theme module builds the palette tokens, so it is the natural
    /// home for `Color32::from_rgb` construction. `ui_terminal.rs` is the
    /// VT100 renderer: cell fg/bg attributes arrive as `(r, g, b)` triples
    /// and the brighten helper works in raw RGB — both are true colour by
    /// design and cannot come from the palette. Anything else must take a
    /// token from [`crate::theme::Colors`] or [`crate::theme::Syntax`].
    fn allows_raw_rgb(rel: &str) -> bool {
        is_theme_module(rel) || rel == "ui_terminal.rs"
    }

    /// FOUND-05 / D-12: every colour the client paints is a token from
    /// `theme::Colors` / `theme::Syntax`, built inside the theme module, at
    /// one of the three named VT100 renderer sites, or the single
    /// luma-picked white ink in `ui/primitives.rs::on_fill`. Anything else
    /// fails this scan and names its file and line.
    #[test]
    fn colour_literals_live_only_in_theme() {
        let from_rgb = from_rgb_needle();
        let white = white_needle();
        let rgba_family = forbidden_alpha_needles();

        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let src = manifest_dir.join("src");

        // Self-match gate: this scan walks ui/mod.rs, so its own source
        // must contain zero whole needles — every one is assembled from
        // concat! fragments above. A whole needle here would make the test
        // impossible to pass on a compliant tree.
        let scan_source =
            std::fs::read_to_string(src.join("ui").join("mod.rs")).expect("read ui/mod.rs");
        for needle in [&from_rgb, &white].into_iter().chain(rgba_family.iter()) {
            assert_eq!(
                scan_source.matches(needle).count(),
                0,
                "ui/mod.rs carries its own needle `{needle}` whole — rebuild it with concat!"
            );
        }

        // Classifier cases: the theme module qualifies by file or by
        // first component; a `ui/theme/` sibling does not.
        assert!(allows_raw_rgb("theme.rs"));
        assert!(allows_raw_rgb("theme/fonts.rs"));
        assert!(!allows_raw_rgb("ui/theme/helpers.rs"));

        let mut visited = 0usize;
        let mut ui_terminal_rgb: Vec<String> = Vec::new();
        let mut stray_rgb: Vec<String> = Vec::new();
        let mut white_outside_theme: Vec<String> = Vec::new();
        let mut rgba_family_hits: Vec<String> = Vec::new();

        for path in rs_files_under(&src) {
            visited += 1;
            let rel = path
                .strip_prefix(&src)
                .expect("the walk never leaves src/")
                .to_str()
                .expect("src paths are UTF-8")
                .replace('\\', "/");
            let source = std::fs::read_to_string(&path)
                .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
            for (index, line) in source.lines().enumerate() {
                let here = format!("{rel}:{}", index + 1);
                if line.contains(from_rgb) {
                    if rel == "ui_terminal.rs" {
                        ui_terminal_rgb.push(format!("{here}: {}", line.trim()));
                    } else if !allows_raw_rgb(&rel) {
                        stray_rgb.push(format!("{here}: {}", line.trim()));
                    }
                }
                if line.contains(white) && !is_theme_module(&rel) {
                    white_outside_theme.push(here.clone());
                }
                for needle in &rgba_family {
                    if line.contains(needle) {
                        rgba_family_hits.push(format!("{here}: {}", line.trim()));
                    }
                }
            }
        }

        assert!(
            visited > 0,
            "the source walk visited zero .rs files — the root is wrong"
        );

        // (1) Raw-colour constructor: exactly the three VT100 sites survive.
        assert!(
            stray_rgb.is_empty(),
            "Color32::from_rgb outside the theme module and ui_terminal.rs:\n{}",
            stray_rgb.join("\n")
        );
        assert_eq!(
            ui_terminal_rgb.len(),
            3,
            "ui_terminal.rs holds exactly the two cell-color conversions and the \
             brighten helper; a fourth raw literal must still fail:\n{}",
            ui_terminal_rgb.join("\n")
        );

        // (2) The white literal: exactly one occurrence outside the theme
        // module, and it is the luma-picked on-fill ink in
        // ui/primitives.rs.
        assert_eq!(
            white_outside_theme.len(),
            1,
            "the white literal outside the theme module must be exactly one — \
             the luma-picked on-fill ink in ui/primitives.rs:\n{}",
            white_outside_theme.join("\n")
        );
        assert!(
            white_outside_theme[0].starts_with("ui/primitives.rs:"),
            "the one white literal outside the theme module lives in \
             ui/primitives.rs, got: {}",
            white_outside_theme[0]
        );

        // (3) The four-channel / alpha / grey constructors are forbidden
        // outright — express the colour as a token instead. (The names are
        // written in fragments in forbidden_alpha_needles so this line
        // carries none of them whole.)
        assert!(
            rgba_family_hits.is_empty(),
            "a forbidden raw-colour constructor (the rgba/alpha/gray family) \
             is present — express the colour as a theme token instead:\n{}",
            rgba_family_hits.join("\n")
        );
    }

    /// FOUND-06 / D-18: every §2.3 rung has a call site under `ui/`, matched
    /// on a digit boundary so a shorter rung cannot hide behind a longer one.
    ///
    /// The gallery's spacing row is what makes the wide rungs true; a rung
    /// with no user is a red test, not a constant waiting for a later phase.
    #[test]
    fn every_spacing_rung_is_used() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("ui");
        let needles = rung_needles();

        // Self-match gate: this module lives inside the tree it walks, so its
        // own source must carry zero whole needles — every one is assembled
        // from concat! fragments above.
        let scan_source = std::fs::read_to_string(dir.join("mod.rs")).expect("read ui/mod.rs");
        for (name, needle) in needles {
            assert_eq!(
                scan_source.matches(needle).count(),
                0,
                "ui/mod.rs carries its own {name} needle `{needle}` whole — \
                 rebuild it with concat!"
            );
        }

        let mut sources = Vec::new();
        for file in rs_files_under(&dir) {
            sources.push(std::fs::read_to_string(&file).expect("read ui source"));
        }
        assert!(
            !sources.is_empty(),
            "the ui/ walk visited zero .rs files — the root is wrong"
        );

        let missing: Vec<&str> = needles
            .iter()
            .filter(|(_, needle)| !sources.iter().any(|source| names_rung(source, needle)))
            .map(|(name, _)| *name)
            .collect();
        assert!(
            missing.is_empty(),
            "every §2.3 spacing rung must have a call site under src/ui/: \
             {missing:?} have none. The gallery's spacing row draws each rung, \
             so add the missing row rather than deleting this assertion."
        );
    }

    /// FOUND-06 / D-18: the six retired semantic spacing names appear zero
    /// times anywhere under `src/`.
    ///
    /// The scale is numeric now; a screen that reintroduces `SM` (or
    /// any sibling) reopens the two-naming-scheme window this phase closed.
    #[test]
    fn no_legacy_space_names() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let needles = legacy_space_needles();

        // Self-match gate, as above: this scan walks `src/`, so its own
        // source must not contain any needle whole.
        let scan_source =
            std::fs::read_to_string(src.join("ui").join("mod.rs")).expect("read ui/mod.rs");
        for needle in needles {
            assert_eq!(
                scan_source.matches(needle).count(),
                0,
                "ui/mod.rs carries its own needle `{needle}` whole — \
                 rebuild it with concat!"
            );
        }

        let mut offenders = Vec::new();
        for file in rs_files_under(&src) {
            let source = std::fs::read_to_string(&file).expect("read src source");
            for (index, line) in source.lines().enumerate() {
                if needles.iter().any(|needle| line.contains(needle)) {
                    offenders.push(format!("{}:{}: {}", file.display(), index + 1, line.trim()));
                }
            }
        }
        assert!(
            offenders.is_empty(),
            "the spacing scale is numeric now: name a rung by its point value \
             (P2 … P48), never a retired semantic name:\n{}",
            offenders.join("\n")
        );
    }

    /// FOUND-02 / D-28: the shell has exactly one width breakpoint, and it is
    /// the layout class.
    ///
    /// Two halves, both needed: the shell must *derives* its class from the
    /// router, and it must no longer carry the retired 720 px comparison. The
    /// needle is the comparison (threshold plus the expression it guarded), not
    /// the bare number — `ui_main.rs` also sizes the gallery window with
    /// `default_width(720.0)`, which is a window dimension, not a breakpoint,
    /// so banning the literal would fail on a correct tree.
    #[test]
    fn the_shell_has_one_width_breakpoint() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("ui_main.rs");
        let source = std::fs::read_to_string(&path).expect("read ui_main.rs");

        assert!(
            source.contains(concat!("LayoutClass::", "from_width(")),
            "ui_main.rs must derive its layout class from the router (D-28)"
        );

        // The needles are assembled so this scan's own source carries neither
        // whole, exactly as the scans above do.
        for retired in [
            concat!("available_width() ", "< 72"),
            concat!("viewport_rect().width() ", "<"),
        ] {
            assert!(
                !source.contains(retired),
                "ui_main.rs still carries the retired breakpoint comparison \
                 `{retired}`; panel mounting must come from LayoutClass alone (D-28)"
            );
        }
    }

    /// FOUND-08: one parser and one painter, both in `ui/diff.rs`.
    ///
    /// The needles are assembled from fragments so this scan's own source
    /// carries none of them whole, exactly as the scans above do. `ui/diff.rs`
    /// is the one allowed home; anything else that reintroduces the old
    /// vocabulary fails and names every offending `path:line`.
    #[test]
    fn only_the_diff_module_parses_patches() {
        let needles = [
            concat!("parse_", "unified"),
            concat!("render_", "diff"),
            concat!("Diff", "Line"),
            concat!("compact_", "context"),
        ];

        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let diff_module = src.join("ui").join("diff.rs");

        // Self-match gate: this module lives inside the tree it walks, so its
        // own source must carry zero whole needles.
        let scan_source =
            std::fs::read_to_string(src.join("ui").join("mod.rs")).expect("read ui/mod.rs");
        for needle in needles {
            assert_eq!(
                scan_source.matches(needle).count(),
                0,
                "ui/mod.rs carries its own needle `{needle}` whole — rebuild it with concat!"
            );
        }

        let mut offenders = Vec::new();
        for file in rs_files_under(&src) {
            if file == diff_module {
                continue;
            }
            let source = std::fs::read_to_string(&file).expect("read src source");
            for (index, line) in source.lines().enumerate() {
                if needles.iter().any(|needle| line.contains(needle)) {
                    offenders.push(format!("{}:{}: {}", file.display(), index + 1, line.trim()));
                }
            }
        }
        assert!(
            offenders.is_empty(),
            "only ui/diff.rs may parse or paint a patch; route this code through ui::diff:\n{}",
            offenders.join("\n")
        );
    }

    /// T-04-16: `handle_shortcuts` owns no submit key, and never consumes a
    /// shortcut it does not name.
    ///
    /// The composer owns Enter (`ui::composer::classify`, which matches exactly
    /// and only runs while the field draws). An `Enter` in this function means
    /// the global path came back: Cmd+Enter would send while the user is typing
    /// in the editor — the same key performing two actions.
    ///
    /// The second needle is the shortcut-consuming call: it matches
    /// *logically*, so a reintroduced arm could hide behind it rather than
    /// spelling out Enter. The palette's Cmd+K names its key and modifiers
    /// directly, so nothing here needs that form. Both needles are assembled
    /// from fragments so this scan's own source carries neither whole.
    #[test]
    fn no_enter_shortcut_in_handle_shortcuts() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("app.rs");
        let source = std::fs::read_to_string(&path).expect("read app.rs");

        let enter = concat!("Key::", "Enter");
        let shortcut = concat!("consume_", "shortcut");

        let scan_source = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("src")
                .join("ui")
                .join("mod.rs"),
        )
        .expect("read ui/mod.rs");
        for needle in [enter, shortcut] {
            assert_eq!(
                scan_source.matches(needle).count(),
                0,
                "ui/mod.rs carries its own needle `{needle}` whole — rebuild it with concat!"
            );
        }

        let start = source
            .find("fn handle_shortcuts")
            .expect("app.rs must still define handle_shortcuts");
        let rest = &source[start..];
        // The body ends at the next method at the same indentation. `find`
        // returns the first match, which is the `poll_all` doc comment's
        // neighbour — the signature, not a call inside this body.
        let end = rest.find("\n    fn ").unwrap_or(rest.len());
        let body = &rest[..end];

        assert!(
            !body.contains(enter),
            "handle_shortcuts handles Enter again — the submit shortcut belongs \
             to the composer, or Cmd+Enter sends while the user types in the editor \
             (T-04-16):\n{body}"
        );
        assert!(
            !body.contains(shortcut),
            "handle_shortcuts consumes a KeyboardShortcut again — a logical match \
             can swallow Enter from under the composer (T-04-16):\n{body}"
        );
    }

    /// The identifier plan 04-05 replaced, split so this file carries no whole
    /// needle.
    ///
    /// The single bool could not say *which* composer it meant: with two
    /// mounted session screens the last writer won, and both composers could
    /// take focus in the same frame. `FocusTarget`/`FocusRequest` is the
    /// replacement, and this scan is what keeps the old shape from returning —
    /// Phase 5 mounts the same composer twice and would reintroduce it first.
    fn retired_focus_needle() -> String {
        concat!("focus_", "composer").to_owned()
    }

    /// SESSION-05 / T-04-15: nothing under `src/` carries the retired focus bool.
    ///
    /// Rooted at `src/`, not `src/ui/`: four of the seven former writers lived
    /// outside `ui/` (`app.rs`, `ui_terminal.rs`, `ui_editor.rs`, `ui_main.rs`),
    /// so a `ui/`-rooted walk would miss most of the surface this replaced.
    ///
    /// The test's own name spells the needle differently on purpose: this
    /// module lives inside the tree it walks, so a name carrying the whole
    /// identifier would trip the self-match gate below and the scan could
    /// never pass on a compliant tree.
    #[test]
    fn no_retired_focus_bool_left() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let needle = retired_focus_needle();

        // Self-match gate: this module lives inside the tree it walks, so its
        // own source must carry zero whole needles.
        let scan_source =
            std::fs::read_to_string(src.join("ui").join("mod.rs")).expect("read ui/mod.rs");
        assert_eq!(
            scan_source.matches(&needle).count(),
            0,
            "the scan's own source must not contain the needle it searches for"
        );

        let mut visited = 0usize;
        let mut offenders = Vec::new();
        for file in rs_files_under(&src) {
            visited += 1;
            let source = std::fs::read_to_string(&file)
                .unwrap_or_else(|err| panic!("read {}: {err}", file.display()));
            for (index, line) in source.lines().enumerate() {
                if line.contains(&needle) {
                    offenders.push(format!("{}:{}: {}", file.display(), index + 1, line.trim()));
                }
            }
        }
        assert!(
            visited > 20,
            "the source walk visited only {visited} .rs files under src/ — the root \
             is wrong, so an empty offender list would prove nothing"
        );
        assert!(
            offenders.is_empty(),
            "focus is a one-shot `FocusRequest` with a target now; a single \
             composer bool cannot say which mounted view it means (T-04-15):\n{}",
            offenders.join("\n")
        );
    }

    /// The retired module's path, split so this file carries no whole needle.
    ///
    /// D-34: the module itself is gone, and FOUND-11's "migrated rather than
    /// duplicated" means a new path reference would reopen a second vocabulary.
    /// This scan is what makes the retirement permanent rather than a promise.
    fn retired_module_needle() -> String {
        concat!("components", "::").to_owned()
    }

    /// FOUND-11 / D-34: nothing under `src/` names the retired module's path.
    ///
    /// Rooted at `src/`, not `src/ui/`: eight of the ten migrated call sites
    /// lived outside `ui/`, so a `ui/`-rooted walk would have missed most of
    /// the migration surface. The allowlist is empty by construction — an
    /// allowlist without a plan that removes it is a permanent hole.
    #[test]
    fn no_components_module_references() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let needle = retired_module_needle();

        // Self-match gate: this module lives inside the tree it walks, so its
        // own source must carry zero whole needles. The needle is assembled
        // from `concat!` fragments above for exactly this reason.
        let scan_source =
            std::fs::read_to_string(src.join("ui").join("mod.rs")).expect("read ui/mod.rs");
        assert_eq!(
            scan_source.matches(&needle).count(),
            0,
            "the scan's own source must not contain the needle it searches for"
        );

        let mut visited = 0usize;
        let mut offenders = Vec::new();
        for file in rs_files_under(&src) {
            visited += 1;
            let source = std::fs::read_to_string(&file)
                .unwrap_or_else(|err| panic!("read {}: {err}", file.display()));
            for (index, line) in source.lines().enumerate() {
                if line.contains(&needle) {
                    offenders.push(format!("{}:{}: {}", file.display(), index + 1, line.trim()));
                }
            }
        }

        // A root that resolved to an empty directory would make the offender
        // list trivially empty; refuse that result loudly instead of passing.
        assert!(
            visited > 20,
            "the source walk visited only {visited} .rs files under src/ — the root \
             is wrong, so an empty offender list would prove nothing"
        );
        assert!(
            offenders.is_empty(),
            "the retired module path is a second component vocabulary; route this \
             code through ui/ instead:\n{}",
            offenders.join("\n")
        );
    }
}
