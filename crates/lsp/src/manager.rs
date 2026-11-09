// SPDX-License-Identifier: AGPL-3.0-or-later
//! Lazy LSP server manager and JSON-RPC transport.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    },
    time::Duration,
};

use async_trait::async_trait;
use serde_json::{Value, json};
use smutje_tools::{DiagnosticSeverity, DiagnosticsProvider, FileDiagnostic};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::{Child, ChildStderr, ChildStdin, ChildStdout, Command},
    sync::{Mutex, RwLock, oneshot},
    task::JoinHandle,
    time::{Instant, timeout},
};

use crate::{
    config::{LspServerConfig, normalize_extension},
    protocol::{FrameDecoder, encode_frame},
    uri::{path_to_uri, uri_to_path},
};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const INITIALIZE_TIMEOUT: Duration = Duration::from_secs(60);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(2);
const DIAGNOSTICS_POLL_INTERVAL: Duration = Duration::from_millis(50);

/// A source location in a file. Lines and columns are 1-based.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    /// File containing the location.
    pub path: PathBuf,
    /// 1-based line.
    pub line: u32,
    /// 1-based column.
    pub column: u32,
}

/// Errors raised by LSP requests and server lifecycle operations.
#[derive(Debug, thiserror::Error)]
pub enum LspError {
    /// No configured server handles the file's extension.
    #[error("no language server is configured for this file")]
    NoServer,
    /// A matching server is configured but its executable is not on `PATH`.
    #[error("language server `{0}` is not available on PATH")]
    Unavailable(String),
    /// A server process could not be started.
    #[error("failed to start language server `{id}`: {message}")]
    Process {
        /// Server id.
        id: String,
        /// Underlying error text.
        message: String,
    },
    /// A request did not receive a response in time.
    #[error("language server `{server}` timed out during `{method}`")]
    Timeout {
        /// Server id.
        server: String,
        /// LSP method.
        method: String,
    },
    /// The server exited or closed its pipes.
    #[error("language server `{server}` closed the connection")]
    Closed {
        /// Server id.
        server: String,
    },
    /// The server returned a JSON-RPC error.
    #[error("language server error {code}: {message}")]
    Rpc {
        /// JSON-RPC error code.
        code: i64,
        /// JSON-RPC error message.
        message: String,
    },
    /// A malformed or unexpected protocol message was received.
    #[error("LSP protocol error: {0}")]
    Protocol(String),
    /// A local I/O operation failed.
    #[error("LSP I/O error: {0}")]
    Io(String),
}

/// Manages language servers for one workspace root.
pub struct LspManager {
    root: PathBuf,
    configs: Vec<LspServerConfig>,
    servers: Mutex<HashMap<String, ServerSlot>>,
}

enum ServerSlot {
    Unavailable,
    Running(Arc<LspServer>),
}

