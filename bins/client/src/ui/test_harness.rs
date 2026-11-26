// SPDX-License-Identifier: AGPL-3.0-or-later
//! Headless frame capture for screen tests (D-35, D-36).
//!
//! A test renders a screen through real egui passes and asserts on what the
//! frame actually drew. The harness is the reason a screen cannot ship blank:
//!
//! - a frame with **zero shapes** fails;
//! - a frame with fewer than its declared **minimum of distinct galley texts**
//!   fails, so a panel that paints only a border fails;
//! - a frame that omits a **required signature string** fails.
//!
//! The same helpers are the seams the rest of the phase builds on: the routes
//! in plans 02–10 name a [`Fixture`] and assert against this capture, and the
//! keyboard helpers are what the gallery's accessibility cases drive. That is
//! why the module carries a `dead_code` allowance while the screens that use
//! each helper land.
#![allow(dead_code)]

use std::collections::BTreeSet;

use egui::{Pos2, Rect, Vec2};

use crate::{
    router::Screen,
    theme::{self, AccentSwatch, ThemeChoice},
    ui::fixtures::Fixture,
};

/// What one rendered frame actually drew.
pub struct Capture {
    /// Number of `ClippedShape`s emitted; a `Shape::Vec` counts once.
    pub shapes: usize,
    /// Number of `Shape::Text` shapes, i.e. text *painted*, not distinct lines.
    pub text_shapes: usize,
    /// AccessKit node count, root included.
    pub widgets: usize,
    /// Every galley text this pass painted, sorted and de-duplicated.
    pub texts: Vec<String>,
    /// The pass's AccessKit tree, for role/label and focus assertions.
    pub tree: Option<egui::accesskit::TreeUpdate>,
}

/// Renders closures into a [`Capture`] through real egui passes.
pub struct Harness {
    /// The context every pass runs on.
    ctx: egui::Context,
    /// The screen size every pass is given.
    size: Vec2,
}

impl Harness {
    /// A context ready to render at `size` in `theme`.
    ///
    /// The order is load-bearing: the faces must be installed before any text
    /// is laid out, AccessKit must be on before the asserted pass (otherwise
    /// `Capture::tree` is `None` and every tree assertion silently passes), the
    /// id-clash painter must be off (its debug text would *raise* a text count
    /// and let a blank screen pass), and the theme must be applied after one
    /// priming pass because it reads `viewport_rect()`, which only settles once
    /// a pass has run.
    pub fn new(size: Vec2, theme_choice: ThemeChoice) -> Self {
        let ctx = egui::Context::default();
        ctx.set_fonts(theme::font_definitions());
        ctx.enable_accesskit();
        ctx.options_mut(|options| options.warn_on_id_clash = false);

        let mut priming = ctx.run_ui(Self::input(size), |_ui| {});
        priming.textures_delta.clear();

        theme::apply(&ctx, theme_choice, 15.0, AccentSwatch::default());

        Self { ctx, size }
    }

    /// Runs three passes and captures the last one.
    ///
    /// Three, not two: `Memory::begin_pass` reads a Tab before widgets
    /// register, `interested_in_focus` moves focus during registration, and
    /// `Previous` is a one-frame delayed `id_next_frame`.
    pub fn settle(&mut self, mut draw: impl FnMut(&mut egui::Ui)) -> Capture {
        let mut capture = None;
        for _ in 0..3 {
            let mut output = self.ctx.run_ui(Self::input(self.size), |ui| draw(ui));
            output.textures_delta.clear();
            capture = Some(capture_frame(&output));
        }
        capture.expect("three passes ran")
    }

