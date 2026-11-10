// SPDX-License-Identifier: AGPL-3.0-or-later
//! `smutje-devcli`: a small development client for the Smutje server.
//!
//! It can create projects and sessions, post messages, stream live session
//! events over WebSocket, and run an end-to-end check that events arrive and
//! survive a reconnect.

mod agent_e2e;
mod api;
mod e2e;
mod events;
mod terminal_e2e;
mod url;
mod ws;

use std::io::Write as _;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use smutje_protocol::{Event, EventId, ProjectId, ServerMessage, SessionId};
use tokio::signal;

use crate::{agent_e2e::AgentE2eOptions, api::ApiClient, ws::SessionSocket};

/// Development CLI test client for the Smutje server.
#[derive(Debug, Parser)]
#[command(name = "smutje-devcli", version, about)]
struct Cli {
    /// REST base URL of the server.
    #[arg(
        long,
        global = true,
        env = "SMUTJE_URL",
        default_value = "http://127.0.0.1:8080"
    )]
    url: String,

    /// Bearer token used for REST and WebSocket authentication.
    #[arg(
        long,
        global = true,
        env = "SMUTJE_DEV_TOKEN",
        default_value = "dev-token"
    )]
    token: String,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Create a project.
    CreateProject {
        /// Project name.
        #[arg(long)]
        name: String,
        /// Optional project description.
        #[arg(long)]
        description: Option<String>,
        /// Git URL to clone into the project.
        #[arg(long)]
        git_url: Option<String>,
    },
    /// Create a session inside a project.
    CreateSession {
        /// Project identifier.
        #[arg(long)]
        project: ProjectId,
        /// Optional session title.
        #[arg(long)]
        title: Option<String>,
    },
    /// Post a text message to a session.
    Post {
        /// Session identifier.
        #[arg(long)]
        session: SessionId,
        /// Message text.
        text: String,
    },
    /// Stream a session's events over WebSocket until Ctrl-C.
    Watch {
        /// Session identifier.
        #[arg(long)]
        session: SessionId,
        /// Resume after this event id (exclusive).
        #[arg(long, default_value_t = 0)]
        after: i64,
    },
    /// Run the end-to-end delivery and replay check.
    E2e {
        /// Project name; defaults to `e2e-<unix millis>`.
        #[arg(long)]
        name: Option<String>,
    },
    /// Writes a project-relative file.
    FileWrite {
        /// Project identifier.
        #[arg(long)]
        project: ProjectId,
        /// Project-relative path.
        #[arg(long)]
        path: String,
        /// File contents.
        #[arg(long)]
        content: String,
    },
    /// Reads a project-relative file.
    FileRead {
        /// Project identifier.
        #[arg(long)]
        project: ProjectId,
        /// Project-relative path.
        #[arg(long)]
        path: String,
    },
    /// Prints a project's jj sync status as JSON.
    SyncStatus {
        /// Project identifier.
        #[arg(long)]
        project: ProjectId,
    },
    /// Snapshots the working copy without pushing.
    SyncSnapshot {
        /// Project identifier.
        #[arg(long)]
        project: ProjectId,
    },
    /// Snapshots, bookmarks, and pushes a checkpoint.
    SyncCheckpoint {
        /// Project identifier.
        #[arg(long)]
        project: ProjectId,
        /// Checkpoint message.
        #[arg(long)]
        message: Option<String>,
    },
    /// Prints the current working-copy diff as JSON.
    SyncDiff {
        /// Project identifier.
        #[arg(long)]
        project: ProjectId,
    },
    /// Fetches the remote and rebases the working copy.
    SyncFetch {
        /// Project identifier.
        #[arg(long)]
        project: ProjectId,
    },
    /// Undoes the last jj operation.
    SyncUndo {
        /// Project identifier.
        #[arg(long)]
        project: ProjectId,
    },
    /// Creates a terminal in a project and verifies command output.
    TerminalE2e {
        /// Existing project; a new one is created when omitted.
        #[arg(long)]
        project: Option<ProjectId>,
    },
    /// Runs an agent turn against a seeded file and verifies the result.
    AgentE2e {
        /// Project-relative file to seed.
        #[arg(long)]
        path: Option<String>,
        /// Initial file contents.
        #[arg(long)]
        content: Option<String>,
        /// Contents expected after the turn.
        #[arg(long)]
        expected_content: Option<String>,
        /// User message sent to the agent.
        #[arg(long)]
        prompt: Option<String>,
        /// Assistant text that must appear before completion.
        #[arg(long)]
        expected_text: Option<String>,
        /// Deny permission prompts instead of approving them.
        #[arg(long)]
        deny: bool,
        /// Print every session event as JSON.
        #[arg(long)]
        verbose: bool,
        /// JSON file seeded as the project's `opencode.json`.
        #[arg(long)]
        config_file: Option<std::path::PathBuf>,
        /// Seed a minimal `Cargo.toml` for language-server tests.
        #[arg(long)]
        cargo: bool,
        /// Substring expected in some tool result (for MCP/LSP checks).
        #[arg(long)]
        expect_tool_output: Option<String>,
        /// Require a live file_diff event (edit scenarios).
        #[arg(long)]
        require_file_diff: bool,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let Cli {
        url,
        token,
        command,
    } = Cli::parse();
    let base = url::rest_base(&url);

    match command {
        Command::CreateProject {
            name,
            description,
            git_url,
        } => {
            let api = ApiClient::new(base, token)?;
            let project = api
                .create_project_with_git(&name, description.as_deref(), git_url.as_deref())
                .await?;
            println!("{}", serde_json::to_string(&project)?);
        }
        Command::CreateSession { project, title } => {
            let api = ApiClient::new(base, token)?;
            let session = api.create_session(project, title.as_deref()).await?;
            println!("{}", serde_json::to_string(&session)?);
        }
        Command::Post { session, text } => {
            let api = ApiClient::new(base, token)?;
            let posted = api.post_message(session, &text).await?;
            println!("{}", serde_json::to_string(&posted)?);
        }
        Command::Watch { session, after } => {
            watch(&base, &token, session, EventId::new(after)).await?;
        }
        Command::E2e { name } => {
            let api = ApiClient::new(base.clone(), token.clone())?;
            e2e::run(&api, &base, &token, name.as_deref()).await?;
        }
        Command::FileWrite {
            project,
            path,
            content,
        } => {
            let api = ApiClient::new(base, token)?;
            let response = api.write_file(project, &path, &content).await?;
            println!("{}", serde_json::to_string(&response)?);
        }
        Command::FileRead { project, path } => {
            let api = ApiClient::new(base, token)?;
            let response = api.read_file(project, &path).await?;
            print!("{}", response.content);
        }
        Command::SyncStatus { project } => {
            let api = ApiClient::new(base, token)?;
            println!(
                "{}",
                serde_json::to_string(&api.sync_status(project).await?)?
            );
        }
        Command::SyncSnapshot { project } => {
            let api = ApiClient::new(base, token)?;
            println!(
                "{}",
                serde_json::to_string(&api.sync_snapshot(project).await?)?
            );
        }
        Command::SyncCheckpoint { project, message } => {
            let api = ApiClient::new(base, token)?;
            println!(
                "{}",
                serde_json::to_string(&api.sync_checkpoint(project, message.as_deref()).await?)?
            );
        }
        Command::SyncDiff { project } => {
            let api = ApiClient::new(base, token)?;
            println!("{}", serde_json::to_string(&api.sync_diff(project).await?)?);
        }
        Command::SyncFetch { project } => {
            let api = ApiClient::new(base, token)?;
            api.sync_fetch(project).await?;
            println!("fetched");
        }
        Command::SyncUndo { project } => {
            let api = ApiClient::new(base, token)?;
            api.sync_undo(project).await?;
            println!("undone");
        }
        Command::TerminalE2e { project } => {
            let api = ApiClient::new(base.clone(), token.clone())?;
            terminal_e2e::run(&api, &base, &token, project).await?;
        }
        Command::AgentE2e {
            path,
            content,
            expected_content,
            prompt,
            expected_text,
            deny,
            verbose,
            config_file,
            cargo,
            expect_tool_output,
            require_file_diff,
        } => {
            let mut options = AgentE2eOptions {
                deny_permissions: deny,
                verbose,
                seed_cargo: cargo,
                expect_tool_output,
                require_file_diff,
                ..AgentE2eOptions::default()
            };
            if let Some(path) = config_file {
                options.seed_config = Some(
                    std::fs::read_to_string(&path)
                        .with_context(|| format!("reading {}", path.display()))?,
                );
            }
            if let Some(value) = path {
                options.path = value;
            }
            if let Some(value) = content {
                options.content = value;
            }
            if let Some(value) = expected_content {
                options.expected_content = value;
            }
            if let Some(value) = prompt {
                options.prompt = value;
            }
            if let Some(value) = expected_text {
                options.expected_text = Some(value);
            }
            let api = ApiClient::new(base.clone(), token.clone())?;
            agent_e2e::run(&api, &base, &token, &options).await?;
        }
    }

    Ok(())
}

