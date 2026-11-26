// SPDX-License-Identifier: AGPL-3.0-or-later
//! The MCP server list: one builder, two surfaces.
//!
//! The session screen's `MCP` context tab paints these rows as cards, and focus
//! mode's `LSP and MCP` section paints the same `McpServerSummary` values as
//! compact status rows. The builder here owns the facts both must agree on —
//! transport word, state word, its [`StatusTone`], the tool count **only when
//! connected**, and the failure **verbatim** — so the two surfaces cannot grow
//! separate answers.
//!
//! Honesty rules:
//! - `None` (nothing has answered) is [`McpPanelBody::NotReported`] and paints
//!   `not reported`; an empty `Some` is [`McpPanelBody::Empty`] and paints
//!   [`NO_MCP_SERVERS`]. They are never collapsed into each other.
//! - A dot is a live claim: `connected` is [`StatusTone::Good`], `failed`
//!   [`StatusTone::Bad`] and `disabled` the faint idle tone (§2.1). LSP has no
//!   dot anywhere because nothing reports it.
//! - A disabled server is listed, not hidden: the user configured it.

use egui::{Label, RichText, Stroke, Ui};
use smutje_protocol::{McpServerState, McpServerSummary};

use crate::{
    theme::{self, Colors, space},
    ui::primitives::{self, StatusTone},
};

/// The sentence an **empty** list paints.
///
/// Distinct from [`crate::ui::chat_sidebar::NOT_REPORTED`] on purpose: "the
/// server says the project configures none" is a fact, while "nobody has told
/// us yet" is another.
pub(crate) const NO_MCP_SERVERS: &str = "No MCP servers are configured.";

/// The word for a server's tool count, singular or plural.
#[must_use]
pub(crate) fn tool_count_label(tools: u32) -> String {
    if tools == 1 {
        "1 tool".to_owned()
    } else {
        format!("{tools} tools")
    }
}

/// §2.1's tone for a reported MCP state.
#[must_use]
pub(crate) const fn tone(state: McpServerState) -> StatusTone {
    match state {
        McpServerState::Connected => StatusTone::Good,
        McpServerState::Failed => StatusTone::Bad,
        // Offline/disabled is `text.faint`, never `danger`: a server the
        // configuration turned off has not failed.
        McpServerState::Disabled => StatusTone::Idle,
    }
}

/// One server as the panel paints it, resolved before any frame runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct McpServerRow {
    /// Configured name.
    pub(crate) name: String,
    /// `stdio` or `http` ([`McpServerSummary::transport`]'s word).
    pub(crate) transport: &'static str,
    /// `connected`, `failed` or `disabled`.
    pub(crate) state: &'static str,
    /// The tone its dot carries.
    pub(crate) tone: StatusTone,
    /// The tool count, **only** for a connected server. A failed or disabled
    /// server reports `0` tools because it offered none, which is not a fact
    /// worth painting as a count.
    pub(crate) tools: Option<String>,
    /// The failure, verbatim, **only** for a failed server.
    pub(crate) error: Option<String>,
}

/// Resolves one summary into the panel's facts.
#[must_use]
pub(crate) fn server_row(server: &McpServerSummary) -> McpServerRow {
    McpServerRow {
        name: server.name.clone(),
        transport: server.transport.label(),
        state: server.state.label(),
        tone: tone(server.state),
        tools: matches!(server.state, McpServerState::Connected)
            .then(|| tool_count_label(server.tools)),
        error: match server.state {
            McpServerState::Failed => server.error.clone(),
            McpServerState::Connected | McpServerState::Disabled => None,
        },
    }
}

/// What the panel paints, decided before it paints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum McpPanelBody {
    /// Nothing has answered yet (or the request failed): the absence, in words.
    NotReported,
    /// The server answered that the project configures no MCP servers.
    Empty,
    /// Configured servers, in configuration order.
    Servers(Vec<McpServerRow>),
}

/// Turns the loaded list into the panel's three honest shapes.
#[must_use]
pub(crate) fn panel_body(servers: Option<&[McpServerSummary]>) -> McpPanelBody {
    match servers {
        None => McpPanelBody::NotReported,
        Some([]) => McpPanelBody::Empty,
        Some(servers) => McpPanelBody::Servers(servers.iter().map(server_row).collect()),
    }
}