    /// Delivers `key` with `modifiers` on the first pass, then lets focus
    /// settle.
    ///
    /// Focus lands on the frame *after* the key, so a single pass would read
    /// the previous focus owner.
    ///
    /// The modifiers are a parameter because egui matches them *logically*:
    /// `Modifiers::SHIFT` reaching a widget is a different event from
    /// `Modifiers::NONE`, so a helper that silently forced `NONE` made
    /// Shift+Enter — the half of SESSION-05 the composer gets wrong —
    /// impossible to press at all.
    ///
    /// No release event is sent. `consume_key`/`key_pressed` are edge-triggered
    /// on the press, and adding a release would change the pass semantics every
    /// existing key test relies on.
    pub fn press_with(
        &mut self,
        key: egui::Key,
        modifiers: egui::Modifiers,
        mut draw: impl FnMut(&mut egui::Ui),
    ) -> Capture {
        let mut capture = None;
        for pass in 0..3 {
            let mut input = Self::input(self.size);
            if pass == 0 {
                input.events.push(egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                });
            }
            let mut output = self.ctx.run_ui(input, |ui| draw(ui));
            output.textures_delta.clear();
            capture = Some(capture_frame(&output));
        }
        capture.expect("three passes ran")
    }

    /// Delivers `key` with `Modifiers::NONE`, then lets focus settle.
    ///
    /// The unmodified case of [`Harness::press_with`], kept so the existing
    /// callers read as "press Enter" rather than "press Enter with no
    /// modifiers".
    pub fn press(&mut self, key: egui::Key, draw: impl FnMut(&mut egui::Ui)) -> Capture {
        self.press_with(key, egui::Modifiers::NONE, draw)
    }

    /// Presses the primary button at `pos`, releases it there, then settles.
    ///
    /// Four passes, not three: the move and the press go together (the widget
    /// must be under the pointer before `interact` reads it), the release is
    /// its own pass — that is the frame on which `Response::clicked()` is true
    /// — and one settle pass captures what the action drew. Releasing on the
    /// widget is what makes the click real.
    pub fn click(&mut self, pos: egui::Pos2, mut draw: impl FnMut(&mut egui::Ui)) -> Capture {
        let mut capture = None;
        for events in [
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            Vec::new(),
            Vec::new(),
        ] {
            let mut input = Self::input(self.size);
            input.events.extend(events);
            let mut output = self.ctx.run_ui(input, |ui| draw(ui));
            output.textures_delta.clear();
            capture = Some(capture_frame(&output));
        }
        capture.expect("four passes ran")
    }

    /// Types `text` into the focused field, then lets the frame settle.
    ///
    /// One pass carries the text and two settle passes capture what it drew.
    ///
    /// **Precondition:** the target field must already hold focus, because
    /// egui routes `Event::Text` to the focused widget and to nothing else. A
    /// caller focuses by clicking the field first — `click` ends with a settle,
    /// so focus has landed by the time this runs.
    ///
    /// No per-character key events are synthesised: the composer's behaviour
    /// under test is the key *decision*, not the text-entry pipeline.
    pub fn type_text(&mut self, text: &str, mut draw: impl FnMut(&mut egui::Ui)) -> Capture {
        let mut capture = None;
        for pass in 0..3 {
            let mut input = Self::input(self.size);
            if pass == 0 {
                input.events.push(egui::Event::Text(text.to_owned()));
            }
            let mut output = self.ctx.run_ui(input, |ui| draw(ui));
            output.textures_delta.clear();
            capture = Some(capture_frame(&output));
        }
        capture.expect("three passes ran")
    }

    /// Drags the primary button from `from` to `to`, then settles.
    ///
    /// Five passes, each with its own reason:
    ///
    /// 0. the pointer moves to `from` and presses there — a drag handle must be
    ///    under the pointer before `interact` reads it, the same rule [`click`](Self::click)
    ///    documents;
    /// 1. the pointer moves to the midpoint — a splitter decides its direction
    ///    from the first movement, and a single jump can be read as a teleport
    ///    rather than a drag;
    /// 2. the pointer moves to `to` — this is the frame the new size is
    ///    computed in;
    /// 3. the button releases at `to` — releasing anywhere else is what makes
    ///    the gesture a cancel in some widgets;
    /// 4. one settle pass captures what the drag drew.
    ///
    /// A panel's resize response is read one frame late (`Panel` reads the
    /// previous frame's response), which is why the release pass plus a settle
    /// pass is what makes the final size observable in the returned capture.
    ///
    /// Proven against the shipped shell's own right-panel splitter by
    /// `dragging_the_context_panel_changes_where_its_controls_are`; that probe
    /// is the evidence for using this helper on a real `Panel` rather than
    /// assuming it.
    pub fn drag(&mut self, from: Pos2, to: Pos2, mut draw: impl FnMut(&mut egui::Ui)) -> Capture {
        let midpoint = from + (to - from) * 0.5;
        let press = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let batches = [
            vec![egui::Event::PointerMoved(from), press(from, true)],
            vec![egui::Event::PointerMoved(midpoint)],
            vec![egui::Event::PointerMoved(to)],
            vec![press(to, false)],
            Vec::new(),
        ];
        let mut capture = None;
        for events in batches {
            let mut input = Self::input(self.size);
            input.events.extend(events);
            let mut output = self.ctx.run_ui(input, |ui| draw(ui));
            output.textures_delta.clear();
            capture = Some(capture_frame(&output));
        }
        capture.expect("five passes ran")
    }

    /// Sends a wheel gesture at `pos`, then settles.
    ///
    /// Two properties are load-bearing. The pointer move is what makes the
    /// scroll area under `pos` the one that scrolls — the area only consumes
    /// the delta when `ui.rect_contains_pointer(outer_rect)` (`scroll_area.rs`).
    /// The `TouchPhase::Start` event puts egui's wheel state in `InTouch`, so
    /// the delta is applied in one frame instead of being exponentially
    /// smoothed over many (`input_state/wheel_state.rs`). A test that skipped
    /// the `Start` event would pass on a slow machine and fail on a fast one.
    pub fn wheel(
        &mut self,
        pos: Pos2,
        delta: Vec2,
        mut draw: impl FnMut(&mut egui::Ui),
    ) -> Capture {
        let wheel = |phase, delta| egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta,
            phase,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        };
        let batches = [
            vec![
                egui::Event::PointerMoved(pos),
                wheel(egui::TouchPhase::Start, Vec2::ZERO),
                wheel(egui::TouchPhase::Move, delta),
            ],
            Vec::new(),
            Vec::new(),
            Vec::new(),
        ];
        let mut capture = None;
        for events in batches {
            let mut input = Self::input(self.size);
            input.events.extend(events);
            let mut output = self.ctx.run_ui(input, |ui| draw(ui));
            output.textures_delta.clear();
            capture = Some(capture_frame(&output));
        }
        capture.expect("four passes ran")
    }

    /// The label (or value) of the node the capture's tree reports as focused.
    ///
    /// egui stores a `Role::Label`'s text in `value`, so both are consulted.
    pub fn focus_label(&self, capture: &Capture) -> Option<String> {
        let tree = capture.tree.as_ref()?;
        let focus = tree.focus;
        let (_, node) = tree.nodes.iter().find(|(id, _)| *id == focus)?;
        node.label()
            .map(str::to_owned)
            .or_else(|| node.value().map(str::to_owned))
    }

    /// Renders `fixture`'s app on `screen` through the shipped frame function.
    pub fn render(
        fixture: &Fixture,
        screen: Screen,
        size: Vec2,
        theme_choice: ThemeChoice,
    ) -> Capture {
        let mut app = fixture.app();
        app.router.go(screen);
        Harness::new(size, theme_choice).settle(|ui| app.frame_ui(ui))
    }

    /// Renders `fixture`'s app and lets one extra pass settle.
    ///
    /// Two settles, not one: a transcript whose scroll state moves paints the
    /// landed frame one pass after the state lands — egui applies a scroll
    /// target after building the content `Ui`, so the frame that snaps still
    /// paints the old offset (and a first pass can carry a stale one: the
    /// phone step's type scale and the panel preferences both materialize on
    /// the second pass). An arrival that rides to the bottom — a first-seen
    /// permission prompt's reveal (2026-11-26) — is settled here, so
    /// prompt-bearing renders measure the frame the user actually sees.
    pub fn render_settled(
        fixture: &Fixture,
        screen: Screen,
        size: Vec2,
        theme_choice: ThemeChoice,
    ) -> Capture {
        let mut app = fixture.app();
        app.router.go(screen);
        let mut harness = Self::new(size, theme_choice);
        harness.settle(|ui| app.frame_ui(ui));
        harness.settle(|ui| app.frame_ui(ui))
    }

    /// Renders an arbitrary closure. This is the harness's must-fail seam.
    pub fn render_with(
        size: Vec2,
        theme_choice: ThemeChoice,
        draw: impl FnMut(&mut egui::Ui),
    ) -> Capture {
        Harness::new(size, theme_choice).settle(draw)
    }

    /// Renders the component gallery whole at `size` in `theme`.
    ///
    /// `Gallery::show` draws every `docs/ui-design.md` §3 component from
    /// fixtures, so this one capture is FOUND-09's surface.
    ///
    /// One limit: the gallery wraps its groups in a `ScrollArea`, and a
    /// clipped `Label` does not paint, so a 900 px capture contains only the
    /// nodes of the first viewport. This helper covers the components that fit
    /// at that size; plan 10's tall-capture gate sweeps the whole tree before
    /// the phase closes.
    pub fn render_gallery(size: Vec2, theme_choice: ThemeChoice) -> Capture {
        Harness::new(size, theme_choice).settle(|ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let colors = crate::theme::colors(ui.ctx());
                crate::ui::Gallery::default().show(ui, &colors);
            });
        })
    }

    /// The four FOUND-10 sizes, each with the layout class D-28 gives it.
    ///
    /// 1280×720 and 900×900 are both Desktop (`< 900` is Compact): two of
    /// FOUND-10's four sizes sit on the desktop side of the boundary, and
    /// Compact coverage comes from the 899×900 and 800 px cases, not here.
    pub fn sizes() -> [(f32, f32, &'static str, &'static str); 4] {
        [
            (1440.0, 900.0, "desktop", "Desktop"),
            (1280.0, 720.0, "desktop-1280", "Desktop"),
            (900.0, 900.0, "desktop-boundary", "Desktop"),
            (390.0, 844.0, "phone", "Phone"),
        ]
    }

    /// The `RawInput` every pass in this harness uses.
    fn input(size: Vec2) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        }
    }

    /// Presses Tab until the focused node's accessible name is `label`,
    /// returning the capture that showed it.
    ///
    /// One settling pass first gives focus a known starting place. `None`
    /// after `max_presses` presses: a widget that cannot be reached is the
    /// defect, so the caller states it rather than the helper looping.
    ///
    /// A method rather than a test-module helper so a screen test in another
    /// module can walk focus to a control without copying the loop.
    pub fn tab_until_focused(
        &mut self,
        label: &str,
        max_presses: usize,
        draw: &mut impl FnMut(&mut egui::Ui),
    ) -> Option<Capture> {
        let mut capture = self.settle(&mut *draw);
        if self.focus_label(&capture).as_deref() == Some(label) {
            return Some(capture);
        }
        for _ in 0..max_presses {
            capture = self.press(egui::Key::Tab, &mut *draw);
            if self.focus_label(&capture).as_deref() == Some(label) {
                return Some(capture);
            }
        }
        None
    }
}

