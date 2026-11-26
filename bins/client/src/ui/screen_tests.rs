// SPDX-License-Identifier: AGPL-3.0-or-later
//! The FOUND-10 acceptance matrix: five destinations at four sizes in both
//! themes (D-35, D-36).
//!
//! Every case names the fixture it renders and requires a string only that
//! route can paint, so the shared shell's chrome can never satisfy the
//! assertion. The minimum is the title-only `FirstRun` route's text count at the
//! same size and theme plus two, measured from a real frame rather than guessed:
//! a screen that silently stops drawing fails.
//!
//! One route is exempt from the plus-two minimum: `FirstRun` is a title-only
//! body in this phase (Phase 7 owns its content, and `ui_main.rs` says so at the
//! route). It cannot beat its own floor; its route-specific signature and the
//! non-zero shape count are the guard. `AgentChat` was exempt while it was a
//! placeholder; since Phase 5 it paints a real focus frame — header, column,
//! sidebar — so its floor is measured from `FirstRun` and `AgentChat` is held to
//! the plus-two rule like every other destination.
//!
//! 1280×720 and 900×900 both resolve to **Desktop** under D-28, so this matrix
//! contains no Compact size; plan 03's 899×900 and 800 px cases are the Compact
//! coverage.

use chrono::{Duration, Utc};
use smutje_protocol::{
    EditorDiagnostic, EditorSeverity, EventPayload, FileEntry, FileTree, Message, MessageId,
    MessageRole, ModelInfo, Part, PartId, PermissionDecision, SessionStatus, TextPosition,
    TextRange, UpdateSessionRequest,
};
use uuid::Uuid;

use crate::{
    api::ApiError,
    app::ClientApp,
    router::{LayoutClass, Screen},
    state::{BottomTab, EditorTabState, MobileTab},
    theme::{ThemeChoice, size, space},
    ui::{
        cook,
        fixtures::{self, Fixture},
        test_harness::{self, Capture, Harness},
    },
};

/// One rendered case: the screen, the fixture it renders, and the strings only
/// that route can paint.
struct Case {
    screen: Screen,
    fixture: fn() -> Fixture,
    signatures: &'static [&'static str],
}

const CASES: [Case; 5] = [
    Case {
        screen: Screen::Projects,
        fixture: fixtures::empty,
        signatures: &["NO PROJECT SELECTED"],
    },
    Case {
        screen: Screen::Session,
        fixture: fixtures::mid_stream,
        // The transcript opens pinned to the bottom (SESSION-07), so a short
        // viewport legitimately culls the first message. Sign on text that
        // scrolls with the newest output, not on the opening turn: the newest
        // row (the diff patch) rather than the plan paragraph above it.
        signatures: &["retry(|| send())", "Fix sync push retries"],
    },
    Case {
        screen: Screen::Settings,
        fixture: fixtures::settings,
        signatures: &["Account & devices"],
    },
    Case {
        screen: Screen::AgentChat,
        // Since Phase 5 this is a real focus frame, not a placeholder: the
        // sparse fixture names the sidebar's first heading and the header's
        // honest absence, so a focus route that stopped painting fails here.
        fixture: fixtures::focus_sparse,
        signatures: &["CONTEXT", "context not reported"],
    },
    Case {
        screen: Screen::FirstRun,
        fixture: fixtures::empty,
        signatures: &["FIRST RUN"],
    },
];

/// The shared shell's floor at `size` in `theme`.
///
/// `FirstRun` is the title-only route, so its count is the chrome plus one body
/// string. Every other route must beat it by two — its own body and a second
/// line that route alone paints — or shell chrome could satisfy the assertion.
///
/// The floor is deliberately **not** read from `AgentChat`: that route was the
/// title-only placeholder this used to measure, and since Phase 5 it paints a
/// header, a column and a sidebar. A floor measured from a route with content is
/// not a floor, and leaving it there made every other case's margin meaningless
/// the moment the shell panels were dropped from that route (05-01 recorded the
/// frame falling from 34 texts to 15).
///
/// Measured by `report_screen_text_counts`, one line per
/// `(fixture, screen, size, class, theme)`. These are a record, not assertions:
/// the derived `floor + 2` rule is the assertion, and a count would rot the
/// moment a label changes.
///
/// **The margins shrank when this was re-based, and `Projects` is now the one to
/// watch.** At every Desktop size the floor is 34 and `Projects` paints exactly
/// 36 — the rule's own minimum, with no slack — and at 390 it is 18 against 17.
/// That is not a reason to lower the rule: `Projects` is a real destination and
/// the floor is a real title-only frame, so the two-text gap is the honest
/// measurement. It is a reason to keep an eye on the welcome route: a label lost
/// there fails here, by name.
///
/// ```text
/// empty Projects 1440×900 Desktop Dark: 36
/// mid_stream Session 1440×900 Desktop Dark: 63
/// settings Settings 1440×900 Desktop Dark: 49
/// focus_sparse AgentChat 1440×900 Desktop Dark: 50
/// empty FirstRun 1440×900 Desktop Dark: 34
/// empty Projects 1440×900 Desktop Light: 36
/// mid_stream Session 1440×900 Desktop Light: 63
/// settings Settings 1440×900 Desktop Light: 49
/// focus_sparse AgentChat 1440×900 Desktop Light: 50
/// empty FirstRun 1440×900 Desktop Light: 34
/// empty Projects 1280×720 Desktop Dark: 36
/// mid_stream Session 1280×720 Desktop Dark: 61
/// settings Settings 1280×720 Desktop Dark: 49
/// focus_sparse AgentChat 1280×720 Desktop Dark: 48
/// empty FirstRun 1280×720 Desktop Dark: 34
/// empty Projects 1280×720 Desktop Light: 36
/// mid_stream Session 1280×720 Desktop Light: 61
/// settings Settings 1280×720 Desktop Light: 49
/// focus_sparse AgentChat 1280×720 Desktop Light: 48
/// empty FirstRun 1280×720 Desktop Light: 34
/// empty Projects 900×900 Desktop Dark: 36
/// mid_stream Session 900×900 Desktop Dark: 61
/// settings Settings 900×900 Desktop Dark: 41
/// focus_sparse AgentChat 900×900 Desktop Dark: 50
/// empty FirstRun 900×900 Desktop Dark: 34
/// empty Projects 900×900 Desktop Light: 36
/// mid_stream Session 900×900 Desktop Light: 61
/// settings Settings 900×900 Desktop Light: 41
/// focus_sparse AgentChat 900×900 Desktop Light: 50
/// empty FirstRun 900×900 Desktop Light: 34
/// empty Projects 390×844 Phone Dark: 18
/// mid_stream Session 390×844 Phone Dark: 39
/// settings Settings 390×844 Phone Dark: 23
/// focus_sparse AgentChat 390×844 Phone Dark: 30
/// empty FirstRun 390×844 Phone Dark: 15
/// empty Projects 390×844 Phone Light: 18
/// mid_stream Session 390×844 Phone Light: 39
/// settings Settings 390×844 Phone Light: 23
/// focus_sparse AgentChat 390×844 Phone Light: 30
/// empty FirstRun 390×844 Phone Light: 15
/// ```
fn floor(size: egui::Vec2, theme: ThemeChoice) -> usize {
    Harness::render(&fixtures::empty(), Screen::FirstRun, size, theme)
        .texts
        .len()
}

/// Whether this route paints a title and no body of its own in this phase.
///
/// `FirstRun`'s content is Phase 7's; until then its body is one section label,
/// so it cannot clear a floor it helps define. It keeps a route-specific
/// signature and the non-zero shape check. `AgentChat` is not in this list any
/// more: Phase 5 gave it a real frame, so it obeys the plus-two rule.
fn is_title_only(screen: Screen) -> bool {
    matches!(screen, Screen::FirstRun)
}

/// Every screen draws at every FOUND-10 size in both themes.
///
/// One hundred and twenty passes: 40 cases × 3 settling passes. The class in
/// each failure message is `LayoutClass::from_width`'s answer, and the table
/// check below pins it to the class `Harness::sizes` claims for the size.
#[test]
fn every_screen_draws_at_every_size_in_both_themes() {
    for (width, height, _slug, expected_class) in Harness::sizes() {
        let size = egui::vec2(width, height);
        let class = LayoutClass::from_width(width);
        assert_eq!(
            format!("{class:?}"),
            expected_class,
            "{width}×{height} must resolve to {expected_class} under D-28, not {class:?}"
        );

        for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
            // Once per (size, theme): the title-only route is the frame every
            // other screen must beat.
            let floor = floor(size, theme);
            for case in &CASES {
                let fixture = (case.fixture)();
                let case_name = format!(
                    "{} {:?} {width}×{height} {class:?} {theme:?}",
                    fixture.name, case.screen
                );
                // Title-only routes cannot beat the floor they define; the
                // signature is what proves they drew.
                let min = if is_title_only(case.screen) {
                    1
                } else {
                    floor + 2
                };
                Harness::render(&fixture, case.screen, size, theme).assert_drew(
                    &case_name,
                    min,
                    case.signatures,
                );
            }
        }
    }
}

/// Reports the distinct-text count of every case; asserts nothing.
///
/// This is the human's measurement pass. The numbers it prints are recorded
/// above [`floor`] and are deliberately not turned into assertions: the
/// derived `floor + 2` rule is the assertion, and a hard-coded count would rot
/// the moment a label changes.
#[test]
#[ignore = "reports counts; run with --ignored --nocapture"]
fn report_screen_text_counts() {
    for (width, height, _slug, expected_class) in Harness::sizes() {
        let size = egui::vec2(width, height);
        let class = LayoutClass::from_width(width);
        assert_eq!(
            format!("{class:?}"),
            expected_class,
            "{width}×{height} must report {expected_class} under D-28, not {class:?}"
        );

        for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
            for case in &CASES {
                let fixture = (case.fixture)();
                let capture = Harness::render(&fixture, case.screen, size, theme);
                println!(
                    "{} {:?} {width}×{height} {class:?} {theme:?}: {} texts",
                    fixture.name,
                    case.screen,
                    capture.texts.len()
                );
            }
        }
    }
}

/// Five screens, each exactly once, each with a signature.
///
/// This stops a later edit from deleting a screen from the matrix without
/// failing; an empty signature list would also make a case unfalsifiable.
#[test]
fn the_matrix_covers_every_screen() {
    assert_eq!(CASES.len(), 5, "FOUND-10 names five destinations");

    let names = ["Projects", "Session", "Settings", "AgentChat", "FirstRun"];
    let mut counts = [0usize; 5];
    for case in &CASES {
        let index = match case.screen {
            Screen::Projects => 0,
            Screen::Session => 1,
            Screen::Settings => 2,
            Screen::AgentChat => 3,
            Screen::FirstRun => 4,
        };
        counts[index] += 1;
        assert!(
            !case.signatures.is_empty(),
            "{:?} must declare at least one signature string",
            case.screen
        );
    }

    for (index, count) in counts.iter().enumerate() {
        assert_eq!(
            *count, 1,
            "{:?} appears {count} times in CASES, expected exactly once",
            names[index]
        );
    }

    // The exemption list is exactly `FirstRun`. `AgentChat` was in it while it
    // was a placeholder; since Phase 5 it paints a header, a column and a
    // sidebar, so leaving it exempt would hand the one route this phase built
    // the weakest possible minimum (1) and hide a regression behind it.
    assert!(
        is_title_only(Screen::FirstRun),
        "FirstRun is Phase 7's content and is still title-only"
    );
    assert!(
        !is_title_only(Screen::AgentChat),
        "AgentChat must clear floor + 2 like every real destination — the focus \
         frame is no longer a title"
    );
}

/// One session state in SESSION-09's matrix: the fixture it renders, the
/// strings only that state paints, the strings it must not paint, and whether
/// its minimum is one below the title-only floor.
///
/// `absent` is what makes a negative assertion possible in the same iteration
/// as the positive one — the settled permission card's old "waiting" lie is the
/// case it exists for.
struct SessionState {
    fixture: fn() -> Fixture,
    signatures: &'static [&'static str],
    absent: &'static [&'static str],
    below_floor: bool,
    /// Scroll toward earlier content before asserting at phone width.
    ///
    /// Only the compaction marker needs this: it sits *between* the user
    /// message and the agent's reply (a Phase-3 assertion), and at 390×844 the
    /// pinned-bottom transcript starts two thirds of the way into that reply,
    /// so the marker is legitimately culled by the newest output. Scrolling
    /// toward the top is the only way to see that the state still draws its
    /// marker; the desktop cases never scroll.
    phone_scroll: bool,
}

/// The seven session states this phase closes over (SESSION-09, D-36).
///
/// Every signature is a string **only** that state paints, so the shared shell's
/// chrome can never satisfy the assertion. Six are inside the transcript's
/// visible region at the short viewport — the area opens pinned to the bottom
/// (SESSION-07), so a row above the newest output is legitimately culled, and
/// these are the rows that sit at or below it. The seventh, `compacted`, cannot
/// be: its marker belongs *between* two messages, above the newest output, so
/// its phone case scrolls toward the top first ([`SessionState::phone_scroll`]).
///
/// `permission_resolved` carries the phase's one negative: criterion 1's card
/// must print the decision and, when the event carries no decider, the honest
/// absence — never the old "waiting" copy that said an answered prompt was
/// still blocked. `queued_message` names its author; `compacted` and
/// `orphan_result` prove their marker and their orphan are rows.
///
/// `empty` is the only state whose minimum is `floor - 1`: the session route
/// paints no title crumb, and one label fewer than the title-only `FirstRun`
/// frame the floor is measured from, so the empty screen cannot beat the floor
/// it helps define. Every other state must clear `floor + 2` — its own body plus
/// a second line that state alone paints.
const SESSION_STATES: [SessionState; 7] = [
    SessionState {
        fixture: fixtures::empty,
        signatures: &["No session is open."],
        absent: &[],
        below_floor: true,
        phone_scroll: false,
    },
    SessionState {
        fixture: fixtures::mid_stream,
        // The opening turn is culled at 390×844 (SESSION-07 pins the view to
        // the bottom, so the oldest row legitimately scrolls out); the plan's
        // assertion is on the newest output instead, which is the row a
        // non-drawing state would actually lose: the diff patch, the
        // transcript's final row.
        signatures: &["retry(|| send())"],
        absent: &[],
        below_floor: false,
        phone_scroll: false,
    },
    SessionState {
        fixture: fixtures::permission_pending,
        signatures: &["Run the test suite?"],
        absent: &[],
        below_floor: false,
        phone_scroll: false,
    },
    SessionState {
        fixture: fixtures::permission_resolved,
        signatures: &["For this session by Ana"],
        // Criterion 1's negative: an answered prompt is not "waiting".
        absent: &["waiting"],
        below_floor: false,
        phone_scroll: false,
    },
    SessionState {
        fixture: fixtures::queued_message,
        signatures: &["Queued from Jonas"],
        absent: &[],
        below_floor: false,
        phone_scroll: false,
    },
    SessionState {
        fixture: fixtures::compacted,
        signatures: &["CONTEXT COMPACTED"],
        absent: &[],
        below_floor: false,
        // Between the user message and the reply, and therefore above the
        // window a 390×844 transcript opens on; see the field's doc comment.
        phone_scroll: true,
    },
    SessionState {
        fixture: fixtures::orphan_result,
        signatures: &["RESULT WITHOUT A CALL"],
        absent: &[],
        below_floor: false,
        phone_scroll: false,
    },
];

