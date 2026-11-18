// SPDX-License-Identifier: AGPL-3.0-or-later
//! Route selection and the width-derived layout class.
//!
//! This module owns the two facts the whole shell branches on, and nothing
//! else: which destination the client is drawing (D-24, D-26), and which
//! panels the current width allows (D-28).
//!
//! - **D-24:** a full-screen destination replaces the whole screen while the
//!   session behind it keeps consuming its event stream. The router therefore
//!   owns no session state — it holds a destination and no more.
//! - **D-26:** all five routes are `Screen` values, and Settings is a screen
//!   rather than a dialog.
//! - **D-28:** [`LayoutClass::from_width`] is a pure, per-frame derivation with
//!   exactly two breakpoints. No cache, no resize event, no persistence.

/// Every destination the client can draw (`docs/ui-design.md` §4, D-26).
///
/// `Hash` is required because the variant is used as an egui id salt at the
/// route root (`AsIdSalt` is implemented for `Hash + Debug`), so navigating
/// between routes never reuses another route's widget state.
///
/// The default is `Projects`, in the first position, so a fresh router lands
/// on the project list rather than a session that does not exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Screen {
    /// Project and session list (`docs/ui-design.md` §4.1) — the default.
    #[default]
    Projects,
    /// The session view (`docs/ui-design.md` §4.1).
    Session,
    /// Settings (`docs/ui-design.md` §4.5).
    Settings,
    /// Agent chat focus mode (`docs/ui-design.md` §4.2).
    AgentChat,
    /// First run and sign in (`docs/ui-design.md` §4.6).
    FirstRun,
}

/// Which panels the window width allows (`docs/ui-design.md` §4, D-28).
///
/// The class decides **which panels are mounted, not how tight they are**
/// (D-30); type scale, gutters and row heights stay the Phase 1 values at every
/// class.
///
/// `Hash` is required because the class is part of every resizable panel's id
/// salt: `egui::AsIdSalt` is implemented for `Hash + Debug` types, so without
/// it the class cannot be in the salt and Desktop and Compact would share one
/// remembered size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutClass {
    /// Wide enough for every panel.
    Desktop,
    /// Narrow enough that the context panel collapses, but not to a phone.
    Compact,
    /// Phone width: the sidebar is not mounted and the bottom panel becomes a
    /// sheet.
    Phone,
}

/// The phone breakpoint in points. The single source of this literal (§4.7).
const PHONE_WIDTH: f32 = 600.0;

/// The compact breakpoint in points. The single source of this literal (§4.1).
const COMPACT_WIDTH: f32 = 900.0;

impl LayoutClass {
    /// Derives the class from the window width (D-28).
    ///
    /// `< 600` is [`LayoutClass::Phone`], `< 900` is [`LayoutClass::Compact`],
    /// anything else is [`LayoutClass::Desktop`]. Pure and per frame: no cache,
    /// no resize-event plumbing, no persistence, so the frame test can assert
    /// the boundaries directly.
    #[must_use]
    pub const fn from_width(width: f32) -> Self {
        if width < PHONE_WIDTH {
            Self::Phone
        } else if width < COMPACT_WIDTH {
            Self::Compact
        } else {
            Self::Desktop
        }
    }

    /// Whether this is the phone class.
    #[must_use]
    pub const fn is_phone(self) -> bool {
        matches!(self, Self::Phone)
    }

    /// Whether this class is compact or narrower, i.e. the context panel
    /// collapses (D-29).
    #[must_use]
    pub const fn is_compact_or_narrower(self) -> bool {
        matches!(self, Self::Compact | Self::Phone)
    }
}

/// Route selection, and the state that must outlive a route change.
///
/// The field is private so a route change goes through [`Router::go`]: the
/// invariant that matters is that nothing else moves when the destination
/// does (D-24).
#[derive(Debug, Clone, Copy, Default)]
pub struct Router {
    /// The destination currently drawn.
    screen: Screen,
}