impl Capture {
    /// The bounds of the **topmost** node whose accessible name is exactly
    /// `label`.
    ///
    /// The same filter as [`Capture::label_center`]: a node matches when its
    /// `label` **or** its `value` is the text, because egui files a
    /// `Role::Label`'s prose under `value` while a button, tab or collapsing
    /// header keeps it in `label`. The topmost (minimum y) match wins for the
    /// same reason: the top bar sits above everything else, so a crumb stays
    /// addressable even when the sidebar paints the same string lower down.
    ///
    /// Bounds, not a centre, because the phone tests measure a control's
    /// height — a helper that returned only a centre would make "is this
    /// 44 px tall" unanswerable. `None` when the label is absent, so the
    /// caller's `expect` names the failure.
    pub fn rect_of(&self, label: &str) -> Option<Rect> {
        let tree = self.tree.as_ref()?;
        tree.nodes
            .iter()
            .filter(|(_, node)| node.label() == Some(label) || node.value() == Some(label))
            .filter_map(|(_, node)| node.bounds())
            .map(|bounds| {
                Rect::from_min_max(
                    Pos2::new(bounds.x0 as f32, bounds.y0 as f32),
                    Pos2::new(bounds.x1 as f32, bounds.y1 as f32),
                )
            })
            .min_by(|left, right| left.min.y.total_cmp(&right.min.y))
    }