/// SESSION-09 / T-04-28: all seven session states draw at both ends of the
/// width range, in both themes.
///
/// Twenty-eight cases: seven states × two sizes × two themes. The states added
/// by this phase's plans — a settled permission card (plan 01) and a queued
/// message (plan 04) — join the two Phase-3 states that had only ever run at
/// desktop width (`compacted`, `orphan_result`). This is the only test that can
/// catch a state which draws correctly at 1440 and falls apart at 390.
///
/// The minimum stays derived, never a hardcoded count: `floor(size, theme)`
/// measures the title-only frame in the same pass, so a label change moves the
/// floor with it and a state that silently stops drawing drops below. Measured
/// distinct-text counts at the time of writing, as a **record** (the derived
/// rule is the assertion):
///
/// ```text
/// state                1440×900 Desktop        390×844 Phone
/// empty                Dark 33   Light 33      Dark 14   Light 14
/// mid_stream           Dark 61   Light 61      Dark 37   Light 37
/// permission_pending   Dark 65   Light 65      Dark 35   Light 35
/// permission_resolved  Dark 64   Light 64      Dark 34   Light 34
/// queued_message       Dark 62   Light 62      Dark 37   Light 37
/// compacted            Dark 65   Light 65      Dark 39   Light 39
/// orphan_result        Dark 65   Light 65      Dark 35   Light 35
/// ```
///
/// The title-only floor is 34 at 1440×900 and 15 at 390×844, so `empty` sits
/// exactly on `floor` − 1 in both places (it paints no title crumb) and the
/// other six clear `floor` + 2 by at least 17 at phone width. The phone counts
/// are the pinned-bottom window; `compacted`'s is after the 400 pt scroll that
/// surfaces its marker. None of these is asserted — a label change must move
/// the derived floor, not fail a hardcoded count.
#[test]
fn the_session_states_draw_at_desktop_and_phone_width() {
    for (width, height) in [(1440.0, 900.0), (390.0, 844.0)] {
        let size = egui::vec2(width, height);
        let class = LayoutClass::from_width(width);
        for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
            // Once per (size, theme): the title-only route is the frame every
            // session state must clear.
            let shell_floor = floor(size, theme);
            for state in &SESSION_STATES {
                let fixture = (state.fixture)();
                let case_name = format!(
                    "{} Session {width}×{height} {class:?} {theme:?}",
                    fixture.name
                );
                let min = if state.below_floor {
                    shell_floor - 1
                } else {
                    shell_floor + 2
                };
                let capture = render_session(&fixture, size, theme, state.phone_scroll);
                capture.assert_drew(&case_name, min, state.signatures);
                for absent in state.absent {
                    assert!(
                        !capture.texts.iter().any(|text| text.contains(absent)),
                        "{case_name}: the state must paint no {absent:?}: {:?}",
                        capture.texts
                    );
                }
            }
        }
    }
}

/// Renders `fixture`'s session screen, optionally scrolling toward earlier
/// content first.
///
/// `Harness::render` is the no-scroll case; the scroll exists for the one state
/// whose signature sits above the window a short viewport opens on (see
/// [`SessionState::phone_scroll`]). The settle pass is required before the
/// wheel: a scroll area only consumes a delta for a rect it has already laid
/// out, so the gesture sent on a fresh harness's first pass is dropped
/// (`Harness::wheel`'s own contract).
fn render_session(
    fixture: &Fixture,
    size: egui::Vec2,
    theme: ThemeChoice,
    scroll: bool,
) -> Capture {
    if !scroll {
        return Harness::render(fixture, Screen::Session, size, theme);
    }

    let mut app = fixture.app();
    app.router.go(Screen::Session);
    let mut harness = Harness::new(size, theme);
    harness.settle(|ui| app.frame_ui(ui));
    harness.wheel(
        egui::pos2(size.x * 0.5, size.y * 0.4),
        egui::vec2(0.0, 400.0),
        |ui| app.frame_ui(ui),
    )
}

/// The session table names seven states, each exactly once, each with a
/// signature.
///
/// The same guard shape as [`the_matrix_covers_every_screen`], for the states
/// instead of the routes: without it a later edit could delete a state from
/// `SESSION_STATES` and the 28-case loop would still pass on six. `empty` is
/// allowed a second entry because it is the one fixture two different states
/// may legitimately share; no other fixture may repeat, or the table would be
/// painting the same screen twice under two names.
#[test]
fn the_table_covers_every_session_state() {
    assert_eq!(
        SESSION_STATES.len(),
        7,
        "SESSION-09 names seven session states: empty, mid_stream, \
         permission_pending, permission_resolved (plan 01), queued_message \
         (plan 04), compacted, orphan_result"
    );

    let mut names: Vec<&str> = Vec::new();
    for state in &SESSION_STATES {
        let fixture = (state.fixture)();
        assert!(
            !state.signatures.is_empty(),
            "{} must declare at least one signature string, or its case is \
             unfalsifiable (T-04-28)",
            fixture.name
        );
        names.push(fixture.name);
    }

    for name in &names {
        let repeats = names.iter().filter(|other| *other == name).count();
        assert!(
            repeats == 1 || *name == "empty",
            "{name} appears {repeats} times in SESSION_STATES, expected exactly \
             once (only `empty` may repeat): {names:?}"
        );
    }

    for required in [
        "permission_resolved",
        "queued_message",
        "permission_pending",
        "mid_stream",
        "compacted",
        "orphan_result",
        "empty",
    ] {
        assert!(
            names.contains(&required),
            "the phase-4 session table must keep {required:?}: {names:?}"
        );
    }
}

/// One sidebar state in CHAT-05's focus matrix: the fixture it renders, the
/// strings only that state paints, and the strings it must not paint.
///
/// `absent` is what makes the sparse case falsifiable with a *negative*: the
/// same iteration that requires `context not reported` forbids a `%` anywhere in
/// the frame, so an absence "fixed" by printing `0%` goes red.
struct FocusState {
    fixture: fn() -> Fixture,
    signatures: &'static [&'static str],
    absent: &'static [&'static str],
}

/// The two sidebar states CHAT-05 names, as one table.
///
/// `focus_populated` answers all three answerable sections and carries §4.2's
/// live status line; `focus_sparse` can answer none of them and must not print a
/// percentage at all. Both are seeded in `fixtures.rs` and guarded there, so a
/// state cannot be claimed by a fixture that cannot support it.
///
/// The status line appears in **both** states on purpose: it reports activity,
/// not the sidebar, so it is not what distinguishes them (see
/// [`fixtures::focus_sparse`]).
const FOCUS_STATES: [FocusState; 2] = [
    FocusState {
        fixture: fixtures::focus_populated,
        signatures: &[
            "CONTEXT",
            "RUNNING ON",
            "LSP AND MCP",
            "MODIFIED FILES",
            "IN THIS SESSION",
            "42% · $0.210",
            "desktop-jonas",
            "online",
            "crates/sync/src/push.rs +4 −1",
            "not reported",
            "Reading crates/sync/src/push.rs…",
        ],
        absent: &[],
    },
    FocusState {
        fixture: fixtures::focus_sparse,
        signatures: &[
            "CONTEXT",
            "RUNNING ON",
            "LSP AND MCP",
            "MODIFIED FILES",
            "IN THIS SESSION",
            "context not reported",
            "not reported",
        ],
        absent: &["%"],
    },
];

/// CHAT-05: a populated and a sparse sidebar draw at both widths, in both
/// themes.
///
/// Eight passes: two sidebar states × two sizes (1440×900 Desktop, 390×844
/// Phone) × two themes. Every pass declares strings only that state paints —
/// the three real figures for the populated case, the absences for the sparse
/// one — so the shell's own chrome can never satisfy an assertion.
///
/// **The phone passes scroll.** D-54 stacks the sheet below the conversation
/// inside the transcript's one scroll area instead of hiding it behind a
/// toggle, so reaching it is part of the criterion: the header's title is
/// asserted *before* the page moves (the band stays pinned), and the sheet's
/// headings once the page reaches them ([`scroll_to_the_sidebar`], which wheels
/// when the settled frame does not already show the sheet — the route is pinned
/// to the bottom, so at 390×844 it usually does). A layout that put the sheet
/// behind a toggle, or outside the area a wheel can move, fails in that helper,
/// by name.
#[test]
fn the_focus_sidebar_draws_populated_and_sparse_at_both_widths_and_both_themes() {
    for (width, height, _slug, class) in [
        (1440.0, 900.0, "desktop", "Desktop"),
        (390.0, 844.0, "phone", "Phone"),
    ] {
        let size = egui::vec2(width, height);
        assert_eq!(
            format!("{:?}", LayoutClass::from_width(width)),
            class,
            "{width}×{height} must resolve to {class}"
        );

        for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
            for state in &FOCUS_STATES {
                let fixture = (state.fixture)();
                // The case names the pass, so a failure says which of the eight
                // it was.
                let case = format!(
                    "{} AgentChat {width}×{height} {class} {theme:?}",
                    fixture.name
                );

                let capture = if LayoutClass::from_width(width) == LayoutClass::Desktop {
                    Harness::render(&fixture, Screen::AgentChat, size, theme)
                } else {
                    let mut app = fixture.app();
                    app.router.go(Screen::AgentChat);
                    let mut harness = Harness::new(size, theme);
                    let pinned = harness.settle(|ui| app.frame_ui(ui));
                    // D-55: the band is pinned, so its title is on screen before
                    // any scrolling — which is what makes the wheel a gesture on
                    // the page rather than on the whole route.
                    pinned.assert_drew(&case, 1, &["# Fix sync push retries"]);
                    scroll_to_the_sidebar(&mut harness, &mut app, pinned)
                };

                capture.assert_drew(&case, 20, state.signatures);
                for absent in state.absent {
                    assert!(
                        !capture.texts.iter().any(|text| text.contains(absent)),
                        "{case}: the state must paint no {absent:?}: {:?}",
                        capture.texts
                    );
                }
            }
        }
    }
}

/// The sparse focus frame prints no percentage anywhere — not `0%`.
///
/// Separate from the matrix's `absent` column on purpose: the matrix could
/// legitimately grow another negative, but "an absence is never printed as a
/// zero" is the milestone's one ban and must survive an edit to that column.
///
/// What this catches: a header or a Context section that fills a missing
/// `ModelInfo.context_window` with zero, which would read as a measurement.
#[test]
fn the_sparse_focus_frame_prints_no_percentage() {
    let capture = Harness::render(
        &fixtures::focus_sparse(),
        Screen::AgentChat,
        egui::vec2(1440.0, 900.0),
        ThemeChoice::Dark,
    );
    // The premise: this is a focus frame, so the absence below is the sidebar's
    // choice and not a route that painted nothing.
    capture.assert_drew(
        "focus_sparse AgentChat 1440×900 Dark",
        1,
        &["# Fix sync push retries", "context not reported"],
    );
    assert!(
        !capture.texts.iter().any(|text| text.contains('%')),
        "a sparse sidebar must print no percentage at all: {:?}",
        capture.texts
    );
}

/// The focus table names both sidebar states, once each, each with a signature,
/// and exactly one with a negative.
///
/// [`the_matrix_covers_every_screen`]'s guard applied to CHAT-05's table: a
/// later edit cannot delete a state without failing, and the negative cannot
/// drift onto both states (which would make `%`-free and populated
/// contradictory) or off the sparse one.
#[test]
fn the_focus_matrix_covers_both_sidebar_states() {
    assert_eq!(
        FOCUS_STATES.len(),
        2,
        "CHAT-05 names two sidebar states: populated and sparse"
    );

    let mut names: Vec<&str> = Vec::new();
    let mut with_absent = 0usize;
    for state in &FOCUS_STATES {
        let fixture = (state.fixture)();
        assert!(
            !state.signatures.is_empty(),
            "{} must declare at least one signature string, or its case is \
             unfalsifiable",
            fixture.name
        );
        if !state.absent.is_empty() {
            with_absent += 1;
        }
        names.push(fixture.name);
    }

    for name in &names {
        let repeats = names.iter().filter(|other| *other == name).count();
        assert!(
            repeats == 1,
            "{name} appears {repeats} times in FOCUS_STATES, expected exactly once: {names:?}"
        );
    }
    assert_eq!(
        with_absent, 1,
        "exactly one state — the sparse one — must declare an absent string: {names:?}"
    );
    for required in ["focus_populated", "focus_sparse"] {
        assert!(
            names.contains(&required),
            "the CHAT-05 table must keep {required:?}: {names:?}"
        );
    }
}

/// Folds one message into the app's transcript through the reducer.
///
/// The same call `live.poll` makes (`SessionState::apply`), never a push into
/// `session.messages` by hand: a test that wrote the vector directly would
/// bypass the ordering and the todo rebuild, and the frame it measured would be
/// a state the app cannot produce.
fn fold_message(app: &mut ClientApp, id: u128, role: MessageRole, parts: Vec<Part>) {
    let session_id = app.selected_session.expect("the fixture selects a session");
    let at = app
        .session
        .messages
        .last()
        .map_or_else(Utc::now, |message| message.created_at)
        + Duration::seconds(1);
    app.session.apply(EventPayload::MessageCreated {
        message: Message {
            id: MessageId::from_uuid(Uuid::from_u128(id)),
            session_id,
            role,
            parts,
            author: None,
            created_at: at,
        },
    });
}

/// CHAT-04: one renderer, two routes — the same fixture paints the same rows.
///
/// **Why this is the behavioural half of CHAT-04.** The strings come from one
/// `chat_stream::items` call consumed by one `chat_items_ui`, so a second
/// renderer would have to reproduce the user's line, the agent's paragraph and
/// the tool target *exactly* to pass. Plan 05-01's source scan is the structural
/// half: it catches a second walk even one that renders nothing, which this
/// assertion could not see. Neither half subsumes the other.
#[test]
fn the_focus_route_and_the_session_route_paint_the_same_rows() {
    let size = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;
    let session = Harness::render(&fixtures::mid_stream(), Screen::Session, size, theme);
    let focus = Harness::render(&fixtures::mid_stream(), Screen::AgentChat, size, theme);

    for signature in [
        // The user's prose.
        "Add retries to the push path.",
        // The agent's prose.
        "I'll wrap push() in a retry with exponential backoff.",
        // The `read` call's target and the diff's path.
        "crates/sync/src/push.rs",
    ] {
        session.assert_drew("mid_stream Session 1440×900", 1, &[signature]);
        focus.assert_drew("mid_stream AgentChat 1440×900", 1, &[signature]);
    }
}

/// CHAT-04: a reply folded **once** paints on both routes.
///
/// One app, two frames: the text is folded through the reducer once and then the
/// route is flipped between two `Harness::settle` passes. `Harness::render`
/// builds a fresh app per call, so using it here would prove nothing about
/// shared state — the second frame would simply be a new app that never saw the
/// fold.
#[test]
fn a_reply_folded_once_paints_on_both_routes() {
    let size = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;
    let reply = "Added the changelog entry.";

    let mut app = fixtures::mid_stream().app();
    fold_message(
        &mut app,
        70,
        MessageRole::Assistant,
        vec![Part::Text {
            id: PartId::from_uuid(Uuid::from_u128(71)),
            text: reply.to_owned(),
        }],
    );

    let mut harness = Harness::new(size, theme);
    app.router.go(Screen::Session);
    let session = harness.settle(|ui| app.frame_ui(ui));
    session.assert_drew("mid_stream Session after one folded reply", 1, &[reply]);

    app.router.go(Screen::AgentChat);
    let focus = harness.settle(|ui| app.frame_ui(ui));
    focus.assert_drew(
        "mid_stream AgentChat after the same folded reply",
        1,
        &[reply],
    );
}

/// CHAT-01/CHAT-04: the focus route's composer is the session composer, and
/// what it sends appears on both screens.
///
/// **Name note.** The plan names this test by joining the retired
/// single-composer bool's two halves with an underscore, and
/// `ui::discipline::no_retired_focus_bool_left` walks every `.rs` under `src/`
/// for exactly that string — with an empty allowlist, by construction (T-04-15).
/// The planned spelling therefore fails a project-wide guard, so the route's
/// name sits between the two halves here. The assertions below are the plan's,
/// unchanged; `ui::screen_tests::the_focus_route_composer` is its filter.
///
/// **The runtime is installed first, and that is the whole point.**
/// `Fixture::app()` builds through `ClientApp::from_persisted`, which never calls
/// [`crate::task::init`]; without it `task::spawn` returns `None` and
/// `post_message`'s `if promise.is_some()` guard skips **both**
/// `pending_send_text` and `composer.clear()` — the two claims this test exists
/// to assert. So `task::init()` runs here (legal in a synchronous `#[test]`, and
/// idempotent through its `OnceLock`). The consequence is bounded and
/// deterministic: the spawned POST targets the fixture's
/// `http://localhost:8080`, fails, and its promise is never polled by
/// `frame_ui`, so nothing this test reads can change under it. Asserting only
/// runtime-less observables was the alternative, and the two claims would then
/// be vacuous.
///
/// The click/focus/type/Enter sequence is the one
/// `ui_session::tests::a_known_slash_runs_and_an_unknown_one_is_posted` already
/// proves reaches `submit_composer`; here it reaches it through the focus
/// route's own mount of the same `composer_ui`.
#[test]
fn the_focus_route_composer_posts_through_the_session_composers_path() {
    let _ = crate::task::init();

    let size = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;
    let sent = "ship it";

    let mut app = fixtures::mid_stream().app();
    let session_id = app.selected_session.expect("mid_stream selects a session");
    // `Idle`, so `submit_composer` takes the send arm rather than the queue arm
    // (`mid_stream` is `Active`, which legitimately queues instead).
    if let Some(session) = app.session.session.as_mut() {
        session.status = SessionStatus::Idle;
    }
    app.router.go(Screen::AgentChat);

    let mut harness = Harness::new(size, theme);
    let capture = harness.settle(|ui| app.frame_ui(ui));
    let field = capture.label_center("Message").unwrap_or_else(|| {
        panic!(
            "the focus route's composer is not addressable as \"Message\": {:?}",
            capture.texts
        )
    });
    harness.click(field, |ui| app.frame_ui(ui));
    harness.type_text(sent, |ui| app.frame_ui(ui));
    harness.press(egui::Key::Enter, |ui| app.frame_ui(ui));

    // The session screen's own send path ran: the same buffer `submit_composer`
    // takes, the same promise slot, and the composer's buffer cleared.
    assert_eq!(
        app.pending_send_text.as_deref(),
        Some(sent),
        "typing and pressing Enter on the focus route must go through \
         submit_composer/post_message"
    );
    assert!(
        app.send_pending.is_some(),
        "the POST must have been handed to the async call"
    );
    assert!(
        app.composer.is_empty(),
        "a posted draft must clear the one composer buffer: {:?}",
        app.composer
    );
    assert_eq!(
        app.router.screen(),
        Screen::AgentChat,
        "sending is not navigation: the route must not move"
    );
    assert!(
        app.composers
            .get(&session_id)
            .is_none_or(|entry| entry.queue.is_empty()),
        "an idle session must send, not queue"
    );

    // The end-to-end half. `pending_send_text` proves the post; only the fold
    // proves the message appears, and it must appear on both routes from the
    // state that post left behind.
    fold_message(
        &mut app,
        80,
        MessageRole::User,
        vec![Part::Text {
            id: PartId::from_uuid(Uuid::from_u128(81)),
            text: sent.to_owned(),
        }],
    );

    let focus = harness.settle(|ui| app.frame_ui(ui));
    focus.assert_drew(
        "mid_stream AgentChat after the sent message was folded",
        1,
        &[sent],
    );

    app.router.go(Screen::Session);
    let session = harness.settle(|ui| app.frame_ui(ui));
    session.assert_drew(
        "mid_stream Session after the focus-sent message was folded",
        1,
        &[sent],
    );
}

