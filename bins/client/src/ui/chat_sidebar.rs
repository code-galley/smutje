// SPDX-License-Identifier: AGPL-3.0-or-later
//! The focus mode's fact sheet — the header figure and the five sidebar
//! sections, from one set of pure builders so the two can never disagree. A row
//! either carries a live fact (and a status tone) or carries the word `not
//! reported` and **no** tone; there is no third state.
//!
//! Every builder here is `#[must_use]` and takes plain data, so every figure the
//! header or the sidebar can print is a table test rather than a frame read.
//! Nothing in this module fetches: a source that has not loaded is another
//! honest absence (D-52).

use egui::{RichText, Ui};
use smutje_protocol::{ExecutorState, McpServerState, McpServerSummary, ModelInfo, TokenUsage};

use crate::{
    reducer::LiveDiff,
    theme::{Colors, space},
    ui::{
        mcp::{self, NO_MCP_SERVERS},
        primitives::{self, StatusTone},
        text,
    },
};

/// The one phrase an unanswerable row or section uses (D-52). Never a zero, a
/// dash or an empty line: a word is a fact about knowledge, a blank is not.
pub(crate) const NOT_REPORTED: &str = "not reported";

/// The five sections every focus-mode sidebar paints, in `docs/ui-design.md`
/// §4.2's order (D-51). A missing section reads as "this app has no such
/// feature", so the list is fixed and always complete.
///
/// These are the design's own words, not pre-uppercased copy:
/// [`crate::ui::primitives::section_label`] uppercases at paint time, so the
/// heading and the test that pins the order read the same string.
pub(crate) const HEADINGS: [&str; 5] = [
    "Context",
    "Running on",
    "LSP and MCP",
    "Modified files",
    "In this session",
];

/// One line in a sidebar section.
///
/// `tone` is the whole rule: `Some` means the system reported a live state, so
/// the row paints a dot and a word; `None` means the row is words only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    /// The row's sentence.
    pub(crate) text: String,
    /// The live state behind the sentence, or `None` for words only.
    pub(crate) tone: Option<StatusTone>,
}

impl Row {
    /// A row that states a fact with no live state behind it.
    #[must_use]
    pub(crate) fn fact(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tone: None,
        }
    }

    /// A row backed by a reported state: it paints a dot and its word.
    #[must_use]
    pub(crate) fn live(text: impl Into<String>, tone: StatusTone) -> Self {
        Self {
            text: text.into(),
            tone: Some(tone),
        }
    }

    /// The absence every section falls back to (D-52).
    #[must_use]
    pub(crate) fn not_reported() -> Self {
        Self::fact(NOT_REPORTED)
    }
}

/// One sidebar section: a heading that always paints and the rows under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Section {
    /// The heading, before `section_label` uppercases it.
    pub(crate) heading: &'static str,
    /// The rows under it — never empty: an answerable section with nothing to
    /// say carries exactly one [`Row::not_reported`] (D-52).
    pub(crate) rows: Vec<Row>,
}

/// The context window of the model that **spent the tokens**.
///
/// `models` is the loaded model list (`None` until Settings or the composer's
/// picker has fetched it), `last_usage` the tokens of the most recent model call
/// (`SessionState::last_usage`), `selection` the session's model row and
/// `last_model` the qualified id of the model the last `Usage` event named.
///
/// Tokens > 0 means `last_model` is set and is the model those tokens were
/// spent on, so its window is the only honest denominator. Resolving the
/// session selection first would print `tokens(model A) / window(model B)` as a
/// fact after a mid-session model change — the exact fabrication D-45 bans.
/// There is no fallback across the two: once usage exists, a `last_model` that
/// does not resolve yields `None` (→ `context not reported`), because borrowing
/// another model's window would be the lie. Before any usage has arrived, the
/// selection is the only model that can be meant.
#[must_use]
pub(crate) fn model_window(
    models: Option<&[ModelInfo]>,
    last_usage: &TokenUsage,
    selection: Option<&str>,
    last_model: Option<&str>,
) -> Option<u64> {
    let wanted = if last_usage.total_tokens() > 0 {
        last_model
    } else {
        selection
    };
    let wanted = wanted?;
    models?
        .iter()
        .find(|model| model.qualified_id() == wanted)
        .map(|model| model.context_window)
}

