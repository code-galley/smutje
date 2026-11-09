// SPDX-License-Identifier: AGPL-3.0-or-later
//! Transports: stdio child processes and streamable HTTP.

use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    },
    time::Duration,
};

use futures_util::StreamExt;
use reqwest::{
    Response as HttpResponse,
    header::{ACCEPT, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue},
};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStderr, ChildStdin, ChildStdout, Command},
    sync::{Mutex, oneshot},
};
use tracing::warn;

use crate::{error::McpError, jsonrpc, sse::SseParser};

type PendingMap = Arc<Mutex<HashMap<i64, oneshot::Sender<Value>>>>;

const SESSION_HEADER: &str = "Mcp-Session-Id";
const CLOSED_CODE: i64 = -32000;

/// A connected transport.
pub(crate) enum Backend {
    /// Newline-delimited JSON-RPC over a child process's stdio.
    Stdio(StdioBackend),
    /// Streamable HTTP POST requests.
    Http(HttpBackend),
}

impl Backend {
    /// Sends a request and waits for the matching response.
    pub(crate) async fn request(
        &self,
        server: &str,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, McpError> {
        match self {
            Self::Stdio(backend) => backend.request(server, method, params, timeout).await,
            Self::Http(backend) => backend.request(server, method, params, timeout).await,
        }
    }

    /// Sends a notification. Servers must not answer these.
    pub(crate) async fn notify(
        &self,
        server: &str,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<(), McpError> {
        match self {
            Self::Stdio(backend) => backend.notify(server, method, params).await,
            Self::Http(backend) => backend.notify(server, method, params, timeout).await,
        }
    }
}

/// Child process transport.
pub(crate) struct StdioBackend {
    stdin: Arc<Mutex<ChildStdin>>,
    pending: PendingMap,
    next_id: AtomicI64,
    // Keeping the child alive keeps `kill_on_drop` armed and reaps it on drop.
    _child: Mutex<Child>,
}

impl StdioBackend {
    /// Spawns the process and starts the stdout/stderr readers.
    pub(crate) async fn spawn(
        name: &str,
        command: Vec<String>,
        environment: BTreeMap<String, String>,
        cwd: Option<PathBuf>,
    ) -> Result<Self, McpError> {
        let (program, args) = command.split_first().ok_or_else(|| McpError::Config {
            server: name.to_owned(),
            message: "local server `command` is empty".to_owned(),
        })?;

        let mut cmd = Command::new(program);
        cmd.args(args);
        if !environment.is_empty() {
            cmd.envs(&environment);
        }
        if let Some(cwd) = cwd.as_ref() {
            cmd.current_dir(cwd);
        }
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = cmd.spawn().map_err(|source| McpError::Spawn {
            server: name.to_owned(),
            source,
        })?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| missing_pipe(name, "stdin"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| missing_pipe(name, "stdout"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| missing_pipe(name, "stderr"))?;

        let stdin = Arc::new(Mutex::new(stdin));
        let pending: PendingMap = Arc::new(Mutex::new(HashMap::new()));

        tokio::spawn(forward_stderr(name.to_owned(), stderr));
        tokio::spawn(read_stdout(
            name.to_owned(),
            stdout,
            Arc::clone(&stdin),
            Arc::clone(&pending),
        ));

        Ok(Self {
            stdin,
            pending,
            next_id: AtomicI64::new(1),
            _child: Mutex::new(child),
        })
    }

    async fn request(
        &self,
        server: &str,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, McpError> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (sender, receiver) = oneshot::channel();
        self.pending.lock().await.insert(id, sender);

        let payload = json!({
            "jsonrpc": jsonrpc::VERSION,
            "id": id,
            "method": method,
            "params": params,
        });
        if let Err(error) = self.write(&payload).await {
            self.pending.lock().await.remove(&id);
            return Err(error);
        }

        match tokio::time::timeout(timeout, receiver).await {
            Ok(Ok(value)) => parse_result(server, value),
            Ok(Err(_)) => {
                self.pending.lock().await.remove(&id);
                Err(McpError::Closed {
                    server: server.to_owned(),
                })
            }
            Err(_) => {
                self.pending.lock().await.remove(&id);
                Err(McpError::Timeout { id, timeout })
            }
        }
    }

    async fn notify(&self, _server: &str, method: &str, params: Value) -> Result<(), McpError> {
        let payload = json!({
            "jsonrpc": jsonrpc::VERSION,
            "method": method,
            "params": params,
        });
        self.write(&payload).await
    }

    async fn write(&self, value: &Value) -> Result<(), McpError> {
        let mut line = serde_json::to_string(value)?;
        line.push('\n');
        let mut stdin = self.stdin.lock().await;
        stdin.write_all(line.as_bytes()).await?;
        stdin.flush().await?;
        Ok(())
    }
}

/// Streamable HTTP transport (JSON or SSE responses).
pub(crate) struct HttpBackend {
    client: reqwest::Client,
    url: String,
    headers: HeaderMap,
    session_id: Mutex<Option<String>>,
    next_id: AtomicI64,
}

impl HttpBackend {
    /// Builds the HTTP client and validates configured headers.
    pub(crate) fn new(
        server: &str,
        url: String,
        headers: BTreeMap<String, String>,
    ) -> Result<Self, McpError> {
        let mut header_map = HeaderMap::new();
        for (key, value) in headers {
            let name =
                HeaderName::from_bytes(key.as_bytes()).map_err(|error| McpError::Config {
                    server: server.to_owned(),
                    message: format!("invalid header name `{key}`: {error}"),
                })?;
            let value = HeaderValue::from_str(&value).map_err(|error| McpError::Config {
                server: server.to_owned(),
                message: format!("invalid value for header `{key}`: {error}"),
            })?;
            header_map.insert(name, value);
        }

        let client = reqwest::Client::builder()
            .build()
            .map_err(|error| McpError::Transport {
                server: server.to_owned(),
                message: format!("failed to build HTTP client: {error}"),
            })?;

        Ok(Self {
            client,
            url,
            headers: header_map,
            session_id: Mutex::new(None),
            next_id: AtomicI64::new(1),
        })
    }

    async fn request(
        &self,
        server: &str,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, McpError> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let payload = json!({
            "jsonrpc": jsonrpc::VERSION,
            "id": id,
            "method": method,
            "params": params,
        });

        let response = self.post(server, &payload, timeout).await?;
        self.capture_session(&response).await;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(McpError::Http {
                status: status.as_u16(),
                body: truncate(body),
            });
        }

        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned();

        if content_type.starts_with("text/event-stream") {
            self.read_sse(server, id, response).await
        } else {
            let value = response
                .json::<Value>()
                .await
                .map_err(|error| McpError::Transport {
                    server: server.to_owned(),
                    message: format!("invalid JSON response: {error}"),
                })?;
            parse_result(server, value)
        }
    }

    async fn notify(
        &self,
        server: &str,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<(), McpError> {
        let payload = json!({
            "jsonrpc": jsonrpc::VERSION,
            "method": method,
            "params": params,
        });
        let response = self.post(server, &payload, timeout).await?;
        self.capture_session(&response).await;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(McpError::Http {
                status: status.as_u16(),
                body: truncate(body),
            });
        }
        Ok(())
    }

    async fn post(
        &self,
        server: &str,
        payload: &Value,
        timeout: Duration,
    ) -> Result<HttpResponse, McpError> {
        let mut request = self
            .client
            .post(&self.url)
            .header(ACCEPT, "application/json, text/event-stream")
            .header(CONTENT_TYPE, "application/json")
            .json(payload)
            .timeout(timeout);

        for (name, value) in &self.headers {
            request = request.header(name.clone(), value.clone());
        }
        if let Some(session) = self.session_id.lock().await.clone() {
            request = request.header(SESSION_HEADER, session);
        }

        request.send().await.map_err(|error| McpError::Transport {
            server: server.to_owned(),
            message: error.to_string(),
        })
    }

    async fn capture_session(&self, response: &HttpResponse) {
        if let Some(value) = response
            .headers()
            .get(SESSION_HEADER)
            .and_then(|value| value.to_str().ok())
        {
            *self.session_id.lock().await = Some(value.to_owned());
        }
    }

    async fn read_sse(
        &self,
        server: &str,
        id: i64,
        response: HttpResponse,
    ) -> Result<Value, McpError> {
        let mut stream = response.bytes_stream();
        let mut parser = SseParser::new();

        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|error| McpError::Transport {
                server: server.to_owned(),
                message: error.to_string(),
            })?;
            let text = String::from_utf8_lossy(&chunk);
            for data in parser.push(&text) {
                let Ok(value) = serde_json::from_str::<Value>(&data) else {
                    continue;
                };
                if value.get("id").and_then(Value::as_i64) == Some(id) {
                    return parse_result(server, value);
                }
            }
        }

        Err(McpError::Transport {
            server: server.to_owned(),
            message: format!("event stream closed before response {id}"),
        })
    }
}

