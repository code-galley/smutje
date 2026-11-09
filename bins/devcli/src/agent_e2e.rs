// SPDX-License-Identifier: AGPL-3.0-or-later
//! End-to-end agent acceptance: seed a file, run a mocked model turn through
//! the server's agent loop, answer permission prompts, and verify the file.

use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail, ensure};
use chrono::Utc;
use smutje_protocol::{
    EventId, EventPayload, MessageRole, Part, PermissionDecision, ServerMessage,
};
use tokio::time::timeout;

use crate::{api::ApiClient, url::session_ws_url, ws};

/// Scenario options.
#[derive(Debug, Clone)]
pub struct AgentE2eOptions {
    /// File seeded into the project.
    pub path: String,
    /// Initial file contents.
    pub content: String,
    /// Contents expected after the agent finishes.
    pub expected_content: String,
    /// User message sent to the agent.
    pub prompt: String,
    /// Optional assistant text that must appear before the turn counts as done.
    pub expected_text: Option<String>,
    /// Deny permission prompts instead of approving them.
    pub deny_permissions: bool,
    /// Print every event as compact JSON.
    pub verbose: bool,
    /// Optional `opencode.json` contents to seed into the project.
    pub seed_config: Option<String>,
    /// Seed a minimal `Cargo.toml` for language-server tests.
    pub seed_cargo: bool,
    /// Substring expected in some tool result during the turn.
    pub expect_tool_output: Option<String>,
    /// Require at least one live `file_diff` event (set for edit scenarios).
    pub require_file_diff: bool,
}

impl Default for AgentE2eOptions {
    fn default() -> Self {
        Self {
            path: "hello.txt".to_string(),
            content: "hello\n".to_string(),
            expected_content: "hello from the agent\n".to_string(),
            prompt: "Please update hello.txt to say hello from the agent.".to_string(),
            expected_text: None,
            deny_permissions: false,
            verbose: false,
            seed_config: None,
            seed_cargo: false,
            expect_tool_output: None,
            require_file_diff: false,
        }
    }
}

const TURN_TIMEOUT: Duration = Duration::from_secs(240);

/// Runs the scenario.
pub async fn run(
    api: &ApiClient,
    base: &str,
    token: &str,
    options: &AgentE2eOptions,
) -> Result<()> {
    let millis = Utc::now().timestamp_millis();
    let project = api
        .create_project(&format!("agent-e2e-{millis}"), Some("agent acceptance"))
        .await
        .context("creating the project")?;
    api.write_file(project.id, &options.path, &options.content)
        .await
        .context("seeding the project file")?;
    if let Some(config) = &options.seed_config {
        api.write_file(project.id, "opencode.json", config)
            .await
            .context("seeding opencode.json")?;
    }
    if options.seed_cargo {
        api.write_file(
            project.id,
            "Cargo.toml",
            "[package]\nname = \"lsp-e2e\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .await
        .context("seeding Cargo.toml")?;
    }
    let session = api
        .create_session(project.id, Some(&format!("agent-e2e {millis}")))
        .await
        .context("creating the session")?;
    println!("agent-e2e: project {} session {}", project.id, session.id);

    let ws_url = session_ws_url(base, session.id, token, EventId::new(0))?;
    let mut socket = ws::connect(&ws_url)
        .await
        .context("opening the event stream")?;

    api.post_message(session.id, &options.prompt)
        .await
        .context("posting the user message")?;

    let decision = if options.deny_permissions {
        PermissionDecision::DenyOnce
    } else {
        PermissionDecision::AllowOnce
    };
    let mut prompts = 0_u32;
    let mut last_text: Option<String> = None;
    let mut idle = false;
    let mut tool_output = String::new();
    let mut file_diffs = 0_u32;

    let wait = async {
        loop {
            match ws::next_message(&mut socket).await? {
                Some(ServerMessage::Event { event }) => {
                    if options.verbose {
                        println!(
                            "event: {}",
                            serde_json::to_string(&event).unwrap_or_default()
                        );
                    }
                    match event.payload {
                        EventPayload::PermissionAsked { prompt } => {
                            prompts += 1;
                            println!(
                                "agent-e2e: permission asked for {}: {}",
                                prompt.tool, prompt.description
                            );
                            api.answer_permission(session.id, &prompt.request_id, decision)
                                .await
                                .context("answering the permission prompt")?;
                        }
                        EventPayload::MessageCreated { message }
                        | EventPayload::MessageUpdated { message } => {
                            if message.role == MessageRole::Tool {
                                for part in &message.parts {
                                    if let Part::ToolResult { output, .. } = part {
                                        tool_output.push_str(output);
                                        tool_output.push('\n');
                                    }
                                }
                            }
                            if message.role == MessageRole::Assistant {
                                let text = message.text();
                                if text.starts_with("Agent error:") {
                                    bail!("agent reported an error: {text}");
                                }
                                if !text.trim().is_empty() {
                                    last_text = Some(text);
                                }
                            }
                        }
                        EventPayload::SessionUpdated { session }
                            if session.status == smutje_protocol::SessionStatus::Idle =>
                        {
                            idle = true;
                        }
                        EventPayload::FileDiff { .. } => {
                            file_diffs += 1;
                        }
                        _ => {}
                    }
                }
                Some(ServerMessage::Error { code, message }) => {
                    bail!("server error {code}: {message}");
                }
                Some(ServerMessage::Hello { .. }) => {
                    bail!("unexpected second hello frame");
                }
                None => bail!("event stream closed before the agent finished"),
            }

            if idle && let Some(text) = &last_text {
                let matches = options
                    .expected_text
                    .as_deref()
                    .is_none_or(|expected| text.contains(expected));
                if matches {
                    println!("agent-e2e: assistant finished: {text}");
                    return Ok::<(), anyhow::Error>(());
                }
            }
        }
    };

    timeout(TURN_TIMEOUT, wait).await.map_err(|_| {
        anyhow!(
            "timed out after {}s waiting for the agent",
            TURN_TIMEOUT.as_secs()
        )
    })??;

    ensure!(
        prompts > 0 || options.deny_permissions,
        "expected at least one permission prompt"
    );

    if options.require_file_diff {
        ensure!(
            file_diffs > 0,
            "expected at least one live file_diff event during the turn"
        );
    }

    if let Some(expected) = &options.expect_tool_output {
        ensure!(
            tool_output.contains(expected),
            "no tool result contained {expected:?}; saw:\n{tool_output}"
        );
    }

    let file = api
        .read_file(project.id, &options.path)
        .await
        .context("reading the project file after the turn")?;
    ensure!(
        file.content.trim_end() == options.expected_content.trim_end(),
        "file `{}` contains {:?}, expected {:?}",
        options.path,
        file.content,
        options.expected_content
    );

    println!(
        "agent-e2e success: session {} prompts {} file {}",
        session.id, prompts, options.path
    );
    Ok(())
}
