// SPDX-License-Identifier: AGPL-3.0-or-later
//! Agent chat focus mode: the same conversation, recomposed
//! (`docs/ui-design.md` §4.2).
//!
//! This route is a *recomposition* of what the session screen already paints,
//! and three rules keep it from becoming a second implementation:
//!
//! - **One painter (D-47).** The transcript is
//!   [`ClientApp::chat_items_ui`](crate::ui_session::ClientApp::chat_items_ui)
//!   over `chat_stream::items`, at [`Density::Compact`]. This module names no
//!   `StreamItem` and no `Part` variant, so it cannot grow a second walk.
//! - **Compact density changes spacing, not style (D-48).** Row gutters and the
//!   880 px column move; type scale, roles, colours and the composer do not.
//! - **The header is 44 px and reports only what resolves (D-45).** Share is
//!   absent because no share endpoint exists — never painted disabled.

use egui::{Frame, Label, Layout, Panel, RichText, ScrollArea, Stroke, Ui, vec2};

use crate::{
    app::ClientApp,
    theme::{Colors, space},
    ui::primitives,
    ui_session::Density,
};

/// The focus-mode header's height, `docs/ui-design.md` §4.2.
pub(crate) const HEADER_HEIGHT: f32 = 44.0;
/// The centred conversation column's maximum width, §4.2.
pub(crate) const COLUMN_MAX: f32 = 880.0;

impl ClientApp {
    /// The focus-mode body (`docs/ui-design.md` §4.2).
    ///
    /// The route owns the whole body and no new state: the transcript, the
    /// composer and the permission prompts are the session screen's own
    /// components, mounted at a second density inside a clamped column.
    pub(crate) fn agent_chat_route(&mut self, ui: &mut Ui) {
        let colors = crate::theme::colors(ui.ctx());
        if self.selected_session.is_none() {
            // The same fact the session route paints (D-24): focus mode never
            // invents a conversation to fill the frame.
            primitives::section_label(ui, "Agent chat", &colors);
            ui.label(
                RichText::new("No session is open.")
                    .small()
                    .color(colors.text_muted),
            );
            return;
        }

        self.focus_header(ui, &colors);

        // The clamp is computed, not delegated to `vertical_centered`: the pad
        // is the slack on one side, so the column's centre is the viewport's
        // centre at every width above 880 and it degrades to full width below it.
        //
        // The height is read *before* `ui.horizontal`, because that helper
        // allocates a row only `interact_size.y` tall: reading it inside the
        // closure would hand the column 24 pt and the transcript would paint a
        // single row.
        let available = ui.available_width();
        let height = ui.available_height();
        let column = available.min(COLUMN_MAX);
        let pad = ((available - column) * 0.5).max(0.0);
        ui.horizontal(|ui| {
            ui.add_space(pad);
            ui.allocate_ui_with_layout(
                vec2(column, height),
                Layout::top_down(egui::Align::Min),
                |ui| self.focus_column(ui, &colors),
            );
        });
    }

    /// The 44 px band above the column (D-45).
    ///
    /// Plan 05-02 fills it with the logo, the title and `context% · $cost`;
    /// this plan paints the emblem and the truncated title, and paints **no**
    /// Share control at all — a greyed control the backend cannot answer is the
    /// failure this milestone bans.
    fn focus_header(&self, ui: &mut Ui, colors: &Colors) {
        let title = self
            .session
            .session
            .as_ref()
            .or_else(|| self.selected_session_meta())
            .map_or_else(
                || "untitled session".to_owned(),
                |session| session.title.clone(),
            );
        // `show`, never `show_inside`: the latter is deprecated in egui 0.37 and
        // `-D warnings` compiles this module.
        Panel::top("smutje-focus-header")
            .exact_size(HEADER_HEIGHT)
            .frame(
                Frame::new()
                    .fill(colors.bg_panel)
                    .stroke(Stroke::new(1.0, colors.border)),
            )
            .show(ui, |ui| {
                // `horizontal_centered`, not `horizontal`: egui 0.37's
                // `horizontal` allocates a row only `spacing.interact_size.y`
                // tall (24 pt), so it sits at the top of the band and the
                // title's centre would be 12 pt in, not 22. `horizontal_centered`
                // allocates the band's full height and centres its items in it,
                // which is what makes the title's centre *the band's centre* —
                // the fact `the_focus_header_is_exactly_44_px` measures.
                ui.horizontal_centered(|ui| {
                    primitives::emblem(ui, 20.0);
                    ui.add_space(space::P8);
                    ui.add(
                        Label::new(
                            RichText::new(format!("# {title}"))
                                .monospace()
                                .color(colors.text),
                        )
                        .truncate(),
                    );
                });
            });
    }

