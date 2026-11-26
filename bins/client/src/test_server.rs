// SPDX-License-Identifier: AGPL-3.0-or-later
//! A one-thread HTTP server for client tests.
//!
//! The provider routes are the first client feature whose *request body* is part
//! of its contract, so the tests have to read what actually went on the wire,
//! not just what state the UI ended in. This module records each request and
//! answers from a closure.
//!
//! It is deliberately tiny and synchronous: one connection at a time, a
//! `Connection: close` on every answer, and a stop flag for the thread. No test
//! needs keep-alive, and a non-blocking accept means `Drop` can always join.
#![allow(dead_code)]

use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

/// One request the server received.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Received {
    /// HTTP method, upper-case.
    pub method: String,
    /// Request target, e.g. `/api/v1/providers/local-llama`.
    pub path: String,
    /// Request body as UTF-8, empty when there was none.
    pub body: String,
}

impl Received {
    /// The body parsed as JSON.
    ///
    /// Panics with the raw body when it is not JSON, which is the failure a
    /// "sent the wrong thing" test wants to read.
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|error| panic!("body is not JSON ({error}): {:?}", self.body))
    }
}

/// What the handler answers.
pub struct Reply {
    /// HTTP status code.
    pub status: u16,
    /// Response body; sent as `application/json`.
    pub body: String,
}

impl Reply {
    /// A JSON answer.
    pub fn json(status: u16, body: impl Into<String>) -> Self {
        Self {
            status,
            body: body.into(),
        }
    }
}

/// A local HTTP server whose every request is recorded.
pub struct TestServer {
    base: String,
    received: Arc<Mutex<Vec<Received>>>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl TestServer {
    /// Starts a server on a free local port.
    ///
    /// The handler runs on the server thread, one request at a time, so it may
    /// count calls through its own captured state.
    pub fn start(handler: impl Fn(&Received) -> Reply + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind a local port");
        listener
            .set_nonblocking(true)
            .expect("make the listener non-blocking");
        let address = listener.local_addr().expect("read the local address");
        let received = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));

        let thread_received = Arc::clone(&received);
        let thread_stop = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            while !thread_stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut socket, _)) => {
                        // The listener is non-blocking so `Drop` can join; an
                        // accepted socket on macOS inherits that flag, which
                        // would make the first read return `WouldBlock` before
                        // the client's bytes arrive. Make the connection
                        // blocking again and let the read timeout bound it.
                        socket.set_nonblocking(false).ok();
                        socket.set_read_timeout(Some(Duration::from_secs(5))).ok();
                        let Some(request) = read_request(&mut socket) else {
                            continue;
                        };
                        thread_received
                            .lock()
                            .expect("request log")
                            .push(request.clone());
                        let reply = handler(&request);
                        write_reply(&mut socket, &reply);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(1));
                    }
                    Err(_) => break,
                }
            }
        });

        Self {
            base: format!("http://{address}"),
            received,
            stop,
            handle: Some(handle),
        }
    }

    /// The base URL to hand [`crate::api::Api::new`].
    pub fn base(&self) -> &str {
        &self.base
    }

    /// Every request received so far, in arrival order.
    pub fn received(&self) -> Vec<Received> {
        self.received.lock().expect("request log").clone()
    }

    /// How many requests match `method` and `path`.
    pub fn count(&self, method: &str, path: &str) -> usize {
        self.received()
            .iter()
            .filter(|request| request.method == method && request.path == path)
            .count()
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// Reads one HTTP request: the head, then `Content-Length` body bytes.
fn read_request(socket: &mut TcpStream) -> Option<Received> {
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 1024];
    let head_end = loop {
        let read = socket.read(&mut chunk).ok()?;
        if read == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(index) = find(&buffer, b"\r\n\r\n") {
            break index + 4;
        }
        if buffer.len() > 64 * 1024 {
            return None;
        }
    };

    let head = String::from_utf8_lossy(&buffer[..head_end]).to_string();
    let mut lines = head.split("\r\n");
    let request_line = lines.next()?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_owned();
    let path = parts.next()?.to_owned();

    let mut content_length = 0_usize;
    for line in lines {
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            content_length = value.trim().parse().unwrap_or(0);
        }
    }

    let mut body = buffer[head_end..].to_vec();
    while body.len() < content_length {
        let read = socket.read(&mut chunk).ok()?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
    }

    Some(Received {
        method,
        path,
        body: String::from_utf8_lossy(&body).to_string(),
    })
}

/// Writes one complete response and closes the connection.
fn write_reply(socket: &mut TcpStream, reply: &Reply) {
    let response = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{}",
        reply.status,
        reason(reply.status),
        reply.body.len(),
        reply.body
    );
    let _ = socket.write_all(response.as_bytes());
    let _ = socket.flush();
}

/// Finds `needle` in `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// The reason phrase for the statuses these tests use.
fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        409 => "Conflict",
        500 => "Internal Server Error",
        _ => "Unknown",
    }
}
