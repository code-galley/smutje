// SPDX-License-Identifier: AGPL-3.0-or-later
//! Terminal acceptance: create a shell in a project, run a command over the
//! streaming WebSocket, and verify output.

use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use futures_util::{SinkExt, StreamExt};
use smutje_protocol::{
    ProjectId, TerminalClientMessage, TerminalServerMessage, TerminalSocketQuery,
};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;

use crate::api::ApiClient;

const WAIT: Duration = Duration::from_secs(30);

/// Runs the terminal scenario.
pub async fn run(
    api: &ApiClient,
    base: &str,
    token: &str,
    project: Option<ProjectId>,
) -> Result<()> {
    let project = match project {
        Some(project) => project,
        None => {
            let millis = chrono::Utc::now().timestamp_millis();
            api.create_project(&format!("terminal-e2e-{millis}"), None)
                .await
                .context("creating the project")?
                .id
        }
    };
    let terminal = api
        .create_terminal(project, 100, 30)
        .await
        .context("creating the terminal")?;
    println!("terminal-e2e: project {} terminal {}", project, terminal.id);

    let url = terminal_ws_url(base, project, terminal.id, token);
    let (mut socket, _) = tokio_tungstenite::connect_async(&url)
        .await
        .with_context(|| format!("connecting {url}"))?;

    let mut output = String::new();
    let mut info = false;
    let mut exited = false;
    let mut sent_exit = false;

    let session = async {
        loop {
            let Some(frame) = socket.next().await else {
                break;
            };
            let frame = frame.context("reading terminal frame")?;
            let Message::Text(text) = frame else {
                continue;
            };
            let message: TerminalServerMessage = serde_json::from_str(&text)
                .with_context(|| format!("decoding terminal frame: {text}"))?;
            match message {
                TerminalServerMessage::Info { .. } => {
                    info = true;
                    let command = STANDARD.encode(b"echo $((6*7))\n");
                    socket
                        .send(Message::Text(
                            serde_json::to_string(&TerminalClientMessage::Input { data: command })?
                                .into(),
                        ))
                        .await
                        .context("writing the first command")?;
                }
                TerminalServerMessage::Output { data } => {
                    let bytes = STANDARD.decode(&data).context("decoding output")?;
                    output.push_str(&String::from_utf8_lossy(&bytes));
                    if output.contains("42") && !sent_exit {
                        sent_exit = true;
                        let command = STANDARD.encode(b"exit\n");
                        socket
                            .send(Message::Text(
                                serde_json::to_string(&TerminalClientMessage::Input {
                                    data: command,
                                })?
                                .into(),
                            ))
                            .await
                            .context("writing exit command")?;
                    }
                }
                TerminalServerMessage::Exit { .. } => {
                    exited = true;
                    break;
                }
                TerminalServerMessage::Error { message } => {
                    bail!("terminal error: {message}");
                }
            }
        }
        Ok::<(), anyhow::Error>(())
    };

    match timeout(WAIT, session).await {
        Ok(result) => result?,
        Err(_) => return Err(anyhow!("timed out waiting for terminal output")),
    }

    ensure!(info, "terminal info frame missing");
    ensure!(output.contains("42"), "command output missing: {output:?}");
    ensure!(exited, "terminal did not report exit");

    api.delete_terminal(project, terminal.id)
        .await
        .context("deleting the terminal")?;
    println!("terminal-e2e success: terminal {}", terminal.id);
    Ok(())
}

fn terminal_ws_url(
    base: &str,
    project: ProjectId,
    terminal: smutje_protocol::TerminalId,
    token: &str,
) -> String {
    let base = base.trim_end_matches('/');
    let scheme = if base.starts_with("https://") {
        "wss"
    } else {
        "ws"
    };
    let host = base
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let query = TerminalSocketQuery { after: None };
    let mut params = vec![format!("token={}", urlencode(token))];
    if let Some(after) = query.after {
        params.push(format!("after={after}"));
    }
    format!(
        "{scheme}://{host}/api/v1/projects/{project}/terminals/{terminal}/ws?{}",
        params.join("&")
    )
}

fn urlencode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}