/// Paints one server card: state dot and word, name, transport, tool count,
/// and — verbatim — the failure.
pub(crate) fn show_row(ui: &mut Ui, row: &McpServerRow, colors: &Colors) {
    egui::Frame::new()
        .fill(colors.bg_panel)
        .stroke(Stroke::new(1.0, colors.border))
        .corner_radius(4)
        .inner_margin(theme::margin(space::P8))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                // The dot never travels without its word (§1).
                primitives::StatusDot::new(row.tone, row.state).show(ui, colors);
                ui.label(
                    RichText::new(row.name.as_str())
                        .monospace()
                        .color(colors.text),
                );
                ui.label(
                    RichText::new(row.transport)
                        .small()
                        .color(colors.text_faint),
                );
            });
            if let Some(tools) = &row.tools {
                ui.label(
                    RichText::new(tools.as_str())
                        .small()
                        .color(colors.text_muted),
                );
            }
            if let Some(error) = &row.error {
                // Verbatim: the server's own sentence, not a paraphrase and not
                // the word "error".
                ui.add(
                    Label::new(RichText::new(error.as_str()).small().color(colors.danger)).wrap(),
                );
            }
        });
    ui.add_space(space::P4);
}

/// A connected, a failed and a disabled server, shared by the tests of both
/// surfaces so a fixture cannot claim a state the contract does not have.
#[cfg(test)]
pub(crate) fn sample_servers() -> Vec<McpServerSummary> {
    use smutje_protocol::McpTransport;
    vec![
        McpServerSummary {
            name: "github".to_owned(),
            transport: McpTransport::Stdio,
            enabled: true,
            state: McpServerState::Connected,
            tools: 7,
            error: None,
        },
        McpServerSummary {
            name: "search".to_owned(),
            transport: McpTransport::Http,
            enabled: true,
            state: McpServerState::Failed,
            tools: 0,
            error: Some("connection refused".to_owned()),
        },
        McpServerSummary {
            name: "postgres".to_owned(),
            transport: McpTransport::Stdio,
            enabled: false,
            state: McpServerState::Disabled,
            tools: 0,
            error: None,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A connected server carries the transport word and its tool count.
    #[test]
    fn a_connected_server_reports_transport_and_tools() {
        let server = McpServerSummary {
            name: "github".to_owned(),
            transport: smutje_protocol::McpTransport::Stdio,
            enabled: true,
            state: McpServerState::Connected,
            tools: 7,
            error: None,
        };
        let row = server_row(&server);
        assert_eq!(row.name, "github");
        assert_eq!(row.transport, "stdio");
        assert_eq!(row.state, "connected");
        assert_eq!(row.tone, StatusTone::Good);
        assert_eq!(row.tools.as_deref(), Some("7 tools"));
        assert_eq!(row.error, None);
    }

    /// A failed server carries the failure verbatim, and no tool count
    /// pretending to be a zero fact.
    #[test]
    fn a_failed_server_reports_the_failure_verbatim_and_no_tool_count() {
        let server = McpServerSummary {
            name: "search".to_owned(),
            transport: smutje_protocol::McpTransport::Http,
            enabled: true,
            state: McpServerState::Failed,
            tools: 0,
            error: Some("connection refused: 127.0.0.1:3000".to_owned()),
        };
        let row = server_row(&server);
        assert_eq!(row.transport, "http");
        assert_eq!(row.state, "failed");
        assert_eq!(row.tone, StatusTone::Bad);
        assert_eq!(
            row.error.as_deref(),
            Some("connection refused: 127.0.0.1:3000"),
            "the failure is the server's sentence, not a paraphrase"
        );
        assert_eq!(
            row.tools, None,
            "a failed server offered no tools; `0 tools` would be a fabricated count"
        );
    }

    /// A disabled server is listed with the idle tone and no count.
    #[test]
    fn a_disabled_server_is_listed_and_idle() {
        let server = McpServerSummary {
            name: "postgres".to_owned(),
            transport: smutje_protocol::McpTransport::Stdio,
            enabled: false,
            state: McpServerState::Disabled,
            tools: 0,
            error: None,
        };
        let row = server_row(&server);
        assert_eq!(row.state, "disabled");
        assert_eq!(
            row.tone,
            StatusTone::Idle,
            "disabled is faint, never a failure (§2.1)"
        );
        assert_eq!(row.tools, None);
        assert_eq!(row.error, None);
    }

    /// "Not loaded" and "loaded and empty" are different answers.
    #[test]
    fn an_unloaded_list_is_not_an_empty_list() {
        assert_eq!(panel_body(None), McpPanelBody::NotReported);
        assert_eq!(panel_body(Some(&[])), McpPanelBody::Empty);

        let servers = sample_servers();
        match panel_body(Some(&servers)) {
            McpPanelBody::Servers(rows) => {
                assert_eq!(rows.len(), 3, "every configured server is listed");
                assert_eq!(rows[2].state, "disabled");
            }
            other => panic!("a loaded list must be Servers, got {other:?}"),
        }
    }

    /// The count is a word, not a bare number, and singular when it is one.
    #[test]
    fn the_tool_count_reads_as_a_word() {
        assert_eq!(tool_count_label(0), "0 tools");
        assert_eq!(tool_count_label(1), "1 tool");
        assert_eq!(tool_count_label(7), "7 tools");
    }
}
