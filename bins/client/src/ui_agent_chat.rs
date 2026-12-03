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
    reducer::LiveDiff,
    router::LayoutClass,
    theme::{self, Colors, space},
    ui::{chat_sidebar, primitives},
    ui_session::Density,
};

/// The focus-mode header's height, `docs/ui-design.md` §4.2.
pub(crate) const HEADER_HEIGHT: f32 = 44.0;
/// The centred conversation column's maximum width, §4.2.
pub(crate) const COLUMN_MAX: f32 = 880.0;
/// The fact sheet's width as a right panel at Desktop, §4.2.
pub(crate) const SIDEBAR_WIDTH: f32 = 300.0;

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

        // The one reported half of `LSP and MCP`: the server answers for MCP, so
        // this route needs the list on first paint. `ensure_mcp_loaded` is a
        // no-op after the first request, so the frame loop never re-fetches.
        self.ensure_mcp_loaded();

        // One computation of the denominator (D-45): the header figure and the
        // Context section read the same window, resolved from the **last call's**
        // tokens (`last_usage`), so the two can never disagree about the same
        // session — and never divide a session sum by one model's window.
        let window = chat_sidebar::model_window(
            self.models(),
            &self.session.last_usage,
            self.selected_model_row().as_deref(),
            self.session.last_model.as_deref(),
        );
        self.focus_header(ui, &colors, window);

        // The sheet's three answerable sections. Everything here is read, never
        // fetched: the phase boundary is "nothing new is fetched", and each
        // source that has not loaded becomes `not reported` rather than a
        // request fired from a route that is only supposed to report.
        let device_label = self
            .session
            .executor
            .as_ref()
            .and_then(|status| status.device_id)
            .or_else(|| {
                self.session
                    .session
                    .as_ref()
                    .and_then(|session| session.executor_device_id)
            })
            .or_else(|| {
                self.selected_session_meta()
                    .and_then(|session| session.executor_device_id)
            })
            .map(|id| {
                self.settings_data
                    .devices
                    .as_ref()
                    .and_then(|devices| devices.iter().find(|device| device.id == id))
                    .map_or_else(|| short_device_id(&id), |device| device.name.clone())
            });
        // `BTreeMap::values()` is path order, which is the order the rows are
        // painted in — no second sort, and no order that differs per frame.
        let diffs: Vec<&LiveDiff> = self.session.live_diffs.values().collect();
        let sidebar = chat_sidebar::ChatSidebar::new(
            // The live context is the last call's; the money is the session's.
            chat_sidebar::context_rows(
                self.session.last_usage.total_tokens(),
                self.session.usage.cost_usd,
                window,
            ),
            chat_sidebar::running_rows(
                device_label.as_deref(),
                self.session.executor.as_ref().map(|status| status.state),
            ),
            // MCP comes from the same list the session's `MCP` tab reads; LSP
            // has no endpoint and the builder keeps its half words-only.
            chat_sidebar::lsp_mcp_rows(self.mcp.servers.as_deref()),
            chat_sidebar::modified_rows(&diffs),
        );

        // D-54: at Desktop the sheet is a right panel; below it, it stacks under
        // the conversation inside the page scroll. The class is the shell's own
        // derivation (D-28), never a second breakpoint.
        let layout = LayoutClass::from_width(ui.ctx().viewport_rect().width());
        let stacked_sidebar = if layout == LayoutClass::Desktop {
            // Created *before* the column: taking the 300 px here is what
            // confines the composer to the space the panel leaves, so the two
            // are beside each other rather than on top of one another.
            Panel::right("smutje-focus-side")
                .exact_size(SIDEBAR_WIDTH)
                .frame(
                    Frame::new()
                        .fill(colors.bg_panel)
                        .stroke(Stroke::new(1.0, colors.border))
                        .inner_margin(theme::margin(space::P12)),
                )
                .show(ui, |ui| sidebar.show(ui, &colors));
            None
        } else {
            Some(sidebar)
        };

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
                |ui| self.focus_column(ui, &colors, stacked_sidebar),
            );
        });
    }

    /// The 44 px band above the column (D-45).
    ///
    /// It carries the logo, the truncated `# title` and exactly one figure:
    /// `42% · $0.210` when both halves resolve, `context not reported` when
    /// either does not. The two halves come from two accumulators (05-07): the
    /// percentage is the **last call's** tokens over the model that made them,
    /// the money is the **session's** cumulative spend. It paints **no** Share
    /// control at all — no share endpoint exists, so a control would be a
    /// greyed promise this milestone bans (D-45). The temptation to add a Share
    /// icon lives exactly here.
    fn focus_header(&self, ui: &mut Ui, colors: &Colors, window: Option<u64>) {
        let title = self
            .session
            .session
            .as_ref()
            .or_else(|| self.selected_session_meta())
            .map_or_else(
                || "untitled session".to_owned(),
                |session| session.title.clone(),
            );
        // Two accumulators, one figure: the percentage is the last call's
        // context, the money is the session's spend (05-07).
        let figure = chat_sidebar::context_label(
            self.session.last_usage.total_tokens(),
            self.session.usage.cost_usd,
            window,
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
                    // The figure sits at the band's trailing edge and takes the
                    // room the title left, so a long title truncates instead of
                    // pushing the figure out of the band (D-55).
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(figure).small().color(colors.text_muted));
                    });
                });
            });
    }

    /// The column's contents: prompts and composer pinned to the bottom, the
    /// transcript above them.
    ///
    /// `stacked_sidebar` is `Some` below Desktop, where the fact sheet is
    /// painted at the end of this scroll area so one scroll reaches both the
    /// conversation and the sheet (D-54). At Desktop the panel has already been
    /// mounted beside the column and the sheet arrives as `None`.
    fn focus_column(
        &mut self,
        ui: &mut Ui,
        colors: &Colors,
        stacked_sidebar: Option<chat_sidebar::ChatSidebar>,
    ) {
        Panel::bottom(("focus-composer", self.selected_session)).show(ui, |ui| {
            // §4.2's live status line. It is **chrome, not a row**: it is not a
            // `StreamItem`, so the item walk and D-47's scan are untouched, and
            // the session screen keeps its own header facts. It sits above the
            // prompts because a pending permission makes the session
            // `WaitingForPermission`, which alone silences `in_flight` — the two
            // can never co-exist, and the order keeps the line next to the
            // transcript it describes.
            if let Some(call) = crate::chat_stream::in_flight(&self.session) {
                activity_line(
                    ui,
                    &activity_label(call.tool, call_target(call.input)),
                    colors,
                );
                ui.add_space(space::P4);
            }
            // D-41 was superseded upstream (2026-11-26): a prompt is a
            // transcript row anchored where it interrupted, so this route
            // paints it through the same item walk as the session screen. The
            // composer is the only chrome pinned here.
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
        let mut answers: Vec<(String, smutje_protocol::PermissionDecision)> = Vec::new();
        let mut revealed = None;
        let mut revealed_is_last = false;
        ScrollArea::vertical()
            .id_salt(("focus-transcript", self.selected_session))
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let items = crate::chat_stream::items(&self.session);
                self.chat_items_ui(
                    ui,
                    &items,
                    Density::Compact,
                    colors,
                    &mut last_rect,
                    &mut answers,
                    None,
                    &mut revealed,
                    &mut revealed_is_last,
                );
                // Keep the last row clear of the composer edge, at this route's
                // density.
                ui.add_space(Density::Compact.row_gap());
                // D-54: below Desktop the sheet wraps under the conversation
                // inside this one scroll area, so both are reachable by
                // scrolling. A toggle would be a second navigation vocabulary
                // beside the breadcrumb, and omitting the sheet would lose the
                // sparse state CHAT-05 asks for at phone width.
                if let Some(sidebar) = stacked_sidebar {
                    ui.separator();
                    ui.add_space(space::P16);
                    sidebar.show(ui, colors);
                }
            });

        // Dispatch what the pass picked after the area has let `self` go, the
        // same seam the session route uses: the painter takes `&self`, so the
        // answer posts here, in the frame the click landed on.
        if let Some(session_id) = self.selected_session {
            for (request_id, decision) in answers {
                self.answer_permission(session_id, &request_id, decision);
            }
        }
    }
}