/// The four helpers plans 08 and 09 touch are pinned through the routes that
/// paint them, not through a private unit test (D-34).
///
/// `SETTINGS` comes from `primitives::section_label`; `PERMISSION` from the
/// legacy `status_chip` → `session_status_style` → `primitives::chip`; `bash`
/// from the prompt's `chip(ui, &prompt.tool, …)`; `Enter to send` from
/// `primitives::keycap`. A `ui/` move that changed a weight, a radius or a
/// string would survive a signature-free unit test and fail here.
#[test]
fn the_text_helpers_paint_before_and_after_their_move() {
    let size = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;

    let settings = Harness::render(&fixtures::settings(), Screen::Settings, size, theme);
    settings.assert_drew(
        "settings: section label",
        1,
        &["SETTINGS", "Account & devices"],
    );

    let session = Harness::render(
        &fixtures::permission_pending(),
        Screen::Session,
        size,
        theme,
    );
    session.assert_drew(
        "session: status chip, prompt chip and keycap",
        1,
        &["PERMISSION", "bash", "Enter to send"],
    );
}

/// The welcome route's `hint`, both button constructors and its error banner are
/// pinned before plan 09 moves them into `ui::primitives` (D-34).
///
/// `welcome_ui` paints only when no project is selected, so the fixture is
/// `empty`, not `projects`: the latter selects a project and the body would be
/// `project_overview`, which has no banner. The hint signature is a substring of
/// the paint because the route wraps it in a longer sentence.
///
/// `notice_banner` has no stable text on a fixture-only frame — no route paints
/// it from the seeded states — so it is covered by clippy and by the same move
/// pattern as its sibling rather than by a fixture invented for this test.
#[test]
fn the_welcome_helpers_paint_before_and_after_their_move() {
    let size = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;

    let welcome = Harness::render(&fixtures::empty(), Screen::Projects, size, theme);
    welcome.assert_drew(
        "welcome: hint and the two button constructors",
        1,
        &[
            "Create a project, or pick one in the left panel.",
            "New project",
            "Refresh",
        ],
    );

    let mut app = fixtures::empty().app();
    app.login.error = Some("the server refused the connection".to_owned());
    let mut harness = Harness::new(size, theme);
    let capture = harness.settle(|ui| app.frame_ui(ui));
    capture.assert_drew(
        "welcome: error banner",
        1,
        &["the server refused the connection"],
    );
}

/// A full-screen destination draws on Phone whatever tab was selected before.
///
/// The tab bar chooses between the *session's* panels; it must never suppress a
/// route. Without this, tapping `SET` from the Files tab painted the Settings
/// breadcrumb over a file tree — and the 40-case matrix could not see it,
/// because every fixture leaves `mobile_tab` at its `Chat` default.
#[test]
fn a_phone_destination_draws_over_any_selected_tab() {
    let size = egui::vec2(390.0, 844.0);
    let theme = ThemeChoice::Dark;

    let mut app = fixtures::mid_stream().app();
    app.router.go(Screen::Settings);
    app.mobile_tab = MobileTab::Files;

    let capture = Harness::render_with(size, theme, |ui| app.frame_ui(ui));
    capture.assert_drew(
        "Settings over the Files tab at 390×844",
        floor(size, theme),
        &["Account & devices"],
    );
}

/// SESSION-06: the header reports the last checkpoint as `turn N · jj <change>`.
///
/// The exact composed string is asserted, in both themes: the separator, the
/// order and the four-character width are what §4.1 specifies, and two separate
/// substring checks would pass on a header that printed them in the wrong
/// order.
#[test]
fn the_header_reports_the_last_checkpoint() {
    let size = egui::vec2(1440.0, 900.0);
    for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
        let case = format!("checkpointed Session 1440×900 {theme:?}");
        Harness::render(&fixtures::checkpointed(), Screen::Session, size, theme).assert_drew(
            &case,
            1,
            &["turn 1 · jj kxqz"],
        );
    }
}

/// A session with no checkpoint paints no turn label at all.
///
/// This is the only assertion that catches a fabricated default: `turn 0` or
/// `jj —` would be an invented fact (SESSION-06), and any presence assertion
/// is blind to one.
#[test]
fn a_session_without_a_checkpoint_paints_no_turn_label() {
    let size = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;
    let capture = Harness::render(&fixtures::mid_stream(), Screen::Session, size, theme);
    assert!(
        !capture.texts.iter().any(|text| text.contains("turn ")),
        "a checkpoint-less session must paint no turn label: {:?}",
        capture.texts
    );
}

/// An idle session that finished a turn paints its turn and the server's
/// status, and invents no activity of its own.
#[test]
fn an_idle_finished_turn_paints_no_activity() {
    let size = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;
    let capture = Harness::render(&fixtures::idle_finished(), Screen::Session, size, theme);
    capture.assert_drew(
        "idle_finished Session 1440×900",
        1,
        &["turn 2 · jj rtwv", "IDLE"],
    );
    assert!(
        !capture.texts.iter().any(|text| {
            let lower = text.to_ascii_lowercase();
            lower.contains("streaming") || lower.contains("working")
        }),
        "an idle finished session must paint no activity word: {:?}",
        capture.texts
    );
}

/// SESSION-05: a queued message names its author, in the message header's voice,
/// and no such line appears when nothing is queued.
///
/// The negative half is what stops the notice becoming always-on chrome: a
/// fixture with no queue (`permission_resolved`) must paint no "Queued from".
#[test]
fn the_queued_message_names_its_author() {
    let size = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;

    let capture = Harness::render(&fixtures::queued_message(), Screen::Session, size, theme);
    capture.assert_drew(
        "queued_message Session 1440×900 Dark",
        1,
        &["Queued from Jonas", "and add a changelog entry"],
    );

    let capture = Harness::render(
        &fixtures::permission_resolved(),
        Screen::Session,
        size,
        theme,
    );
    assert!(
        !capture
            .texts
            .iter()
            .any(|text| text.contains("Queued from")),
        "a session with an empty queue must paint no queued notice: {:?}",
        capture.texts
    );
}

/// SESSION-04's proof at the frame: a click answers the prompt, and the card
/// settles in place — named decision, honest absence, no button left.
///
/// Three phases, because the requirement is a transition rather than a state:
/// the open card (a real `Button` labelled "Allow once"), the click (recorded in
/// `permission_answers` *and* posted through `answer_permission`), and the
/// settled card after the event. The POST promise is `unreachable_promise()`
/// under the test runtime and `frame_ui` never polls promises, so the map is
/// still populated when this returns; the test must never await it.
#[test]
fn the_permission_answer_settles_the_card() {
    let size = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;
    let case = "permission_pending Session 1440×900 Dark answer";

    let mut app = fixtures::permission_pending().app();
    app.router.go(Screen::Session);
    let mut harness = Harness::new(size, theme);

    // Before: the open card offers the server's buttons and names the ask.
    let capture = harness.settle(|ui| app.frame_ui(ui));
    let allow = capture.label_center("Allow once").unwrap_or_else(|| {
        panic!(
            "{case}: the open prompt offers no Allow once control: {:?}",
            capture.texts
        )
    });
    assert!(
        capture
            .texts
            .iter()
            .any(|text| text.contains("Run the test suite?")),
        "{case}: the open prompt's title is missing: {:?}",
        capture.texts
    );

    // The click: `permission_answers` proves the card's own answer path,
    // `permission_pending` proves `answer_permission` ran.
    harness.click(allow, |ui| app.frame_ui(ui));
    assert_eq!(
        app.permission_answers.get("perm-1"),
        Some(&PermissionDecision::AllowOnce),
        "{case}: the click must record the decision locally"
    );
    assert!(
        app.permission_pending.contains_key("perm-1"),
        "{case}: the click must post the answer"
    );

    // After: the event always wins. The server also restores the session to
    // `Active` when it resolves, so the replay carries that too — otherwise the
    // "waiting for a permission answer" banner would paint over a settled card.
    app.session.apply(EventPayload::PermissionResolved {
        request_id: "perm-1".into(),
        decision: PermissionDecision::AllowOnce,
        decided_by: None,
    });
    if let Some(mut session) = app.session.session.clone() {
        session.status = SessionStatus::Active;
        app.session.apply(EventPayload::SessionUpdated { session });
    }

    let capture = harness.settle(|ui| app.frame_ui(ui));
    capture.assert_drew(case, 1, &["Allow once · who is not reported"]);
    assert!(
        capture
            .texts
            .iter()
            .any(|text| text.contains("Run the test suite?")),
        "{case}: the settled card must keep the prompt's title: {:?}",
        capture.texts
    );
    let tree = capture
        .tree
        .as_ref()
        .expect("the capture must carry an AccessKit tree");
    for (id, node) in &tree.nodes {
        if node.role() == egui::Role::Button
            && let Some(label) = node.label()
        {
            assert!(
                !label.contains("Allow"),
                "{case}: the settled card still offers {label:?} ({id:?})"
            );
        }
    }

    // Criterion 1's two shapes, from the fixture built for it: a name when the
    // event carries one, an honest absence when it does not.
    let capture = Harness::render(
        &fixtures::permission_resolved(),
        Screen::Session,
        size,
        theme,
    );
    capture.assert_drew(
        "permission_resolved Session 1440×900 Dark",
        1,
        &["For this session by Ana", "Deny once · who is not reported"],
    );
    assert!(
        !capture.texts.iter().any(|text| text.contains("waiting")),
        "a settled session must paint no waiting copy: {:?}",
        capture.texts
    );
}

/// 04-16/T3: a successful answer POST must not delete the prompt the event needs.
///
/// The production frame is `poll_all`: `poll_session` (which polls the answer
/// POST, `app.rs:990`) runs before `live.poll` (which folds the event, `:999`), so
/// the 2xx can land one frame before the `PermissionResolved` that settles the
/// card. `the_permission_answer_settles_the_card` folds the event while the
/// prompt is still open and cannot see that ordering; this test drives it — the
/// ready POST is polled first, and only then is the event folded through the
/// same call `live.poll` makes (`SessionState::apply_payload_json`,
/// `live.rs:284`), because `Live`'s socket is private to its module.
#[test]
fn the_post_success_arm_leaves_the_prompt_for_the_event() {
    let size = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;
    let case = "permission_pending Session 1440×900 Dark POST-then-event";
    let ctx = egui::Context::default();

    let mut app = fixtures::permission_pending().app();
    app.router.go(Screen::Session);
    let mut harness = Harness::new(size, theme);

    let capture = harness.settle(|ui| app.frame_ui(ui));
    let allow = capture.label_center("Allow once").unwrap_or_else(|| {
        panic!(
            "{case}: the open prompt offers no Allow once control: {:?}",
            capture.texts
        )
    });
    harness.click(allow, |ui| app.frame_ui(ui));
    assert_eq!(
        app.permission_answers.get("perm-1"),
        Some(&PermissionDecision::AllowOnce),
        "{case}: the click must record the decision locally"
    );

    // The POST resolves first, in `poll_session`. `answer_permission`'s spawn
    // cannot resolve under the test runtime, so a ready success stands in for
    // it — the same value the real promise would deliver.
    app.permission_pending.insert(
        "perm-1".to_owned(),
        poll_promise::Promise::from_ready(("perm-1".to_owned(), Ok(()))),
    );
    app.poll_session(&ctx);
    assert!(
        app.permission_pending.is_empty(),
        "{case}: the ready POST was not polled"
    );
    assert_eq!(
        app.session.permissions.len(),
        1,
        "{case}: the successful POST deleted the prompt the event needs: {:?}",
        app.session.permissions
    );
    assert_eq!(
        app.permission_answers.get("perm-1"),
        Some(&PermissionDecision::AllowOnce),
        "{case}: the optimistic answer must survive the POST"
    );

    // Until the event lands, the user sees their own answer on the open card.
    let capture = harness.settle(|ui| app.frame_ui(ui));
    capture.assert_drew(case, 1, &["Allow once by you", "Run the test suite?"]);

    // The event arrives in the following `live.poll` — the reducer settles only
    // a prompt it still finds in `permissions`.
    app.session.apply_payload_json(&serde_json::json!({
        "type": "permission_resolved",
        "request_id": "perm-1",
        "decision": "allow_once"
    }));
    // The server also restores the session to `Active` when it resolves (see the
    // neighbouring test), or the "waiting for a permission answer" banner would
    // paint over the settled card.
    if let Some(mut session) = app.session.session.clone() {
        session.status = SessionStatus::Active;
        app.session.apply(EventPayload::SessionUpdated { session });
    }

    // (a) exactly one settled card, carrying the decision the user picked.
    assert_eq!(
        app.session.resolved.len(),
        1,
        "{case}: the event must settle exactly one card: {:?}",
        app.session.resolved
    );
    assert_eq!(
        app.session.resolved[0].decision,
        PermissionDecision::AllowOnce,
        "{case}: the settled card must carry the user's decision"
    );
    // (b) no open prompt survives the event.
    assert!(
        app.session.permissions.is_empty(),
        "{case}: the event must close the prompt: {:?}",
        app.session.permissions
    );
    // (d) the settled card is still titled by the prompt's original text.
    assert_eq!(
        app.session.resolved[0].prompt.description, "Run the test suite?",
        "{case}: the settled card lost the prompt that titles it"
    );

    // The pruning rule now keys on the event: the next `poll_session` drops the
    // optimistic answer because the prompt has left `permissions` — and only
    // because of that.
    app.poll_session(&ctx);
    assert!(
        !app.permission_answers.contains_key("perm-1"),
        "{case}: the settled prompt's optimistic answer must be pruned"
    );

    let capture = harness.settle(|ui| app.frame_ui(ui));
    capture.assert_drew(
        case,
        1,
        &["Allow once · who is not reported", "Run the test suite?"],
    );
    // (c) no answer button is left behind.
    let tree = capture
        .tree
        .as_ref()
        .expect("the capture must carry an AccessKit tree");
    for (id, node) in &tree.nodes {
        if node.role() == egui::Role::Button
            && let Some(label) = node.label()
        {
            assert!(
                !label.contains("Allow") && !label.contains("Deny"),
                "{case}: the settled card still offers {label:?} ({id:?})"
            );
        }
    }
}