    /// The centre of the **topmost** node whose accessible name is exactly
    /// `label`.
    ///
    /// "Accessible name" is the node's `label` **or** its `value`: egui files a
    /// `Role::Label`'s text under `value` (`response.rs`'s
    /// `fill_accesskit_node_from_widget_info`), while a button, tab or
    /// collapsing header keeps it in `label`. Consult both so a transcript's
    /// prose and tool verbs are addressable the same way a crumb is.
    ///
    /// Only the top bar sits above everything else in the frame, so the
    /// topmost match is the crumb even when another widget carries the same
    /// text — the sidebar's project row does. `None` when the label is absent,
    /// so the caller's `expect` names the failure.
    ///
    /// Defined as the centre of [`Capture::rect_of`] so the label-or-value
    /// filter and the topmost tie-break exist once.
    ///
    /// egui sets the node bounds from the widget rect in points, so the centre
    /// is a pointer position the harness can click with no scaling.
    pub fn label_center(&self, label: &str) -> Option<Pos2> {
        self.rect_of(label).map(|rect| rect.center())
    }

    /// Fails when the frame drew nothing, drew too little text, or lost a
    /// required string.
    ///
    /// **Matching contract:** a signature matches when any captured text
    /// *contains* it — substring, not equality. `ui::diff::show` composes one
    /// `LayoutJob` per row, and a screen may wrap a label in a longer sentence,
    /// so an equality assertion could never pass. Every later screen test
    /// asserts against this rule.
    ///
    /// `signatures` must not be empty: a case that declares no distinguishing
    /// string would pass on the shell's own chrome alone.
    pub fn assert_drew(&self, case: &str, min_texts: usize, signatures: &[&str]) {
        assert!(
            !signatures.is_empty(),
            "{case}: a case must declare at least one signature string"
        );
        assert!(self.shapes > 0, "{case}: the frame drew no shapes");
        assert!(
            self.texts.len() >= min_texts,
            "{case}: the frame drew {} distinct texts, expected at least {min_texts}: {:?}",
            self.texts.len(),
            self.texts
        );
        for signature in signatures {
            assert!(
                self.texts.iter().any(|text| text.contains(signature)),
                "{case}: signature {signature:?} is absent from the frame: {:?}",
                self.texts
            );
        }
    }