    /// The column's contents: prompts and composer pinned to the bottom, the
    /// transcript above them.
    fn focus_column(&mut self, ui: &mut Ui, colors: &Colors) {
        // D-41: the prompt is chrome above the composer and outside the scroll
        // area, exactly as on the session screen — the same two functions, so
        // the submit path and the prompt path cannot fork.
        Panel::bottom(("focus-composer", self.selected_session)).show(ui, |ui| {
            self.permissions_ui(ui, colors);
            self.composer_ui(ui, colors);
        });

        // A distinct salt from the session screen's `("transcript", session_id)`:
        // two mounted views must not share one offset.
        //
        // `self.transcript` is deliberately neither read nor written. The
        // jump-to-latest overlay is the session screen's affordance, and this
        // view does not offer it: it always sticks to the newest row, which is
        // the whole point of a focus mode.
        let mut last_rect = None;
        ScrollArea::vertical()
            .id_salt(("focus-transcript", self.selected_session))
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let items = crate::chat_stream::items(&self.session);
                self.chat_items_ui(ui, &items, Density::Compact, colors, &mut last_rect);
                // Keep the last row clear of the composer edge, at this route's
                // density.
                ui.add_space(Density::Compact.row_gap());
            });
    }
}

#[cfg(test)]
mod tests {
    use egui::vec2;

    use super::*;
    use crate::{
        router::Screen,
        theme::{ThemeChoice, size},
        ui::{
            fixtures,
            test_harness::{Capture, Harness},
        },
    };

    const DESKTOP: egui::Vec2 = vec2(1440.0, 900.0);
    const PHONE: egui::Vec2 = vec2(390.0, 844.0);

    /// Renders `fixture` on the focus route through one harness pass-set.
    fn focus(fixture: &fixtures::Fixture, size: egui::Vec2) -> Capture {
        Harness::render(fixture, Screen::AgentChat, size, ThemeChoice::Dark)
    }

    /// D-47's visible half: the focus route paints the same rows the session
    /// route paints, from the same `chat_stream::items` call, at a second
    /// density.
    ///
    /// What this catches: a focus route that paints a title, a column or a
    /// composer but no transcript — and a compact density that loses a row
    /// type the session screen draws. The strings are the user's line, the
    /// agent's paragraph and the `read` row's target, so prose and tool rows
    /// are both required.

    #[test]
    fn the_focus_route_paints_the_same_prose_and_tool_rows() {
        let session = Harness::render(
            &fixtures::mid_stream(),
            Screen::Session,
            DESKTOP,
            ThemeChoice::Dark,
        );
        let focus_capture = focus(&fixtures::mid_stream(), DESKTOP);
        for signature in [
            "Add retries to the push path.",
            "I'll wrap push() in a retry with exponential backoff.",
            "crates/sync/src/push.rs",
        ] {
            session.assert_drew("mid_stream Session 1440×900", 1, &[signature]);
            focus_capture.assert_drew("mid_stream AgentChat 1440×900", 1, &[signature]);
        }
    }