impl LspManager {
    /// Creates a manager. No server process is spawned until a matching file
    /// is requested.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>, configs: Vec<LspServerConfig>) -> Arc<Self> {
        Arc::new(Self {
            root: canonicalize_if_possible(absolutize(root.into())),
            configs,
            servers: Mutex::new(HashMap::new()),
        })
    }

    /// Returns diagnostics for `path` with `content`, waiting up to the
    /// server's timeout for a fresh publish.
    pub async fn diagnostics(&self, path: &Path, content: &str) -> Vec<FileDiagnostic> {
        let path = self.resolve_file(path);
        match self.diagnostics_inner(&path, content).await {
            Ok(diagnostics) => diagnostics,
            Err(error) => {
                tracing::debug!(
                    path = %path.display(),
                    %error,
                    "LSP diagnostics unavailable"
                );
                Vec::new()
            }
        }
    }

    /// Returns hover text at a 1-based line and character.
    pub async fn hover(&self, path: &Path, line: u32, character: u32) -> Result<String, LspError> {
        let path = self.resolve_file(path);
        let server = self.prepare(&path).await?;
        let result = server
            .request(
                "textDocument/hover",
                position_params(&path, line, character),
            )
            .await?;
        Ok(hover_text(&result))
    }

    /// Returns definitions at a 1-based line and character.
    pub async fn definition(
        &self,
        path: &Path,
        line: u32,
        character: u32,
    ) -> Result<Vec<Location>, LspError> {
        let path = self.resolve_file(path);
        let server = self.prepare(&path).await?;
        let result = server
            .request(
                "textDocument/definition",
                position_params(&path, line, character),
            )
            .await?;
        Ok(parse_locations(&result))
    }

    /// Returns references at a 1-based line and character.
    pub async fn references(
        &self,
        path: &Path,
        line: u32,
        character: u32,
    ) -> Result<Vec<Location>, LspError> {
        let path = self.resolve_file(path);
        let server = self.prepare(&path).await?;
        let mut params = position_params(&path, line, character);
        params["context"] = json!({ "includeDeclaration": true });
        let result = server.request("textDocument/references", params).await?;
        Ok(parse_locations(&result))
    }

    /// Stops every running language server.
    pub async fn shutdown(&self) {
        let running: Vec<Arc<LspServer>> = {
            let mut servers = self.servers.lock().await;
            servers
                .drain()
                .filter_map(|(_, slot)| match slot {
                    ServerSlot::Running(server) => Some(server),
                    ServerSlot::Unavailable => None,
                })
                .collect()
        };

        for server in running {
            server.shutdown().await;
        }
    }

    /// Ids of enabled servers whose executable is present on `PATH`.
    #[must_use]
    pub fn available_servers(&self) -> Vec<String> {
        let mut ids: Vec<String> = self
            .configs
            .iter()
            .filter(|config| config.enabled)
            .filter(|config| {
                config
                    .command
                    .first()
                    .is_some_and(|program| find_executable(program).is_some())
            })
            .map(|config| config.id.clone())
            .collect();
        ids.sort();
        ids.dedup();
        ids
    }

    fn resolve_file(&self, path: &Path) -> PathBuf {
        let path = if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.root.join(path)
        };
        canonicalize_if_possible(path)
    }

    fn config_for(&self, path: &Path) -> Option<&LspServerConfig> {
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| format!(".{}", value.to_ascii_lowercase()))?;

        self.configs.iter().find(|config| {
            config.enabled
                && config
                    .extensions
                    .iter()
                    .any(|candidate| normalize_extension(candidate) == extension)
        })
    }

    async fn diagnostics_inner(
        &self,
        path: &Path,
        content: &str,
    ) -> Result<Vec<FileDiagnostic>, LspError> {
        let server = self.ensure_server(path).await?;
        let version = server.sync_document(path, content).await?;
        let deadline = Instant::now() + server.diagnostics_timeout;
        let mut latest = None;

        loop {
            {
                let diagnostics = server.shared.diagnostics.read().await;
                if let Some(entry) = diagnostics.get(path) {
                    if entry.version.is_none_or(|published| published >= version)
                        && !entry.diagnostics.is_empty()
                    {
                        return Ok(entry.diagnostics.clone());
                    }
                    latest = Some(entry.diagnostics.clone());
                }
            }

            if Instant::now() >= deadline {
                break;
            }
            tokio::time::sleep(DIAGNOSTICS_POLL_INTERVAL).await;
        }

        Ok(latest.unwrap_or_default())
    }

    async fn prepare(&self, path: &Path) -> Result<Arc<LspServer>, LspError> {
        let server = self.ensure_server(path).await?;
        let content = tokio::fs::read_to_string(path)
            .await
            .map_err(|error| LspError::Io(format!("failed to read {}: {error}", path.display())))?;
        server.sync_document(path, &content).await?;
        Ok(server)
    }

    async fn ensure_server(&self, path: &Path) -> Result<Arc<LspServer>, LspError> {
        let config = self.config_for(path).ok_or(LspError::NoServer)?.clone();

        let mut servers = self.servers.lock().await;
        match servers.get(&config.id) {
            Some(ServerSlot::Running(server)) => return Ok(Arc::clone(server)),
            Some(ServerSlot::Unavailable) => {
                return Err(LspError::Unavailable(config.id));
            }
            None => {}
        }

        let Some(program) = config.command.first() else {
            servers.insert(config.id.clone(), ServerSlot::Unavailable);
            return Err(LspError::Unavailable(config.id));
        };
        let Some(executable) = find_executable(program) else {
            tracing::debug!(
                server = %config.id,
                program = %program,
                "language server executable not found on PATH"
            );
            servers.insert(config.id.clone(), ServerSlot::Unavailable);
            return Err(LspError::Unavailable(config.id));
        };

        tracing::debug!(
            server = %config.id,
            executable = %executable.display(),
            "starting language server"
        );

        match start_server(&config, &executable, &self.root).await {
            Ok(server) => {
                servers.insert(config.id.clone(), ServerSlot::Running(Arc::clone(&server)));
                Ok(server)
            }
            Err(error) => {
                tracing::warn!(server = %config.id, %error, "failed to start language server");
                servers.insert(config.id.clone(), ServerSlot::Unavailable);
                Err(error)
            }
        }
    }
}