/// The percentage of `window` the **last call** occupied, rounded to the
/// nearest whole.
///
/// `tokens` is `SessionState::last_usage.total_tokens()`, never the session
/// total: the window is one model's, and the context in use is what the most
/// recent call sent. The caller names the accumulator it passes — that choice is
/// the defect 05-07 fixed, so it is made at the call site, not here.
///
/// `None` when nothing has been spent or the window is zero: a percentage of no
/// usage is not 0 %, it is unanswerable, and `0%` is exactly the invented figure
/// this phase bans.
///
/// Deliberately not clamped: a call that overran its window reads as `104 %`,
/// which is a fact. The `u32` conversion only refuses a value no real call can
/// produce, rather than wrapping it into a small, plausible-looking number.
#[must_use]
pub(crate) fn context_percent(tokens: u64, window: u64) -> Option<u32> {
    if tokens == 0 || window == 0 {
        return None;
    }
    let percent = (u128::from(tokens) * 100 + u128::from(window) / 2) / u128::from(window);
    u32::try_from(percent).ok()
}

/// The header's one figure: `42% · $0.210`, or `context not reported`.
///
/// The two halves come from different accumulators, on purpose: `tokens` is the
/// last call's (`SessionState::last_usage.total_tokens()`) so the percentage is
/// occupancy, while `spent_cost` is the session's cumulative cost
/// (`SessionState::usage.cost_usd`) so the money is what the session cost.
///
/// Both halves must resolve: a percentage needs the model's
/// [`context_window`](ModelInfo::context_window) **and** a `Usage` event. When
/// either is missing the whole figure is the absence, because a percentage
/// printed against an unknown window would be a guess dressed as a measurement.
///
/// The money half is [`text::format_cost`] rather than a second money formatter,
/// so the header and the rest of the app can never disagree about a cost; a
/// usage event that carried no cost says `cost not reported` instead of letting
/// `format_cost(None)`'s `$—` stand in for a real figure.
#[must_use]
pub(crate) fn context_label(tokens: u64, spent_cost: Option<f64>, window: Option<u64>) -> String {
    let Some(percent) = window.and_then(|window| context_percent(tokens, window)) else {
        return format!("context {NOT_REPORTED}");
    };
    format!("{percent}% · {}", cost_phrase(spent_cost))
}

/// The Context section's rows: used tokens, the percentage, and what it cost.
///
/// The header's rule decides here too — `vec![Row::not_reported()]` whenever the
/// figure cannot be computed — and the three facts are stated in the same units
/// the header uses.
///
/// The first two rows are the **last call's** occupancy (`tokens`), so they agree
/// with the percentage beside them; only `spent` is the cumulative cost, because
/// that is a session fact. A `tokens` row that summed the session would overstate
/// a multi-call turn and mix two models after a switch.
///
/// **No auto-compact threshold row.** The design shows one, but nothing reports
/// a session's threshold and the model's window is not it: a hard-coded number
/// would be invented, so the row is absent until a backend reports it.
#[must_use]
pub(crate) fn context_rows(tokens: u64, spent_cost: Option<f64>, window: Option<u64>) -> Vec<Row> {
    let Some(window) = window else {
        return vec![Row::not_reported()];
    };
    let Some(percent) = context_percent(tokens, window) else {
        return vec![Row::not_reported()];
    };
    vec![
        Row::fact(format!(
            "{} of {} tokens",
            text::format_tokens(tokens),
            text::format_tokens(window)
        )),
        Row::fact(format!("{percent}% of window")),
        Row::fact(match spent_cost {
            Some(cost) => format!("spent {}", text::format_cost(Some(cost))),
            None => "cost not reported".to_owned(),
        }),
    ]
}

/// The Running-on section's rows: the device and its reported state.
///
/// `device` is already a display label (the device's name, or its short id when
/// the device list has not loaded), and `state` is the
/// [`ExecutorStatus.state`](smutje_protocol::ExecutorStatus) the server
/// reported. Neither is inferred: a session being open is not evidence that an
/// executor is online, so an unreported state paints no dot at all.
///
/// `Offline` is [`StatusTone::Idle`], **not** [`StatusTone::Bad`]. §2.1 draws
/// offline at `text.faint` and reserves `danger` for a failure; an executor that
/// is simply not attached has not failed, and a red dot beside the word
/// "offline" would say that it had.
#[must_use]
pub(crate) fn running_rows(device: Option<&str>, state: Option<ExecutorState>) -> Vec<Row> {
    if device.is_none() && state.is_none() {
        return vec![Row::not_reported()];
    }
    let mut rows = vec![Row::fact(device.unwrap_or(NOT_REPORTED))];
    if let Some(state) = state {
        let (word, tone) = match state {
            ExecutorState::Online => ("online", StatusTone::Good),
            ExecutorState::Busy => ("busy", StatusTone::Waiting),
            ExecutorState::Offline => ("offline", StatusTone::Idle),
        };
        rows.push(Row::live(word, tone));
    }
    rows
}