    /// §4.2: the conversation column is clamped to 880 px and centred in the
    /// space the route owns.
    ///
    /// What this catches: a column that stretches with the window (the composer
    /// would be ~1400 px wide) and a column that is not centred (a stray left
    /// panel, or a pad applied twice). The centre is asserted against the
    /// viewport, because this plan's route has no sidebar yet — plan 05-02
    /// replaces that half with the sidebar-relative form.
    #[test]
    fn the_focus_column_is_clamped_and_centred() {
        let capture = focus(&fixtures::mid_stream(), DESKTOP);
        let composer = capture
            .rect_of("Message")
            .expect("the composer's TextInput must be addressable as \"Message\"");
        assert!(
            composer.width() <= COLUMN_MAX + 1.0,
            "the column must be clamped to {COLUMN_MAX} px, got a {} px composer",
            composer.width()
        );
        assert!(
            composer.width() >= COLUMN_MAX * 0.85,
            "the clamp must not leave a sliver: the composer is {} px of {COLUMN_MAX}",
            composer.width()
        );
        assert!(
            (composer.center().x - DESKTOP.x / 2.0).abs() <= 40.0,
            "the column must be centred in the viewport: composer centre x is {} against {}",
            composer.center().x,
            DESKTOP.x / 2.0
        );
    }

    /// D-30: the session route still paints the roomy card, with nothing to
    /// click.
    ///
    /// What this catches: the compact collapse leaking into the session route
    /// through a defaulted density. The patch line is unique to `diff_card`'s
    /// live diff, so only the expanded card body can paint it.
    #[test]
    fn the_session_route_keeps_its_roomy_card() {
        let capture = Harness::render(
            &fixtures::diff_card(),
            Screen::Session,
            DESKTOP,
            ThemeChoice::Dark,
        );
        assert!(
            capture
                .texts
                .iter()
                .any(|text| text.contains("retry_forever();")),
            "the session route must paint the card's body without a click: {:?}",
            capture.texts
        );
    }

    /// D-49/D-50: compact density collapses the card to one line, and clicking
    /// that line paints the *existing* card in place.
    ///
    /// What this catches: a collapsed row that is not a hit target (the
    /// `label_center` below would return `None` and name it), a summary that
    /// hides the counts, and an expand that paints a second component instead
    /// of the session screen's own. One `Harness` throughout, because the open
    /// state lives in egui memory and a fresh harness would forget it.
    #[test]
    fn a_click_on_a_collapsed_row_expands_the_full_component() {
        let mut app = fixtures::diff_card().app();
        app.router.go(Screen::AgentChat);
        let mut harness = Harness::new(DESKTOP, ThemeChoice::Dark);

        let collapsed = harness.settle(|ui| app.frame_ui(ui));
        assert!(
            !collapsed
                .texts
                .iter()
                .any(|text| text.contains("retry_forever();")),
            "a collapsed card must not paint its body: {:?}",
            collapsed.texts
        );
        assert!(
            collapsed.texts.iter().any(|text| text == "+4 −1"),
            "the collapsed line must show the live diff's counts: {:?}",
            collapsed.texts
        );

        let row = collapsed
            .label_center("Expand edit crates/sync/src/push.rs")
            .unwrap_or_else(|| {
                panic!(
                    "the collapsed row is not a clickable control: {:?}",
                    collapsed.texts
                )
            });
        let expanded = harness.click(row, |ui| app.frame_ui(ui));
        assert!(
            expanded
                .texts
                .iter()
                .any(|text| text.contains("retry_forever();")),
            "a click on the collapsed row must paint the full component in place: {:?}",
            expanded.texts
        );

        let collapse = expanded
            .label_center("Collapse edit crates/sync/src/push.rs")
            .unwrap_or_else(|| {
                panic!(
                    "the expanded row must offer the inverse action: {:?}",
                    expanded.texts
                )
            });
        let collapsed_again = harness.click(collapse, |ui| app.frame_ui(ui));
        assert!(
            !collapsed_again
                .texts
                .iter()
                .any(|text| text.contains("retry_forever();")),
            "a second click must put the component away again: {:?}",
            collapsed_again.texts
        );
    }