#[async_trait]
impl DiagnosticsProvider for LspManager {
    async fn diagnostics_for(&self, path: &Path, content: &str) -> Vec<FileDiagnostic> {
        self.diagnostics(path, content).await
    }
}

struct LspServer {
    shared: Arc<ServerShared>,
    child: Mutex<Child>,
    documents: Mutex<HashMap<PathBuf, i64>>,
    reader: Mutex<Option<JoinHandle<()>>>,
    diagnostics_timeout: Duration,
}

impl LspServer {
    fn id(&self) -> &str {
        &self.shared.id
    }

    async fn request(&self, method: &str, params: Value) -> Result<Value, LspError> {
        self.shared
            .request_with_timeout(method, params, REQUEST_TIMEOUT)
            .await
    }

    async fn initialize(&self, root: &Path, config: &LspServerConfig) -> Result<(), LspError> {
        let root_uri = path_to_uri(root);
        let mut params = json!({
            "processId": std::process::id(),
            "clientInfo": {
                "name": "smutje",
                "version": env!("CARGO_PKG_VERSION")
            },
            "rootUri": root_uri,
            "workspaceFolders": [{ "uri": root_uri.clone(), "name": "workspace" }],
            "capabilities": {
                "workspace": {
                    "configuration": true,
                    "workspaceFolders": true
                },
                "textDocument": {
                    "synchronization": {
                        "dynamicRegistration": false,
                        "willSave": false,
                        "willSaveWaitUntil": false,
                        "didSave": false
                    },
                    "publishDiagnostics": {
                        "relatedInformation": true,
                        "versionSupport": true
                    },
                    "hover": {
                        "contentFormat": ["markdown", "plaintext"]
                    },
                    "definition": {
                        "linkSupport": true
                    },
                    "references": {}
                },
                "window": {
                    "workDoneProgress": true
                }
            }
        });
        if let Some(options) = &config.initialization_options {
            params["initializationOptions"] = options.clone();
        }

        let result = self
            .shared
            .request_with_timeout("initialize", params, INITIALIZE_TIMEOUT)
            .await?;
        let capabilities = result.get("capabilities").cloned().unwrap_or(Value::Null);
        tracing::debug!(server = %self.id(), %capabilities, "language server initialized");

        self.shared
            .send_notification("initialized", json!({}))
            .await?;
        self.shared
            .send_notification(
                "workspace/didChangeConfiguration",
                json!({ "settings": {} }),
            )
            .await?;

        Ok(())
    }