fn parse_result(server: &str, value: Value) -> Result<Value, McpError> {
    let response = jsonrpc::Response::parse(&value).ok_or_else(|| McpError::Transport {
        server: server.to_owned(),
        message: "malformed JSON-RPC response".to_owned(),
    })?;
    response.into_result().map_err(|error| McpError::Rpc {
        server: server.to_owned(),
        code: error.code,
        message: error.message,
    })
}

async fn read_stdout(
    server: String,
    stdout: ChildStdout,
    stdin: Arc<Mutex<ChildStdin>>,
    pending: PendingMap,
) {
    let mut lines = BufReader::new(stdout).lines();
    loop {
        match lines.next_line().await {
            Ok(Some(line)) => {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                let value: Value = match serde_json::from_str(line) {
                    Ok(value) => value,
                    Err(error) => {
                        warn!(server = %server, %error, "invalid JSON from MCP server");
                        continue;
                    }
                };

                if let Some(method) = value.get("method").and_then(Value::as_str) {
                    if let Some(id) = value.get("id") {
                        let response = if method == "ping" {
                            jsonrpc::success_value(id.clone(), json!({}))
                        } else {
                            jsonrpc::error_value(
                                id.clone(),
                                jsonrpc::METHOD_NOT_FOUND,
                                "method not found",
                            )
                        };
                        write_line(&server, &stdin, &response).await;
                    }
                    // Requests from the server are answered above; notifications
                    // carry no id and are ignored.
                    continue;
                }

                if let Some(id) = value.get("id").and_then(Value::as_i64)
                    && let Some(sender) = pending.lock().await.remove(&id)
                {
                    let _ = sender.send(value);
                }
            }
            Ok(None) => break,
            Err(error) => {
                warn!(server = %server, %error, "failed reading from MCP server");
                break;
            }
        }
    }

    // Fail every outstanding request instead of letting each one wait for its
    // own timeout after the child has gone away.
    let mut pending = pending.lock().await;
    for (_, sender) in pending.drain() {
        let _ = sender.send(json!({
            "jsonrpc": jsonrpc::VERSION,
            "error": {"code": CLOSED_CODE, "message": "MCP connection closed"}
        }));
    }
}

