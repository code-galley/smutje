// SPDX-License-Identifier: AGPL-3.0-or-later
//! Interactive terminal sessions hosted by the executor.

use std::{
    collections::HashMap,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use anyhow::{Context, Result, bail};
use chrono::Utc;
use smutje_protocol::{
    CreateTerminalRequest, ProjectId, TerminalId, TerminalInfo, TerminalServerMessage,
};
use smutje_sandbox::Sandbox;
use smutje_terminal::{PtySpec, PtyTerminal, TerminalBuffer};
use tokio::sync::{Mutex, broadcast};

const SCROLLBACK_BYTES: usize = 1024 * 1024;

/// One live terminal owned by the server executor.
pub struct TerminalSession {
    info: std::sync::Mutex<TerminalInfo>,
    buffer: std::sync::Mutex<TerminalBuffer>,
    events: broadcast::Sender<TerminalServerMessage>,
    pty: Mutex<PtyTerminal>,
    alive: AtomicBool,
}

impl TerminalSession {
    /// Returns the terminal's metadata.
    #[must_use]
    pub fn info(&self) -> TerminalInfo {
        let mut info = self
            .info
            .lock()
            .map(|info| info.clone())
            .unwrap_or_else(|_| {
                let mut info = TerminalInfo {
                    id: TerminalId::nil(),
                    project_id: ProjectId::nil(),
                    session_id: None,
                    title: "Terminal".to_string(),
                    cols: 0,
                    rows: 0,
                    alive: false,
                    created_at: Utc::now(),
                };
                info.alive = false;
                info
            });
        info.alive = self.alive.load(Ordering::Relaxed);
        info
    }

    /// Subscribes to live output/exit frames.
    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<TerminalServerMessage> {
        self.events.subscribe()
    }

    /// Returns scrollback after `offset` and the new offset.
    #[must_use]
    pub fn snapshot(&self, offset: u64) -> (u64, Vec<u8>) {
        match self.buffer.lock() {
            Ok(buffer) => buffer.snapshot_from(offset),
            Err(_) => (offset, Vec::new()),
        }
    }

    /// Writes bytes to the PTY.
    pub async fn write(&self, bytes: Vec<u8>) {
        if let Err(error) = self.pty.lock().await.write(&bytes) {
            tracing::debug!(terminal = %self.id(), %error, "terminal write failed");
        }
    }

    /// Resizes the PTY.
    pub async fn resize(&self, cols: u16, rows: u16) {
        if let Err(error) = self.pty.lock().await.resize(cols, rows) {
            tracing::debug!(terminal = %self.id(), %error, "terminal resize failed");
            return;
        }
        if let Ok(mut info) = self.info.lock() {
            info.cols = cols;
            info.rows = rows;
        }
    }

    /// Terminal id.
    #[must_use]
    pub fn id(&self) -> TerminalId {
        self.info
            .lock()
            .map(|info| info.id)
            .unwrap_or_else(|_| TerminalId::nil())
    }

    /// Kills the shell.
    pub async fn close(&self) {
        if let Err(error) = self.pty.lock().await.kill() {
            tracing::debug!(terminal = %self.id(), %error, "terminal kill failed");
        }
    }

    /// Whether the shell is still running.
    #[must_use]
    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Relaxed)
    }
}

/// Registry of terminals grouped by project.
#[derive(Default)]
pub struct TerminalRegistry {
    sessions: Mutex<HashMap<TerminalId, Arc<TerminalSession>>>,
    by_project: Mutex<HashMap<ProjectId, Vec<TerminalId>>>,
}

impl TerminalRegistry {
    /// Creates a terminal inside the project workspace/sandbox.
    pub async fn create(
        &self,
        project_id: ProjectId,
        workspace: &Path,
        sandbox: Arc<dyn Sandbox>,
        request: CreateTerminalRequest,
    ) -> Result<TerminalInfo> {
        let mut command = sandbox.interactive_command();
        if command.is_empty() {
            bail!("sandbox returned an empty interactive command");
        }
        let program = command.remove(0);
        let spec = PtySpec {
            program,
            args: command,
            cwd: Some(workspace.to_path_buf()),
            env: std::collections::BTreeMap::new(),
            cols: request.cols.max(1),
            rows: request.rows.max(1),
        };
        let pty = PtyTerminal::spawn(spec).context("spawning terminal shell")?;
        let mut output = pty.output();

        let id = TerminalId::from_uuid(uuid::Uuid::new_v4());
        let info = TerminalInfo {
            id,
            project_id,
            session_id: request.session_id,
            title: request
                .title
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| "Terminal".to_string()),
            cols: request.cols.max(1),
            rows: request.rows.max(1),
            alive: true,
            created_at: Utc::now(),
        };

        let (events, _) = broadcast::channel(512);
        let session = Arc::new(TerminalSession {
            info: std::sync::Mutex::new(info.clone()),
            buffer: std::sync::Mutex::new(TerminalBuffer::new(SCROLLBACK_BYTES)),
            events: events.clone(),
            pty: Mutex::new(pty),
            alive: AtomicBool::new(true),
        });

        {
            let buffer = Arc::clone(&session);
            let events = events.clone();
            tokio::spawn(async move {
                while let Some(bytes) = output.recv().await {
                    if let Ok(mut state) = buffer.buffer.lock() {
                        state.push(&bytes);
                    }
                    let _ = events.send(TerminalServerMessage::Output {
                        data: base64_encode(&bytes),
                    });
                }
                buffer.alive.store(false, Ordering::Relaxed);
                let _ = events.send(TerminalServerMessage::Exit { code: None });
            });
        }

        let mut sessions = self.sessions.lock().await;
        sessions.insert(id, session);
        self.by_project
            .lock()
            .await
            .entry(project_id)
            .or_default()
            .push(id);
        Ok(info)
    }

    /// Lists a project's terminals.
    pub async fn list(&self, project_id: ProjectId) -> Vec<TerminalInfo> {
        let ids = self
            .by_project
            .lock()
            .await
            .get(&project_id)
            .cloned()
            .unwrap_or_default();
        let sessions = self.sessions.lock().await;
        ids.iter()
            .filter_map(|id| sessions.get(id).map(|session| session.info()))
            .collect()
    }

    /// Loads a terminal by id.
    pub async fn get(&self, id: TerminalId) -> Option<Arc<TerminalSession>> {
        self.sessions.lock().await.get(&id).cloned()
    }

    /// Kills and removes a project's terminal.
    pub async fn kill(&self, project_id: ProjectId, id: TerminalId) -> bool {
        let session = self.sessions.lock().await.remove(&id);
        if let Some(session) = session {
            session.close().await;
            if let Some(ids) = self.by_project.lock().await.get_mut(&project_id) {
                ids.retain(|candidate| *candidate != id);
            }
            true
        } else {
            false
        }
    }
}

fn base64_encode(bytes: &[u8]) -> String {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    STANDARD.encode(bytes)
}

/// Decodes terminal input received from a controller.
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    STANDARD.decode(text).ok()
}