/// The device's own id, shortened, when the device list has not been loaded.
///
/// A real fact beats `not reported` here: the executor named a device, so the id
/// is what we know. The name arrives with the device list, and this route
/// fetches nothing (the phase boundary).
fn short_device_id(id: &smutje_protocol::DeviceId) -> String {
    id.to_string().chars().take(8).collect()
}

/// The call's own target, or `None` when its input carries none (D-56).
///
/// Deliberately **not** `ui_session::tool_target`, which falls back to the
/// tool's own name: that fallback would turn an opaque input into
/// `Writing edit…`, a path the input never carried.
#[must_use]
fn call_target(input: &serde_json::Value) -> Option<&str> {
    const KEYS: [&str; 4] = ["path", "filePath", "command", "pattern"];
    KEYS.iter()
        .find_map(|key| input.get(*key).and_then(serde_json::Value::as_str))
        .filter(|value| !value.trim().is_empty())
}

/// The live status line's sentence (D-56, §4.2).
///
/// The write family and `read` name what they act on; a shell call is named by
/// its tool, because its command line is long, changes as the agent retries,
/// and the design's own copy reads "Running bash…". Everything else, and any
/// call whose input carries no usable target, falls back to the tool's name —
/// never to a path derived from anywhere else.
#[must_use]
pub(crate) fn activity_label(tool: &str, target: Option<&str>) -> String {
    match tool {
        "edit" | "write" | "multiedit" | "patch" => match target {
            Some(path) => format!("Writing {path}…"),
            None => format!("Running {tool}…"),
        },
        "read" => match target {
            Some(path) => format!("Reading {path}…"),
            None => "Running read…".to_owned(),
        },
        _ => format!("Running {tool}…"),
    }
}

