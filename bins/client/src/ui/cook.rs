// SPDX-License-Identifier: AGPL-3.0-or-later
//! The cook at work: a small painted Smutje that tosses a pancake for as long
//! as a model turn runs.
//!
//! Ported from `animation-sample/Cooking.dc.html` — the 2 s loop (dip, toss,
//! flip with squash, catch), the rising steam, the head bob and the eyes that
//! follow the pancake — as egui shapes rather than HTML/CSS/SVG. Nothing here
//! is rasterised and no image is embedded: every mark is painted with
//! `epaint` primitives inside the widget's own square.
//!
//! The widget is an **inline row**, not an overlay: the session screen paints
//! it inside the transcript's scroll area after the item walk, so it scrolls
//! with the conversation and reads as the last thing the agent is doing. It is
//! shown only while a turn exists; the idle screen carries no mascot and no
//! tail space.
//!
//! It is also a **fixed illustration**: every mark comes from the sample's own
//! palette (`BRAND_INK`, `BRAND_PAPER`, `BRAND_LINEN`, …) rather than from
//! [`Colors`](crate::theme::Colors), so the cook looks the same in the dark and
//! light themes. The surrounding chat stays themed; the drawing does not.
//!
//! The animation is driven by `SessionStatus` alone, never by streamed text
//! (`ui_session.rs` records why an inferred suffix was wrong). Only
//! [`CookState::Running`] asks for a repaint; every other state is a still
//! pose, so an idle session costs nothing per frame.

use egui::{
    Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, epaint::EllipseShape, pos2, vec2,
};
use smutje_protocol::SessionStatus;

use crate::theme::{
    self, BRAND_BLUSH, BRAND_INK, BRAND_LINEN, BRAND_PAN_INNER, BRAND_PAN_WELL, BRAND_PANCAKE,
    BRAND_PANCAKE_CRUST, BRAND_PANCAKE_SHINE, BRAND_PAPER, BRAND_PEACH, BRAND_PEACH_SHADE,
    BRAND_RUST, space,
};

/// One full toss, in seconds — the sample's loop.
pub const LOOP_SECONDS: f32 = 2.0;

/// The cook's illustration side on desktop.
///
/// Small on purpose: it is an illustration, not a control, so it does not need
/// the 44 pt touch floor. 56 keeps the toque, face, arm, pan and pancake
/// legible without turning the row into chrome.
pub const SIZE: f32 = 56.0;

/// The cook's illustration side on a phone. Smaller than [`SIZE`] so the row
/// never clips in the narrower transcript.
pub const SIZE_PHONE: f32 = 48.0;

/// What the cook is doing, derived from the server-reported session status.
///
/// There is no fourth "unknown" state: `Migrating` is frozen in the resting
/// pose because the brief forbids inventing a motion for it, and `Archived`
/// reads as idle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CookState {
    /// A model turn is in flight: run the loop.
    Running,
    /// The agent is blocked on a permission prompt: hold still and look at the
    /// user.
    Waiting,
    /// No turn is running, or the session is archived/migrating: resting pose,
    /// no steam.
    Resting,
}

impl CookState {
    /// The state a session status paints.
    #[must_use]
    pub const fn for_status(status: SessionStatus) -> Self {
        match status {
            SessionStatus::Active => Self::Running,
            SessionStatus::WaitingForPermission => Self::Waiting,
            SessionStatus::Idle | SessionStatus::Migrating | SessionStatus::Archived => {
                Self::Resting
            }
        }
    }

    /// The accessible name — the only wording the cook adds.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Running => "Smutje is cooking",
            Self::Waiting => "Smutje is waiting for you",
            Self::Resting => "Smutje is idle",
        }
    }

    /// The hover tooltip: one sentence naming the state and what it means.
    #[must_use]
    pub const fn hint(self) -> &'static str {
        match self {
            Self::Running => "Smutje is cooking. The model turn is running.",
            Self::Waiting => "Smutje is waiting for you. Answer the permission prompt to continue.",
            Self::Resting => "Smutje is idle. No model turn is running.",
        }
    }
}

/// Which part of the loop may move this frame.
///
/// The loop is the one animated thing this widget draws, so it is what a
/// reduced-motion flag gates. egui 0.37 has no `reduce_motion` option and the
/// client has no platform signal, so the switch lives here: [`reduced_motion`]
/// is the single place a later OS/AccessKit flag has to be threaded through.
#[must_use]
pub const fn animating(state: CookState) -> bool {
    matches!(state, CookState::Running) && !reduced_motion()
}