    async fn sync_document(&self, path: &Path, content: &str) -> Result<i64, LspError> {
        let uri = path_to_uri(path);
        let language_id = language_id(path);
        let mut documents = self.documents.lock().await;
        let (version, first) = match documents.get(path) {
            Some(&version) => (version.saturating_add(1), false),
            None => (1, true),
        };

        if first {
            self.shared
                .send_notification(
                    "textDocument/didOpen",
                    json!({
                        "textDocument": {
                            "uri": uri,
                            "languageId": language_id,
                            "version": version,
                            "text": content
                        }
                    }),
                )
                .await?;
        } else {
            self.shared
                .send_notification(
                    "textDocument/didChange",
                    json!({
                        "textDocument": {
                            "uri": uri,
                            "version": version
                        },
                        "contentChanges": [{ "text": content }]
                    }),
                )
                .await?;
        }

        documents.insert(path.to_path_buf(), version);
        Ok(version)
    }

    async fn shutdown(&self) {
        let _ = self
            .shared
            .request_with_timeout("shutdown", Value::Null, SHUTDOWN_TIMEOUT)
            .await;
        let _ = self.shared.send_notification("exit", Value::Null).await;
        self.abort().await;
    }

    async fn abort(&self) {
        {
            let mut stdin = self.shared.stdin.lock().await;
            *stdin = None;
        }

        {
            let mut child = self.child.lock().await;
            let _ = child.start_kill();
            let _ = timeout(SHUTDOWN_TIMEOUT, child.wait()).await;
        }

        if let Some(reader) = self.reader.lock().await.take() {
            reader.abort();
        }
    }
}

struct ServerShared {
    id: String,
    stdin: Mutex<Option<ChildStdin>>,
    next_id: AtomicI64,
    pending: Mutex<HashMap<i64, oneshot::Sender<Result<Value, PendingError>>>>,
    diagnostics: RwLock<HashMap<PathBuf, DiagnosticEntry>>,
}

#[derive(Debug, Clone)]
enum PendingError {
    Rpc { code: i64, message: String },
    Closed,
}

struct DiagnosticEntry {
    version: Option<i64>,
    diagnostics: Vec<FileDiagnostic>,
}

impl ServerShared {
    async fn send_message(&self, message: &Value) -> Result<(), LspError> {
        let body =
            serde_json::to_vec(message).map_err(|error| LspError::Protocol(error.to_string()))?;
        let frame = encode_frame(&body);

        let mut stdin = self.stdin.lock().await;
        let Some(stdin) = stdin.as_mut() else {
            return Err(LspError::Closed {
                server: self.id.clone(),
            });
        };
        stdin
            .write_all(&frame)
            .await
            .map_err(|error| LspError::Io(error.to_string()))?;
        stdin
            .flush()
            .await
            .map_err(|error| LspError::Io(error.to_string()))?;
        Ok(())
    }

    async fn send_notification(&self, method: &str, params: Value) -> Result<(), LspError> {
        self.send_message(&json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        }))
        .await
    }

    async fn request_with_timeout(
        &self,
        method: &str,
        params: Value,
        duration: Duration,
    ) -> Result<Value, LspError> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (sender, receiver) = oneshot::channel();
        self.pending.lock().await.insert(id, sender);

        let message = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });
        if let Err(error) = self.send_message(&message).await {
            self.pending.lock().await.remove(&id);
            return Err(error);
        }

        match timeout(duration, receiver).await {
            Ok(Ok(Ok(value))) => Ok(value),
            Ok(Ok(Err(PendingError::Rpc { code, message }))) => {
                Err(LspError::Rpc { code, message })
            }
            Ok(Ok(Err(PendingError::Closed))) => Err(LspError::Closed {
                server: self.id.clone(),
            }),
            Ok(Err(_)) => {
                self.pending.lock().await.remove(&id);
                Err(LspError::Closed {
                    server: self.id.clone(),
                })
            }
            Err(_) => {
                self.pending.lock().await.remove(&id);
                Err(LspError::Timeout {
                    server: self.id.clone(),
                    method: method.to_owned(),
                })
            }
        }
    }

    async fn fail_pending(&self) {
        let mut pending = self.pending.lock().await;
        for (_, sender) in pending.drain() {
            let _ = sender.send(Err(PendingError::Closed));
        }
    }
}