async fn forward_stderr(server: String, stderr: ChildStderr) {
    let mut lines = BufReader::new(stderr).lines();
    loop {
        match lines.next_line().await {
            Ok(Some(line)) => warn!(server = %server, line = %line, "MCP server stderr"),
            Ok(None) => break,
            Err(error) => {
                warn!(server = %server, %error, "failed reading MCP server stderr");
                break;
            }
        }
    }
}

async fn write_line(server: &str, stdin: &Arc<Mutex<ChildStdin>>, value: &Value) {
    let Ok(mut line) = serde_json::to_string(value) else {
        return;
    };
    line.push('\n');
    let mut guard = stdin.lock().await;
    if let Err(error) = guard.write_all(line.as_bytes()).await {
        warn!(server = %server, %error, "failed writing to MCP server");
    } else if let Err(error) = guard.flush().await {
        warn!(server = %server, %error, "failed flushing MCP server stdin");
    }
}

fn missing_pipe(server: &str, pipe: &str) -> McpError {
    McpError::Transport {
        server: server.to_owned(),
        message: format!("child process has no {pipe} pipe"),
    }
}

fn truncate(body: String) -> String {
    const LIMIT: usize = 2_000;
    if body.len() <= LIMIT {
        return body;
    }
    let mut truncated = body;
    // Truncating on a UTF-8 boundary keeps the error printable.
    let mut end = LIMIT;
    while !truncated.is_char_boundary(end) {
        end -= 1;
    }
    truncated.truncate(end);
    truncated.push('…');
    truncated
}