/// The component's one reduced-motion switch.
///
/// `false` today. `docs/ui-design.md` §6 already promises "no pulsing dot, no
/// slide-in sheet": a looping toss belongs to the same class. With it `true`
/// the running pose freezes on the loop's still first frame and no repaint is
/// requested; state changes still ease through
/// [`egui::Context::animate_bool_with_time`] (a 250 ms border tint, not a loop).
#[must_use]
const fn reduced_motion() -> bool {
    false
}

/// The illustration's side at this width: small on desktop, smaller on a phone.
#[must_use]
pub fn side(ctx: &egui::Context) -> f32 {
    if theme::is_phone_width(ctx) {
        SIZE_PHONE
    } else {
        SIZE
    }
}

/// Paints the cook inline in `ui`'s vertical flow, left-aligned on its own row.
///
/// `ui` is the transcript's content `Ui`, so the row scrolls with the
/// conversation. The small gap above it belongs to the widget: the caller adds
/// the normal tail space after it, and `last_rect` then includes both.
pub fn inline(ui: &mut Ui, status: SessionStatus) -> egui::Response {
    ui.add_space(space::P8);
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(side(ui.ctx())), Sense::hover());
    show(ui, rect, status)
}

/// Which eyes the face paints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eyes {
    /// Running: the pupils follow the pancake.
    Following,
    /// Waiting: open eyes, held on the user.
    Watching,
    /// Idle: the sample's closed curves.
    Closed,
}

/// One rising wisp of steam, in the loop's own terms.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Steam {
    /// 0 to 0.8; the sample fades in and out once per loop.
    pub opacity: f32,
    /// How far up the wisp has travelled, in design units.
    pub lift: f32,
}

/// Everything the painter needs for one frame, in the cook's 100 × 100 space.
///
/// Pure data: [`pose`] builds it from a time and a state, and the paint pass is
/// a straight reading of it. Tests cover the maths without a frame harness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Pan and arm rotation about the shoulder, radians (negative lifts).
    pub toss: f32,
    /// Head lift, design units (negative is up).
    pub bob: f32,
    /// Eye offset toward the pancake, design units.
    pub look: Vec2,
    /// Pancake offset from its rest place in the pan.
    pub pancake: Vec2,
    /// Pancake squash/stretch: `y` runs through 0 as it flips.
    pub pancake_scale: Vec2,
    /// Pancake spin, radians.
    pub pancake_angle: f32,
    /// Three steam wisps, oldest first.
    pub steam: [Steam; 3],
    /// Which eyes to draw.
    pub eyes: Eyes,
}

impl Pose {
    /// The still pose the sample pauses on.
    fn still(eyes: Eyes) -> Self {
        Self {
            toss: 0.0,
            bob: 0.0,
            look: Vec2::ZERO,
            pancake: Vec2::ZERO,
            pancake_scale: vec2(1.0, 1.0),
            pancake_angle: 0.0,
            steam: [Steam::default(); 3],
            eyes,
        }
    }
}

// ---------------------------------------------------------------------------
// The loop
// ---------------------------------------------------------------------------

// The sample's keyframes, as (fraction of the loop, value). TOSS and FLIP_ANGLE
// are degrees; BOB and the flip offsets are design units.

const TOSS: &[(f32, f32)] = &[
    (0.0, 0.0),
    (0.08, 6.0),
    (0.16, -14.0),
    (0.26, 0.0),
    (0.74, 0.0),
    (0.80, 4.0),
    (0.88, 0.0),
    (1.0, 0.0),
];

const BOB: &[(f32, f32)] = &[(0.0, 0.0), (0.5, -1.0), (1.0, 0.0)];

const FLIP_X: &[(f32, f32)] = &[
    (0.0, 0.0),
    (0.14, 0.0),
    (0.22, -1.2),
    (0.34, -2.4),
    (0.46, -2.8),
    (0.58, -2.0),
    (0.72, -0.6),
    (0.78, 0.0),
    (0.82, 0.0),
    (0.88, 0.0),
    (1.0, 0.0),
];

const FLIP_Y: &[(f32, f32)] = &[
    (0.0, 0.0),
    (0.14, 0.0),
    (0.22, -14.0),
    (0.34, -26.0),
    (0.46, -30.0),
    (0.58, -24.0),
    (0.72, -7.0),
    (0.78, 0.0),
    (0.82, 1.2),
    (0.88, 0.0),
    (1.0, 0.0),
];

const FLIP_SCALE_X: &[(f32, f32)] = &[
    (0.0, 1.0),
    (0.78, 1.0),
    (0.82, 1.1),
    (0.88, 1.0),
    (1.0, 1.0),
];

const FLIP_SCALE_Y: &[(f32, f32)] = &[
    (0.0, 1.0),
    (0.14, 1.0),
    (0.22, 0.4),
    (0.34, -1.0),
    (0.46, -0.3),
    (0.58, 0.6),
    (0.72, 1.0),
    (0.78, 1.0),
    (0.82, 0.8),
    (0.88, 1.0),
    (1.0, 1.0),
];

