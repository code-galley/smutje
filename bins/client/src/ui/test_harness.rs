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

    /// Delivers `key` on the first pass, then lets focus settle.
    ///
    /// Focus lands on the frame *after* the key, so a single pass would read
    /// the previous focus owner.
    pub fn press(&mut self, key: egui::Key, mut draw: impl FnMut(&mut egui::Ui)) -> Capture {
        let mut capture = None;
        for pass in 0..3 {
            let mut input = Self::input(self.size);
            if pass == 0 {
                input.events.push(egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let mut output = self.ctx.run_ui(input, |ui| draw(ui));
            output.textures_delta.clear();
            capture = Some(capture_frame(&output));
        }
        capture.expect("three passes ran")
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

    /// Renders an arbitrary closure. This is the harness's must-fail seam.
    pub fn render_with(
        size: Vec2,
        theme_choice: ThemeChoice,
        draw: impl FnMut(&mut egui::Ui),
    ) -> Capture {
        Harness::new(size, theme_choice).settle(draw)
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
}

impl Capture {
    /// The centre of the **topmost** node whose label is exactly `label`.
    ///
    /// Only the top bar sits above everything else in the frame, so the
    /// topmost match is the crumb even when another widget carries the same
    /// text — the sidebar's project row does. `None` when the label is absent,
    /// so the caller's `expect` names the failure.
    ///
    /// egui sets the node bounds from the widget rect in points, so the centre
    /// is a pointer position the harness can click with no scaling.
    pub fn label_center(&self, label: &str) -> Option<Pos2> {
        let tree = self.tree.as_ref()?;
        tree.nodes
            .iter()
            .filter(|(_, node)| node.label() == Some(label))
            .filter_map(|(_, node)| node.bounds())
            .map(|bounds| {
                Pos2::new(
                    ((bounds.x0 + bounds.x1) * 0.5) as f32,
                    ((bounds.y0 + bounds.y1) * 0.5) as f32,
                )
            })
            .min_by(|left, right| left.y.total_cmp(&right.y))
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
    use crate::theme::ThemeChoice;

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
}