/// The Modified-files section's rows: one per live diff, path and counts.
///
/// An empty list is **not** evidence that nothing changed: `live_diffs` is
/// in-memory and per-turn, so a session whose changes were not streamed here
/// looks identical to one that changed nothing. Hence `not reported` rather than
/// "no changes".
///
/// The caller passes a slice in `BTreeMap` order, which is path order, so the
/// rows are already sorted without a second sort here.
#[must_use]
pub(crate) fn modified_rows(diffs: &[&LiveDiff]) -> Vec<Row> {
    if diffs.is_empty() {
        return vec![Row::not_reported()];
    }
    diffs
        .iter()
        .map(|diff| {
            Row::fact(format!(
                "{} +{} −{}",
                diff.path, diff.additions, diff.deletions
            ))
        })
        .collect()
}

/// The `LSP and MCP` section's rows: the reported MCP half, then the blind LSP
/// half.
///
/// MCP is **reported**: [`crate::api::Api::mcp_servers`] answers, and the same
/// list feeds the session screen's `MCP` tab. `None` means nothing has answered
/// yet, so the section keeps D-52's one plain line — and keeps the eight-pass
/// focus matrix's sparse signature unchanged, because a fixture that loads no
/// MCP looks exactly like the pre-MCP app did.
///
/// A loaded list paints one row per configured server: the design's
/// `name (mcp)` shape, the state word that keeps the dot from being colour
/// alone, and the tool count only when connected. A disabled server is listed
/// with the idle tone: the user configured it and the state is the reason it
/// did nothing. An **empty** list is a different fact and says
/// [`NO_MCP_SERVERS`].
///
/// LSP has no endpoint, so its half is always exactly one [`Row::not_reported`]
/// with **no tone** — even when the MCP rows beside it carry live dots.
#[must_use]
pub(crate) fn lsp_mcp_rows(servers: Option<&[McpServerSummary]>) -> Vec<Row> {
    let Some(servers) = servers else {
        return vec![Row::not_reported()];
    };

    let mut rows: Vec<Row> = servers
        .iter()
        .map(|server| {
            let text = match server.state {
                McpServerState::Connected => format!(
                    "{} (mcp) · connected · {}",
                    server.name,
                    mcp::tool_count_label(server.tools)
                ),
                McpServerState::Failed => format!("{} (mcp) · failed", server.name),
                McpServerState::Disabled => format!("{} (mcp) · disabled", server.name),
            };
            Row::live(text, mcp::tone(server.state))
        })
        .collect();

    if rows.is_empty() {
        rows.push(Row::fact(NO_MCP_SERVERS));
    }
    // The LSP half: never a dot, because no endpoint reports a state to claim.
    rows.push(Row::not_reported());
    rows
}

/// The money half of the header figure and of the Context section.
///
/// Takes the **cumulative** cost (`SessionState::usage.cost_usd`), never the
/// last call's: one phrase, so the two surfaces can never print a cost
/// differently.
#[must_use]
fn cost_phrase(spent_cost: Option<f64>) -> String {
    match spent_cost {
        Some(cost) => text::format_cost(Some(cost)),
        None => "cost not reported".to_owned(),
    }
}

/// The focus mode's right-hand fact sheet (`docs/ui-design.md` §4.2, D-51).
///
/// Five sections always paint, in [`HEADINGS`] order, because a missing section
/// reads as "this app has no such feature" (D-52). The component owns no state
/// and fetches nothing: the screen hands it the rows.
#[derive(Debug, Clone)]
pub(crate) struct ChatSidebar {
    sections: Vec<Section>,
}