const FLIP_ANGLE: &[(f32, f32)] = &[
    (0.0, 0.0),
    (0.14, 0.0),
    (0.22, -8.0),
    (0.34, -14.0),
    (0.46, -10.0),
    (0.58, -4.0),
    (0.72, 0.0),
    (0.78, 0.0),
    (1.0, 0.0),
];

/// Samples a keyframe track with a smoothstep between neighbours.
///
/// The sample's CSS uses `ease-in-out` for the toss and a cubic-bezier for the
/// flip; one easing for both is what keeps this small and reads the same at
/// 72 pt.
fn track(t: f32, keys: &[(f32, f32)]) -> f32 {
    for pair in keys.windows(2) {
        let ((t0, v0), (t1, v1)) = (pair[0], pair[1]);
        if t <= t1 {
            let u = ((t - t0) / (t1 - t0).max(f32::EPSILON)).clamp(0.0, 1.0);
            let eased = u * u * (3.0 - 2.0 * u);
            return v0 + (v1 - v0) * eased;
        }
    }
    keys.last().map_or(0.0, |key| key.1)
}

/// The pose for `t` seconds into a turn's clock in `state`.
///
/// Only `Running` moves. The pose is continuous across the loop boundary — the
/// steam's three wisps share the 2 s period with offsets, so a turn that starts
/// mid-loop never pops.
#[must_use]
pub fn pose(t: f32, state: CookState) -> Pose {
    if !animating(state) {
        return Pose::still(match state {
            CookState::Resting => Eyes::Closed,
            CookState::Waiting | CookState::Running => Eyes::Watching,
        });
    }

    let phase = (t / LOOP_SECONDS).rem_euclid(1.0);
    let pancake = vec2(track(phase, FLIP_X), track(phase, FLIP_Y));
    let steam = std::array::from_fn(|index| {
        let p = (phase + index as f32 * 0.33).fract();
        let curve = (p * std::f32::consts::PI).sin();
        Steam {
            opacity: curve * curve * 0.8,
            lift: p * STEAM_RISE,
        }
    });
    Pose {
        toss: track(phase, TOSS).to_radians(),
        bob: track(phase, BOB),
        // The pupils follow the pancake, clamped so they stay on the face.
        look: vec2(
            (pancake.x * 0.07).clamp(-1.4, 1.4),
            (pancake.y * 0.06).clamp(-1.4, 0.6),
        ),
        pancake,
        pancake_scale: vec2(track(phase, FLIP_SCALE_X), track(phase, FLIP_SCALE_Y)),
        pancake_angle: track(phase, FLIP_ANGLE).to_radians(),
        steam,
        eyes: Eyes::Following,
    }
}

// ---------------------------------------------------------------------------
// Geometry
// ---------------------------------------------------------------------------

/// Design units across the square.
const UNIT: f32 = 100.0;
/// The arm's pivot (the shoulder), design units.
const PIVOT: Pos2 = pos2(63.0, 60.0);
/// The hand at rest.
const HAND: Pos2 = pos2(71.0, 55.0);
/// The pan's centre at rest.
const PAN_CENTRE: Pos2 = pos2(83.0, 53.0);
/// The pan's radii at rest.
const PAN_RADIUS: Vec2 = vec2(9.0, 3.4);
/// The pancake sits this far above the pan's centre.
const PANCAKE_LIFT: f32 = 1.8;
/// The pancake's radii at rest: a shallow disc, like the sample's.
const PANCAKE_RADIUS: Vec2 = vec2(6.0, 2.4);
/// Steam wisps: the first one's x, the spacing between them, their curl.
const STEAM_X: f32 = 78.0;
const STEAM_STEP: f32 = 4.5;
const STEAM_TOP: f32 = 34.0;
const STEAM_BOTTOM: f32 = 45.5;
const STEAM_RISE: f32 = 7.0;

fn rotate(pivot: Pos2, point: Pos2, angle: f32) -> Pos2 {
    pivot + egui::emath::Rot2::from_angle(angle) * (point - pivot)
}

fn unit(rect: Rect) -> f32 {
    rect.width() / UNIT
}

/// `x, y` in design units as a screen position inside `rect`.
fn at(rect: Rect, x: f32, y: f32) -> Pos2 {
    rect.min + vec2(x, y) * unit(rect)
}

/// A design-unit rect as a screen rect inside `rect`.
fn box_at(rect: Rect, x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
    Rect::from_min_max(at(rect, x0, y0), at(rect, x1, y1))
}

fn stroke(rect: Rect, color: Color32, width: f32) -> Stroke {
    Stroke::new((width * unit(rect)).max(1.0), color)
}