    /// The focus route paints no control that would act on a panel it does not
    /// mount.
    ///
    /// A toggle that paints `active` for an unmounted panel is a button that
    /// lies about state: `LEFT`/`RIGHT`/`TERM` each flip a persisted flag (and
    /// `TERM` fetches terminals) for a panel this route has already dropped, and
    /// each mobile tab flips `mobile_tab` for a panel it mounts none of.
    ///
    /// The assertion is on **painted text**, not on `rect_of`: the top bar's
    /// view buttons carry their hint as the accessible name
    /// (`top_bar.rs`'s `response.widget_info`), so `rect_of("LEFT")` is `None`
    /// even on a route where the button is drawn. The text is the falsifiable
    /// half. `SET` stays, because it acts on this route.
    #[test]
    fn the_focus_route_paints_no_panel_toggles() {
        let desktop = focus(&fixtures::mid_stream(), DESKTOP);
        for label in ["LEFT", "RIGHT", "TERM"] {
            assert!(
                !desktop.texts.iter().any(|text| text == label),
                "the focus route must not paint the {label} toggle: {:?}",
                desktop.texts
            );
            assert!(
                desktop.rect_of(label).is_none(),
                "the focus route must not mount a node named {label}"
            );
        }
        assert!(
            desktop.texts.iter().any(|text| text == "SET"),
            "SET acts on this route and must stay: {:?}",
            desktop.texts
        );

        let phone = focus(&fixtures::mid_stream(), PHONE);
        for label in ["Sessions", "Chat", "Files"] {
            assert!(
                !phone.texts.iter().any(|text| text == label),
                "the phone focus route must not paint the {label} tab: {:?}",
                phone.texts
            );
            assert!(
                phone.rect_of(label).is_none(),
                "the phone focus route must not mount a node named {label}"
            );
        }
    }

    /// D-41 in focus mode: a pending prompt is chrome **above** the composer.
    ///
    /// What this catches: a prompt scrolled into the transcript (it would
    /// disappear with the history) and a prompt painted below the input. The
    /// session screen's own proof, `the_permission_answer_settles_the_card`,
    /// renders `Screen::Session`, so it cannot be this route's evidence.
    #[test]
    fn a_permission_prompt_paints_above_the_composer_in_focus_mode() {
        let capture = focus(&fixtures::permission_pending(), DESKTOP);
        capture.assert_drew(
            "permission_pending AgentChat 1440×900 Dark",
            1,
            &["Run the test suite?", "bash"],
        );
        let allow = capture
            .rect_of("Allow once")
            .expect("the prompt's allow button must be in the frame");
        let input = capture
            .rect_of("Message")
            .expect("the composer's TextInput must be in the frame");
        assert!(
            allow.bottom() <= input.top(),
            "the prompt must sit above the composer, not below or inside it: \
             allow bottom {} vs input top {}",
            allow.bottom(),
            input.top()
        );
    }

    /// D-45/§4.2: the header band is exactly 44 px, measured rather than
    /// contained.
    ///
    /// What this catches: a header that grew to 60 px. A containment assertion
    /// (`band.contains(title)`) would pass for any header up to the band's own
    /// slack; asserting the title's centre against
    /// `TOP_BAR + the central panel's inner margin + header height / 2` fails by
    /// 8 pt on a 60 px header. The title's centre *is* the band's centre because
    /// the header body fills the band and centres its items in it —
    /// `horizontal_centered`, not `horizontal`, which would sit the row at the
    /// band's top.
    #[test]
    fn the_focus_header_is_exactly_44_px() {
        // §4.2's number restated here on purpose: a test whose expectation is
        // derived from `HEADER_HEIGHT` follows the constant wherever it goes, so
        // it could never catch the constant itself drifting to 60. The literal
        // is the design's, and this is the one place that says so.
        const DESIGN_HEADER: f32 = 44.0;
        assert_eq!(
            HEADER_HEIGHT, DESIGN_HEADER,
            "docs/ui-design.md §4.2 makes the header 44 px"
        );

        let capture = focus(&fixtures::mid_stream(), DESKTOP);
        let title = capture
            .rect_of("# Fix sync push retries")
            .expect("the header's title must be painted");
        let band_top = size::TOP_BAR + space::P12;
        let expected = band_top + DESIGN_HEADER / 2.0;
        assert!(
            (title.center().y - expected).abs() <= 4.0,
            "the header must be {DESIGN_HEADER} px tall (band top {band_top}, expected \
             title centre {expected}), measured {}",
            title.center().y
        );
    }