/// Two mounted session views must not share focus, scroll offset, or composer.///
/// The frame harness disables egui's id-clash warning (`test_harness.rs`), so a
/// missing salt fails **silently** and only a cross-instance assertion can see
/// it. Both halves therefore compare the two apps against each other, never one
/// against a constant.
#[test]
fn two_mounted_session_views_keep_focus_and_scroll_apart() {
    use crate::app::FocusTarget;
    use crate::ui::composer::composer_id;

    let size = egui::vec2(1440.0, 900.0);

    // ---- focus: a request to A lands on A's composer and not on B's.
    let (mut a, mut b) = fixtures::two_session_apps();
    let a_id = a.selected_session.expect("A selects a session");
    let b_id = b.selected_session.expect("B selects a session");
    a.request_focus(FocusTarget::SessionComposer);
    let capture = Harness::render_with(size, ThemeChoice::Dark, |ui| {
        ui.columns(2, |columns| {
            a.session_view(&mut columns[0]);
            b.session_view(&mut columns[1]);
        });
    });
    let tree = capture
        .tree
        .as_ref()
        .expect("the capture must carry an AccessKit tree");
    assert_eq!(
        tree.focus,
        composer_id(Some(a_id)).accesskit_id(),
        "the focus request must land on A's composer, not merely on a control \
         whose label is \"Message\" — both mounted composers declare that label"
    );
    assert_ne!(
        tree.focus,
        composer_id(Some(b_id)).accesskit_id(),
        "B's composer holds the focus A asked for: the two composers share an id"
    );

    // ---- scroll: the wheel moves the view it was sent to and leaves the other
    // where it was. B starts pinned to the bottom (`stick_to_bottom`), so its
    // "untouched" value is the one measured before the wheel, not zero.
    let (mut a, mut b) = fixtures::two_session_apps_from(&fixtures::long_transcript());
    let mut harness = Harness::new(size, ThemeChoice::Dark);
    {
        let mut draw = |ui: &mut egui::Ui| {
            ui.columns(2, |columns| {
                a.session_view(&mut columns[0]);
                b.session_view(&mut columns[1]);
            });
        };
        harness.settle(&mut draw);
    }
    let a_before = a.transcript.offset;
    let b_before = b.transcript.offset;
    assert!(
        a_before > 0.0,
        "the long transcript must overflow its viewport, or the wheel has \
         nowhere to go: A's offset is {a_before}"
    );

    // Positive y: `MouseWheel.delta` is content motion, so this scrolls toward
    // earlier content — away from the bottom the view starts pinned to.
    {
        let mut draw = |ui: &mut egui::Ui| {
            ui.columns(2, |columns| {
                a.session_view(&mut columns[0]);
                b.session_view(&mut columns[1]);
            });
        };
        harness.wheel(
            egui::pos2(size.x * 0.25, size.y * 0.6),
            egui::vec2(0.0, 240.0),
            &mut draw,
        );
    }

    assert!(
        a.transcript.offset < a_before,
        "the wheel over A's column did not move A: before {a_before}, after {}",
        a.transcript.offset
    );
    assert!(
        a.transcript.offset > 0.0,
        "the wheel moved A all the way to the top — the test cannot tell a \
         scroll from a collision at that offset"
    );
    assert_eq!(
        b.transcript.offset, b_before,
        "B moved although the wheel was sent to A: the two transcripts share \
         their scroll offset"
    );

    // ---- drafts: each view paints its own buffer. The capture de-duplicates
    // its texts, so presence is the strongest claim a set can support; the
    // per-session draft round trip is proved in `app.rs`.
    let (mut a, mut b) = fixtures::two_session_apps();
    a.composer = "half a thought from A".to_owned();
    b.composer = "half a thought from B".to_owned();
    let capture = Harness::render_with(size, ThemeChoice::Dark, |ui| {
        ui.columns(2, |columns| {
            a.session_view(&mut columns[0]);
            b.session_view(&mut columns[1]);
        });
    });
    for text in ["half a thought from A", "half a thought from B"] {
        assert!(
            capture.texts.iter().any(|painted| painted == text),
            "a mounted composer did not paint its own draft {text:?}: {:?}",
            capture.texts
        );
    }
}

/// A mid-stream session whose terminal geometry is `(desktop, compact)`, open
/// in **both** classes.
///
/// Both open flags are set because a closed terminal is not mounted at all, and
/// two composers would then agree trivially — the comparison has to run in a
/// layout where the panel exists (SESSION-08).
fn app_with_terminal_heights(desktop: f32, compact: f32) -> crate::app::ClientApp {
    let mut app = fixtures::mid_stream().app();
    app.router.go(Screen::Session);
    app.persisted.panels.desktop.terminal = desktop;
    app.persisted.panels.compact.terminal = compact;
    app.persisted.panels.desktop.terminal_open = true;
    app.persisted.panels.compact.terminal_open = true;
    // The first frame takes this from `Persisted` once the seeding path exists;
    // setting it here keeps the fixture correct on its own, so the size test
    // exercises the geometry and not the open flag.
    app.terminal.open = true;
    app
}

/// The y of the bottom panel's resize handle, i.e. the terminal's top edge.
///
/// `Capture::rect_of` keeps the *topmost* match, and the left and right panels
/// are resizable too, so their splitters (which start near the top bar) would
/// win. The bottom panel's edge is the *maximum* y among the splitters'
/// centres. Reading it from AccessKit is exact: the handle egui registers is
/// the rect a drag actually has to hit.
fn bottom_panel_edge(capture: &test_harness::Capture) -> Option<f32> {
    let tree = capture.tree.as_ref()?;
    tree.nodes
        .iter()
        .filter(|(_, node)| node.role() == egui::Role::Splitter)
        .filter_map(|(_, node)| node.bounds())
        .map(|bounds| bounds.y0 as f32 + (bounds.y1 - bounds.y0) as f32 * 0.5)
        .max_by(f32::total_cmp)
}

/// SESSION-08: the terminal opens at the size `Persisted` holds for the class
/// in force.
///
/// Two persisted sizes that differ by a known amount, compared through one
/// measured control, are the only shape that tells `default_size(prefs.terminal)`
/// from a hardcoded constant: a constant (or a read that ignored `Persisted`)
/// makes the two composers agree, and the 40 px assertion then fails. The
/// Compact pair is what proves the read is **per class** rather than global —
/// the desktop field changed and the compact field did not, so a composer
/// difference there would mean one class's value leaked into another's.
#[test]
fn the_terminal_panel_opens_at_the_persisted_size() {
    let desktop = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;

    let mut short = app_with_terminal_heights(200.0, 260.0);
    let short = Harness::render_with(desktop, theme, |ui| short.frame_ui(ui));
    short.assert_drew("terminal at 200 px", 1, &["No terminals yet."]);
    let mut tall = app_with_terminal_heights(240.0, 260.0);
    let tall = Harness::render_with(desktop, theme, |ui| tall.frame_ui(ui));
    tall.assert_drew("terminal at 240 px", 1, &["No terminals yet."]);

    let top = |capture: &test_harness::Capture, which: &str| {
        capture
            .rect_of("Message")
            .unwrap_or_else(|| panic!("{which}: the composer's TextInput is not in the frame"))
            .min
            .y
    };
    let short_top = top(&short, "terminal at 200 px");
    let tall_top = top(&tall, "terminal at 240 px");
    let moved = short_top - tall_top;
    assert!(
        (moved - 40.0).abs() <= 6.0,
        "a 40 px taller terminal must push the composer up by 40 px, but it moved {moved:.1} px \
         ({short_top:.1} -> {tall_top:.1}); a hardcoded default_size or a read that ignored \
         Persisted moves it by 0"
    );

    // The same two blobs at Compact: only the desktop field differs, so this
    // pair must NOT differ — that is what proves the read is per class.
    let compact = egui::vec2(899.0, 900.0);
    let mut short = app_with_terminal_heights(200.0, 260.0);
    let short = Harness::render_with(compact, theme, |ui| short.frame_ui(ui));
    let mut tall = app_with_terminal_heights(240.0, 260.0);
    let tall = Harness::render_with(compact, theme, |ui| tall.frame_ui(ui));
    let short_top = top(&short, "compact terminal");
    let tall_top = top(&tall, "compact terminal");
    assert!(
        (short_top - tall_top).abs() < 0.5,
        "the desktop terminal height leaked into Compact: the composer moved \
         {:.1} px although the compact field was 260 in both blobs",
        short_top - tall_top
    );
}

/// SESSION-08/T-04-21: a real drag is what changes the saved size, and the
/// next launch opens at it.
///
/// Plan 02's probe proved `Harness::drag` moves the shipped right-panel
/// splitter, so the write-back can be driven through a real pointer gesture.
/// Reopening is a **fresh** app built from the dragged blob: a fresh
/// `PanelState` cache is what a relaunch actually has, and it is the only way
/// to see that `Persisted` — not the memory entry — carried the size.
#[test]
fn a_dragged_size_is_persisted_and_reopened() {
    let size = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;
    let mut app = app_with_terminal_heights(168.0, 260.0);
    let mut harness = Harness::new(size, theme);

    let before = harness.settle(|ui| app.frame_ui(ui));
    let before_composer = before
        .rect_of("Message")
        .expect("the composer's TextInput is not in the frame")
        .min
        .y;
    let edge = bottom_panel_edge(&before).unwrap_or_else(|| {
        panic!(
            "the terminal panel registered no resize handle: {:?}",
            before.texts
        )
    });

    // Upwards grows a bottom panel.
    let from = egui::pos2(size.x * 0.5, edge);
    let to = from - egui::vec2(0.0, 50.0);
    harness.drag(from, to, |ui| app.frame_ui(ui));

    let dragged = app.persisted.panels(LayoutClass::Desktop).terminal;
    assert!(
        (dragged - 218.0).abs() <= 8.0,
        "dragging the terminal's top edge up 50 px from 168 must persist about \
         218, not {dragged:.1} — the write-back is gated on a real drag"
    );
    assert!(
        app.dirty_persist,
        "the write-back must mark the blob dirty, or persist_if_dirty never reaches disk"
    );

    // Relaunch: a fresh app, the dragged blob, no PanelState cache. The open
    // flag comes from the blob too, via the first-frame seeding path.
    let mut relaunched = fixtures::mid_stream().app();
    relaunched.router.go(Screen::Session);
    relaunched.persisted = app.persisted.clone();
    let capture = Harness::render_with(size, theme, |ui| relaunched.frame_ui(ui));
    let reopened_composer = capture
        .rect_of("Message")
        .expect("the composer's TextInput is not in the frame")
        .min
        .y;
    assert!(
        reopened_composer <= before_composer - 30.0,
        "the relaunched shell opened at the old height: the composer is at \
         {reopened_composer:.1} px, was {before_composer:.1} px before a 50 px drag"
    );
}

/// SESSION-08: a collapsed context panel is not mounted at Desktop, and an open
/// one is.
///
/// The negative half asserts the absence of the panel's **tab strip** (`FILES`),
/// not of a body string: a culled body would pass a body assertion and still
/// leave the panel mounted. Both apps take their flag from `Persisted`, so this
/// also proves the first-frame read reaches the mount decision.
#[test]
fn a_collapsed_panel_is_not_mounted() {
    let size = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;

    let mut open = fixtures::mid_stream().app();
    open.router.go(Screen::Session);
    open.persisted.panels.desktop.right_open = true;
    let open = Harness::render_with(size, theme, |ui| open.frame_ui(ui));
    open.assert_drew("context panel open at Desktop", 1, &["FILES"]);

    let mut collapsed = fixtures::mid_stream().app();
    collapsed.router.go(Screen::Session);
    collapsed.persisted.panels.desktop.right_open = false;
    let collapsed = Harness::render_with(size, theme, |ui| collapsed.frame_ui(ui));
    assert!(
        !collapsed.texts.iter().any(|text| text.contains("FILES")),
        "a collapsed context panel must not be mounted at Desktop: {:?}",
        collapsed.texts
    );
}

/// The bottom panel offers exactly Terminal and Problems, and the body follows
/// the chip.
///
/// The negative half is what stops the chip strip being always-on chrome: with
/// `Terminal` selected the Problems empty state must not paint. A `selectable_
/// label` click is what switches them, so the same tab enum drives both.
#[test]
fn the_bottom_panel_offers_terminal_and_problems() {
    let size = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;

    let mut problems = app_with_terminal_heights(168.0, 260.0);
    problems.bottom_tab = BottomTab::Problems;
    let problems = Harness::render_with(size, theme, |ui| problems.frame_ui(ui));
    problems.assert_drew(
        "bottom panel: Problems",
        1,
        &[
            "Terminal",
            "Problems",
            "No diagnostics reported for open files.",
        ],
    );

    let mut terminal = app_with_terminal_heights(168.0, 260.0);
    terminal.bottom_tab = BottomTab::Terminal;
    let terminal = Harness::render_with(size, theme, |ui| terminal.frame_ui(ui));
    terminal.assert_drew(
        "bottom panel: Terminal",
        1,
        &["Terminal", "No terminals yet."],
    );
    assert!(
        !terminal
            .texts
            .iter()
            .any(|text| text.contains("No diagnostics")),
        "the Problems empty state must not paint while Terminal is selected: {:?}",
        terminal.texts
    );
}

/// The Problems list is wired to the open tabs' diagnostics, not to a fixture.
///
/// This is the only test that proves the row's path, 1-based line and message
/// come out of `EditorTabState.diagnostics` and reach the frame.
#[test]
fn the_problems_list_is_wired_to_the_open_tabs() {
    let size = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;

    let mut app = app_with_terminal_heights(168.0, 260.0);
    app.bottom_tab = BottomTab::Problems;
    let mut tab = EditorTabState::new(
        "crates/sync/src/push.rs".to_owned(),
        "fn push() {}".to_owned(),
    );
    tab.diagnostics.push(EditorDiagnostic {
        path: "crates/sync/src/push.rs".to_owned(),
        range: TextRange {
            start: TextPosition {
                line: 11,
                character: 0,
            },
            end: TextPosition {
                line: 11,
                character: 6,
            },
        },
        severity: EditorSeverity::Error,
        message: "mismatched types".to_owned(),
        source: None,
        code: None,
    });
    app.editor
        .tabs
        .insert("crates/sync/src/push.rs".to_owned(), tab);

    let capture = Harness::render_with(size, theme, |ui| app.frame_ui(ui));
    capture.assert_drew(
        "bottom panel: one diagnostic",
        1,
        &["crates/sync/src/push.rs:12 · mismatched types"],
    );
}

/// The phone size every SESSION-09 assertion runs at.
const PHONE: egui::Vec2 = egui::vec2(390.0, 844.0);

/// The composer's own rect: its `TextInput`, the node the send path keys on.
///
/// Panics with the case name when it is absent, so an absent control fails by
/// name rather than by comparing two defaults (`Capture::rect_of` returns
/// `None` for an absent label).
fn composer_rect(capture: &Capture, case: &str) -> egui::Rect {
    capture.rect_of("Message").unwrap_or_else(|| {
        panic!(
            "{case}: the composer's TextInput (\"Message\") is not in the frame: {:?}",
            capture.texts
        )
    })
}

/// Every interactive node the tree reports, with its reported bounds.
///
/// The predicate is the label gate's (`is_input(role) || role == Role::Unknown`),
/// so an anonymous custom rect cannot slip out of the walk, and the only
/// exemptions are `ScrollBar` and `Splitter` **by name** — Pitfall 7's failure
/// mode is a walk that also drops what it cannot measure and then reports
/// success while every button is 24 px.
fn phone_targets(capture: &Capture) -> Vec<(String, egui::Rect)> {
    let tree = capture.tree.as_ref().unwrap_or_else(|| {
        panic!(
            "no accesskit tree — Context::enable_accesskit() must run before the asserted passes"
        )
    });
    tree.nodes
        .iter()
        .filter(|(_, node)| {
            !matches!(node.role(), egui::Role::ScrollBar | egui::Role::Splitter)
                && (egui::accessibility::is_input(node.role())
                    || node.role() == egui::Role::Unknown)
        })
        .filter_map(|(id, node)| {
            let bounds = node.bounds()?;
            let rect = egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            );
            let name = node
                .label()
                .or_else(|| node.value())
                .unwrap_or("<unnamed>")
                .to_owned();
            Some((format!("{id:?} — role {:?}, {name:?}", node.role()), rect))
        })
        .collect()
}