fn corner(rect: Rect, design_radius: f32) -> u8 {
    (design_radius * unit(rect)).round().clamp(0.0, 255.0) as u8
}

impl Pose {
    /// The pan's centre after the toss rotation.
    fn pan_centre(&self) -> Pos2 {
        rotate(PIVOT, PAN_CENTRE, self.toss)
    }

    /// The pancake's centre, in the pan's frame but outside its rotation.
    fn pancake_centre(&self) -> Pos2 {
        self.pan_centre() + vec2(self.pancake.x, self.pancake.y - PANCAKE_LIFT)
    }
}

/// The cook's painted extents for `pose`, in design units.
///
/// One upper bound over every mark the paint pass makes: the body, the head
/// (with its bob), the arm and pan (with the toss), the pancake (with its
/// squash and spin) and the steam. The test uses it to prove the animation
/// never leaves the allocated square at any phase.
#[must_use]
#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "read by the pose-bounds test; the paint pass is its consumer in spirit"
    )
)]
pub fn pose_bounds(pose: &Pose) -> Rect {
    let mut bounds = Rect::from_min_max(pos2(31.0, 20.0 + pose.bob), pos2(69.0, 92.0));

    let hand = rotate(PIVOT, HAND, pose.toss);
    bounds = bounds.union(Rect::from_two_pos(PIVOT, hand).expand(4.0));

    let pan = pose.pan_centre();
    bounds = bounds.union(Rect::from_center_size(
        pan,
        (PAN_RADIUS + vec2(2.0, 3.0)) * 2.0,
    ));

    let centre = pose.pancake_centre();
    let rx = PANCAKE_RADIUS.x * pose.pancake_scale.x.abs();
    let ry = PANCAKE_RADIUS.y * pose.pancake_scale.y.abs();
    let (sin, cos) = pose.pancake_angle.sin_cos();
    let half = vec2(
        (rx * cos).abs() + (ry * sin).abs(),
        (rx * sin).abs() + (ry * cos).abs(),
    ) + Vec2::splat(1.6);
    bounds = bounds.union(Rect::from_center_size(centre, half * 2.0));

    for (index, wisp) in pose.steam.iter().enumerate() {
        if wisp.opacity <= 0.01 {
            continue;
        }
        let x = STEAM_X + index as f32 * STEAM_STEP;
        bounds = bounds.union(Rect::from_min_max(
            pos2(x - 2.5, STEAM_TOP - wisp.lift - 1.5),
            pos2(x + 2.5, STEAM_BOTTOM + 1.0),
        ));
    }

    bounds
}

// ---------------------------------------------------------------------------
// The widget
// ---------------------------------------------------------------------------

/// Paints the cook at `rect` for `status`, and returns its (hover-only)
/// response.
///
/// Non-interactive by design: [`Sense::hover`] keeps the pointer working
/// underneath, and the AccessKit node carries a role and a label so a screen
/// reader announces the turn without the widget printing status text of its
/// own — the composer already prints WORKING/IDLE. The illustration is painted
/// from fixed colours, so there is no `Colors` parameter to theme.
pub fn show(ui: &mut Ui, rect: Rect, status: SessionStatus) -> egui::Response {
    let state = CookState::for_status(status);
    let response = ui.interact(rect, ui.scope_id().with("smutje-cook"), Sense::hover());

    let now = ui.input(|input| input.time) as f32;
    paint(ui.painter(), rect, &pose(now, state));

    if animating(state) {
        // The loop is the point: keep asking until the turn ends. No other
        // state requests a repaint.
        ui.ctx().request_repaint();
    }

    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, state.label()));
    response.on_hover_text(state.hint())
}

fn paint(painter: &egui::Painter, rect: Rect, pose: &Pose) {
    // No background, border or glow: what paints is the illustration alone.
    let painter = painter.with_clip_rect(painter.clip_rect().intersect(rect));

    paint_steam(&painter, rect, pose);
    paint_body(&painter, rect);
    paint_head(&painter, rect, pose);
    paint_arm_and_pan(&painter, rect, pose);
}

fn paint_steam(painter: &egui::Painter, rect: Rect, pose: &Pose) {
    for (index, wisp) in pose.steam.iter().enumerate() {
        if wisp.opacity <= 0.01 {
            continue;
        }
        let x = STEAM_X + index as f32 * STEAM_STEP;
        let points = [
            at(rect, x, STEAM_BOTTOM - wisp.lift),
            at(rect, x - 2.4, 42.0 - wisp.lift),
            at(rect, x + 2.4, 38.0 - wisp.lift),
            at(rect, x, STEAM_TOP - wisp.lift),
        ];
        // The sample's stroke-opacity (`0.35`) times the wisp's own fade.
        let alpha = (0.35 * wisp.opacity).clamp(0.0, 1.0);
        painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
            points,
            false,
            Color32::TRANSPARENT,
            stroke(rect, BRAND_INK.gamma_multiply(alpha), 1.5),
        ));
    }
}