impl ChatSidebar {
    /// Assembles the five sections from the four that can be answered.
    #[must_use]
    pub(crate) fn new(
        context: Vec<Row>,
        running: Vec<Row>,
        lsp_mcp: Vec<Row>,
        modified: Vec<Row>,
    ) -> Self {
        Self {
            sections: vec![
                Self::section(HEADINGS[0], context),
                Self::section(HEADINGS[1], running),
                // MCP is reported by the server; LSP is not. The builder keeps
                // the LSP half words-only even when the MCP rows carry dots.
                Self::section(HEADINGS[2], lsp_mcp),
                Self::section(HEADINGS[3], modified),
                // No presence channel exists (CHAT-06): the current device is
                // not the room, so naming it would be a fabricated participant.
                Self::section(HEADINGS[4], vec![Row::not_reported()]),
            ],
        }
    }

    /// One section, with D-52's one-line floor applied at the seam.
    ///
    /// The builders always return at least one row, so this guard is for the
    /// caller that passes `vec![]`: a heading with nothing under it would read
    /// as an empty feature, which is the failure the section exists to avoid.
    fn section(heading: &'static str, rows: Vec<Row>) -> Section {
        Section {
            heading,
            rows: if rows.is_empty() {
                vec![Row::not_reported()]
            } else {
                rows
            },
        }
    }

    /// The sections, for the tests that pin the order and the tones.
    ///
    /// Test-only on purpose: the production surface is [`ChatSidebar::show`],
    /// and an accessor nothing outside a test reads would be dead code in the
    /// binary, which `-D warnings` refuses.
    #[cfg(test)]
    pub(crate) fn sections(&self) -> &[Section] {
        &self.sections
    }