async fn start_server(
    config: &LspServerConfig,
    executable: &Path,
    root: &Path,
) -> Result<Arc<LspServer>, LspError> {
    let mut command = Command::new(executable);
    command
        .args(config.command.iter().skip(1))
        .current_dir(root)
        .envs(&config.environment)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = command.spawn().map_err(|error| LspError::Process {
        id: config.id.clone(),
        message: error.to_string(),
    })?;
    let stdin = child.stdin.take().ok_or_else(|| LspError::Process {
        id: config.id.clone(),
        message: "server stdin was not piped".to_owned(),
    })?;
    let stdout = child.stdout.take().ok_or_else(|| LspError::Process {
        id: config.id.clone(),
        message: "server stdout was not piped".to_owned(),
    })?;
    let stderr = child.stderr.take().ok_or_else(|| LspError::Process {
        id: config.id.clone(),
        message: "server stderr was not piped".to_owned(),
    })?;

    let shared = Arc::new(ServerShared {
        id: config.id.clone(),
        stdin: Mutex::new(Some(stdin)),
        next_id: AtomicI64::new(1),
        pending: Mutex::new(HashMap::new()),
        diagnostics: RwLock::new(HashMap::new()),
    });

    let reader_shared = Arc::clone(&shared);
    let reader = tokio::spawn(async move {
        read_loop(reader_shared, stdout).await;
    });
    drop(tokio::spawn(async move {
        read_stderr(stderr).await;
    }));

    let server = Arc::new(LspServer {
        shared,
        child: Mutex::new(child),
        documents: Mutex::new(HashMap::new()),
        reader: Mutex::new(Some(reader)),
        diagnostics_timeout: config.diagnostics_timeout,
    });

    if let Err(error) = server.initialize(root, config).await {
        server.abort().await;
        return Err(error);
    }

    Ok(server)
}

async fn read_loop(shared: Arc<ServerShared>, mut stdout: ChildStdout) {
    let mut decoder = FrameDecoder::new();
    let mut buffer = [0_u8; 8192];

    loop {
        match stdout.read(&mut buffer).await {
            Ok(0) => break,
            Ok(read) => match decoder.push(&buffer[..read]) {
                Ok(frames) => {
                    for frame in frames {
                        handle_frame(&shared, &frame).await;
                    }
                }
                Err(error) => {
                    tracing::warn!(server = %shared.id, %error, "invalid LSP frame");
                    break;
                }
            },
            Err(error) => {
                tracing::debug!(server = %shared.id, %error, "LSP stdout read failed");
                break;
            }
        }
    }

    shared.fail_pending().await;
}

async fn read_stderr(mut stderr: ChildStderr) {
    let mut buffer = [0_u8; 4096];

    loop {
        match stderr.read(&mut buffer).await {
            Ok(0) | Err(_) => break,
            Ok(read) => {
                let text = String::from_utf8_lossy(&buffer[..read]);
                tracing::debug!(target: "smutje_lsp", "{}", text.trim_end());
            }
        }
    }
}

async fn handle_frame(shared: &Arc<ServerShared>, frame: &[u8]) {
    let value: Value = match serde_json::from_slice(frame) {
        Ok(value) => value,
        Err(error) => {
            tracing::warn!(server = %shared.id, %error, "invalid LSP JSON");
            return;
        }
    };

    let Some(object) = value.as_object() else {
        return;
    };

    if object.contains_key("id") && (object.contains_key("result") || object.contains_key("error"))
    {
        handle_response(shared, &value).await;
        return;
    }

    if object.contains_key("method") {
        if object.contains_key("id") {
            handle_server_request(shared, &value).await;
        } else {
            handle_notification(shared, &value).await;
        }
    }
}

async fn handle_response(shared: &ServerShared, value: &Value) {
    let Some(id) = value.get("id").and_then(Value::as_i64) else {
        return;
    };
    let Some(sender) = shared.pending.lock().await.remove(&id) else {
        return;
    };

    let outcome = if let Some(error) = value.get("error") {
        let code = error.get("code").and_then(Value::as_i64).unwrap_or(0);
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("unknown error")
            .to_owned();
        Err(PendingError::Rpc { code, message })
    } else {
        Ok(value.get("result").cloned().unwrap_or(Value::Null))
    };

    let _ = sender.send(outcome);
}