/// The accessible labels of every disclosure in the frame, in tree order.
///
/// The Diff and Chat passes assert against this rather than trusting the
/// non-vacuity count alone: T1 measured both tabs on an empty body, and a count
/// the shell's own buttons can satisfy cannot tell a populated screen from a
/// bare one.
fn phone_disclosures(capture: &Capture) -> Vec<String> {
    capture
        .tree
        .as_ref()
        .map(|tree| {
            tree.nodes
                .iter()
                .filter(|(_, node)| node.role() == egui::Role::DisclosureTriangle)
                .filter_map(|(_, node)| node.label().or_else(|| node.value()).map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// The seven tabs the phone's session screen mounts, in the strip's own order
/// (`ui_main.rs:774-782`).
///
/// One list, so a new `MobileTab` variant cannot be added without this walk
/// either reaching it or failing to compile.
const PHONE_TABS: [MobileTab; 7] = [
    MobileTab::Sessions,
    MobileTab::Chat,
    MobileTab::Files,
    MobileTab::Editor,
    MobileTab::Terminal,
    MobileTab::Diff,
    MobileTab::Sync,
];

/// The window every phone assertion runs in, as a rect.
fn phone_frame() -> egui::Rect {
    egui::Rect::from_min_size(egui::Pos2::ZERO, PHONE)
}

/// The fixture the tab walk renders: `permission_pending` plus the bodies its
/// tabs need to paint a populated screen.
///
/// Files, Editor, Terminal, Diff and jj paint their header controls without
/// data, but the controls this walk exists for are inside the bodies: the file
/// tree's `clickable_row`s, the Editor's per-tab `×`, and — the gap T1 left —
/// the Diff tab's diff cards and hunk buttons. A bare fixture would let those
/// tabs pass on their reload button alone, which is the vacuous coverage this
/// test replaces. The Diff, jj and Chat bodies come from
/// [`fixtures::populate_phone_session`], so the walk and the fixture guard seed
/// the same shape.
fn phone_session_app() -> ClientApp {
    let mut app = fixtures::permission_pending().app();
    app.router.go(Screen::Session);

    // Files: a root with one directory expanded and one file selected, so the
    // walk sees a directory row, a nested file row and the "Open editor"
    // control beside the selected path.
    app.files.root = Some(FileTree {
        path: String::new(),
        entries: vec![
            FileEntry {
                path: "src".to_owned(),
                name: "src".to_owned(),
                is_dir: true,
                size: 0,
            },
            FileEntry {
                path: "README.md".to_owned(),
                name: "README.md".to_owned(),
                is_dir: false,
                size: 12,
            },
        ],
    });
    app.files.expanded.insert("src".to_owned());
    app.files.dirs.insert(
        "src".to_owned(),
        FileTree {
            path: "src".to_owned(),
            entries: vec![FileEntry {
                path: "src/lib.rs".to_owned(),
                name: "lib.rs".to_owned(),
                is_dir: false,
                size: 20,
            }],
        },
    );
    app.files.selected = Some("src/lib.rs".to_owned());

    // Editor: an open document (the populate step adds the live diff's file as
    // a second), so the tab strip paints a close `×` per tab rather than only
    // the empty-state finder button.
    app.editor.store.open("src/lib.rs", "fn main() {}\n");
    app.editor.tabs.insert(
        "src/lib.rs".to_owned(),
        EditorTabState::new("src/lib.rs".to_owned(), "fn main() {}\n".to_owned()),
    );

    // Diff, jj and Chat: the working-copy diff, the jj change log and a
    // reasoning block at the end of the transcript. Without these the Diff and
    // Chat tabs paint an empty body and their controls go unmeasured — the
    // false coverage this walk replaces.
    fixtures::populate_phone_session(&mut app);
    app
}

/// Switches the app to `tab` by clicking the shell's own tab button.
///
/// The strip is a horizontal `ScrollArea` (`ui_main.rs:784`), so at 390 px the
/// last tabs paint past the viewport. A thumb reaches them by scrolling the
/// strip, and so does this: the click is the app's switch in both cases. The
/// test never writes `mobile_tab` itself, so a tab that only mounts when the
/// field is set directly cannot pass.
fn click_phone_tab(
    app: &mut ClientApp,
    harness: &mut Harness,
    capture: Capture,
    tab: MobileTab,
) -> Capture {
    let mut capture = capture;
    for _ in 0..4 {
        let target = capture.rect_of(tab.label()).unwrap_or_else(|| {
            panic!(
                "the mobile tab bar has no {:?} button: {:?}",
                tab.label(),
                capture.texts
            )
        });
        if phone_frame().contains_rect(target) {
            return harness.click(target.center(), |ui| app.frame_ui(ui));
        }
        // Scroll the strip to the right by a few buttons and re-read. The
        // horizontal axis is the one a horizontal `ScrollArea` consumes, so the
        // delta is horizontal: a vertical delta is a no-op here and is what
        // made this helper fail to reach `Terminal` the first time it ran.
        let strip = capture.rect_of(MobileTab::Chat.label()).unwrap_or_else(|| {
            panic!(
                "the mobile tab bar's Chat button is not in the frame: {:?}",
                capture.texts
            )
        });
        capture = harness.wheel(
            egui::pos2(PHONE.x * 0.5, strip.center().y),
            egui::vec2(-target.width() * 4.0, 0.0),
            |ui| app.frame_ui(ui),
        );
    }
    panic!(
        "could not reach the {:?} tab by scrolling the tab strip",
        tab.label()
    );
}

/// Scrolls the focus route's page until the stacked sidebar is on screen.
///
/// The phone layout puts the fact sheet **below the conversation, inside the
/// transcript's own `ScrollArea`** (D-54), so the sheet is reachable by moving
/// the page and nothing else. A helper that wrote a scroll offset directly would
/// hide exactly the defect D-54 forbids — a sheet a thumb cannot get to — so the
/// gesture is the same wheel a reader sends, and the failure names the frame's
/// texts instead of an offset.
///
/// The transcript opens pinned to the bottom and the sheet is the last block of
/// its content, so the settled capture usually already shows it; the wheel is
/// the fallback for a viewport short enough that it does not. Each step is a
/// **negative** y delta — content motion toward later content — because later
/// content is where the sheet lives. A sidebar that never arrives panics here.
fn scroll_to_the_sidebar(harness: &mut Harness, app: &mut ClientApp, capture: Capture) -> Capture {
    let mut capture = capture;
    for _ in 0..4 {
        if let Some(rect) = capture.rect_of("CONTEXT")
            && phone_frame().contains_rect(rect)
        {
            return capture;
        }
        capture = harness.wheel(
            egui::pos2(PHONE.x * 0.5, PHONE.y * 0.4),
            egui::vec2(0.0, -320.0),
            |ui| app.frame_ui(ui),
        );
    }
    panic!(
        "could not reach the sidebar at 390×844 by scrolling the page: {:?}",
        capture.texts
    );
}

/// The non-vacuity floor for one tab, and the count measured at the time of
/// writing.
///
/// The floors sit two below the measured counts, so a row leaving the viewport
/// does not make the test flaky while a body that stopped mounting — or a tab
/// that silently fell back to Chat — falls far below them.
fn phone_tab_floor(tab: MobileTab) -> (usize, usize) {
    match tab {
        MobileTab::Sessions => (14, 16),
        MobileTab::Chat => (21, 23),
        MobileTab::Files => (15, 17),
        MobileTab::Editor => (19, 21),
        MobileTab::Terminal => (11, 13),
        MobileTab::Diff => (15, 17),
        MobileTab::Sync => (15, 17),
    }
}

/// SESSION-09 / T-04-24: every interactive node at 390×844 is ≥44 px tall, on
/// **every** tab the phone's session screen mounts.
///
/// The walk visits all seven `MobileTab` variants — Sessions, Chat, Files,
/// Editor, Terminal, Diff and jj — in both themes, because the tab bar decides
/// which body the phone paints (`ui_main.rs:91-99`) and a palette swap must not
/// change geometry. Each tab is reached by clicking the shell's own button
/// (`click_phone_tab`), never by writing `mobile_tab` in the test.
///
/// **Non-vacuity is part of the assertion, per tab.** Each pass demands a
/// minimum number of *checked* nodes, because the failure Pitfall 7 names is a
/// walk that silently measures nothing and reports success. `phone_tab_floor`
/// holds the measured count for the tab the case names; a tab whose body failed
/// to mount cannot reach its floor.
///
/// **The screen is populated, not bare.** `phone_session_app` seeds a live
/// diff, a working-copy diff, a jj change and a reasoning block, and the Diff
/// and Chat passes assert their disclosures by label as well as by count: T1
/// measured the Diff tab with an empty body (13 nodes, reload button only) and
/// reported a floor it had not actually checked.
///
/// **What it does not measure:** each diff *line row* is one selectable `Label`,
/// not an input, so the walk sees the card's disclosure and hunk controls but
/// not the rows themselves; the reasoning prose sits inside the header it
/// measured. The disclosure headers need no site-local `min_size`: egui grows a
/// `CollapsingHeader` header to `spacing.interact_size`
/// (`egui/src/containers/collapsing_header.rs:568`), which the phone theme sets
/// to the touch floor, so they pass by the same step as a stock button.
///
/// The two shapes this walk exists for are the ones egui's phone `interact_size`
/// step cannot reach: a `.small_button` (the small class gets `min_size:
/// Vec2::ZERO`, `theme.rs:972-980`) and `primitives::clickable_row`'s exact
/// `allocate_exact_size`. Both are fixed where they are drawn with
/// `primitives::touch_min_size`, never by widening this assertion.
#[test]
fn every_phone_hit_target_meets_the_touch_floor() {
    for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
        for tab in PHONE_TABS {
            let case = format!(
                "permission_pending Session {} 390×844 {theme:?}",
                tab.label()
            );
            let mut app = phone_session_app();
            let mut harness = Harness::new(PHONE, theme);
            let capture = harness.settle(|ui| app.frame_ui(ui));
            let capture = click_phone_tab(&mut app, &mut harness, capture, tab);
            assert_eq!(
                app.mobile_tab, tab,
                "{case}: clicking the tab bar did not switch the app to {tab:?}"
            );
            let (floor, measured) = phone_tab_floor(tab);
            assert_phone_floor(&capture, &case, floor, measured);

            // Coverage, not just a floor. The Diff body is only populated when
            // the fixture seeds a working-copy diff *and* a live diff, and the
            // Chat pass must still see a reasoning block; a node count the
            // shell's own buttons can reach would let either go unmeasured
            // again — the false coverage T1's unseeded Diff left behind.
            let disclosures = phone_disclosures(&capture);
            match tab {
                MobileTab::Diff => {
                    let patch = disclosures
                        .iter()
                        .filter(|label| label.as_str() == "patch")
                        .count();
                    assert!(
                        patch >= 2,
                        "{case}: the Diff walk measured {patch} `patch` disclosure(s), \
                         expected the working-copy card and the live-diff card: {disclosures:?}"
                    );
                }
                MobileTab::Chat => assert!(
                    disclosures.iter().any(|label| label == "Thinking"),
                    "{case}: the Chat walk measured no thinking disclosure: {disclosures:?}"
                ),
                _ => {}
            }
        }

        // The named controls the floor walk cannot identify on its own. The
        // Chat pass above already walked their tree; these assert the specific
        // labels.

        // The status bar's executor pill is the control the phone chrome had to
        // grow for, and it is the one the `interact_size` step cannot reach at
        // all (it is a `Frame` whose node is registered separately). Asserted
        // by name, so the pill's *own* node is what satisfies the floor rather
        // than some neighbouring 44 px control (T-04-24, task 1's third
        // criterion).
        let capture = Harness::render(
            &fixtures::permission_pending(),
            Screen::Session,
            PHONE,
            theme,
        );
        let case = format!("permission_pending Session Chat 390×844 {theme:?}");
        let pill = capture.rect_of("no executor").unwrap_or_else(|| {
            panic!(
                "{case}: the status bar's executor pill is not in the frame: {:?}",
                capture.texts
            )
        });
        assert!(
            pill.height() >= size::TOUCH_TARGET - 0.5,
            "{case}: the status bar's pill reports {:.1} px, below the {} px floor ({pill:?})",
            pill.height(),
            size::TOUCH_TARGET
        );

        // 04-15: the composer's model button and every row of the picker it
        // opens. The trigger asks for the floor itself via `touch_min_size`
        // rather than relying on the class's `interact_size` step; the rows are
        // allocated at the same floor by `model_row`.
        let mut app = fixtures::permission_pending().app();
        app.settings_data.models = Some(picker_models());
        app.router.go(Screen::Session);
        let mut harness = Harness::new(PHONE, theme);
        let case = format!("permission_pending Session Chat 390×844 {theme:?} model picker");
        let capture = harness.settle(|ui| app.frame_ui(ui));
        let trigger = capture
            .rect_of("Change model · server default")
            .unwrap_or_else(|| {
                panic!(
                    "{case}: the composer's model button is not in the frame: {:?}",
                    capture.texts
                )
            });
        assert!(
            trigger.height() >= size::TOUCH_TARGET - 0.5,
            "{case}: the model button reports {:.1} px, below the {} px floor ({trigger:?})",
            trigger.height(),
            size::TOUCH_TARGET
        );
        let opened = harness.click(trigger.center(), |ui| app.frame_ui(ui));
        // The open picker adds its three rows to the walked tree; the floor
        // guard keeps the walk from measuring none of them.
        assert_phone_floor(&opened, &case, 22, 26);
        for label in ["Use server default", OPUS_ROW, GPT_ROW] {
            let row = opened.rect_of(label).unwrap_or_else(|| {
                panic!(
                    "{case}: the picker row {label:?} is not in the frame: {:?}",
                    opened.texts
                )
            });
            assert!(
                row.height() >= size::TOUCH_TARGET - 0.5,
                "{case}: the row {label:?} reports {:.1} px, below the {} px floor ({row:?})",
                row.height(),
                size::TOUCH_TARGET
            );
        }
    }
}

/// The walk itself, shared by every tab's pass.
fn assert_phone_floor(capture: &Capture, case: &str, min_checked: usize, measured: usize) {
    let targets = phone_targets(capture);
    let checked = targets.len();
    let offenders: Vec<String> = targets
        .iter()
        .filter(|(_, rect)| rect.height() < size::TOUCH_TARGET - 0.5)
        .map(|(name, rect)| format!("{name}: {:.1} px tall", rect.height()))
        .collect();

    assert!(
        checked >= min_checked,
        "{case}: the walk checked only {checked} nodes, below its {min_checked} floor \
         ({measured} at the time of writing) — a walk that measures nothing passes vacuously \
         (Pitfall 7)"
    );
    assert!(
        offenders.is_empty(),
        "{case}: {} interactive node(s) are below the {} px touch floor:\n{}",
        offenders.len(),
        size::TOUCH_TARGET,
        offenders.join("\n")
    );
}

/// SESSION-09 / T-04-25: the composer sits above the whole bottom chrome.
///
/// The phone shell mounts **two** bottom bars — `smutje-mobile-tabs` at
/// `TOUCH_TARGET + P24` and `smutje-status` at `TOUCH_TARGET` — so a bound of
/// `844 - TOUCH_TARGET` would pass a composer sitting *under* the tab strip,
/// which is exactly the overlap the criterion forbids. Two bounds are asserted:
/// the tab strip's own reported rect (geometric, follows the bar wherever a
/// later change puts it) and the arithmetic derived from the two mounted heights
/// plus the spacing token (so a chrome change moves both sides).
#[test]
fn the_composer_sits_above_the_chrome() {
    for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
        let case = format!("permission_pending Session Chat 390×844 {theme:?}");
        let capture = Harness::render(
            &fixtures::permission_pending(),
            Screen::Session,
            PHONE,
            theme,
        );
        assert!(
            capture.tree.is_some(),
            "{case}: no accesskit tree — Context::enable_accesskit() must run before the asserted passes"
        );
        let composer = composer_rect(&capture, &case);
        let chat_tab = capture.rect_of("Chat").unwrap_or_else(|| {
            panic!(
                "{case}: the mobile tab bar's Chat button is not in the frame: {:?}",
                capture.texts
            )
        });
        let strip_top = chat_tab.bottom() - chat_tab.height();
        let arithmetic = PHONE.y - (size::TOUCH_TARGET + space::P24) - size::TOUCH_TARGET;
        assert!(
            composer.bottom() <= strip_top,
            "{case}: the composer's bottom is {:.1}, below the tab strip's top {strip_top:.1} \
             (composer {composer:?}, strip {chat_tab:?})",
            composer.bottom()
        );
        assert!(
            composer.bottom() <= arithmetic,
            "{case}: the composer's bottom is {:.1}, past the arithmetic bound {arithmetic:.1} \
             (844 − (TOUCH_TARGET + P24) − TOUCH_TARGET)",
            composer.bottom()
        );
    }
}

/// SESSION-09 / T-04-25: nothing sits on top of the composer.
///
/// AccessKit is a flat node list with no reliable parent chain to walk, so
/// "ancestor" is read geometrically: a node whose rect *contains* the
/// composer's rect is a wrapping container and legitimately overlaps, and the
/// composer's own node is excluded by identity. Everything else is asserted —
/// including a control *smaller* than the composer, which is exactly the "a
/// button floating over the input" defect, so the documented narrowing is not
/// used. The composer's SEND button sits below the input's rect rather than
/// inside it, so it is not excluded by containment and does not intersect.
///
/// The overlay half is the reason this test exists: the jump-to-latest control
/// is placed with a hand-computed rect, and task 2 moved it up by 16 px. A long
/// transcript is wheeled away from the bottom to mount it, then measured
/// against the same composer rect.
///
/// Honest limit: the overlay is anchored to the scroll viewport, so it sits
/// ~51 px above the input's rect on this chrome — a 16 px slip lands inside the
/// transcript rather than on the input, and this assertion would not see it.
/// What it does see is any control whose rect actually reaches the input
/// (proved by placing the overlay on it), which is the defect the criterion
/// names.
#[test]
fn nothing_overlaps_the_composer() {
    for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
        let case = format!("permission_pending Session Chat 390×844 {theme:?}");
        let capture = Harness::render(
            &fixtures::permission_pending(),
            Screen::Session,
            PHONE,
            theme,
        );
        assert!(
            capture.tree.is_some(),
            "{case}: no accesskit tree — Context::enable_accesskit() must run before the asserted passes"
        );
        let composer = composer_rect(&capture, &case);
        assert_clear_of_composer(&capture, composer, &case);

        // The same assertion with the jump-to-latest overlay mounted: wheel
        // toward earlier content so the transcript is no longer at the bottom.
        let mut app = fixtures::long_transcript().app();
        app.router.go(Screen::Session);
        let mut harness = Harness::new(PHONE, theme);
        // One settling pass first: the scroll area only consumes a wheel whose
        // pointer is over a rect it has already laid out, so the delta sent on a
        // fresh harness's first pass is dropped.
        harness.settle(|ui| app.frame_ui(ui));
        let case = format!("long_transcript Session Chat 390×844 {theme:?} scrolled");
        let capture = harness.wheel(
            egui::pos2(PHONE.x * 0.5, PHONE.y * 0.4),
            egui::vec2(0.0, 400.0),
            |ui| app.frame_ui(ui),
        );
        let composer = composer_rect(&capture, &case);
        let overlay = capture.rect_of("↓ latest").unwrap_or_else(|| {
            panic!(
                "{case}: the jump-to-latest overlay is not in the frame although the transcript \
                 was scrolled: {:?}",
                capture.texts
            )
        });
        assert!(
            overlay.bottom() <= composer.top(),
            "{case}: the jump-to-latest overlay ({overlay:?}) sits on the composer ({composer:?})"
        );
        assert_clear_of_composer(&capture, composer, &case);
    }
}

/// The no-overlap assertion, over `capture` and `composer`.
fn assert_clear_of_composer(capture: &Capture, composer: egui::Rect, case: &str) {
    let overlapping: Vec<String> = phone_targets(capture)
        .into_iter()
        .filter(|(_, rect)| !rect.contains_rect(composer) && *rect != composer)
        .filter(|(_, rect)| rect.intersects(composer))
        .map(|(name, rect)| format!("{name}: {rect:?}"))
        .collect();
    assert!(
        overlapping.is_empty(),
        "{case}: {} interactive node(s) overlap the composer ({composer:?}):\n{}",
        overlapping.len(),
        overlapping.join("\n")
    );
}

/// SESSION-09 / T-04-27: the phone's glyph controls are named by words.
///
/// A glyph is not an accessible name. The four controls this plan touches are
/// two `↻` and the sidebar's `+`; the terminal tab strip's `×`/`+` carry the
/// same treatment but no fixture mounts a terminal, so they are covered by the
/// code and the walk rather than here. Each assertion is an `expect`-style
/// lookup, so a control that lost its name fails with the name it lost rather
/// than with a bare inequality.
#[test]
fn the_phone_glyph_controls_are_named_by_words() {
    let capture = Harness::render(
        &fixtures::permission_pending(),
        Screen::Session,
        PHONE,
        ThemeChoice::Dark,
    );
    for label in ["Reconnect", "Reload messages"] {
        assert!(
            capture.rect_of(label).is_some(),
            "the session header's {label:?} control has no such accessible name: {:?}",
            capture.texts
        );
    }
    assert!(
        capture.rect_of("↻").is_none(),
        "a header button is still announced by its glyph"
    );

    let mut app = fixtures::permission_pending().app();
    app.router.go(Screen::Session);
    app.mobile_tab = MobileTab::Sessions;
    let capture = Harness::render_with(PHONE, ThemeChoice::Dark, |ui| app.frame_ui(ui));
    for label in ["New project", "+ New session"] {
        assert!(
            capture.rect_of(label).is_some(),
            "the sidebar's {label:?} control has no such accessible name: {:?}",
            capture.texts
        );
    }
}

/// Two reported models, so the picker is non-vacuous and marks a choice.
fn picker_models() -> Vec<ModelInfo> {
    vec![
        ModelInfo {
            provider: "anthropic".to_owned(),
            id: "claude-opus-5".to_owned(),
            name: "Claude Opus 5".to_owned(),
            context_window: 200_000,
            max_output_tokens: 64_000,
            supports_tools: true,
            supports_reasoning: true,
            cost: None,
        },
        ModelInfo {
            provider: "openai".to_owned(),
            id: "gpt-9".to_owned(),
            name: "GPT-9".to_owned(),
            context_window: 128_000,
            max_output_tokens: 32_000,
            supports_tools: true,
            supports_reasoning: false,
            cost: None,
        },
    ]
}

/// The picker's row label for a reported model, in the ComboBox vocabulary.
const OPUS_ROW: &str = "Use anthropic/claude-opus-5 · Claude Opus 5";
const GPT_ROW: &str = "Use openai/gpt-9 · GPT-9";

/// 04-15: picking a model issues one PATCH with the qualified id, and the
/// labels read the returned row.
///
/// The promise is `unreachable_promise()` under the test runtime and `frame_ui`
/// never polls promises, so the slot still holds the request when this returns
/// — the same seam the permission-answer test documents. "Exactly one" is
/// proved by clearing the recorded body and settling: a frame that re-issued
/// the PATCH would fill it again.
#[test]
fn picking_a_model_patches_once_and_the_header_reads_it() {
    let size = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;
    let case = "mid_stream Session 1440×900 Dark model pick";

    let mut app = fixtures::mid_stream().app();
    let session_id = app.selected_session.expect("mid_stream selects a session");
    app.settings_data.models = Some(picker_models());
    app.router.go(Screen::Session);

    let mut harness = Harness::new(size, theme);
    let before = harness.settle(|ui| app.frame_ui(ui));
    let trigger = before
        .label_center("Change model · server default")
        .unwrap_or_else(|| {
            panic!(
                "{case}: the composer's model button has no \"Change model · …\" name: {:?}",
                before.texts
            )
        });
    let opened = harness.click(trigger, |ui| app.frame_ui(ui));

    for label in ["Use server default", OPUS_ROW, GPT_ROW] {
        assert!(
            opened.rect_of(label).is_some(),
            "{case}: the open picker is missing the row {label:?}: {:?}",
            opened.texts
        );
    }
    assert!(
        opened
            .texts
            .iter()
            .any(|text| text.contains("MODEL FOR THE NEXT TURN")),
        "{case}: the picker must say the choice applies to the next turn: {:?}",
        opened.texts
    );

    let row = opened.label_center(OPUS_ROW).unwrap_or_else(|| {
        panic!(
            "{case}: the reported model's row is not clickable: {:?}",
            opened.texts
        )
    });
    let after = harness.click(row, |ui| app.frame_ui(ui));

    // One request, with the qualified id, and no optimistic write.
    assert_eq!(
        app.last_model_request,
        Some((
            session_id,
            UpdateSessionRequest {
                model: Some(Some("anthropic/claude-opus-5".to_owned())),
            },
        )),
        "{case}: the pick must issue exactly one PATCH with the qualified id"
    );
    assert!(
        app.model_pending.is_some(),
        "{case}: the PATCH was built but not handed to the async call"
    );
    assert_eq!(
        app.session
            .session
            .as_ref()
            .and_then(|session| session.model.clone()),
        None,
        "{case}: the selection must not flip before the server answers"
    );
    assert!(
        after.rect_of("Use server default").is_none(),
        "{case}: the picker must close on a pick: {:?}",
        after.texts
    );

    // No frame after the click issues it again.
    app.last_model_request = None;
    harness.settle(|ui| app.frame_ui(ui));
    assert!(
        app.last_model_request.is_none(),
        "{case}: a later frame re-issued the PATCH"
    );

    // The returned row is the authority: feed it through the poll path that
    // ships, and the header, composer and list must all read it.
    let mut returned = app
        .session
        .session
        .clone()
        .expect("mid_stream carries the session row");
    returned.model = Some("anthropic/claude-opus-5".to_owned());
    app.model_pending = Some(poll_promise::Promise::from_ready((
        session_id,
        Ok(returned),
    )));
    app.poll_session(&egui::Context::default());
    assert_eq!(
        app.sessions
            .iter()
            .find(|session| session.id == session_id)
            .and_then(|session| session.model.clone()),
        Some("anthropic/claude-opus-5".to_owned()),
        "{case}: the reply must also reach the session list"
    );
    let capture = harness.settle(|ui| app.frame_ui(ui));
    assert!(
        capture
            .texts
            .iter()
            .any(|text| text.contains("build · anthropic/claude-opus-5 ·")),
        "{case}: the header did not read the returned model: {:?}",
        capture.texts
    );
    assert!(
        capture
            .texts
            .iter()
            .any(|text| text == "anthropic/claude-opus-5"),
        "{case}: the composer's model button did not read the returned model: {:?}",
        capture.texts
    );
}

/// 04-15: `server default` sends JSON `null`, and after the row comes back the
/// header must not keep claiming the last turn's model.
///
/// `last_model` is evidence of what ran, so it may still appear in the agent
/// message header — labelled "last ran …". What it may not do is masquerade as
/// the selection the header and composer show.
#[test]
fn clearing_to_the_server_default_patches_null_and_stops_showing_the_last_model() {
    let size = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;
    let case = "mid_stream Session 1440×900 Dark model clear";

    let mut app = fixtures::mid_stream().app();
    let session_id = app.selected_session.expect("mid_stream selects a session");
    app.settings_data.models = Some(picker_models());
    if let Some(session) = app.session.session.as_mut() {
        session.model = Some("openai/gpt-9".to_owned());
    }
    app.session.last_model = Some("openai/gpt-9".to_owned());
    app.router.go(Screen::Session);

    let mut harness = Harness::new(size, theme);
    let before = harness.settle(|ui| app.frame_ui(ui));
    assert!(
        before
            .texts
            .iter()
            .any(|text| text.contains("build · openai/gpt-9 ·")),
        "{case}: the header must show the session's selection: {:?}",
        before.texts
    );
    let trigger = before
        .label_center("Change model · openai/gpt-9")
        .unwrap_or_else(|| {
            panic!(
                "{case}: the composer's button does not name the selection: {:?}",
                before.texts
            )
        });
    let opened = harness.click(trigger, |ui| app.frame_ui(ui));
    let row = opened
        .label_center("Use server default")
        .unwrap_or_else(|| {
            panic!(
                "{case}: the server-default row is not clickable: {:?}",
                opened.texts
            )
        });
    harness.click(row, |ui| app.frame_ui(ui));

    assert_eq!(
        app.last_model_request,
        Some((session_id, UpdateSessionRequest { model: Some(None) })),
        "{case}: clearing must send an explicit null"
    );

    let mut returned = app
        .session
        .session
        .clone()
        .expect("mid_stream carries the session row");
    returned.model = None;
    app.apply_session_row(returned);
    let capture = harness.settle(|ui| app.frame_ui(ui));

    assert!(
        capture
            .texts
            .iter()
            .any(|text| text.contains("build · server default ·")),
        "{case}: the header must read server default after the clear: {:?}",
        capture.texts
    );
    assert!(
        capture.texts.iter().any(|text| text == "server default"),
        "{case}: the composer's button must read server default: {:?}",
        capture.texts
    );
    assert!(
        !capture.texts.iter().any(|text| text == "openai/gpt-9"),
        "{case}: last_model is masquerading as the selection: {:?}",
        capture.texts
    );
    assert!(
        capture
            .texts
            .iter()
            .any(|text| text.contains("last ran openai/gpt-9")),
        "{case}: the transcript should keep what ran, labelled as such: {:?}",
        capture.texts
    );
}

/// 04-15: Escape closes the picker and issues nothing.
#[test]
fn escape_closes_the_model_picker_without_patching() {
    let mut app = fixtures::mid_stream().app();
    app.settings_data.models = Some(picker_models());
    app.router.go(Screen::Session);

    let mut harness = Harness::new(egui::vec2(1440.0, 900.0), ThemeChoice::Dark);
    let before = harness.settle(|ui| app.frame_ui(ui));
    let trigger = before
        .label_center("Change model · server default")
        .expect("the composer's model button is not addressable");
    let opened = harness.click(trigger, |ui| app.frame_ui(ui));
    assert!(
        opened.rect_of("Use server default").is_some(),
        "the picker did not open: {:?}",
        opened.texts
    );

    let after = harness.press(egui::Key::Escape, |ui| app.frame_ui(ui));
    assert!(
        after.rect_of("Use server default").is_none(),
        "Escape did not close the picker: {:?}",
        after.texts
    );
    assert!(
        app.last_model_request.is_none(),
        "closing the picker must not issue a PATCH"
    );
}

/// 04-15: an empty model list is an honest sentence, not an empty popup, and
/// the clear row is still offered.
#[test]
fn an_empty_model_list_says_so_instead_of_an_empty_popup() {
    let mut app = fixtures::mid_stream().app();
    app.settings_data.models = Some(Vec::new());
    app.router.go(Screen::Session);

    let mut harness = Harness::new(egui::vec2(1440.0, 900.0), ThemeChoice::Dark);
    let before = harness.settle(|ui| app.frame_ui(ui));
    let trigger = before
        .label_center("Change model · server default")
        .expect("the composer's model button is not addressable");
    let opened = harness.click(trigger, |ui| app.frame_ui(ui));

    assert!(
        opened.texts.iter().any(|text| text == "no models reported"),
        "an empty list must say so: {:?}",
        opened.texts
    );
    assert!(
        opened.rect_of("Use server default").is_some(),
        "the clear row must survive an empty list: {:?}",
        opened.texts
    );
}

/// 04-15: a failed PATCH leaves the selection alone and takes the existing
/// composer/network error path (a toast plus the connection state).
#[test]
fn a_failed_model_change_leaves_the_selection_and_surfaces_the_error() {
    let mut app = fixtures::mid_stream().app();
    let session_id = app.selected_session.expect("mid_stream selects a session");
    if let Some(session) = app.session.session.as_mut() {
        session.model = Some("openai/gpt-9".to_owned());
    }
    app.now = 100.0;

    // A ready error stands in for the server's reply, the same way
    // `unreachable_promise` stands in for an unanswered POST.
    app.model_pending = Some(poll_promise::Promise::from_ready((
        session_id,
        Err(ApiError::network("no route to server")),
    )));
    app.poll_session(&egui::Context::default());

    assert_eq!(
        app.session
            .session
            .as_ref()
            .and_then(|session| session.model.as_deref()),
        Some("openai/gpt-9"),
        "a failed PATCH must leave the selection unchanged"
    );
    assert!(
        app.model_pending.is_none(),
        "the failed promise must be taken, not left to fire again"
    );
    assert!(
        app.toasts
            .iter()
            .any(|toast| toast.text.contains("Could not change model")),
        "the failure must be surfaced like the other composer errors: {:?}",
        app.toasts
            .iter()
            .map(|toast| &toast.text)
            .collect::<Vec<_>>()
    );
}

// ---------------------------------------------------------------------------
// The focus route's phone pass (CHAT-05, D-54, D-55)
// ---------------------------------------------------------------------------

/// The first transcript row `fixtures::focus_populated` paints.
const FOCUS_FIRST_ROW: &str = "Add retries to the push path.";

/// The focus header's title, as `focus_header` formats it (D-45, D-55).
const FOCUS_TITLE: &str = "# Fix sync push retries";

/// The header's one figure when both halves resolve (D-45).
const FOCUS_FIGURE: &str = "42% · $0.210";

/// The interactive nodes the focus route registers at 390×844.
///
/// Measured on `focus_populated` and `orphan_result` in both themes: **13** in
/// all four passes, before and after the page is scrolled — the top bar's four
/// controls, the composer's input, model button and send button, the status
/// bar's executor pill, the disclosure the fixture carries, and the collapsed
/// tool row. A record, not an assertion: the floor below is the assertion.
const FOCUS_TARGETS_MEASURED: usize = 13;

/// The focus walk's non-vacuity floor: two below the measured count, the same
/// slack `phone_tab_floor` keeps, so one node leaving the frame does not make
/// the test flaky while a route that paints only the shell's chrome falls far
/// below it.
const FOCUS_TARGET_FLOOR: usize = FOCUS_TARGETS_MEASURED - 2;

/// The wheel step the phone page assertions send, in points.
///
/// Positive `y` is content motion toward **earlier** content, measured on this
/// page: one `+600` pass moves every row down by exactly 600, and a second
/// brings the first row from `-48` to `156`. That is the direction a thumb uses
/// to walk back up a transcript that opened pinned to its newest row.
const PAGE_STEP: f32 = 600.0;

/// Where a wheel sent at a point inside the phone's transcript lands.
fn page_pointer() -> egui::Pos2 {
    egui::pos2(PHONE.x * 0.5, PHONE.y * 0.4)
}

/// Wheels the focus page until `label`'s node sits inside the phone frame.
///
/// **`rect_of` is not visibility.** A `ScrollArea` culls a row's paint but
/// AccessKit still reports its *layout* rect, so a row 300 px above the viewport
/// answers `rect_of` — and a rect above the viewport is not a thumb target.
/// `phone_frame().contains_rect` is the stronger predicate the loop uses, and it
/// is what makes the floor walk measure the row it names rather than its echo.
///
/// **The gesture is the reader's, not a written offset.** `stick_to_bottom`
/// opens the page pinned to the newest row (05-04 measured the sheet in that
/// frame), so everything above it is laid out at negative `y`; the wheel below
/// is the same one a reader sends. The loop is bounded and its failure prints
/// every target's rect, because a row the page cannot reach must not be
/// reportable as a pass by [`assert_phone_floor`].
fn scroll_page_to_show(
    harness: &mut Harness,
    app: &mut ClientApp,
    capture: Capture,
    label: &str,
    case: &str,
) -> Capture {
    let mut capture = capture;
    for _ in 0..4 {
        if let Some(rect) = capture.rect_of(label)
            && phone_frame().contains_rect(rect)
        {
            return capture;
        }
        capture = harness.wheel(page_pointer(), egui::vec2(0.0, PAGE_STEP), |ui| {
            app.frame_ui(ui)
        });
    }
    let targets: Vec<String> = phone_targets(&capture)
        .into_iter()
        .map(|(name, rect)| format!("{name}: {rect:?}"))
        .collect();
    panic!("{case}: could not scroll {label:?} into the frame at 390×844: {targets:#?}");
}

/// CHAT-05 / SESSION-09's phone floor, on the **focus** route.
///
/// Two fixtures × two themes at 390×844, because the two boxed presentations
/// take different branches of `tool_run_ui`: `focus_populated` carries an `edit`
/// card (a `Card`, with a live diff behind it) and `orphan_result` a resolved
/// `bash` (a `Shell`), so a walk over one of them would leave the other's
/// collapsed row unmeasured — 04-VERIFICATION's gap in its focus-mode form.
///
/// **Non-vacuity is part of the assertion.** The floor is
/// [`FOCUS_TARGET_FLOOR`] (two below the [`FOCUS_TARGETS_MEASURED`] nodes
/// measured at the time of writing), and two by-name guards run *before* any
/// height: the composer's `TextInput` and this fixture's collapsed row. Without
/// them a route that painted the top bar's `SET` button and nothing else would
/// clear a count and report success (Pitfall 7); the guards fail naming the row
/// that is missing instead.
///
/// **The row is measured on screen.** The page opens pinned to its newest row,
/// so the collapsed row is laid out above the fold with a layout rect that would
/// pass a height check while no thumb could reach it; [`scroll_page_to_show`]
/// scrolls it into the frame first. The collapsed row is a
/// `primitives::clickable_row` at `touch_min_size(ui).y.max(space::P24)`
/// (`ui_session.rs:1057`), which is 44 px at 390 and 24 px at 1440 — which is
/// why this walk never runs at Desktop.
///
/// The row is also bounded from *above* — `TOUCH_TARGET + P8` — because a floor
/// alone would pass a 200 px band that swallowed the transcript.
#[test]
fn every_focus_hit_target_meets_the_touch_floor() {
    for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
        for (fixture, row_label) in [
            (
                fixtures::focus_populated as fn() -> Fixture,
                "Expand edit crates/sync/src/push.rs",
            ),
            (
                fixtures::orphan_result as fn() -> Fixture,
                "Expand bash cargo test -p smutje-sync",
            ),
        ] {
            let rendered = fixture();
            let case = format!("{} AgentChat 390×844 {theme:?}", rendered.name);
            let mut app = rendered.app();
            app.router.go(Screen::AgentChat);
            let mut harness = Harness::new(PHONE, theme);
            let settled = harness.settle(|ui| app.frame_ui(ui));
            let capture = scroll_page_to_show(&mut harness, &mut app, settled, row_label, &case);

            let targets = phone_targets(&capture);
            let names: Vec<&str> = targets.iter().map(|(name, _)| name.as_str()).collect();
            assert!(
                targets.len() >= FOCUS_TARGET_FLOOR,
                "{case}: the walk checked only {} nodes, below its {FOCUS_TARGET_FLOOR} floor \
                 ({FOCUS_TARGETS_MEASURED} at the time of writing): {names:#?}",
                targets.len()
            );

            // Guard 1: the composer's input. A route that forgot to mount the
            // composer would otherwise be measured on the shell's chrome.
            assert!(
                targets.iter().any(|(name, _)| name.contains("\"Message\"")),
                "{case}: the walk found no composer input (\"Message\") — the route paints no \
                 TextInput: {names:#?}"
            );
            // Guard 2: this fixture's collapsed row. This is the control the
            // phase added, and the one `interact_size` cannot reach.
            let row = targets
                .iter()
                .find(|(name, _)| name.contains(row_label))
                .map(|(_, rect)| *rect)
                .unwrap_or_else(|| {
                    panic!(
                        "{case}: the walk found no {row_label:?} row — the collapsed tool row is \
                         not a hit target: {names:#?}"
                    )
                });
            assert!(
                row.height() >= size::TOUCH_TARGET - 0.5
                    && row.height() <= size::TOUCH_TARGET + space::P8,
                "{case}: the collapsed row is {:.1} px tall, expected the {} px floor and not a \
                 band taller than {} px: {row:?}",
                row.height(),
                size::TOUCH_TARGET,
                size::TOUCH_TARGET + space::P8
            );

            assert_phone_floor(&capture, &case, FOCUS_TARGET_FLOOR, FOCUS_TARGETS_MEASURED);
        }
    }
}