    /// Paints every section, heading first, rows under it.
    pub(crate) fn show(self, ui: &mut Ui, colors: &Colors) {
        for (index, section) in self.sections.iter().enumerate() {
            primitives::section_label(ui, section.heading, colors);
            for row in &section.rows {
                match row.tone {
                    // A toned row is a live claim, so §1's rule applies: the
                    // dot never travels without its word.
                    Some(tone) => {
                        primitives::StatusDot::new(tone, row.text.as_str()).show(ui, colors);
                    }
                    // The words-only path is the whole reason a blind section
                    // paints no dot: this arm has no painter call.
                    None => {
                        ui.label(
                            RichText::new(row.text.as_str())
                                .small()
                                .color(colors.text_muted),
                        );
                    }
                }
            }
            if index + 1 < self.sections.len() {
                ui.add_space(space::P12);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use smutje_protocol::EventPayload;

    use super::*;
    use crate::{reducer::SessionState, theme::ThemeChoice, ui::test_harness::Harness};

    /// A usage event of 84k tokens, the size the header's worked example uses.
    fn usage(cost_usd: Option<f64>) -> TokenUsage {
        TokenUsage {
            input_tokens: 70_000,
            output_tokens: 14_000,
            cost_usd,
        }
    }

    fn model(provider: &str, id: &str, context_window: u64) -> ModelInfo {
        ModelInfo {
            provider: provider.to_owned(),
            id: id.to_owned(),
            name: id.to_owned(),
            context_window,
            max_output_tokens: 8_192,
            supports_tools: true,
            supports_reasoning: false,
            cost: None,
        }
    }

    fn diff(path: &str, additions: u32, deletions: u32) -> LiveDiff {
        LiveDiff {
            path: path.to_owned(),
            patch: String::new(),
            additions,
            deletions,
        }
    }

    /// D-45: the figure is both halves or the absence. Never `0%`.
    ///
    /// What this catches: a label that prints `0%` for a session whose usage has
    /// not arrived, a percentage with no window behind it, and a missing cost
    /// rendered as `$—`, which reads as a figure rather than an absence.
    #[test]
    fn context_label_says_not_reported_without_both_halves() {
        let cases = [
            (
                "no usage yet",
                0,
                None,
                Some(200_000),
                "context not reported",
            ),
            (
                "no window resolved",
                84_000,
                Some(0.21),
                None,
                "context not reported",
            ),
            (
                "both halves",
                84_000,
                Some(0.21),
                Some(200_000),
                "42% · $0.210",
            ),
            (
                "usage without a cost",
                84_000,
                None,
                Some(200_000),
                "42% · cost not reported",
            ),
        ];
        for (case, tokens, cost, window, expected) in cases {
            assert_eq!(context_label(tokens, cost, window), expected, "{case}");
        }

        // The absence must carry no percentage at all: `0%` is the invented
        // figure this phase bans, and "0% of window" would look measured.
        let absent = context_label(0, None, Some(200_000));
        assert!(
            !absent.contains('%'),
            "an unanswerable figure must print no percentage: {absent:?}"
        );
    }

    /// The percentage is a measurement, rounded — and absent when it would be a
    /// guess.
    #[test]
    fn context_percent_rounds_to_the_nearest_whole() {
        assert_eq!(context_percent(84_000, 200_000), Some(42));
        assert_eq!(
            context_percent(199_600, 200_000),
            Some(100),
            "99.8 % rounds to 100, it does not truncate to 99"
        );
        assert_eq!(
            context_percent(0, 200_000),
            None,
            "zero tokens is unanswerable, not 0 %"
        );
        assert_eq!(
            context_percent(84_000, 0),
            None,
            "a zero window has no percentage"
        );
    }

    /// 05-07: the numerator is the last call, not the session's sum.
    ///
    /// What this catches: dividing `SessionState::usage` — every `Usage` event
    /// added up — by one window. A multi-call turn then prints spend as
    /// occupancy, and the number grows every call on unchanged context. Here the
    /// session total (140 000) is above the 100 000 window, so a cumulative
    /// divide would read 140 %; the last call sent 70 000 and must read 70 %.
    #[test]
    fn context_percent_uses_the_last_call_not_the_session_total() {
        let mut session = SessionState::default();
        for (input_tokens, output_tokens) in [(60_000_u64, 10_000_u64), (50_000, 20_000)] {
            session.apply(EventPayload::Usage {
                model: "anthropic/claude-sonnet-4".into(),
                usage: TokenUsage {
                    input_tokens,
                    output_tokens,
                    cost_usd: Some(0.10),
                },
            });
        }

        let window = 100_000;
        assert!(
            session.usage.total_tokens() > window,
            "the premise: the session total ({}) is above the window, so a \
             cumulative divide would print more than 100 %",
            session.usage.total_tokens()
        );
        assert_eq!(
            context_percent(session.last_usage.total_tokens(), window),
            Some(70),
            "the last call sent 70 000 of the 100 000 window; the session total \
             is {} and is not context occupancy",
            session.usage.total_tokens()
        );
    }

    /// The three Context facts, in the header's units and with its cost rule.
    #[test]
    fn context_rows_report_used_max_percent_and_cost() {
        let rows = context_rows(84_000, Some(0.21), Some(200_000));
        assert_eq!(
            rows,
            vec![
                Row::fact("84.0k of 200.0k tokens"),
                Row::fact("42% of window"),
                Row::fact("spent $0.210"),
            ]
        );

        let no_cost = context_rows(84_000, None, Some(200_000));
        assert_eq!(no_cost[2], Row::fact("cost not reported"));
    }

    /// 05-07: the `X of Y tokens` row is the last call, agree with its
    /// percentage, and only `spent` is cumulative.
    ///
    /// What this catches: a rows builder that reports the session total
    /// (`89.0k of 100.0k tokens` / `89% of window`) beside a header that reports
    /// the last call — the two surfaces of one figure disagreeing — and a money
    /// row that silently switched to the last call's cost.
    #[test]
    fn context_rows_keep_the_live_context_and_the_cumulative_cost_apart() {
        let rows = context_rows(5_000, Some(0.71), Some(100_000));
        assert_eq!(
            rows,
            vec![
                Row::fact("5.0k of 100.0k tokens"),
                Row::fact("5% of window"),
                Row::fact("spent $0.710"),
            ],
            "the tokens rows are the last call; spent is the session"
        );
    }

    /// D-45: the window belongs to the model that spent the tokens.
    ///
    /// The second case is the one that matters: selection B with `last_model` A
    /// and usage > 0 must answer A's window. A `model_window` that resolved the
    /// selection first would print `usage(A) / window(B)` after a mid-session
    /// model change — a measured number divided by the wrong denominator.
    #[test]
    fn model_window_follows_the_model_that_spent_the_tokens() {
        let models = [
            model("anthropic", "claude-sonnet-4", 200_000),
            model("openai", "gpt-5", 400_000),
        ];
        let listed = Some(models.as_slice());
        let zero = TokenUsage::default();

        assert_eq!(
            model_window(listed, &zero, Some("anthropic/claude-sonnet-4"), None),
            Some(200_000),
            "before any usage the selection is the only model that can be meant"
        );
        assert_eq!(
            model_window(
                listed,
                &usage(Some(0.21)),
                Some("openai/gpt-5"),
                Some("anthropic/claude-sonnet-4")
            ),
            Some(200_000),
            "after usage the window is the spending model's, not the selection's"
        );
        assert_eq!(
            model_window(
                listed,
                &usage(Some(0.21)),
                Some("openai/gpt-5"),
                Some("unknown/model")
            ),
            None,
            "an unresolvable last_model borrows no other model's window"
        );
        assert_eq!(
            model_window(listed, &usage(Some(0.21)), Some("openai/gpt-5"), None),
            None,
            "usage with no last_model cannot be attributed to any window"
        );
        assert_eq!(
            model_window(None, &usage(Some(0.21)), None, Some("openai/gpt-5")),
            None,
            "an unloaded model list is an absence, not a default"
        );
        assert_eq!(
            model_window(listed, &zero, Some("openai/gpt-5"), None),
            Some(400_000),
            "the selection resolves before any usage has arrived"
        );
    }

    /// D-52: every answerable section with nothing to say keeps exactly one
    /// plain line, and it carries no tone.
    ///
    /// Exactly one, not zero and not two: the heading stays and a single
    /// `not reported` stands under it, because omitting the section reads as
    /// "this app has no such feature".
    #[test]
    fn a_section_with_nothing_to_report_keeps_one_plain_line() {
        for (case, rows) in [
            (
                "context with no usage and no window",
                context_rows(0, None, None),
            ),
            (
                "running with no device and no state",
                running_rows(None, None),
            ),
            ("modified with no live diffs", modified_rows(&[])),
        ] {
            assert_eq!(
                rows,
                vec![Row::not_reported()],
                "{case}: exactly one plain line"
            );
            assert_eq!(rows[0].tone, None, "{case}: a plain line carries no tone");
        }
    }

    /// §2.1: offline is `text.faint`, not `danger`.
    ///
    /// What this catches: a red dot beside the word "offline" (an executor that
    /// is not attached has not failed), a synthesised state when only one half
    /// is known, and a dot on a row whose state nobody reported.
    #[test]
    fn running_rows_name_the_device_and_the_state() {
        let online = running_rows(Some("desktop-jonas"), Some(ExecutorState::Online));
        assert_eq!(online.len(), 2);
        assert_eq!(online[0], Row::fact("desktop-jonas"));
        assert_eq!(online[1].text, "online");
        assert_eq!(online[1].tone, Some(StatusTone::Good));

        let offline = running_rows(Some("laptop"), Some(ExecutorState::Offline));
        assert_eq!(offline[1].text, "offline");
        assert_eq!(
            offline[1].tone,
            Some(StatusTone::Idle),
            "offline is faint, never a failure (§2.1)"
        );

        let busy = running_rows(Some("laptop"), Some(ExecutorState::Busy));
        assert_eq!(busy[1], Row::live("busy", StatusTone::Waiting));

        // A device with no reported state: the name is a fact, the state is not
        // — so one plain row and no dot.
        let unnamed_state = running_rows(Some("desktop-jonas"), None);
        assert_eq!(unnamed_state, vec![Row::fact("desktop-jonas")]);

        // A state with no device: the state is real, the name is not.
        let nameless_state = running_rows(None, Some(ExecutorState::Online));
        assert_eq!(nameless_state[0], Row::not_reported());
        assert_eq!(nameless_state[1], Row::live("online", StatusTone::Good));

        assert_eq!(running_rows(None, None), vec![Row::not_reported()]);
    }

    /// An empty diff map is not evidence that nothing changed.
    ///
    /// What this catches: "no changes" inferred from a per-turn map that may
    /// simply not have been streamed here, and a silently dropped diff.
    #[test]
    fn modified_rows_count_the_live_diffs() {
        assert_eq!(modified_rows(&[]), vec![Row::not_reported()]);

        let push = diff("crates/sync/src/push.rs", 4, 1);
        assert_eq!(
            modified_rows(&[&push]),
            vec![Row::fact("crates/sync/src/push.rs +4 −1")]
        );

        let agent = diff("crates/agent/src/run.rs", 9, 0);
        assert_eq!(
            modified_rows(&[&agent, &push]),
            vec![
                Row::fact("crates/agent/src/run.rs +9 −0"),
                Row::fact("crates/sync/src/push.rs +4 −1"),
            ],
            "the caller's path order is preserved, not re-sorted"
        );
    }

    /// A sidebar whose four answerable sections were all given: three real,
    /// and MCP loaded so the section is no longer wholly blind.
    fn mixed_sidebar() -> ChatSidebar {
        let live = diff("crates/sync/src/push.rs", 4, 1);
        let servers = crate::ui::mcp::sample_servers();
        ChatSidebar::new(
            context_rows(84_000, Some(0.21), Some(200_000)),
            running_rows(Some("desktop-jonas"), Some(ExecutorState::Online)),
            lsp_mcp_rows(Some(&servers)),
            modified_rows(&[&live]),
        )
    }

    /// D-51: the five sections ship, in the design's order, always.
    ///
    /// What this catches: a section dropped as "we have nothing to put there"
    /// (which reads as "this app has no such feature"), a reordering, and a
    /// sixth section invented beside them. It also pins D-52's floor at the
    /// component seam: an empty row list keeps its heading and exactly one
    /// plain line rather than a bare heading.
    #[test]
    fn the_five_sections_ship_in_this_order() {
        let sidebar = ChatSidebar::new(vec![], vec![], vec![], vec![]);
        let headings: Vec<&str> = sidebar
            .sections()
            .iter()
            .map(|section| section.heading)
            .collect();
        assert_eq!(headings, HEADINGS.to_vec(), "D-51's order, all five");
        assert_eq!(sidebar.sections().len(), 5);

        for section in sidebar.sections() {
            assert_eq!(
                section.rows,
                vec![Row::not_reported()],
                "{} must keep one plain line",
                section.heading
            );
        }
    }

    /// D-51, amended: presence is still blind, and the LSP half stays words
    /// even when MCP is reported beside it.
    ///
    /// A dot is a live claim. Presence has no channel to claim one from, and
    /// LSP has no endpoint; MCP does, so section 2 may now carry tones — the
    /// last row is the LSP half and must not. The control cases (Running on and
    /// the MCP rows) keep the no-tone assertions from being vacuous.
    #[test]
    fn the_presence_section_and_the_lsp_half_carry_no_status_tone() {
        let blind = ChatSidebar::new(vec![], vec![], vec![], vec![]);
        let real = mixed_sidebar();

        for sidebar in [&blind, &real] {
            let presence = &sidebar.sections()[4];
            assert_eq!(presence.heading, HEADINGS[4]);
            assert_eq!(
                presence.rows,
                vec![Row::not_reported()],
                "presence must be words only"
            );
            assert_eq!(presence.rows[0].tone, None);

            let lsp_mcp = &sidebar.sections()[2];
            assert_eq!(lsp_mcp.heading, HEADINGS[2]);
            assert_eq!(
                lsp_mcp.rows.last(),
                Some(&Row::not_reported()),
                "the LSP half is always the section's last row"
            );
            assert_eq!(
                lsp_mcp.rows.last().and_then(|row| row.tone),
                None,
                "the LSP half must carry no tone, so no dot can reach it"
            );
        }

        // The section is no longer wholly blind: its MCP rows carry tones.
        let mcp_rows = &real.sections()[2].rows;
        assert!(
            mcp_rows[..mcp_rows.len() - 1]
                .iter()
                .any(|row| row.tone.is_some()),
            "the loaded MCP rows must carry tones, or the LSP no-tone assertion \
             proves nothing about the half that is reported"
        );
        assert!(
            real.sections()[1].rows.iter().any(|row| row.tone.is_some()),
            "the control case must carry a tone in Running on"
        );
    }

    /// MCP is reported; LSP is not. One builder, both halves.
    ///
    /// What this catches: hiding a loaded server (including the disabled one),
    /// dropping the tool count from a connected row, letting the failed row
    /// masquerade as another state, and — the honesty rule — painting
    /// `not reported` instead of the LSP absence's plain line, or conflating a
    /// list nobody reported with one the server said is empty.
    #[test]
    fn lsp_mcp_rows_report_mcp_and_leave_lsp_unreported() {
        let servers = crate::ui::mcp::sample_servers();
        let rows = lsp_mcp_rows(Some(&servers));

        assert_eq!(rows.len(), 4, "three servers plus the LSP line");
        assert_eq!(
            rows[0],
            Row::live("github (mcp) · connected · 7 tools", StatusTone::Good)
        );
        assert_eq!(rows[1], Row::live("search (mcp) · failed", StatusTone::Bad));
        assert_eq!(
            rows[2],
            Row::live("postgres (mcp) · disabled", StatusTone::Idle)
        );
        assert_eq!(rows[3], Row::not_reported());
        assert_eq!(rows[3].tone, None, "LSP has no endpoint, so no dot");

        // Not loaded: the section is D-52's single plain line, which is also
        // why the eight-pass focus matrix's sparse fixture is unchanged.
        assert_eq!(lsp_mcp_rows(None), vec![Row::not_reported()]);

        // Loaded and empty: a different fact, with its own sentence.
        assert_eq!(
            lsp_mcp_rows(Some(&[])),
            vec![Row::fact(NO_MCP_SERVERS), Row::not_reported()]
        );
    }

    /// A loaded MCP list paints its rows **and** the LSP absence in one frame.
    ///
    /// The shape count is the honesty rule measured: a dot is a circle, so
    /// three MCP rows with tones paint exactly three circles. Painting one on
    /// the LSP half would make it four and fail here — which is the must-fail
    /// for this rule.
    #[test]
    fn the_sidebar_paints_mcp_rows_and_still_says_lsp_is_not_reported() {
        let servers = crate::ui::mcp::sample_servers();
        let capture = Harness::render_with(egui::vec2(320.0, 420.0), ThemeChoice::Dark, |ui| {
            let colors = crate::theme::colors(ui.ctx());
            ChatSidebar::new(vec![], vec![], lsp_mcp_rows(Some(&servers)), vec![])
                .show(ui, &colors);
        });

        capture.assert_drew(
            "ChatSidebar with MCP loaded",
            6,
            &[
                "github (mcp) · connected · 7 tools",
                "search (mcp) · failed",
                "postgres (mcp) · disabled",
                "not reported",
            ],
        );
        assert_eq!(
            capture.shapes - capture.text_shapes,
            3,
            "exactly the three MCP rows carry a dot; a fourth circle would be a \
             dot on the LSP half"
        );
    }

    /// §1/D-51 measured on a frame: a tone-free sidebar paints words and nothing
    /// else, and one toned row adds exactly one shape.
    ///
    /// Both baselines are measured in the test rather than hard-coded, so the
    /// harness's own contribution cannot make this pass or fail for the wrong
    /// reason. The two ways a dot could sneak into a blind section are both
    /// checked: a painted circle (the shape delta) and a `●` glyph (a text
    /// search, which the shape count alone would miss).
    #[test]
    fn a_tone_less_sidebar_paints_no_dot() {
        let size = egui::vec2(320.0, 260.0);
        let blind = Harness::render_with(size, ThemeChoice::Dark, |ui| {
            let colors = crate::theme::colors(ui.ctx());
            ChatSidebar::new(vec![], vec![], vec![], vec![]).show(ui, &colors);
        });
        let toned = Harness::render_with(size, ThemeChoice::Dark, |ui| {
            let colors = crate::theme::colors(ui.ctx());
            ChatSidebar::new(
                context_rows(0, None, None),
                running_rows(Some("desktop-jonas"), Some(ExecutorState::Online)),
                vec![],
                modified_rows(&[]),
            )
            .show(ui, &colors);
        });

        assert_eq!(
            blind.shapes, blind.text_shapes,
            "a sidebar with no toned row must paint text and nothing else: \
             {} shapes against {} texts",
            blind.shapes, blind.text_shapes
        );
        assert_eq!(
            toned.shapes.saturating_sub(toned.text_shapes),
            blind.shapes - blind.text_shapes + 1,
            "exactly one circle must appear for the one toned row: toned {} shapes / \
             {} texts against blind {} / {}",
            toned.shapes,
            toned.text_shapes,
            blind.shapes,
            blind.text_shapes
        );

        for heading in HEADINGS {
            let upper = heading.to_uppercase();
            assert!(
                blind.texts.contains(&upper),
                "{upper} must paint even though the section has nothing to report: {:?}",
                blind.texts
            );
        }
        assert!(
            !blind.texts.iter().any(|text| text.contains('●')),
            "a dot glyph in a blind section is still a dot: {:?}",
            blind.texts
        );
    }
}