fn paint_body(painter: &egui::Painter, rect: Rect) {
    let ink = BRAND_INK;
    let paper = BRAND_PAPER;

    // Feet first, so the coat's outline sits on top of them.
    for [x0, x1] in [[34.0, 44.0], [56.0, 66.0]] {
        painter.rect(
            box_at(rect, x0, 88.0, x1, 92.0),
            corner(rect, 2.0),
            ink,
            Stroke::NONE,
            StrokeKind::Inside,
        );
    }

    // The coat: the sample's white jacket.
    painter.rect(
        box_at(rect, 30.0, 56.0, 70.0, 88.0),
        corner(rect, 6.0),
        paper,
        stroke(rect, ink, 2.2),
        StrokeKind::Inside,
    );

    // Two of the sample's five stripes; the apron covers the middle.
    for y in [62.0, 67.0] {
        painter.line_segment(
            [at(rect, 31.0, y), at(rect, 69.0, y)],
            stroke(rect, ink.gamma_multiply(0.5), 2.0),
        );
    }

    // The apron, with three accent marks standing in for the sample's `$_`.
    painter.rect(
        box_at(rect, 39.0, 65.0, 61.0, 85.0),
        corner(rect, 3.0),
        BRAND_LINEN,
        stroke(rect, ink, 1.6),
        StrokeKind::Inside,
    );
    for (y, x1) in [(70.0, 57.0), (74.0, 52.0), (78.0, 57.0)] {
        painter.line_segment(
            [at(rect, 43.0, y), at(rect, x1, y)],
            stroke(rect, BRAND_RUST, 1.8),
        );
    }

    // A soft highlight down the coat's left edge keeps it from reading flat.
    painter.line_segment(
        [at(rect, 33.5, 58.5), at(rect, 33.5, 63.0)],
        stroke(rect, ink.gamma_multiply(0.35), 1.4),
    );
}

fn paint_head(painter: &egui::Painter, rect: Rect, pose: &Pose) {
    let ink = BRAND_INK;
    let paper = BRAND_PAPER;
    let bob = pose.bob;

    // Ears behind the face.
    for [x0, x1] in [[31.5, 35.5], [64.5, 68.5]] {
        painter.rect(
            box_at(rect, x0, 46.0 + bob, x1, 52.0 + bob),
            corner(rect, 2.0),
            BRAND_PEACH,
            stroke(rect, ink, 1.6),
            StrokeKind::Inside,
        );
    }

    painter.rect(
        box_at(rect, 35.0, 42.0 + bob, 65.0, 60.0 + bob),
        corner(rect, 5.0),
        BRAND_PEACH,
        stroke(rect, ink, 2.2),
        StrokeKind::Inside,
    );

    // Blush tabs, the sample's accent over the peach, pre-blended in `theme`
    // because a half-transparent accent would need a forbidden constructor.
    for [x0, x1] in [[38.5, 43.0], [57.0, 61.5]] {
        painter.rect(
            box_at(rect, x0, 50.5 + bob, x1, 53.5 + bob),
            corner(rect, 1.5),
            BRAND_BLUSH,
            Stroke::NONE,
            StrokeKind::Inside,
        );
    }

    painter.rect(
        box_at(rect, 48.0, 47.5 + bob, 52.0, 51.5 + bob),
        corner(rect, 1.5),
        BRAND_PEACH_SHADE,
        Stroke::NONE,
        StrokeKind::Inside,
    );

    match pose.eyes {
        Eyes::Closed => {
            for (x0, x1) in [(40.5, 43.5), (56.5, 59.5)] {
                painter.line_segment(
                    [
                        at(rect, x0, 46.8 + bob),
                        at(rect, (x0 + x1) * 0.5, 45.8 + bob),
                    ],
                    stroke(rect, ink, 1.6),
                );
                painter.line_segment(
                    [
                        at(rect, (x0 + x1) * 0.5, 45.8 + bob),
                        at(rect, x1, 46.8 + bob),
                    ],
                    stroke(rect, ink, 1.6),
                );
            }
        }
        Eyes::Watching | Eyes::Following => {
            let look = pose.look;
            for x in [42.0, 58.0] {
                painter.circle_filled(
                    at(rect, x + look.x, 46.0 + bob + look.y),
                    (1.55 * unit(rect)).max(0.7),
                    ink,
                );
            }
        }
    }

    // Moustache and smile, one path each.
    painter.line(
        vec![
            at(rect, 40.5, 53.5 + bob),
            at(rect, 45.0, 55.2 + bob),
            at(rect, 50.0, 54.0 + bob),
            at(rect, 55.0, 55.2 + bob),
            at(rect, 59.5, 53.5 + bob),
        ],
        stroke(rect, ink, 2.0),
    );
    painter.line(
        vec![
            at(rect, 46.5, 57.3 + bob),
            at(rect, 50.0, 58.3 + bob),
            at(rect, 53.5, 57.3 + bob),
        ],
        stroke(rect, ink, 1.4),
    );

    // The toque last: its band meets the face's top edge. The puff is wider
    // than the band, as the sample draws it.
    painter.rect(
        box_at(rect, 34.0, 21.0 + bob, 66.0, 36.0 + bob),
        corner(rect, 6.0),
        paper,
        stroke(rect, ink, 2.2),
        StrokeKind::Inside,
    );
    painter.rect(
        box_at(rect, 36.0, 35.0 + bob, 64.0, 42.0 + bob),
        corner(rect, 3.0),
        paper,
        stroke(rect, ink, 2.2),
        StrokeKind::Inside,
    );
}