/// Asserts `label`'s node reports the same rect as `before`, and returns it.
///
/// All four edges, because a control can keep its top edge and lose its height —
/// a composer that scrolled away under the thumb while its top stayed put would
/// pass a `top`-only comparison.
fn assert_did_not_move(
    capture: &Capture,
    before: egui::Rect,
    label: &str,
    case: &str,
    when: &str,
) -> egui::Rect {
    let now = capture.rect_of(label).unwrap_or_else(|| {
        panic!(
            "{case}: {label:?} left the frame {when}: {:?}",
            capture.texts
        )
    });
    for (edge, was, is) in [
        ("left", before.left(), now.left()),
        ("right", before.right(), now.right()),
        ("top", before.top(), now.top()),
        ("bottom", before.bottom(), now.bottom()),
    ] {
        assert!(
            (was - is).abs() <= 0.5,
            "{case}: {label:?} moved {when}: {edge} {was:.1} -> {is:.1} \
             ({before:?} -> {now:?})"
        );
    }
    now
}

/// D-55 at 390×844: the 44 px header compresses, and nothing below it is
/// painted inside it.
///
/// **The band is derived from real chrome.** `TOP_BAR` is the shell's top panel
/// at every class (`ui_main.rs:64-67`) and the band starts one inner margin
/// below it: `P8` for the phone `CentralPanel` (`ui_main.rs:89-94`), where the
/// desktop and compact panels use `P12` (`ui_main.rs:210`, `:251`). A shell
/// margin change moves this band with it, which is why it is arithmetic over the
/// constants and not a literal.
///
/// **Which test owns what.** `ui_agent_chat::tests::the_focus_header_is_exactly_
/// 44_px` owns the "the header is 44 px" claim, and states the design's own
/// literal so it can catch the constant drifting. This test owns the *phone*
/// band's contents: one line, inside the band, with the content below starting
/// below it.
///
/// **What it catches.** A header whose body outgrew its band: the title's centre
/// is measured against `band_top + HEADER_HEIGHT / 2`, so a body 16 px taller
/// than the band moves it 8 pt and fails, with the measured centre in the
/// message. A title that wrapped instead of truncating: it is taller than the
/// band and `band.contains_rect` fails. A control that overlaps the band. And a
/// header that dropped its second fact while compressing.
///
/// **The lower bound is the only bound, on purpose.** At 390 `focus_populated`
/// overflows the page and the stacked sheet shares it, so the page opens pinned
/// to `stick_to_bottom`, where the first row is culled and a partially clipped
/// row reports its *layout* rect — above the viewport top — which would fail
/// correct code. Inventing a tolerance wide enough to admit a clipped row would
/// make the assertion unfalsifiable, so the upper side is left to the title
/// centre and the band sweep, and this half is measured at scroll offset zero
/// (`scroll_page_to_show`), where no clipping can excuse a row drawn into the
/// band.
#[test]
fn the_phone_focus_header_compresses_and_never_overlaps() {
    for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
        let case = format!("focus_populated AgentChat 390×844 {theme:?} header");
        let mut app = fixtures::focus_populated().app();
        app.router.go(Screen::AgentChat);
        let mut harness = Harness::new(PHONE, theme);
        let settled = harness.settle(|ui| app.frame_ui(ui));
        let capture = scroll_page_to_show(&mut harness, &mut app, settled, FOCUS_FIRST_ROW, &case);

        let band_top = size::TOP_BAR + space::P8;
        let band = egui::Rect::from_min_max(
            egui::pos2(0.0, band_top),
            egui::pos2(PHONE.x, band_top + crate::ui_agent_chat::HEADER_HEIGHT),
        );

        let title = capture.rect_of(FOCUS_TITLE).unwrap_or_else(|| {
            panic!(
                "{case}: the focus header's title {FOCUS_TITLE:?} is not in the frame: {:?}",
                capture.texts
            )
        });
        let centre = band_top + crate::ui_agent_chat::HEADER_HEIGHT / 2.0;
        assert!(
            (title.center().y - centre).abs() <= 4.0,
            "{case}: the title must sit at the centre of the {} px band starting at \
             {band_top} (expected centre {centre}, band {band:?}), measured {} ({title:?}) — \
             a header body taller than its band moves it",
            crate::ui_agent_chat::HEADER_HEIGHT,
            title.center().y
        );
        assert!(
            band.contains_rect(title),
            "{case}: the title must be truncated, never wrapped: it leaves the {band_top}..{} \
             band ({band:?}), measured {title:?}",
            band.bottom()
        );
        assert!(
            title.height() <= 28.0,
            "{case}: the title must be one line at phone body size, measured {} pt tall ({title:?})",
            title.height()
        );

        // D-55's second half, at scroll offset zero: nothing below the header is
        // laid out inside it.
        let first = capture.rect_of(FOCUS_FIRST_ROW).unwrap_or_else(|| {
            panic!(
                "{case}: the transcript's first row {FOCUS_FIRST_ROW:?} is not in the frame: {:?}",
                capture.texts
            )
        });
        assert!(
            first.top() >= band.bottom() - 1.0,
            "{case}: the first transcript row starts at {:.1}, inside the header band whose \
             bottom is {:.1} ({first:?})",
            first.top(),
            band.bottom()
        );

        // "Nothing in the header may overlap the column below it", read both
        // ways round: a control either ends above the band or starts below it.
        let overlapping: Vec<String> = phone_targets(&capture)
            .into_iter()
            .filter(|(_, rect)| {
                !(rect.bottom() <= band.top() + 0.5 || rect.top() >= band.bottom() - 0.5)
            })
            .map(|(name, rect)| format!("{name}: {rect:?}"))
            .collect();
        assert!(
            overlapping.is_empty(),
            "{case}: {} interactive node(s) overlap the {} px header band {band:?}:\n{}",
            overlapping.len(),
            crate::ui_agent_chat::HEADER_HEIGHT,
            overlapping.join("\n")
        );

        // Compressing must not have dropped the second fact.
        let figure = capture.rect_of(FOCUS_FIGURE).unwrap_or_else(|| {
            panic!(
                "{case}: the header's figure {FOCUS_FIGURE:?} is not painted: {:?}",
                capture.texts
            )
        });
        assert!(
            band.contains_rect(figure),
            "{case}: the header figure must stay inside the band {band:?}, measured {figure:?}"
        );
    }
}