/// Paints the line through the component the client already owns (D-56).
///
/// [`live_status`](crate::ui::message::live_status) **is** the live status line
/// in this codebase — "A live status line with a pulsing dot"
/// (`ui/message.rs:123-135`), drawn by the gallery and, until now, by nothing
/// else. A second renderer here would be exactly the fork this phase exists to
/// prevent (D-47), so the row is that function and not a copy of it: it paints
/// the accent circle and the sentence in one call, which is what makes a dot
/// without a word unreachable.
///
/// `phase` is a constant. §4.2 draws the dot pulsing; motion is A11Y-05's
/// (Phase 9) and this is the parameter reduced motion will drive. `0.25` is
/// deliberately not `0.0`: the component's alpha is
/// `0.45 + 0.55 * |sin(phase * TAU)|`, so `0.25` lands on full accent — the
/// static dot §4.2 asks for — while `0.0` would paint the dimmest phase (45 %)
/// and read as a disabled control.
///
/// An empty label returns early: the component would still paint the circle,
/// and a circle with no sentence is precisely the claim §1 forbids.
pub(crate) fn activity_line(ui: &mut Ui, label: &str, colors: &Colors) {
    if label.trim().is_empty() {
        return;
    }
    crate::ui::message::live_status(ui, label, 0.25, colors);
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, Utc};
    use egui::vec2;
    use serde_json::json;
    use smutje_protocol::{
        EventPayload, Message, MessageId, MessageRole, ModelInfo, Part, PartId, SessionStatus,
        TokenUsage,
    };
    use uuid::Uuid;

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
    /// space the sheet leaves.
    ///
    /// What this catches: a column that stretches with the window (the composer
    /// would be ~1400 px wide) and a column that is not centred in its own
    /// area (a pad applied twice, a second panel still mounted on the left, or
    /// the sheet mounted after the column so it is drawn on top of it instead
    /// of beside it).
    ///
    /// The 40 px tolerance is stated as 40 on purpose. With a 300 px right
    /// panel the column's centre and the viewport's centre differ by 150 px, so
    /// any layout that lost the panel (centre 720), kept the shell's left panel
    /// (centre ≈ 690) or applied the pad twice (centre ≈ 840) lands far outside
    /// it. The central panel's `P12` margin and the panel's own `P12` inner
    /// margin are the only slack left, which is why the bound is not tighter.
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

        // The sheet's own heading is the panel's left edge plus its `P12` inner
        // margin, so half of it is the centre of the space the column inhabits.
        let sidebar_left = capture
            .rect_of("CONTEXT")
            .expect("the sidebar's CONTEXT heading must be painted at Desktop")
            .left();
        assert!(
            (composer.center().x - sidebar_left / 2.0).abs() <= 40.0,
            "the column must be centred in the space the sheet leaves: composer \
             centre x is {} against half the sheet's left edge {}",
            composer.center().x,
            sidebar_left / 2.0
        );
    }

    /// D-54/D-55: beside the column at Desktop, under it below 900 px.
    ///
    /// What this catches: a sheet painted *over* the column (it would start
    /// before the composer's right edge at Desktop), a sheet left off the frame
    /// at phone width (the panel form would put it at x ≈ 90 with a 90 px
    /// column, and the wheel would never find it), and a phone layout that
    /// opened a second column instead of wrapping (the sheet's left would be
    /// its panel x rather than the conversation's gutter).
    #[test]
    fn the_sidebar_sits_right_of_the_column_at_desktop_and_below_it_at_phone() {
        let desktop = focus(&fixtures::mid_stream(), DESKTOP);
        let composer = desktop
            .rect_of("Message")
            .expect("the desktop composer must be in the frame");
        let sidebar_left = desktop
            .rect_of("CONTEXT")
            .expect("the sheet must be painted at Desktop")
            .left();
        assert!(
            sidebar_left > composer.right(),
            "at Desktop the sheet is a right panel beside the column, not over it: \
             sheet left {sidebar_left} against composer right {}",
            composer.right()
        );

        let mut app = fixtures::mid_stream().app();
        app.router.go(Screen::AgentChat);
        let mut harness = Harness::new(PHONE, ThemeChoice::Dark);
        let capture = wheel_until_sidebar(&mut harness, &mut app, PHONE);
        let composer = capture
            .rect_of("Message")
            .expect("the phone composer must stay in the frame");
        let sidebar_left = capture
            .rect_of("CONTEXT")
            .expect("scrolling to the bottom must reach the sheet at 390 px")
            .left();
        assert!(
            (sidebar_left - composer.left()).abs() <= 40.0,
            "at 390 px the sheet wraps below the conversation at the same gutter, \
             not into a second column: sheet left {sidebar_left} against composer \
             left {}",
            composer.left()
        );
    }

    /// Renders `app` on the focus route and scrolls until the sheet's heading is
    /// on screen.
    ///
    /// The sheet is the last content in the scroll area, so `stick_to_bottom`
    /// usually opens on it; the wheel is the fallback for a viewport short enough
    /// that the sheet starts above it. It scrolls *up* (a positive y delta),
    /// because the sheet begins the last block of content.
    fn wheel_until_sidebar(
        harness: &mut Harness,
        app: &mut ClientApp,
        size: egui::Vec2,
    ) -> Capture {
        let frame = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let mut capture = harness.settle(|ui| app.frame_ui(ui));
        for _ in 0..8 {
            if let Some(rect) = capture.rect_of("CONTEXT")
                && rect.width() > 0.0
                && frame.contains(rect.center())
            {
                break;
            }
            capture = harness.wheel(
                egui::pos2(size.x * 0.5, size.y * 0.4),
                egui::vec2(0.0, 400.0),
                |ui| app.frame_ui(ui),
            );
        }
        capture
    }

    /// D-51/D-52: the sheet's five sections ship at Compact too, and the shell's
    /// context strip and its overlay drawer do not paint on this route.
    ///
    /// The premise is asserted in the same test, on the route that *does* mount
    /// the panel: at 800×900 with `context_overlay_open` seeded true,
    /// `Screen::Session` paints the strip and the drawer. Without that half the
    /// absence below could pass because nothing was ever drawn there — the
    /// drawer is seeded open precisely so its suppression can fail.
    #[test]
    fn the_compact_focus_frame_stacks_and_paints_no_context_strip() {
        const COMPACT: egui::Vec2 = vec2(800.0, 900.0);
        assert_eq!(
            LayoutClass::from_width(COMPACT.x),
            LayoutClass::Compact,
            "800 px must be the Compact class this case is about"
        );

        let mut session = fixtures::mid_stream().app();
        session.context_overlay_open = true;
        session.router.go(Screen::Session);
        let premise = Harness::new(COMPACT, ThemeChoice::Dark).settle(|ui| session.frame_ui(ui));
        assert!(
            premise.rect_of("FILES").is_some(),
            "the premise: at 800 px the session route mounts the context strip: {:?}",
            premise.texts
        );
        assert!(
            premise.rect_of("TODO").is_some(),
            "the premise: with context_overlay_open seeded true the drawer paints on a \
             route that mounts it, so its absence on AgentChat is suppression: {:?}",
            premise.texts
        );

        let mut app = fixtures::mid_stream().app();
        app.context_overlay_open = true;
        app.router.go(Screen::AgentChat);
        let mut harness = Harness::new(COMPACT, ThemeChoice::Dark);
        let capture = wheel_until_sidebar(&mut harness, &mut app, COMPACT);

        for label in ["FILES", "EDITOR", "DIFF", "JJ", "TODO"] {
            assert!(
                capture.rect_of(label).is_none(),
                "the focus route at 800×900 must mount no context strip or drawer, \
                 found the {label} control: {:?}",
                capture.texts
            );
            assert!(
                !capture.texts.iter().any(|text| text == label),
                "the focus route at 800×900 must paint no {label} label: {:?}",
                capture.texts
            );
        }

        // Compact stacks like Phone: the sheet wraps below the conversation at
        // the column's own gutter rather than opening a second column.
        let composer = capture
            .rect_of("Message")
            .expect("the compact composer must stay in the frame");
        let sidebar_left = capture
            .rect_of("CONTEXT")
            .expect("the sheet must be reachable at 800×900 by scrolling")
            .left();
        assert!(
            (sidebar_left - composer.left()).abs() <= 40.0,
            "at 800 px the sheet stacks under the conversation: sheet left \
             {sidebar_left} against composer left {}",
            composer.left()
        );

        // "No strip" is not "no route": the conversation and the composer are
        // still this screen's content.
        capture.assert_drew(
            "mid_stream AgentChat 800×900 Compact",
            1,
            &["# Fix sync push retries"],
        );
        assert!(
            capture.rect_of("Message").is_some(),
            "the compact focus route must still paint the composer input: {:?}",
            capture.texts
        );
    }

    /// D-45: one figure, and it is a measurement or the absence.
    ///
    /// What this catches: `0%` for a session that has spent nothing, a
    /// percentage with no window behind it, and a header that keeps a stale
    /// figure after the data goes away.
    #[test]
    fn the_focus_header_reports_context_or_says_it_is_not_reported() {
        // Seeded inline rather than in `fixtures.rs`: the fixture set is plan
        // 05-04's surface, and this state is one test's.
        let mut app = fixtures::mid_stream().app();
        app.settings_data.models = Some(vec![ModelInfo {
            provider: "anthropic".into(),
            id: "claude-sonnet-4".into(),
            name: "Sonnet 4".into(),
            context_window: 200_000,
            max_output_tokens: 8_192,
            supports_tools: true,
            supports_reasoning: true,
            cost: None,
        }]);
        let Some(session) = app.session.session.as_mut() else {
            panic!("mid_stream opens a session");
        };
        session.model = Some("anthropic/claude-sonnet-4".into());
        app.session.apply(EventPayload::Usage {
            model: "anthropic/claude-sonnet-4".into(),
            usage: TokenUsage {
                input_tokens: 70_000,
                output_tokens: 14_000,
                cost_usd: Some(0.21),
            },
        });
        app.router.go(Screen::AgentChat);
        let resolved = Harness::new(DESKTOP, ThemeChoice::Dark).settle(|ui| app.frame_ui(ui));
        resolved.assert_drew(
            "mid_stream AgentChat with a resolved window",
            1,
            &["42% · $0.210", "# Fix sync push retries"],
        );
        // The figure must be *the band's*, not the Context section's: the same
        // session paints `42% of window` below, so a substring search alone
        // could pass with a header that printed nothing. The node's rect is what
        // says which one this is.
        let band_top = size::TOP_BAR + space::P12;
        let figure = resolved
            .rect_of("42% · $0.210")
            .expect("the header's figure must be a painted label");
        assert!(
            figure.top() >= band_top - 1.0 && figure.bottom() <= band_top + HEADER_HEIGHT + 1.0,
            "the figure belongs to the {HEADER_HEIGHT} px header band (top {band_top}), \
             measured {figure:?}"
        );

        // The untouched fixture has no model list and no usage event: the same
        // route must say so rather than print a number.
        let absent = focus(&fixtures::mid_stream(), DESKTOP);
        absent.assert_drew(
            "mid_stream AgentChat without a window",
            1,
            &["context not reported"],
        );
        for text in &absent.texts {
            assert!(
                !text.contains('%'),
                "a frame with no usage event and no model list must print no \
                 percentage at all: {text:?}"
            );
        }
        // `rect_of` keeps the topmost match, and the header sits above the
        // sheet, so this is the header's own copy of the words.
        let words = absent
            .rect_of("context not reported")
            .expect("the header must say the figure is not reported");
        assert!(
            words.top() >= band_top - 1.0 && words.bottom() <= band_top + HEADER_HEIGHT + 1.0,
            "the absence must be said in the header band, not only in the sheet: \
             measured {words:?}"
        );
    }

    /// 05-07: the header's two halves come from two accumulators, and say so.
    ///
    /// What this catches: one accumulator driving both halves — the defect that
    /// printed the session sum as occupancy. Two calls, A then B on a second
    /// model: the percentage must be B's 5 000 over B's 100 000 window, while
    /// the money must stay the session's `$0.71`. A header reading the session
    /// sum prints `89%`; one reading the last call's cost prints `$0.500`.
    #[test]
    fn the_focus_header_keeps_the_cumulative_cost_while_the_percentage_tracks_the_last_call() {
        let mut app = fixtures::mid_stream().app();
        app.settings_data.models = Some(vec![
            ModelInfo {
                provider: "anthropic".into(),
                id: "claude-sonnet-4".into(),
                name: "Sonnet 4".into(),
                context_window: 200_000,
                max_output_tokens: 8_192,
                supports_tools: true,
                supports_reasoning: true,
                cost: None,
            },
            ModelInfo {
                provider: "openai".into(),
                id: "gpt-5".into(),
                name: "GPT-5".into(),
                context_window: 100_000,
                max_output_tokens: 8_192,
                supports_tools: true,
                supports_reasoning: true,
                cost: None,
            },
        ]);
        let Some(session) = app.session.session.as_mut() else {
            panic!("mid_stream opens a session");
        };
        // The session row still names A: the figure must follow `last_model`.
        session.model = Some("anthropic/claude-sonnet-4".into());
        app.session.apply(EventPayload::Usage {
            model: "anthropic/claude-sonnet-4".into(),
            usage: TokenUsage {
                input_tokens: 70_000,
                output_tokens: 14_000,
                cost_usd: Some(0.21),
            },
        });
        app.session.apply(EventPayload::Usage {
            model: "openai/gpt-5".into(),
            usage: TokenUsage {
                input_tokens: 4_000,
                output_tokens: 1_000,
                cost_usd: Some(0.50),
            },
        });
        app.router.go(Screen::AgentChat);
        let capture = Harness::new(DESKTOP, ThemeChoice::Dark).settle(|ui| app.frame_ui(ui));

        capture.assert_drew(
            "mid_stream AgentChat after a model switch",
            1,
            &["5% · $0.710"],
        );
        // The figure must be the band's, not the sheet's: the sheet prints its
        // own `5% of window` below, so a substring search alone would pass with
        // a header that printed nothing.
        let band_top = size::TOP_BAR + space::P12;
        let figure = capture
            .rect_of("5% · $0.710")
            .expect("the header's figure must be a painted label");
        assert!(
            figure.top() >= band_top - 1.0 && figure.bottom() <= band_top + HEADER_HEIGHT + 1.0,
            "the figure belongs to the {HEADER_HEIGHT} px header band (top {band_top}), \
             measured {figure:?}"
        );

        // The sheet agrees with the header, and its money row is the session's
        // too — the two surfaces of one figure.
        capture.assert_drew(
            "mid_stream AgentChat after a model switch, sheet",
            1,
            &["5.0k of 100.0k tokens", "5% of window", "spent $0.710"],
        );

        // Neither the session sum nor the last call's cost may paint on the
        // figure's surfaces: those are the two ways one accumulator could drive
        // both halves. The status bar's `89.0k tokens · $0.710 today` is the
        // session meter and stays cumulative — only the `of window` row and the
        // percentage are occupancy.
        for text in &capture.texts {
            assert!(
                !text.contains("89%") && !text.contains("89.0k of"),
                "the session sum must not paint as occupancy: {text:?}"
            );
            assert!(
                !text.contains("$0.500"),
                "the money half is the session's spend, not the last call's: {text:?}"
            );
        }
    }

    /// 05-07, end to end: the `focus_after_model_switch` fixture — two `Usage`
    /// events, two models — paints the last call through the whole route.
    ///
    /// What this catches: a reducer that keeps only the session sum (the
    /// fixtures all folded one event, which is why the defect shipped), and a
    /// route that resolves the window from the session row rather than
    /// `last_model`. The fixture folds A's 84 000 then B's 5 000, so the session
    /// sum over B's window is 89 %; the frame must print 5 %.
    #[test]
    fn a_model_switch_frame_reports_the_last_call() {
        let capture = focus(&fixtures::focus_after_model_switch(), DESKTOP);
        capture.assert_drew(
            "focus_after_model_switch AgentChat 1440×900",
            1,
            &[
                "5% · $0.710",
                "5.0k of 100.0k tokens",
                "5% of window",
                "spent $0.710",
                "desktop-jonas",
                "crates/sync/src/push.rs +4 −1",
            ],
        );
        // The status bar's own `89.0k tokens · $0.710 today` is the session
        // meter and stays cumulative; nothing that claims occupancy may print
        // the sum.
        for text in &capture.texts {
            assert!(
                !text.contains("89%") && !text.contains("89.0k of"),
                "a frame built on the switch fixture must not print the session \
                 sum as context: {text:?}"
            );
        }
    }

    /// D-45: no share endpoint exists, so no Share control is painted — not even
    /// a disabled one.
    ///
    /// The match is case-sensitive on `hare`, which catches `Share`, `share
    /// session` and `ShareSmutje` in one go. Both halves are checked: painted
    /// text and the AccessKit tree, because a control can announce a name it
    /// never draws as glyphs.
    #[test]
    fn the_focus_header_offers_no_share_control() {
        let capture = focus(&fixtures::mid_stream(), DESKTOP);
        // The premise: this is the focus frame, so an absent Share is the
        // header's choice and not a screen that painted nothing.
        assert!(
            capture.rect_of("# Fix sync push retries").is_some(),
            "the focus header's title must be in the frame the search reads: {:?}",
            capture.texts
        );
        for text in &capture.texts {
            assert!(
                !text.contains("hare"),
                "the focus header must paint no Share control: {text:?}"
            );
        }
        let tree = capture
            .tree
            .as_ref()
            .expect("enable_accesskit must have run before the asserted pass");
        for (id, node) in &tree.nodes {
            for name in [node.label(), node.value()].into_iter().flatten() {
                assert!(
                    !name.contains("hare"),
                    "an AccessKit node announces a Share control: {id:?} — {name:?}"
                );
            }
        }
    }

    /// The session route collapses boxed rows by default too (OpenCode-style),
    /// showing the live-diff counts until the row is expanded.
    #[test]
    fn the_session_route_collapses_boxed_rows() {
        let capture = Harness::render(
            &fixtures::diff_card(),
            Screen::Session,
            DESKTOP,
            ThemeChoice::Dark,
        );
        assert!(
            !capture
                .texts
                .iter()
                .any(|text| text.contains("retry_forever();")),
            "the session route must not paint the card body until expanded: {:?}",
            capture.texts
        );
        assert!(
            capture.texts.iter().any(|text| text == "+4 −1"),
            "the collapsed row must show the live-diff counts: {:?}",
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

    /// A pending prompt paints **in the column, above the composer**.
    ///
    /// D-41's pinned placement was superseded upstream (2026-11-26): a prompt is
    /// a transcript row anchored where it interrupted, so this route gets it
    /// through the same item walk as the session screen. What this catches: a
    /// prompt painted below the input, or one that never reaches this route at
    /// all because the focus column forgot to collect answers. The session
    /// screen's own proof, `the_permission_answer_settles_the_card`, renders
    /// `Screen::Session`, so it cannot be this route's evidence.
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

    /// Appends one message to the open session's transcript.
    ///
    /// The timestamps ascend so the transcript's order is the push order — the
    /// reducer sorts by `created_at` and this bypasses it deliberately, because
    /// the point is to reach one specific frame, not to exercise the fold.
    fn append(app: &mut ClientApp, id: u128, role: MessageRole, parts: Vec<Part>) {
        let session_id = app.selected_session.expect("the fixture selects a session");
        let at = app
            .session
            .messages
            .last()
            .map_or_else(Utc::now, |message| message.created_at)
            + Duration::seconds(30);
        app.session.messages.push(Message {
            id: MessageId::from_uuid(Uuid::from_u128(id)),
            session_id,
            role,
            parts,
            author: None,
            created_at: at,
        });
    }

    /// Every non-text primitive the frame drew.
    ///
    /// `Capture::shapes` counts clipped shapes and `text_shapes` counts the text
    /// primitives inside them, so the difference is what is not a word — the
    /// accent circle is one of them. This is the measured baseline a glyph
    /// search cannot give: §1 forbids a dot with no word, and a `"●"` literal
    /// would be *text*, so it could never satisfy this count.
    fn nontext(capture: &Capture) -> usize {
        capture.shapes.saturating_sub(capture.text_shapes)
    }

    /// Asserts the frame claims no activity at all.
    fn silent(capture: &Capture, case: &str) {
        for prefix in ["Writing ", "Reading ", "Running "] {
            assert!(
                !capture.texts.iter().any(|text| text.contains(prefix)),
                "{case}: a frame with no activity in flight must claim none, found \
                 {prefix:?} in {:?}",
                capture.texts
            );
        }
    }

    /// D-56: the sentence is the call's own tool and target, never a guess.
    ///
    /// What this catches: a `bash` line that names the command line (it is long
    /// and changes as the agent retries), a `read`/write line that invents a path
    /// the input never carried, and a fallback that reaches for
    /// `ui_session::tool_target`'s tool-name default.
    #[test]
    fn an_activity_label_uses_the_tools_own_target_and_never_a_guess() {
        for (tool, target, expected) in [
            (
                "edit",
                Some("crates/sync/src/push.rs"),
                "Writing crates/sync/src/push.rs…",
            ),
            (
                "write",
                Some("docs/decisions.md"),
                "Writing docs/decisions.md…",
            ),
            (
                "read",
                Some("crates/sync/src/push.rs"),
                "Reading crates/sync/src/push.rs…",
            ),
            // The command is not the subject: the design's own copy is
            // "Running bash…".
            ("bash", Some("cargo test -p sync"), "Running bash…"),
            // Never `Writing …` with an invented path.
            ("edit", None, "Running edit…"),
            ("read", None, "Running read…"),
            ("unknown_mcp_tool", Some("x"), "Running unknown_mcp_tool…"),
        ] {
            assert_eq!(
                activity_label(tool, target),
                expected,
                "{tool} with target {target:?} must read as {expected:?}"
            );
        }
    }

    /// §4.2/D-56, both sides: the line names the newest unanswered call on an
    /// active session, and only that.
    ///
    /// `mid_stream` is the wave-1 fixture whose newest call is `read call-1`
    /// with nothing answering it (the `FileDiff` row that follows is not prose),
    /// so the line is there by construction. The dot is **measured**, not
    /// searched for: exactly one non-text primitive leaves the frame with the
    /// sentence, which is what tells the accent circle apart from a `"●"` glyph.
    #[test]
    fn the_activity_line_names_the_tool_in_flight() {
        let mut app = fixtures::mid_stream().app();
        app.router.go(Screen::AgentChat);
        let mut harness = Harness::new(DESKTOP, ThemeChoice::Dark);

        let with_line = harness.settle(|ui| app.frame_ui(ui));
        with_line.assert_drew(
            "mid_stream AgentChat 1440×900 with a call in flight",
            1,
            &["Reading crates/sync/src/push.rs…"],
        );
        let with_dot = nontext(&with_line);

        // Fold the answer to `call-1`. An empty output keeps the resolved row's
        // own detail from appearing, so the only change is the line leaving.
        append(
            &mut app,
            40,
            MessageRole::Tool,
            vec![Part::ToolResult {
                id: PartId::from_uuid(Uuid::from_u128(41)),
                call_id: "call-1".to_owned(),
                tool: "read".to_owned(),
                output: String::new(),
                is_error: false,
                metadata: None,
            }],
        );
        let without = harness.settle(|ui| app.frame_ui(ui));
        silent(&without, "mid_stream AgentChat after the result landed");
        assert_eq!(
            with_dot,
            nontext(&without) + 1,
            "exactly one non-text shape (the accent circle) must leave with the sentence: \
             with {with_dot} ({} shapes, {} texts) against {} ({} shapes, {} texts)",
            with_line.shapes,
            with_line.text_shapes,
            nontext(&without),
            without.shapes,
            without.text_shapes
        );

        // A newer call claims the line: it follows the newest call, not the
        // first one.
        append(
            &mut app,
            42,
            MessageRole::Assistant,
            vec![Part::ToolCall {
                id: PartId::from_uuid(Uuid::from_u128(43)),
                call_id: "call-9".to_owned(),
                tool: "edit".to_owned(),
                input: json!({ "path": "crates/sync/src/push.rs" }),
            }],
        );
        let newest = harness.settle(|ui| app.frame_ui(ui));
        newest.assert_drew(
            "mid_stream AgentChat with a newer edit in flight",
            1,
            &["Writing crates/sync/src/push.rs…"],
        );
    }

    /// D-56's "no activity, no claim" from four directions.
    ///
    /// The milestone's one ban is a status that claims work that is not
    /// happening, and these are the four ways the line could lie: prose arriving
    /// after a call whose turn ended (the stale call), the gap after a result
    /// landed, an idle session carrying a lost result, and a person being asked
    /// for permission. Cases 1–3 also measure the shape delta, so a dot left
    /// behind without its sentence fails as well as a wrong sentence.
    #[test]
    fn an_idle_or_prose_only_frame_paints_no_activity_line() {
        // The baseline: the same fixture with the line present.
        let active = focus(&fixtures::mid_stream(), DESKTOP);
        active.assert_drew(
            "mid_stream AgentChat with a call in flight",
            1,
            &["Reading crates/sync/src/push.rs…"],
        );
        let with_dot = nontext(&active);

        // 1. Prose after the call: the turn ended unanswered and the next turn
        //    is only just writing.
        let mut prose = fixtures::mid_stream().app();
        prose.router.go(Screen::AgentChat);
        append(
            &mut prose,
            50,
            MessageRole::Assistant,
            vec![Part::Text {
                id: PartId::from_uuid(Uuid::from_u128(51)),
                text: "and then the retry lands".to_owned(),
            }],
        );
        let prose_frame = Harness::new(DESKTOP, ThemeChoice::Dark).settle(|ui| prose.frame_ui(ui));
        silent(&prose_frame, "prose after the call");
        assert_eq!(
            with_dot,
            nontext(&prose_frame) + 1,
            "the appended paragraph adds text, not shapes, so only the circle may \
             vanish: with {with_dot}, without {} ({} shapes, {} texts)",
            nontext(&prose_frame),
            prose_frame.shapes,
            prose_frame.text_shapes
        );

        // 2. Completed: the gap between two steps.
        let mut done = fixtures::mid_stream().app();
        done.router.go(Screen::AgentChat);
        append(
            &mut done,
            60,
            MessageRole::Tool,
            vec![Part::ToolResult {
                id: PartId::from_uuid(Uuid::from_u128(61)),
                call_id: "call-1".to_owned(),
                tool: "read".to_owned(),
                output: String::new(),
                is_error: false,
                metadata: None,
            }],
        );
        let done_frame = Harness::new(DESKTOP, ThemeChoice::Dark).settle(|ui| done.frame_ui(ui));
        silent(&done_frame, "the call completed");
        assert_eq!(
            with_dot,
            nontext(&done_frame) + 1,
            "the resolved call must take the circle with it: with {with_dot}, without {} \
             ({} shapes, {} texts)",
            nontext(&done_frame),
            done_frame.shapes,
            done_frame.text_shapes
        );

        // 3. Idle carrying a lost result.
        let mut idle = fixtures::mid_stream().app();
        idle.router.go(Screen::AgentChat);
        if let Some(session) = idle.session.session.as_mut() {
            session.status = SessionStatus::Idle;
        }
        let idle_frame = Harness::new(DESKTOP, ThemeChoice::Dark).settle(|ui| idle.frame_ui(ui));
        silent(&idle_frame, "idle with an unanswered call");
        // Two shapes, not one: the composer's Stop control is also tied to a
        // turn in flight (the 2026-11-26 cancellation work), so an idle frame
        // loses the activity dot **and** the Stop button. A dot left behind on
        // an idle frame would read 41 here and fail; the sentence is checked by
        // `silent` above.
        assert_eq!(
            with_dot,
            nontext(&idle_frame) + 2,
            "an idle session's unanswered call is a lost result, not activity: \
             with {with_dot}, without {} ({} shapes, {} texts)",
            nontext(&idle_frame),
            idle_frame.shapes,
            idle_frame.text_shapes
        );

        // 4. Waiting for a person. Text only: this frame mounts the prompt card
        //    and its buttons, so a shape delta would not be attributable to the
        //    dot. The dot's absence here rests on `activity_line` being the only
        //    caller of `live_status` plus the three measured pairs above.
        let waiting = focus(&fixtures::permission_pending(), DESKTOP);
        silent(&waiting, "waiting for permission");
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
    ///
    /// The scan covers the **production half** of the file, everything before
    /// `#[cfg(test)]`: a frame test legitimately folds a `Part::ToolResult` into
    /// the app to reach one specific frame, and that is the app's state, not a
    /// row this module paints. The painter half is what D-47 governs, and a
    /// split that landed nowhere fails the premise assertion below rather than
    /// passing vacuously.
    #[test]
    fn the_focus_route_matches_no_stream_item_variant() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("ui_agent_chat.rs");
        let source = std::fs::read_to_string(&path).expect("read ui_agent_chat.rs");
        let production = source
            .split(concat!("#[cfg(", "test)]"))
            .next()
            .unwrap_or_default();
        assert!(
            production.contains(concat!("fn agent_chat", "_route")),
            "the scan must read the route's own source, not an empty prefix of it"
        );
        for needle in [concat!("StreamItem", "::"), concat!("Part", "::")] {
            assert!(
                !production.contains(needle),
                "{} must not paint a row itself: found {needle:?} — the item walk belongs to \
                 ui_session::chat_items_ui (D-47)",
                path.display()
            );
        }
        assert!(
            production.contains(concat!("chat_items_ui", "(")),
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

            // D-27/D-44: the Escape owner is `eframe::App::ui`
            // (`app.rs:1222`), which the harness never enters, and
            // `ClientApp::frame_ui` does not call `handle_shortcuts`. A press
            // asserted through `frame_ui` alone would pass while no code read
            // the key at all — the vacuous shape this test had before plan
            // 05-06. The `handle_shortcuts(ui.ctx())` prologue is how
            // `app.rs:1317` drives the same key, and
            // `screen_tests::the_phone_exit_is_the_breadcrumb_only` uses it
            // for the same reason.
            harness.press(egui::Key::Escape, |ui| {
                app.handle_shortcuts(ui.ctx());
                app.frame_ui(ui);
            });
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