    /// Every interactive node has a role it is not ashamed of and a label a
    /// screen reader can announce. Panics with the offending ids.
    ///
    /// # Why the predicate is `is_input(role) || role == Role::Unknown`
    ///
    /// [`egui::accessibility::is_input`] is egui's own exhaustive list of the
    /// roles a user reaches by name (`Button`, `Tab`, `TextInput`, …). It
    /// covers the widgets the library builds and deliberately excludes
    /// `Role::ScrollBar`: egui's own scroll bar carries no label and never
    /// should, so it stays out of the gate.
    ///
    /// `Role::Unknown` is what a focusable widget has when nothing declared
    /// anything — egui gives every focusable widget a default node. That is
    /// the half that catches a custom-painted rect: `is_input` puts `Unknown`
    /// in its `=> false` arm, so an assertion built only on it would skip
    /// exactly the defect this phase fixes.
    ///
    /// # Coverage limit
    ///
    /// Only widgets visible this pass appear in the tree, so a control culled
    /// by a `ScrollArea` is not checked. That is why the gallery is rendered
    /// whole (unscrolled) rather than scrolled, and why plan 10's tall capture
    /// is the full sweep.
    pub fn assert_controls_are_labelled(&self, case: &str) {
        let tree = self.tree.as_ref().unwrap_or_else(|| {
            panic!(
                "{case}: no accesskit tree — Context::enable_accesskit() must run before the asserted passes"
            )
        });
        assert!(
            !tree.nodes.is_empty(),
            "{case}: the accesskit tree has no nodes"
        );

        let mut unlabelled = Vec::new();
        for (id, node) in &tree.nodes {
            let role = node.role();
            if !(egui::accessibility::is_input(role) || role == egui::Role::Unknown) {
                continue;
            }
            if role == egui::Role::Unknown {
                unlabelled.push(format!("{id:?} — role Unknown"));
            } else if !has_accessible_name(node) {
                unlabelled.push(format!("{id:?} — role {role:?}"));
            }
        }

        assert!(
            unlabelled.is_empty(),
            "{case}: {} interactive nodes have no accessible label or role:\n{}",
            unlabelled.len(),
            unlabelled.join("\n")
        );
    }
}

/// Whether `node` carries a non-empty accessible name.
///
/// A `Role::Label`'s text lands in `value()`, not `label()`, so both are
/// consulted rather than assuming the role.
fn has_accessible_name(node: &egui::accesskit::Node) -> bool {
    node.label().is_some_and(|label| !label.trim().is_empty())
        || node.value().is_some_and(|value| !value.trim().is_empty())
}

/// Builds a [`Capture`] from one pass's output.
fn capture_frame(output: &egui::FullOutput) -> Capture {
    let mut text_shapes = 0;
    let mut texts = BTreeSet::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut text_shapes, &mut texts);
    }
    let tree = output.platform_output.accesskit_update.clone();
    let widgets = tree.as_ref().map_or(0, |tree| tree.nodes.len());
    Capture {
        shapes: output.shapes.len(),
        text_shapes,
        widgets,
        texts: texts.into_iter().collect(),
        tree,
    }
}