/// D-54's corollary at 390: the sheet and the transcript share one page, and the
/// composer and header do not move while that page scrolls.
///
/// **Which gesture this sends, and why.** The plan asks for "scroll until the
/// sheet arrives"; 05-04 measured that the settled phone frame already reports
/// `CONTEXT` without any wheel, because the sheet is the *last* block of the
/// page the transcript also lives on and the page opens pinned to the bottom. A
/// test that wheeled and then asserted "now visible" would therefore be vacuous.
/// This one asserts the honest invariant instead, on rects that the wheel
/// demonstrably moves:
///
/// - the sheet and the transcript move by the **same** delta, which is what
///   makes them one `ScrollArea` rather than a sheet pinned outside it;
/// - the composer's `TextInput`, the model button and the header's title move by
///   **zero** across four wheel passes — the input does not scroll away under
///   the thumb, and the header stays pinned;
/// - a second pass puts the transcript's first row inside the frame, so the
///   direction the deltas claim is the direction a reader can actually travel;
/// - wheeling back down returns the page to the resting offset
///   `stick_to_bottom` gives it, which is what makes the first delta a scroll
///   and not a one-way jump.
///
/// What it catches: a composer mounted inside the scroll area (it moves on the
/// first wheel), a header that scrolls with the content, and a sheet painted
/// outside the page — that last one fails the delta equality, not a visibility
/// check.
#[test]
fn the_phone_composer_stays_pinned_while_the_sidebar_scrolls() {
    for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
        let case = format!("focus_populated AgentChat 390×844 {theme:?} pinned");
        let mut app = fixtures::focus_populated().app();
        app.router.go(Screen::AgentChat);
        let mut harness = Harness::new(PHONE, theme);
        let settled = harness.settle(|ui| app.frame_ui(ui));

        let composer = composer_rect(&settled, &case);
        let title = settled.rect_of(FOCUS_TITLE).unwrap_or_else(|| {
            panic!(
                "{case}: the focus header's title is not in the frame: {:?}",
                settled.texts
            )
        });
        let row = settled.rect_of(FOCUS_FIRST_ROW).unwrap_or_else(|| {
            panic!(
                "{case}: the transcript's first row is not in the frame: {:?}",
                settled.texts
            )
        });
        let sheet = settled.rect_of("CONTEXT").unwrap_or_else(|| {
            panic!(
                "{case}: the stacked sheet's first heading is not in the settled frame: {:?}",
                settled.texts
            )
        });
        // The premise, with no gesture: the two ends of one page, transcript
        // first. If this ever fails, the page no longer overflows and the test
        // below is measuring a scroll that cannot happen.
        assert!(
            row.top() < sheet.top(),
            "{case}: the transcript must be laid out above the sheet on one page: row {row:?} \
             against sheet {sheet:?}"
        );

        let moved = harness.wheel(page_pointer(), egui::vec2(0.0, PAGE_STEP), |ui| {
            app.frame_ui(ui)
        });
        let row_moved = moved.rect_of(FOCUS_FIRST_ROW).unwrap_or_else(|| {
            panic!(
                "{case}: the transcript's first row left the frame on the first wheel: {:?}",
                moved.texts
            )
        });
        let sheet_moved = moved.rect_of("CONTEXT").unwrap_or_else(|| {
            panic!(
                "{case}: the sheet's first heading left the frame on the first wheel: {:?}",
                moved.texts
            )
        });
        let row_delta = row_moved.top() - row.top();
        let sheet_delta = sheet_moved.top() - sheet.top();
        assert!(
            row_delta >= 100.0,
            "{case}: a {PAGE_STEP} pt wheel must move the page, but the first row moved \
             {row_delta:.1} pt ({row:?} -> {row_moved:?})"
        );
        assert!(
            (sheet_delta - row_delta).abs() <= 1.0,
            "{case}: the sheet and the transcript must be one scroll area, but the sheet moved \
             {sheet_delta:.1} pt against the transcript's {row_delta:.1}"
        );
        assert_did_not_move(&moved, composer, "Message", &case, "on the first wheel");
        assert_did_not_move(&moved, title, FOCUS_TITLE, &case, "on the first wheel");

        let top = harness.wheel(page_pointer(), egui::vec2(0.0, PAGE_STEP), |ui| {
            app.frame_ui(ui)
        });
        let row_top = top.rect_of(FOCUS_FIRST_ROW).unwrap_or_else(|| {
            panic!(
                "{case}: the transcript's first row left the frame at the top of the page: {:?}",
                top.texts
            )
        });
        assert!(
            phone_frame().contains_rect(row_top),
            "{case}: two {PAGE_STEP} pt wheels must bring the transcript's first row inside the \
             frame, measured {row_top:?}"
        );
        assert_did_not_move(&top, composer, "Message", &case, "at the top of the page");
        let title_top =
            assert_did_not_move(&top, title, FOCUS_TITLE, &case, "at the top of the page");
        let band_bottom = size::TOP_BAR + space::P8 + crate::ui_agent_chat::HEADER_HEIGHT;
        assert!(
            title_top.top() >= size::TOP_BAR + space::P8 - 0.5
                && title_top.bottom() <= band_bottom + 0.5,
            "{case}: the pinned header must stay inside the {}..{band_bottom} band, measured \
             {title_top:?}",
            size::TOP_BAR + space::P8
        );

        // And back down: the page returns to the offset `stick_to_bottom` had it
        // at, so the deltas above were a scroll and not a one-way jump.
        // Two passes: the page is ~1200 pt taller than its viewport (measured:
        // two `+600` passes reach the top), so two `-600` passes return it.
        harness.wheel(page_pointer(), egui::vec2(0.0, -PAGE_STEP), |ui| {
            app.frame_ui(ui)
        });
        let back = harness.wheel(page_pointer(), egui::vec2(0.0, -PAGE_STEP), |ui| {
            app.frame_ui(ui)
        });
        let row_back = back.rect_of(FOCUS_FIRST_ROW).unwrap_or_else(|| {
            panic!(
                "{case}: the transcript's first row left the frame wheeling back down: {:?}",
                back.texts
            )
        });
        assert!(
            (row_back.top() - row.top()).abs() <= 1.0,
            "{case}: wheeling back down must return the page to the resting offset, but the first \
             row is at {:.1} against {:.1} ({row_back:?} against {row:?})",
            row_back.top(),
            row.top()
        );
        let sheet_back = back.rect_of("CONTEXT").unwrap_or_else(|| {
            panic!(
                "{case}: the sheet's first heading left the frame wheeling back down: {:?}",
                back.texts
            )
        });
        assert!(
            (sheet_back.top() - sheet.top()).abs() <= 1.0,
            "{case}: the sheet must come back with the page, measured {sheet_back:?} against \
             {sheet:?}"
        );
        assert_did_not_move(&back, composer, "Message", &case, "wheeling back down");
    }
}

