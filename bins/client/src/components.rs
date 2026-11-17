// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shared screen helpers — retired by plan 10 of Phase 2.
//!
//! Every helper this module ever exported now lives in `ui/`: the widget half
//! in [`crate::ui::primitives`], the pure formatters in [`crate::ui::text`],
//! and the diff parser in [`crate::ui::diff`]. Nothing here has a second copy.
//!
//! D-34: the module is deleted in this phase, not frozen. Task 2 of this plan
//! removes the file and its `mod` declaration and adds a source scan rooted at
//! `src/` that fails on any new reference to its path, so the retirement is
//! enforced rather than trusted.