async fn handle_server_request(shared: &ServerShared, value: &Value) {
    let Some(id) = value.get("id") else {
        return;
    };
    let method = value
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let params = value.get("params").unwrap_or(&Value::Null);

    let response = match method {
        "workspace/configuration" => {
            let count = params
                .get("items")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": vec![Value::Null; count]
            })
        }
        "client/registerCapability"
        | "client/unregisterCapability"
        | "window/workDoneProgress/create"
        | "workspace/workspaceFolders" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": Value::Null
        }),
        _ => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {
                "code": -32601,
                "message": format!("method not found: {method}")
            }
        }),
    };

    if let Err(error) = shared.send_message(&response).await {
        tracing::debug!(server = %shared.id, %error, "failed to answer LSP server request");
    }
}

async fn handle_notification(shared: &ServerShared, value: &Value) {
    let method = value
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();

    match method {
        "textDocument/publishDiagnostics" => {
            let params = value.get("params").unwrap_or(&Value::Null);
            record_diagnostics(shared, params).await;
        }
        "window/showMessage" | "window/logMessage" => {
            if let Some(message) = value
                .get("params")
                .and_then(|params| params.get("message"))
                .and_then(Value::as_str)
            {
                tracing::debug!(server = %shared.id, %message, "language server message");
            }
        }
        _ => {}
    }
}

async fn record_diagnostics(shared: &ServerShared, params: &Value) {
    let Some(uri) = params.get("uri").and_then(Value::as_str) else {
        return;
    };
    let Some(path) = uri_to_path(uri) else {
        return;
    };

    let version = params.get("version").and_then(Value::as_i64);
    let diagnostics = params
        .get("diagnostics")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| parse_diagnostic(&path, item))
                .collect()
        })
        .unwrap_or_default();

    shared.diagnostics.write().await.insert(
        path,
        DiagnosticEntry {
            version,
            diagnostics,
        },
    );
}

fn parse_diagnostic(path: &Path, value: &Value) -> Option<FileDiagnostic> {
    let start = value.get("range")?.get("start")?;
    let line = u32::try_from(start.get("line")?.as_u64()?)
        .ok()?
        .checked_add(1)?;
    let column = u32::try_from(start.get("character")?.as_u64()?)
        .ok()?
        .checked_add(1)?;
    let severity =
        DiagnosticSeverity::from_lsp(value.get("severity").and_then(Value::as_i64).unwrap_or(1));
    let message = value
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let source = value
        .get("source")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let code = value.get("code").and_then(code_to_string);

    Some(FileDiagnostic {
        path: path.to_path_buf(),
        line,
        column,
        severity,
        message,
        source,
        code,
    })
}

fn code_to_string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Null => None,
        other => Some(other.to_string()),
    }
}

fn hover_text(value: &Value) -> String {
    value
        .get("contents")
        .map_or_else(String::new, flatten_contents)
}

fn flatten_contents(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .map(flatten_contents)
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Object(map) => {
            if let Some(text) = map.get("value").and_then(Value::as_str) {
                text.to_owned()
            } else if let Some(contents) = map.get("contents") {
                flatten_contents(contents)
            } else {
                String::new()
            }
        }
        _ => String::new(),
    }
}

fn parse_locations(value: &Value) -> Vec<Location> {
    match value {
        Value::Array(items) => items.iter().filter_map(parse_location).collect(),
        Value::Object(_) => parse_location(value).into_iter().collect(),
        _ => Vec::new(),
    }
}