impl Router {
    /// A router on the default destination.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            screen: Screen::Projects,
        }
    }

    /// The destination currently drawn.
    #[must_use]
    pub const fn screen(&self) -> Screen {
        self.screen
    }

    /// Switches destination.
    ///
    /// This touches nothing else: session state is not owned by a route, so
    /// the event stream, the composer draft and the panel sizes survive the
    /// swap (D-24).
    pub fn go(&mut self, screen: Screen) {
        self.screen = screen;
    }

    /// Which destination a breadcrumb click opens (D-25).
    ///
    /// The last crumb is the current page and opens nothing. The crumb before a
    /// full-screen destination is the session it was opened from. Everything else
    /// is the project level.
    #[must_use]
    pub fn crumb_target(
        &self,
        index: usize,
        crumb_count: usize,
        has_session: bool,
    ) -> Option<Screen> {
        if crumb_count == 0 || index >= crumb_count || index + 1 == crumb_count {
            return None;
        }
        if self.screen != Screen::Session && has_session && index + 2 == crumb_count {
            return Some(Screen::Session);
        }
        Some(Screen::Projects)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    use super::{LayoutClass, Router, Screen};

    /// A class-salted panel id differs per class and is identical for the same
    /// class, so a Desktop drag cannot resize the Compact panel and the id does
    /// not wander between frames or runs.
    ///
    /// `Id::unique` hashes its source with the fixed seeds `(1, 2, 3, 4)`
    /// (`egui-0.37.0/src/id.rs:88-100`), so every assertion here is a stable
    /// property of the value rather than an accident of hash order. The
    /// stability line is what catches a counter smuggled into the
    /// construction. `Id::new` is deprecated in 0.37 (`id.rs:101`) and
    /// `-D warnings` compiles this module, so `Id::unique` is the constructor.
    #[test]
    fn a_class_salted_id_is_different_per_class() {
        let desktop = egui::Id::unique(("smutje-right", LayoutClass::Desktop));
        let compact = egui::Id::unique(("smutje-right", LayoutClass::Compact));
        let phone = egui::Id::unique(("smutje-right", LayoutClass::Phone));

        assert_ne!(desktop, compact, "Desktop and Compact must not share an id");
        assert_ne!(compact, phone, "Compact and Phone must not share an id");
        assert_ne!(desktop, phone, "Desktop and Phone must not share an id");

        assert_eq!(
            egui::Id::unique(("smutje-right", LayoutClass::Compact)),
            compact,
            "the same class and salt must produce the same id"
        );
    }

    /// D-28: exactly two breakpoints, and each boundary width lands on one
    /// class. 600 is Compact and 900 is Desktop, so FOUND-10's 900×900 case is
    /// on the desktop side of the line.
    #[test]
    fn layout_class_splits_at_600_and_900() {
        for (width, expected) in [
            (0.0, LayoutClass::Phone),
            (599.0, LayoutClass::Phone),
            (600.0, LayoutClass::Compact),
            (899.0, LayoutClass::Compact),
            (900.0, LayoutClass::Desktop),
            (4000.0, LayoutClass::Desktop),
        ] {
            assert_eq!(
                LayoutClass::from_width(width),
                expected,
                "width {width} must resolve to {expected:?}"
            );
            assert_eq!(
                LayoutClass::from_width(width).is_phone(),
                expected == LayoutClass::Phone,
                "width {width}: is_phone must agree with the class"
            );
            assert_eq!(
                LayoutClass::from_width(width).is_compact_or_narrower(),
                expected != LayoutClass::Desktop,
                "width {width}: is_compact_or_narrower must agree with the class"
            );
        }
    }

    /// The router holds a destination and round-trips it without touching
    /// anything else (D-24), and starts on `Projects`.
    #[test]
    fn the_router_round_trips_a_destination() {
        assert_eq!(Router::new().screen(), Screen::Projects);

        let mut router = Router::default();
        assert_eq!(router.screen(), Screen::Projects);

        for screen in [Screen::Settings, Screen::Session, Screen::Settings] {
            router.go(screen);
            assert_eq!(router.screen(), screen, "after go({screen:?})");
        }
    }

    /// `Screen` is used as an egui id salt, which needs a stable `Debug`
    /// string and `Hash` equality. This guards the derive set if one is ever
    /// dropped.
    #[test]
    fn a_screen_is_stable_as_an_id_salt() {
        assert_eq!(format!("{:?}", Screen::AgentChat), "AgentChat");

        let mut first = DefaultHasher::new();
        Screen::Settings.hash(&mut first);
        let mut second = DefaultHasher::new();
        Screen::Settings.hash(&mut second);
        assert_eq!(first.finish(), second.finish());

        let mut other = DefaultHasher::new();
        Screen::Session.hash(&mut other);
        assert_ne!(
            first.finish(),
            other.finish(),
            "different destinations must hash differently"
        );
    }

    /// D-25: the breadcrumb is the only back path, and the crumb before a
    /// full-screen destination is the session it was opened from. The table is
    /// the four paths the shell produces.
    #[test]
    fn clicking_a_crumb_returns_to_that_destination() {
        /// One (index, expected destination).
        type Expectation = (usize, Option<Screen>);
        /// One path: the screen, its crumb count, whether a session is open,
        /// and the index-by-index expectation.
        type CrumbCase = (Screen, usize, bool, &'static [Expectation]);

        // The four paths the shell produces.
        let cases: &[CrumbCase] = &[
            // Settings with nothing selected: `smutje / Settings`.
            (
                Screen::Settings,
                2,
                false,
                &[(0, Some(Screen::Projects)), (1, None)],
            ),
            // Settings with a session open: `smutje / project / session / Settings`.
            (
                Screen::Settings,
                4,
                true,
                &[
                    (0, Some(Screen::Projects)),
                    (1, Some(Screen::Projects)),
                    (2, Some(Screen::Session)),
                    (3, None),
                ],
            ),
            // The session itself: `smutje / project / session`.
            (
                Screen::Session,
                3,
                true,
                &[
                    (0, Some(Screen::Projects)),
                    (1, Some(Screen::Projects)),
                    (2, None),
                ],
            ),
            // Projects with nothing selected: `smutje`.
            (Screen::Projects, 1, false, &[(0, None)]),
        ];

        for (screen, count, has_session, expectations) in cases {
            let mut router = Router::new();
            router.go(*screen);
            for (index, expected) in *expectations {
                assert_eq!(
                    router.crumb_target(*index, *count, *has_session),
                    *expected,
                    "{screen:?} with {count} crumbs, has_session={has_session}, index {index}"
                );
            }
            // The last crumb is the current page and opens nothing.
            assert_eq!(
                router.crumb_target(count - 1, *count, *has_session),
                None,
                "{screen:?}: the last crumb must never be a link"
            );
        }
    }
}