/// D-25/D-44 at 390: the breadcrumb is the only exit, it is a thumb target, and
/// Escape leaves the destination alone.
///
/// The phone layout has no tab bar on this route (the tabs choose between the
/// session's panels and focus mode mounts none — `ui_main.rs:69-80`, proved by
/// `ui_agent_chat::tests::the_focus_route_paints_no_panel_toggles`), and the
/// shell's panels are dropped with it, so the crumb before the current page is
/// the whole way back. Two failures this test names:
///
/// - an Escape handler that "goes home" from a full-screen destination — the
///   key must never navigate (D-27), and focus mode is the route where adding it
///   would look helpful;
/// - a second vocabulary beside the breadcrumb — a `Back` or `Close` control is
///   a defect rather than a convenience, because it would be a second thing to
///   keep true.
///
/// One theme, deliberately: the crumb's geometry is theme-independent and the
/// 44 px floor is asserted once rather than twice.
#[test]
fn the_phone_exit_is_the_breadcrumb_only() {
    let case = "focus_populated AgentChat 390×844 Dark exit";
    let mut app = fixtures::focus_populated().app();
    app.router.go(Screen::AgentChat);
    let mut harness = Harness::new(PHONE, ThemeChoice::Dark);
    let capture = harness.settle(|ui| app.frame_ui(ui));

    // The exit is the session's crumb: `crumb_labels` puts the session title
    // before the current page, and `rect_of` keeps the topmost match, so this is
    // the top bar's node rather than the same words in the focus header.
    let crumb = capture.rect_of("Fix sync push retries").unwrap_or_else(|| {
        panic!(
            "{case}: the session crumb is not in the frame: {:?}",
            capture.texts
        )
    });
    assert!(
        crumb.top() < size::TOP_BAR,
        "{case}: the crumb must be inside the {:.0} px top bar, measured {crumb:?}",
        size::TOP_BAR
    );
    assert!(
        crumb.height() >= size::TOUCH_TARGET - 0.5,
        "{case}: the way back reports {:.1} px, below the {} px floor ({crumb:?}) — the only exit \
         at 390 must be reachable by a thumb",
        crumb.height(),
        size::TOUCH_TARGET
    );

    // The premise that makes "only" honest: the tab bar is not on this route.
    for tab in ["Sessions", "Chat", "Files"] {
        assert!(
            !capture.texts.iter().any(|text| text == tab),
            "{case}: the phone focus route must mount no {tab} tab — a tab bar beside the crumb \
             would be a second exit: {:?}",
            capture.texts
        );
    }

    // D-27: Escape never navigates, and that includes not closing this route.
    //
    // `handle_shortcuts` runs explicitly, and that is the whole point:
    // `ClientApp::frame_ui` does *not* call it — the Escape owner is
    // `eframe::App::ui` (`app.rs:1218`), which the harness never enters. A press
    // asserted through `frame_ui` alone would pass while no code read the key at
    // all, which is the vacuous shape this phase exists to remove. The same
    // `app.handle_shortcuts(ui.ctx())` prologue is how `app.rs:1317` drives it.
    harness.press(egui::Key::Escape, |ui| {
        app.handle_shortcuts(ui.ctx());
        app.frame_ui(ui);
    });
    assert_eq!(
        app.router.screen(),
        Screen::AgentChat,
        "{case}: Escape must not leave focus mode — it dismisses modals and never navigates \
         (D-27, D-44)"
    );

    // No second vocabulary: nothing on this route is named Back or Close.
    let tree = capture
        .tree
        .as_ref()
        .expect("the capture must carry an AccessKit tree");
    for (id, node) in &tree.nodes {
        if node.role() != egui::Role::Button {
            continue;
        }
        let Some(label) = node.label() else { continue };
        assert!(
            !label.contains("Back") && !label.contains("Close"),
            "{case}: {label:?} ({id:?}) is a second way back beside the breadcrumb"
        );
    }

    // And the crumb is the exit it claims to be: one click lands on the session.
    harness.click(crumb.center(), |ui| app.frame_ui(ui));
    assert_eq!(
        app.router.screen(),
        Screen::Session,
        "{case}: clicking the session crumb must return to the session it came from"
    );
}

// ---------------------------------------------------------------------------
// The cook (`ui::cook`): an inline, fixed-palette illustration in the transcript.
// ---------------------------------------------------------------------------

/// The cook's three accessible names, exactly as `ui::cook` paints them.
const COOK_RUNNING: &str = "Smutje is cooking";
const COOK_WAITING: &str = "Smutje is waiting for you";
const COOK_RESTING: &str = "Smutje is idle";
const COOK_ALL: [&str; 3] = [COOK_RUNNING, COOK_WAITING, COOK_RESTING];

/// The two FOUND-10 widths the cook is measured at; both themes run on each.
const COOK_SIZES: [(f32, f32); 2] = [(1440.0, 900.0), (390.0, 844.0)];

/// Renders `fixture`'s session route and returns the app beside the capture.
///
/// The app is returned because the transcript's viewport (`ScrollAreaOutput`'s
/// `inner_rect`) and `at_bottom` only the app records; a capture alone would
/// have to guess them from the frame.
fn render_session_with_app(
    fixture: &Fixture,
    size: egui::Vec2,
    theme: ThemeChoice,
) -> (ClientApp, Capture) {
    let mut app = fixture.app();
    app.router.go(Screen::Session);
    let mut harness = Harness::new(size, theme);
    let capture = harness.settle(|ui| app.frame_ui(ui));
    (app, capture)
}

/// The cook is visible exactly while a turn exists, and its name is the turn's.
///
/// The negative half is the policy at the call site: `cook::show` happily paints
/// the resting pose, so a caller that forgot to gate it would leave an idle
/// screen carrying a mascot — which is what `COOK_RESTING`'s absence catches.
#[test]
fn the_cook_paints_only_while_a_turn_exists() {
    let size = egui::vec2(1440.0, 900.0);
    let theme = ThemeChoice::Dark;

    for (fixture, present, absent) in [
        (fixtures::mid_stream(), COOK_RUNNING, COOK_WAITING),
        (fixtures::permission_pending(), COOK_WAITING, COOK_RUNNING),
    ] {
        let case = format!("{} Session 1440×900 Dark", fixture.name);
        let (_, capture) = render_session_with_app(&fixture, size, theme);
        assert!(
            capture.rect_of(present).is_some(),
            "{case}: the cook is not addressable as {present:?}: {:?}",
            capture.texts
        );
        assert!(
            capture.rect_of(absent).is_none(),
            "{case}: the cook is addressable as {absent:?}, but its name is the turn's status"
        );
    }

    // Resting is not a turn: no cook node of any name.
    let (_, idle) = render_session_with_app(&fixtures::idle_finished(), size, theme);
    for name in COOK_ALL {
        assert!(
            idle.rect_of(name).is_none(),
            "idle_finished Session: the cook must not be painted while resting, but \
             {name:?} is in the tree: {:?}",
            idle.texts
        );
    }
}

/// The cook is a row: below the newest message, above the composer, at the
/// illustration's small size, at both widths and in both themes.
#[test]
fn the_cook_sits_inline_below_the_newest_message_and_above_the_composer() {
    for (width, height) in COOK_SIZES {
        let size = egui::vec2(width, height);
        for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
            let case = format!("long_transcript Session {width}×{height} {theme:?}");
            let (app, capture) = render_session_with_app(&fixtures::long_transcript(), size, theme);

            let viewport = app
                .transcript
                .viewport
                .unwrap_or_else(|| panic!("{case}: the transcript recorded no viewport"));
            let cook = capture.rect_of(COOK_RUNNING).unwrap_or_else(|| {
                panic!(
                    "{case}: the running cook is not in the frame: {:?}",
                    capture.texts
                )
            });

            let expected = if width < 600.0 {
                cook::SIZE_PHONE
            } else {
                cook::SIZE
            };
            assert!(
                (cook.width() - expected).abs() < 0.5 && (cook.height() - expected).abs() < 0.5,
                "{case}: the illustration is {cook:?}, not the {expected} pt square"
            );
            assert!(
                viewport.contains_rect(cook),
                "{case}: the illustration {cook:?} leaves the transcript viewport {viewport:?}"
            );

            let composer = composer_rect(&capture, &case);
            assert!(
                !cook.intersects(composer),
                "{case}: the illustration {cook:?} covers the composer {composer:?}"
            );

            let last = capture.rect_of("note 23").unwrap_or_else(|| {
                panic!(
                    "{case}: the newest row is not in the frame, so the inline \
                     assertion would prove nothing: {:?}",
                    capture.texts
                )
            });
            assert!(
                last.bottom() <= cook.top() + 0.5,
                "{case}: the illustration {cook:?} is not below the newest row {last:?}"
            );
            assert!(
                (cook.min.x - last.min.x).abs() < 1.0,
                "{case}: the illustration starts at x={:.1}, not the prose's x={:.1}, so it \
                 does not read as the agent's last row",
                cook.min.x,
                last.min.x
            );
        }
    }
}

/// The cook scrolls with the transcript: a wheel moves it by the same delta as
/// the newest row.
///
/// An overlay would stay pinned to the viewport. The wheel is small (`40` px)
/// so the illustration stays inside the window — at the bottom its top is
/// `SIZE + P12` above the viewport's bottom, which is more than 40.
#[test]
fn the_cook_scrolls_with_the_transcript() {
    for (width, height) in COOK_SIZES {
        let size = egui::vec2(width, height);
        for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
            let case = format!("long_transcript Session {width}×{height} {theme:?} wheel");
            let mut app = fixtures::long_transcript().app();
            app.router.go(Screen::Session);
            let mut harness = Harness::new(size, theme);
            let before = harness.settle(|ui| app.frame_ui(ui));
            let cook_before = before
                .rect_of(COOK_RUNNING)
                .unwrap_or_else(|| panic!("{case}: the cook is not painted at the bottom"));
            let last_before = before
                .rect_of("note 23")
                .unwrap_or_else(|| panic!("{case}: the newest row is not painted at the bottom"));

            let capture = harness.wheel(
                egui::pos2(width * 0.5, height * 0.4),
                egui::vec2(0.0, 40.0),
                |ui| app.frame_ui(ui),
            );
            let cook_after = capture.rect_of(COOK_RUNNING).unwrap_or_else(|| {
                panic!(
                    "{case}: the cook left the frame after a 40 px wheel, so it was \
                     clipped rather than laid out inline: {:?}",
                    capture.texts
                )
            });
            let last_after = capture.rect_of("note 23").unwrap_or_else(|| {
                panic!(
                    "{case}: the newest row left the frame after a 40 px wheel: {:?}",
                    capture.texts
                )
            });

            let cook_delta = cook_after.min.y - cook_before.min.y;
            let last_delta = last_after.min.y - last_before.min.y;
            assert!(
                last_delta.abs() > 20.0,
                "{case}: the transcript did not move, so the wheel proves nothing \
                 (row delta {last_delta:.1})"
            );
            assert!(
                (cook_delta - last_delta).abs() < 1.0,
                "{case}: the cook moved {cook_delta:.1} px while the newest row moved \
                 {last_delta:.1} px; an illustration that does not follow the content is \
                 an overlay"
            );
        }
    }
}

/// The illustration is a fixed drawing: the same frame in either theme paints
/// the same shapes in the same place.
///
/// The colours themselves are asserted in `ui::cook`'s own unit test, which can
/// read the frame's shapes; the harness here observes the cook's node and the
/// frame's shape count.
#[test]
fn the_cook_paints_the_same_illustration_in_both_themes() {
    for (width, height) in COOK_SIZES {
        let size = egui::vec2(width, height);
        let case = format!("long_transcript Session {width}×{height}");
        let (_, dark) =
            render_session_with_app(&fixtures::long_transcript(), size, ThemeChoice::Dark);
        let (_, light) =
            render_session_with_app(&fixtures::long_transcript(), size, ThemeChoice::Light);

        let dark_cook = dark
            .rect_of(COOK_RUNNING)
            .unwrap_or_else(|| panic!("{case}: no cook node in the dark frame"));
        let light_cook = light
            .rect_of(COOK_RUNNING)
            .unwrap_or_else(|| panic!("{case}: no cook node in the light frame"));
        assert_eq!(
            dark_cook, light_cook,
            "{case}: the illustration moves between themes; it must be a fixed drawing"
        );
        assert_eq!(
            dark.shapes, light.shapes,
            "{case}: the dark frame paints {} shapes and the light frame {}; a themed \
             illustration would change the drawing",
            dark.shapes, light.shapes
        );
    }
}

/// The jump control still targets the true bottom, cook included.
///
/// If the jump target stopped at the last message, the view would land with the
/// illustration's row still below the window: the cook's bottom would not meet
/// the `P12` tail at the viewport's bottom, and the control would not disappear.
#[test]
fn the_jump_control_reaches_the_bottom_with_the_cook_painted() {
    for (width, height) in COOK_SIZES {
        let size = egui::vec2(width, height);
        for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
            let case = format!("long_transcript Session {width}×{height} {theme:?} jump");
            let mut app = fixtures::long_transcript().app();
            app.router.go(Screen::Session);
            let mut harness = Harness::new(size, theme);
            harness.settle(|ui| app.frame_ui(ui));

            // Scroll away from the end so the control appears.
            let scrolled = harness.wheel(
                egui::pos2(width * 0.5, height * 0.4),
                egui::vec2(0.0, 400.0),
                |ui| app.frame_ui(ui),
            );
            let jump = scrolled.label_center("↓ latest").unwrap_or_else(|| {
                panic!(
                    "{case}: the jump control is absent although the transcript was \
                     scrolled away from the bottom: {:?}",
                    scrolled.texts
                )
            });
            harness.click(jump, |ui| app.frame_ui(ui));

            assert!(
                app.transcript.at_bottom,
                "{case}: the jump control did not reach the end with the cook painted \
                 (offset {:.1} of {:.1})",
                app.transcript.offset,
                app.transcript
                    .viewport
                    .map_or(0.0, |viewport| viewport.height())
            );
            let landed = harness.settle(|ui| app.frame_ui(ui));
            assert!(
                landed.rect_of("↓ latest").is_none(),
                "{case}: the jump control is still painted at the end: {:?}",
                landed.texts
            );

            let viewport = app
                .transcript
                .viewport
                .unwrap_or_else(|| panic!("{case}: the transcript recorded no viewport"));
            let cook = landed.rect_of(COOK_RUNNING).unwrap_or_else(|| {
                panic!(
                    "{case}: the cook is not painted at the end after the jump: {:?}",
                    landed.texts
                )
            });
            assert!(
                viewport.contains_rect(cook),
                "{case}: the landed cook {cook:?} is outside the viewport {viewport:?}"
            );
            // The allocated rect is followed by egui's item spacing before the
            // P12 tail, so allow one `P8` of slack. A target that stopped at the
            // last message would leave the cook's whole `SIZE + P8` row below
            // the bottom instead.
            assert!(
                (cook.max.y - (viewport.bottom() - space::P12)).abs() <= space::P8 + 0.5,
                "{case}: the cook's bottom is {:.1}, not the viewport bottom {:.1} minus \
                 the {} pt tail, so the jump target stopped short of the true bottom",
                cook.max.y,
                viewport.bottom(),
                space::P12
            );
        }
    }
}