async fn watch(base: &str, token: &str, session: SessionId, after: EventId) -> Result<()> {
    let ws_url = url::session_ws_url(base, session, token, after)?;
    let mut socket: SessionSocket = ws::connect(&ws_url).await?;
    eprintln!("watch: streaming session {session} after event {after} (Ctrl-C to stop)");

    let ctrl_c = signal::ctrl_c();
    tokio::pin!(ctrl_c);

    loop {
        tokio::select! {
            _ = &mut ctrl_c => {
                eprintln!("watch: interrupted");
                break;
            }
            frame = ws::next_message(&mut socket) => {
                match frame? {
                    Some(ServerMessage::Event { event }) => print_event(&event)?,
                    Some(ServerMessage::Hello { .. }) => {
                        bail!("server sent an unexpected second hello frame");
                    }
                    Some(ServerMessage::Error { code, message }) => {
                        bail!("server error {code}: {message}");
                    }
                    None => {
                        eprintln!("watch: connection closed by the server");
                        break;
                    }
                }
            }
        }
    }

    Ok(())
}

fn print_event(event: &Event) -> Result<()> {
    let line = serde_json::to_string(event).context("encoding event")?;
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{line}").context("writing event to stdout")?;
    stdout.flush().context("flushing stdout")?;
    Ok(())
}