fn parse_location(value: &Value) -> Option<Location> {
    let object = value.as_object()?;
    let (uri, range) = if let Some(uri) = object.get("uri") {
        (uri.as_str()?, object.get("range")?)
    } else {
        (
            object.get("targetUri")?.as_str()?,
            object
                .get("targetSelectionRange")
                .or_else(|| object.get("targetRange"))?,
        )
    };

    if !uri.starts_with("file://") {
        return None;
    }

    let path = uri_to_path(uri)?;
    let start = range.get("start")?;
    let line = u32::try_from(start.get("line")?.as_u64()?)
        .ok()?
        .checked_add(1)?;
    let column = u32::try_from(start.get("character")?.as_u64()?)
        .ok()?
        .checked_add(1)?;

    Some(Location { path, line, column })
}

fn position_params(path: &Path, line: u32, character: u32) -> Value {
    json!({
        "textDocument": { "uri": path_to_uri(path) },
        "position": {
            "line": line.saturating_sub(1),
            "character": character.saturating_sub(1)
        }
    })
}

fn language_id(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    match extension.as_str() {
        "rs" => "rust",
        "ts" => "typescript",
        "tsx" => "typescriptreact",
        "js" => "javascript",
        "jsx" => "javascriptreact",
        "py" => "python",
        "go" => "go",
        "c" => "c",
        "h" => "c",
        "cc" | "cpp" | "cxx" => "cpp",
        "hpp" | "hh" | "hxx" => "cpp",
        _ => "plaintext",
    }
}

fn find_executable(program: &str) -> Option<PathBuf> {
    if program.is_empty() {
        return None;
    }

    let path = Path::new(program);
    if path.is_absolute() || path.components().count() > 1 {
        return is_executable(path).then(|| path.to_path_buf());
    }

    let paths = std::env::var_os("PATH")?;
    for directory in std::env::split_paths(&paths) {
        let candidate = directory.join(program);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }

    None
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }

    #[cfg(not(unix))]
    {
        true
    }
}

fn absolutize(path: PathBuf) -> PathBuf {
    if path.is_absolute() {
        return path;
    }
    match std::env::current_dir() {
        Ok(cwd) => cwd.join(path),
        Err(_) => path,
    }
}

/// Resolve symlinks when the path exists so server URIs and diagnostic keys
/// agree on macOS, where `/var` is a symlink to `/private/var`.
fn canonicalize_if_possible(path: PathBuf) -> PathBuf {
    std::fs::canonicalize(&path).unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flattens_hover_markup_and_marked_strings() {
        assert_eq!(
            hover_text(&json!({
                "contents": { "kind": "markdown", "value": "**answer**" }
            })),
            "**answer**"
        );
        assert_eq!(
            hover_text(&json!({
                "contents": [
                    { "language": "rust", "value": "fn f()" },
                    "second"
                ]
            })),
            "fn f()\nsecond"
        );
    }

    #[test]
    fn parses_location_and_location_link() {
        let locations = parse_locations(&json!([
            {
                "uri": "file:///tmp/a.rs",
                "range": { "start": { "line": 2, "character": 4 } }
            },
            {
                "targetUri": "file:///tmp/b%20c.rs",
                "targetSelectionRange": { "start": { "line": 0, "character": 0 } },
                "targetRange": { "start": { "line": 9, "character": 9 } }
            },
            {
                "uri": "https://example.com/c.rs",
                "range": { "start": { "line": 0, "character": 0 } }
            }
        ]));

        assert_eq!(locations.len(), 2);
        assert_eq!(locations[0].path, PathBuf::from("/tmp/a.rs"));
        assert_eq!((locations[0].line, locations[0].column), (3, 5));
        assert_eq!(locations[1].path, PathBuf::from("/tmp/b c.rs"));
        assert_eq!((locations[1].line, locations[1].column), (1, 1));
    }

    #[test]
    fn derives_language_ids_from_extensions() {
        assert_eq!(language_id(Path::new("a.rs")), "rust");
        assert_eq!(language_id(Path::new("a.tsx")), "typescriptreact");
        assert_eq!(language_id(Path::new("a.unknown")), "plaintext");
    }

    #[test]
    fn finds_executables_on_path() {
        assert!(find_executable("").is_none());
        assert!(find_executable("definitely-not-a-real-lsp-binary").is_none());
    }
}