/// Collects every `Shape::Text` galley in `shape`, recursing through `Vec`.
///
/// Text inside `Shape::Callback` or `Shape::Mesh` is unreachable — the terminal
/// paints through a callback — so a fixture must never rely on the terminal for
/// its text count.
fn walk(shape: &egui::Shape, text_shapes: &mut usize, texts: &mut BTreeSet<String>) {
    match shape {
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                walk(shape, text_shapes, texts);
            }
        }
        egui::Shape::Text(text) => {
            *text_shapes += 1;
            texts.insert(text.galley.job.text.clone());
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::Harness;
    use crate::router::Screen;
    use crate::theme::ThemeChoice;
    use crate::ui::{
        fixtures,
        primitives::StatusTone,
        sidebar::{Sidebar, SidebarAction, SidebarProject, SidebarSession},
        tabs::Tabs,
    };

    /// The nodes the label gate inspects: egui's input roles plus the
    /// anonymous `Role::Unknown` a custom-painted control leaves behind.
    fn interactive_node_count(capture: &super::Capture) -> usize {
        capture.tree.as_ref().map_or(0, |tree| {
            tree.nodes
                .iter()
                .filter(|(_, node)| {
                    egui::accessibility::is_input(node.role()) || node.role() == egui::Role::Unknown
                })
                .count()
        })
    }

    /// The harness's reason to exist: a screen that draws nothing must fail.
    #[test]
    #[should_panic(expected = "the harness must fail an empty screen")]
    fn the_harness_fails_an_empty_screen() {
        Harness::render_with(egui::vec2(1440.0, 900.0), ThemeChoice::Dark, |_ui| {}).assert_drew(
            "the harness must fail an empty screen",
            1,
            &["anything"],
        );
    }

    /// A frame that draws the shell's own chrome but not the route must still
    /// fail: a low text minimum alone would pass here.
    #[test]
    #[should_panic(expected = "signature")]
    fn the_harness_fails_a_missing_signature() {
        Harness::render_with(egui::vec2(1440.0, 900.0), ThemeChoice::Dark, |ui| {
            ui.label("shell only");
        })
        .assert_drew(
            "the harness must fail a missing signature",
            1,
            &["Settings"],
        );
    }

    /// A one-label frame is below any real screen's text floor.
    #[test]
    #[should_panic(expected = "text")]
    fn the_harness_fails_below_its_text_minimum() {
        Harness::render_with(egui::vec2(1440.0, 900.0), ThemeChoice::Dark, |ui| {
            ui.label("shell only");
        })
        .assert_drew(
            "the harness must fail below its text minimum",
            50,
            &["shell"],
        );
    }

    /// The positive case: shapes, texts, widgets and a tree are all captured.
    /// A `tree` of `None` here means `enable_accesskit` was dropped.
    #[test]
    fn the_harness_captures_text_and_widgets() {
        let capture = Harness::render_with(egui::vec2(1440.0, 900.0), ThemeChoice::Dark, |ui| {
            ui.label("alpha");
            let _ = ui.button("beta");
        });

        assert!(capture.shapes > 0, "no shapes were captured");
        assert!(capture.text_shapes > 0, "no text shapes were captured");
        assert!(
            capture.texts.iter().any(|text| text == "alpha"),
            "missing alpha: {:?}",
            capture.texts
        );
        assert!(
            capture.texts.iter().any(|text| text == "beta"),
            "missing beta: {:?}",
            capture.texts
        );
        assert!(capture.widgets > 0, "no accesskit nodes were captured");
        assert!(
            capture.tree.is_some(),
            "enable_accesskit() must have run before the asserted passes"
        );
    }

    /// The modifier set reaches the widget: a press that forced
    /// `Modifiers::NONE` would make Shift+Enter unpressable.
    ///
    /// `consume_key` compares the event's modifiers *logically*, so this passes
    /// only when `press_with` sent SHIFT and fails on the old hardcoded `NONE`.
    #[test]
    fn press_with_delivers_the_modifiers() {
        let mut harness = Harness::new(egui::vec2(1280.0, 720.0), ThemeChoice::Dark);
        let mut shifted_enter = false;
        let mut draw = |ui: &mut egui::Ui| {
            if ui.input_mut(|input| input.consume_key(egui::Modifiers::SHIFT, egui::Key::Enter)) {
                shifted_enter = true;
            }
        };

        harness.press_with(egui::Key::Enter, egui::Modifiers::SHIFT, &mut draw);

        assert!(
            shifted_enter,
            "press_with did not deliver Modifiers::SHIFT with the key"
        );
    }

    /// `rect_of` consults `label` *and* `value`, and keeps the topmost match.
    ///
    /// The horizontal row is centred in the 24 px interact height, so the
    /// button (full height) starts above the label even though the label is
    /// added first. A `rect_of` that looked only at `label()`, or that took the
    /// first match instead of the topmost, would return the label's shorter
    /// rect and fail the height comparison.
    #[test]
    fn rect_of_keeps_the_topmost_match_and_label_center_follows_it() {
        let size = egui::vec2(1440.0, 900.0);
        let mixed = Harness::render_with(size, ThemeChoice::Dark, |ui| {
            ui.horizontal(|ui| {
                ui.label("alpha");
                let _ = ui.button("alpha");
            });
        });
        let rect = mixed.rect_of("alpha").expect("no node named alpha");
        let center = mixed.label_center("alpha").expect("no centre for alpha");
        assert_eq!(
            center,
            rect.center(),
            "label_center is not the centre of rect_of's rectangle"
        );

        let button = Harness::render_with(size, ThemeChoice::Dark, |ui| {
            let _ = ui.button("alpha");
        })
        .rect_of("alpha")
        .expect("the button alone is not addressable");
        let label = Harness::render_with(size, ThemeChoice::Dark, |ui| {
            ui.label("alpha");
        })
        .rect_of("alpha")
        .expect("the label alone is not addressable");

        assert!(
            button.height() > label.height(),
            "the button and the label are the same height, so this test cannot tell them apart"
        );
        assert!(
            (rect.height() - button.height()).abs() < 0.5,
            "rect_of returned a {:.1} px rect; the topmost match is the {:.1} px button, not the {:.1} px label",
            rect.height(),
            button.height(),
            label.height()
        );
    }

    /// Every interactive node the gallery paints announces a role and a name.
    ///
    /// Both themes: a palette swap must not change the metadata.
    #[test]
    fn every_gallery_control_is_labelled() {
        for (theme_choice, case) in [
            (ThemeChoice::Dark, "gallery 1440×900 dark"),
            (ThemeChoice::Light, "gallery 1440×900 light"),
        ] {
            let capture = Harness::render_gallery(egui::vec2(1440.0, 900.0), theme_choice);
            // The label gate runs first so a dropped `enable_accesskit` panics
            // with the message that names it, not with the vacuity guard below.
            capture.assert_controls_are_labelled(case);
            let checked = interactive_node_count(&capture);
            assert!(
                checked > 0,
                "{case}: no interactive nodes were visible, so the label assertion would check nothing"
            );
        }
    }

    /// A focusable rect nothing declared anything for has `Role::Unknown` and
    /// no label — exactly the defect the gallery used to have. Without the
    /// `Role::Unknown` half of the predicate this would pass, so would a
    /// harness that forgot `enable_accesskit`.
    #[test]
    #[should_panic(expected = "no accessible label or role")]
    fn an_anonymous_control_fails_the_label_assertion() {
        Harness::render_with(egui::vec2(1440.0, 900.0), ThemeChoice::Dark, |ui| {
            let (_, response) =
                ui.allocate_exact_size(egui::vec2(40.0, 20.0), egui::Sense::click());
            let _ = response;
        })
        .assert_controls_are_labelled("anonymous");
    }

    /// FOUND-09's first roadmap-named case: the icon-only `+` in the sidebar
    /// is Tab-reachable under its accessible name and Enter activates it.
    ///
    /// Before task 1 the control announced `"+"`; the name is `"New project"`
    /// now, which is what the focus search looks for.
    #[test]
    fn the_icon_only_button_activates_from_the_keyboard() {
        let projects = [
            SidebarProject {
                name: "smutje",
                selected: true,
            },
            SidebarProject {
                name: "website",
                selected: false,
            },
        ];
        let sessions = [
            SidebarSession {
                title: "Fix sync push retries",
                state: "running on desktop",
                tone: Some(StatusTone::Good),
                selected: true,
            },
            SidebarSession {
                title: "Add LSP rename tool",
                state: "waiting for you",
                tone: Some(StatusTone::Waiting),
                selected: false,
            },
        ];
        let mut harness = Harness::new(egui::vec2(1280.0, 720.0), ThemeChoice::Dark);
        let mut action = None;
        let mut draw = |ui: &mut egui::Ui| {
            let colors = crate::theme::colors(ui.ctx());
            // Only assign on a report: `press` draws three passes and only the
            // first sees the synthetic click, so a later `None` must not erase
            // the action the first pass reported.
            if let Some(picked) = Sidebar::new(&projects, &sessions).show(ui, &colors) {
                action = Some(picked);
            }
        };

        assert!(
            harness
                .tab_until_focused("New project", 12, &mut draw)
                .is_some(),
            "the '+' control is not reachable by Tab"
        );
        harness.press(egui::Key::Enter, &mut draw);
        assert_eq!(action, Some(SidebarAction::NewProject));
    }

    /// FOUND-09's second roadmap-named case: the tab strip's *other* tab is
    /// reachable by Tab and Enter reports it, while the selected tab already
    /// carries its selection state.
    #[test]
    fn the_selected_tab_activates_from_the_keyboard() {
        let mut harness = Harness::new(egui::vec2(1280.0, 720.0), ThemeChoice::Dark);
        let mut picked = None;
        let mut draw = |ui: &mut egui::Ui| {
            let colors = crate::theme::colors(ui.ctx());
            if let Some(index) = Tabs::new(&["Chat", "Diff"], 0).show(ui, &colors) {
                picked = Some(index);
            }
        };

        assert!(
            harness.tab_until_focused("Diff", 8, &mut draw).is_some(),
            "the 'Diff' tab is not reachable by Tab"
        );
        harness.press(egui::Key::Enter, &mut draw);
        assert_eq!(picked, Some(1));
    }

    /// The traversal helper's loop can fail, so the two positive assertions
    /// above are not tautologies.
    #[test]
    fn an_unreachable_control_never_gains_focus() {
        let mut harness = Harness::new(egui::vec2(1280.0, 720.0), ThemeChoice::Dark);
        let mut draw = |ui: &mut egui::Ui| {
            let colors = crate::theme::colors(ui.ctx());
            let _ = Tabs::new(&["Chat", "Diff"], 0).show(ui, &colors);
        };

        assert!(
            harness
                .tab_until_focused("no such label", 4, &mut draw)
                .is_none(),
            "Tab landed on a label that is not on the surface"
        );
    }

    /// `type_text` reaches the focused field and nowhere else.
    ///
    /// Focus is granted by the widget itself here rather than by a click: a
    /// bare `TextEdit` has no accessible name to click, and the precondition
    /// under test is "already focused", not "focusable".
    #[test]
    fn type_text_reaches_the_focused_field() {
        let mut harness = Harness::new(egui::vec2(1280.0, 720.0), ThemeChoice::Dark);
        let mut text = String::new();
        let id = egui::Id::unique("type-text-probe");
        {
            let mut draw = |ui: &mut egui::Ui| {
                let response = ui.add(egui::TextEdit::singleline(&mut text).id(id));
                if !response.has_focus() {
                    response.request_focus();
                }
            };
            harness.settle(&mut draw);
            assert!(
                harness.ctx.memory(|memory| memory.has_focus(id)),
                "the probe field never took focus, so the type_text pass would prove nothing"
            );
            harness.type_text("hello", &mut draw);
        }

        assert_eq!(text, "hello", "type_text did not reach the focused field");
    }

    /// The drag probe: `drag` must move the shipped shell's **own** right-panel
    /// splitter, not only a test widget.
    ///
    /// The splitter is the panel's left edge, one `space::P12` inner margin to
    /// the left of the first chip it paints. Dragging it 80 px left must move
    /// the chip by most of that distance; a frame that lost the panel entirely
    /// must not pass by vanishing, so the chip is required to still exist after
    /// the drag.
    ///
    /// Plan 07's panel-size test depends on this result: a passing probe means
    /// a resize can be driven through `drag`; a failing one means that test
    /// must inject `egui::PanelState` through `insert_persisted` instead, and
    /// this probe is deleted rather than weakened.
    #[test]
    fn dragging_the_context_panel_changes_where_its_controls_are() {
        let size = egui::vec2(1440.0, 900.0);
        let mut app = fixtures::mid_stream().app();
        app.router.go(Screen::Session);
        let mut harness = Harness::new(size, ThemeChoice::Dark);

        let before = harness.settle(|ui| app.frame_ui(ui));
        let chip = before
            .rect_of("FILES")
            .expect("the right panel's FILES tab is not in the frame");
        let from = egui::pos2(chip.min.x - crate::theme::space::P12, chip.center().y);
        let to = from - egui::vec2(80.0, 0.0);

        let after = harness.drag(from, to, |ui| app.frame_ui(ui));
        let moved = after
            .rect_of("FILES")
            .expect("the right panel vanished during the drag");

        assert!(
            moved.min.x <= chip.min.x - 40.0,
            "the right panel's splitter did not follow the drag: FILES moved from x={:.1} to x={:.1}",
            chip.min.x,
            moved.min.x
        );
    }
}