    /// D-47: the focus route paints rows and names no row.
    ///
    /// `paint_item`/`tool_run_ui` are private to `ui_session`, so a second walk
    /// would have to re-match `StreamItem` variants here; this scan is the alarm
    /// for exactly that. The needles are built from fragments so this module —
    /// which is inside the tree it reads — does not count itself.
    #[test]
    fn the_focus_route_matches_no_stream_item_variant() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("ui_agent_chat.rs");
        let source = std::fs::read_to_string(&path).expect("read ui_agent_chat.rs");
        for needle in [concat!("StreamItem", "::"), concat!("Part", "::")] {
            assert!(
                !source.contains(needle),
                "{} must not paint a row itself: found {needle:?} — the item walk belongs to \
                 ui_session::chat_items_ui (D-47)",
                path.display()
            );
        }
        assert!(
            source.contains(concat!("chat_items_ui", "(")),
            "the focus route must paint through ui_session::chat_items_ui"
        );
    }

    /// D-44/D-27: the session header opens focus mode, Escape leaves the route
    /// alone, and the breadcrumb is the only way back.
    ///
    /// Both widths, because the `FOCUS` control carries the 44 px phone floor
    /// and a control that is present but unreachable at 390 would still satisfy
    /// a desktop-only test. The palette entry (`PaletteActionKind::AgentChat`)
    /// is the second entry point and is already covered by `ui_main::tests`; it
    /// is named here rather than duplicated.
    #[test]
    fn focus_mode_opens_from_the_session_header_and_escape_does_not_close_it() {
        for size in [DESKTOP, PHONE] {
            let mut app = fixtures::mid_stream().app();
            app.router.go(Screen::Session);
            let mut harness = Harness::new(size, ThemeChoice::Dark);

            let capture = harness.settle(|ui| app.frame_ui(ui));
            let focus = capture.label_center("Focus mode").unwrap_or_else(|| {
                panic!(
                    "{}×{}: the session header carries no focus control: {:?}",
                    size.x, size.y, capture.texts
                )
            });
            harness.click(focus, |ui| app.frame_ui(ui));
            assert_eq!(
                app.router.screen(),
                Screen::AgentChat,
                "{}×{}: the header control must open focus mode",
                size.x,
                size.y
            );

            harness.press(egui::Key::Escape, |ui| app.frame_ui(ui));
            assert_eq!(
                app.router.screen(),
                Screen::AgentChat,
                "{}×{}: Escape must not close focus mode — it never navigates (D-27, D-44)",
                size.x,
                size.y
            );
        }

        // The crumb before the current page is the session the route was opened
        // from (`Router::crumb_target`), so it is the one exit.
        let mut app = fixtures::mid_stream().app();
        app.router.go(Screen::AgentChat);
        let mut harness = Harness::new(DESKTOP, ThemeChoice::Dark);
        let capture = harness.settle(|ui| app.frame_ui(ui));
        let crumb = capture
            .label_center("Fix sync push retries")
            .unwrap_or_else(|| panic!("the session crumb is missing: {:?}", capture.texts));
        harness.click(crumb, |ui| app.frame_ui(ui));
        assert_eq!(
            app.router.screen(),
            Screen::Session,
            "the breadcrumb is the only way back (D-25)"
        );
    }
}