fn paint_arm_and_pan(painter: &egui::Painter, rect: Rect, pose: &Pose) {
    let ink = BRAND_INK;
    let hand = rotate(PIVOT, HAND, pose.toss);
    let pan = pose.pan_centre();

    // The sleeve is an outlined capsule rather than a stick: ink first, then
    // the paper-coloured body of the arm, the sample's double line.
    painter.line_segment(
        [at(rect, PIVOT.x, PIVOT.y), at(rect, hand.x, hand.y)],
        stroke(rect, ink, 7.2),
    );
    painter.circle_filled(at(rect, PIVOT.x, PIVOT.y), (3.6 * unit(rect)).max(1.0), ink);
    painter.line_segment(
        [at(rect, PIVOT.x, PIVOT.y), at(rect, hand.x, hand.y)],
        stroke(rect, BRAND_PAPER, 4.4),
    );
    painter.circle_filled(
        at(rect, PIVOT.x, PIVOT.y),
        (2.2 * unit(rect)).max(1.0),
        BRAND_PAPER,
    );

    // The handle, then the pan: ink rim, the sample's two navy wells.
    painter.line_segment(
        [at(rect, hand.x, hand.y), at(rect, pan.x - 6.8, pan.y + 0.2)],
        stroke(rect, ink, 2.6),
    );
    painter.add(EllipseShape {
        center: at(rect, pan.x, pan.y),
        radius: PAN_RADIUS * unit(rect),
        fill: BRAND_PAN_WELL,
        stroke: stroke(rect, ink, 1.4),
        angle: pose.toss,
    });
    painter.add(EllipseShape {
        center: at(rect, pan.x, pan.y - 0.6),
        radius: vec2(PAN_RADIUS.x - 2.0, PAN_RADIUS.y - 1.4) * unit(rect),
        fill: BRAND_PAN_INNER,
        stroke: Stroke::NONE,
        angle: pose.toss,
    });

    // The hand over the handle's root.
    painter.circle(
        at(rect, hand.x, hand.y),
        (2.9 * unit(rect)).max(1.0),
        BRAND_PEACH,
        stroke(rect, ink, 1.4),
    );

    // The pancake: crust, batter, and a shine that only shows while it is
    // the right way up.
    let centre = pose.pancake_centre();
    let rx = PANCAKE_RADIUS.x * pose.pancake_scale.x.abs();
    let ry = PANCAKE_RADIUS.y * pose.pancake_scale.y.abs();
    painter.add(EllipseShape {
        center: at(rect, centre.x, centre.y),
        radius: vec2(rx, ry) * unit(rect),
        fill: BRAND_PANCAKE_CRUST,
        stroke: stroke(rect, ink, 1.2),
        angle: pose.pancake_angle,
    });
    if ry * unit(rect) >= 0.8 {
        painter.add(EllipseShape {
            center: at(rect, centre.x, centre.y - 0.5),
            radius: vec2(rx * 0.78, ry * 0.62) * unit(rect),
            fill: BRAND_PANCAKE,
            stroke: Stroke::NONE,
            angle: pose.pancake_angle,
        });
        if pose.pancake_scale.y > 0.0 {
            painter.add(EllipseShape {
                center: at(rect, centre.x - 1.6, centre.y - 1.2),
                radius: vec2(rx * 0.3, ry * 0.3) * unit(rect),
                fill: BRAND_PANCAKE_SHINE,
                stroke: Stroke::NONE,
                angle: pose.pancake_angle,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every status lands on the state the brief names.
    #[test]
    fn every_status_maps_to_the_designed_cook_state() {
        let cases = [
            (SessionStatus::Active, CookState::Running),
            (SessionStatus::WaitingForPermission, CookState::Waiting),
            (SessionStatus::Idle, CookState::Resting),
            (SessionStatus::Migrating, CookState::Resting),
            (SessionStatus::Archived, CookState::Resting),
        ];
        for (status, expected) in cases {
            assert_eq!(
                CookState::for_status(status),
                expected,
                "{status:?} must paint {expected:?}"
            );
        }
    }

    /// Only a running turn animates; every still state is still at every time.
    #[test]
    fn only_the_running_state_has_motion() {
        assert!(animating(CookState::Running));
        for state in [CookState::Waiting, CookState::Resting] {
            assert!(!animating(state), "{state:?} must not request repaints");
            let first = pose(0.0, state);
            let later = pose(1.37, state);
            assert_eq!(first, later, "{state:?} must not move with the clock");
            assert_eq!(first.steam, [Steam::default(); 3]);
            assert_eq!(first.pancake, Vec2::ZERO);
        }
        assert_eq!(pose(0.4, CookState::Waiting).eyes, Eyes::Watching);
        assert_eq!(pose(0.4, CookState::Resting).eyes, Eyes::Closed);
        assert_eq!(pose(0.4, CookState::Running).eyes, Eyes::Following);
    }

    /// The toss really leaves the pan: the pancake rises above it mid-loop and
    /// the arm swings past the shoulder.
    #[test]
    fn the_running_loop_tosses_the_pancake() {
        let rest = pose(0.0, CookState::Running);
        let mut highest = f32::MAX;
        let mut lowest = f32::MAX;
        let mut swing: f32 = 0.0;
        for step in 0..=200 {
            let p = pose(step as f32 * 0.01, CookState::Running);
            highest = highest.min(p.pancake.y);
            lowest = lowest.min(p.pancake_scale.y);
            swing = swing.max(p.toss.abs());
            assert!(p.steam.iter().any(|wisp| wisp.opacity > 0.0));
        }
        assert!(
            highest <= -25.0,
            "the pancake must climb about 30 units mid-loop, got {highest}"
        );
        assert!(
            lowest < 0.0,
            "the pancake must flip through its edge, got scale {lowest}"
        );
        assert!(
            swing > 0.2,
            "the arm must swing more than 0.2 rad at the toss, got {swing}"
        );
        assert_eq!(
            rest.pancake,
            Vec2::ZERO,
            "the loop starts with it in the pan"
        );
    }

    /// The loop's end is its beginning: no field jumps across the seam.
    #[test]
    fn the_loop_is_seamless() {
        let end = pose(LOOP_SECONDS - 0.001, CookState::Running);
        let start = pose(0.0, CookState::Running);
        let close = |a: f32, b: f32| (a - b).abs() < 0.05;
        assert!(
            close(end.toss, start.toss),
            "{} vs {}",
            end.toss,
            start.toss
        );
        assert!(close(end.bob, start.bob));
        assert!(close(end.pancake.x, start.pancake.x));
        assert!(close(end.pancake.y, start.pancake.y));
        assert!(close(end.steam[0].opacity, start.steam[0].opacity));
        assert!(close(end.steam[1].opacity, start.steam[1].opacity));
    }

    /// The pose stays inside the square at every phase, in every state — and
    /// therefore inside whatever row rect the caller allocates.
    #[test]
    fn the_pose_stays_within_the_allocated_square() {
        let square = Rect::from_min_size(pos2(10.0, 20.0), Vec2::splat(SIZE));
        assert_eq!(square.size(), Vec2::splat(SIZE));

        let inside = Rect::from_min_size(Pos2::ZERO, Vec2::splat(UNIT));
        for state in [CookState::Running, CookState::Waiting, CookState::Resting] {
            for step in 0..400 {
                let t = step as f32 * 0.01;
                let bounds = pose_bounds(&pose(t, state));
                assert!(
                    inside.contains_rect(bounds),
                    "{state:?} at {t:.2}s leaves the 100-unit square: {bounds:?}"
                );
                let painted = Rect::from_min_max(
                    at(square, bounds.min.x, bounds.min.y),
                    at(square, bounds.max.x, bounds.max.y),
                );
                assert!(
                    square.contains_rect(painted),
                    "{state:?} at {t:.2}s paints outside its {SIZE} pt square: {painted:?}"
                );
            }
        }
    }

    /// Every shape one frame of [`show`] emits, flattened out of `Shape::Vec`.
    ///
    /// The test paints into a real context and reads the frame's shapes, so a
    /// card, a themed ink or a missing part is observable rather than assumed
    /// from the source.
    fn painted(theme_choice: theme::ThemeChoice) -> Vec<egui::Shape> {
        let ctx = egui::Context::default();
        ctx.set_fonts(theme::font_definitions());
        let input = || egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0))),
            ..Default::default()
        };
        let mut priming = ctx.run_ui(input(), |_ui| {});
        priming.textures_delta.clear();
        theme::apply(&ctx, theme_choice, 15.0, theme::AccentSwatch::default());
        let mut output = ctx.run_ui(input(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(SIZE), Sense::hover());
            show(ui, rect, SessionStatus::Active);
        });
        output.textures_delta.clear();

        fn flatten(shape: &egui::Shape, out: &mut Vec<egui::Shape>) {
            match shape {
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        flatten(shape, out);
                    }
                }
                other => out.push(other.clone()),
            }
        }

        let mut shapes = Vec::new();
        for clipped in &output.shapes {
            flatten(&clipped.shape, &mut shapes);
        }
        shapes
    }

    /// Every colour a shape fills or strokes with.
    fn painted_colors(shapes: &[egui::Shape]) -> std::collections::BTreeSet<[u8; 4]> {
        fn solid(mode: &egui::epaint::ColorMode) -> Option<Color32> {
            match mode {
                egui::epaint::ColorMode::Solid(color) => Some(*color),
                egui::epaint::ColorMode::UV(_) => None,
            }
        }

        let mut colors = std::collections::BTreeSet::new();
        for shape in shapes {
            let (fill, stroke) = match shape {
                egui::Shape::Rect(shape) => (Some(shape.fill), Some(shape.stroke.color)),
                egui::Shape::Circle(shape) => (Some(shape.fill), Some(shape.stroke.color)),
                egui::Shape::Ellipse(shape) => (Some(shape.fill), Some(shape.stroke.color)),
                egui::Shape::LineSegment { stroke, .. } => (None, Some(stroke.color)),
                egui::Shape::Path(shape) => (Some(shape.fill), solid(&shape.stroke.color)),
                egui::Shape::CubicBezier(shape) => (Some(shape.fill), solid(&shape.stroke.color)),
                _ => (None, None),
            };
            for color in fill.into_iter().chain(stroke) {
                colors.insert(color.to_array());
            }
        }
        colors
    }

    /// The badge is gone: the illustration paints no rect anywhere near the
    /// full square, so there is no card, border or glow behind the character.
    #[test]
    fn the_illustration_paints_no_badge_rectangle() {
        let shapes = painted(theme::ThemeChoice::Dark);
        let mut rects = 0;
        for shape in &shapes {
            if let egui::Shape::Rect(rect) = shape {
                rects += 1;
                assert!(
                    rect.rect.width() < SIZE * 0.6 && rect.rect.height() < SIZE * 0.6,
                    "the cook still paints a card behind the character: {:?}",
                    rect.rect
                );
            }
        }
        assert!(
            rects >= 4,
            "the body's own rects did not paint, so the card assertion proved nothing: {rects}"
        );
    }

    /// The illustration is a fixed drawing, not a themed surface: both themes
    /// paint the same shapes from the sample's own palette.
    #[test]
    fn the_illustration_uses_the_same_fixed_palette_in_both_themes() {
        let dark = painted(theme::ThemeChoice::Dark);
        let light = painted(theme::ThemeChoice::Light);
        assert_eq!(
            dark.len(),
            light.len(),
            "the cook paints a different number of shapes per theme ({} dark, {} light)",
            dark.len(),
            light.len()
        );

        let dark_colors = painted_colors(&dark);
        let light_colors = painted_colors(&light);
        assert_eq!(
            dark_colors, light_colors,
            "the cook's colours follow the theme; it must be a fixed illustration"
        );
        for (name, color) in [
            ("BRAND_INK", BRAND_INK),
            ("BRAND_PAPER", BRAND_PAPER),
            ("BRAND_LINEN", BRAND_LINEN),
            ("BRAND_RUST", BRAND_RUST),
            ("BRAND_PAN_WELL", BRAND_PAN_WELL),
            ("BRAND_PAN_INNER", BRAND_PAN_INNER),
            ("BRAND_PEACH", BRAND_PEACH),
        ] {
            assert!(
                dark_colors.contains(&color.to_array()),
                "{name} is not painted, so the port is not using the sample palette: {dark_colors:?}"
            );
        }
    }

    /// The three accessible names are the brief's and are distinct.
    #[test]
    fn the_accessible_names_say_what_the_cook_is_doing() {
        assert_eq!(CookState::Running.label(), "Smutje is cooking");
        assert_eq!(CookState::Waiting.label(), "Smutje is waiting for you");
        assert_eq!(CookState::Resting.label(), "Smutje is idle");
        for state in [CookState::Running, CookState::Waiting, CookState::Resting] {
            assert!(!state.hint().is_empty(), "{state:?} must have a tooltip");
        }
    }
}
