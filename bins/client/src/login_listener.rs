// SPDX-License-Identifier: AGPL-3.0-or-later
//! A one-shot loopback listener for native sign-in.
//!
//! On the web the identity provider redirects the page itself, so the client
//! reads `login_code` from its own URL. A desktop app has no page of its own, so
//! it does what RFC 8252 recommends: binds a loopback port, hands that URL to the
//! server as `app_redirect`, opens the system browser, and receives the
//! one-time code on the loopback socket. The server already permits loopback
//! redirects without configuration.
//!
//! One listener serves one sign-in attempt: it stops after the first code, on
//! drop, or after [`DEADLINE`]. A code is single-use and short-lived (the server
//! keeps it for 120 s), so accepting the first request that carries one is safe.

use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

/// How long a sign-in attempt may wait for the browser.
const DEADLINE: Duration = Duration::from_secs(300);

/// A loopback socket waiting for one `login_code` callback.
pub struct LoginListener {
    redirect: String,
    code: Receiver<Result<String, String>>,
    stop: Arc<AtomicBool>,
}

impl LoginListener {
    /// Binds an ephemeral loopback port and starts waiting for the callback.
    pub fn start() -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        let (sender, code) = mpsc::channel();
        thread::spawn(move || {
            let deadline = Instant::now() + DEADLINE;
            loop {
                if thread_stop.load(Ordering::Relaxed) {
                    return;
                }
                if Instant::now() > deadline {
                    let _ = sender.send(Err("Sign-in timed out. Try again.".to_owned()));
                    return;
                }
                match listener.accept() {
                    Ok((mut socket, _)) => {
                        let _ = socket.set_nonblocking(false);
                        let _ = socket.set_read_timeout(Some(Duration::from_secs(2)));
                        let mut buffer = [0_u8; 4096];
                        let read = socket.read(&mut buffer).unwrap_or(0);
                        let request = String::from_utf8_lossy(&buffer[..read]);
                        let found = login_code_from_request(&request);
                        let body = if found.is_some() {
                            "<p>Signed in. You can close this tab and return to Smutje.</p>"
                        } else {
                            "<p>This page is not a Smutje sign-in callback.</p>"
                        };
                        let response = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\
                             Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                        let _ = socket.write_all(response.as_bytes());
                        if let Some(code) = found {
                            let _ = sender.send(Ok(code));
                            return;
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(50));
                    }
                    Err(error) => {
                        let _ = sender.send(Err(format!("Sign-in listener failed: {error}")));
                        return;
                    }
                }
            }
        });
        Ok(Self {
            redirect: format!("http://127.0.0.1:{port}/"),
            code,
            stop,
        })
    }

    /// The `app_redirect` to hand to the server for this attempt.
    #[must_use]
    pub fn redirect(&self) -> String {
        self.redirect.clone()
    }

    /// Returns the code once the browser comes back, and `None` before that.
    #[must_use]
    pub fn poll(&self) -> Option<Result<String, String>> {
        match self.code.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(Err("The sign-in listener stopped unexpectedly.".to_owned()))
            }
        }
    }
}

impl Drop for LoginListener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The `login_code` in a raw HTTP request line, if there is one.
///
/// Split out because it is the one part worth testing without a browser: the
/// request is `GET /?login_code=…&state=… HTTP/1.1`.
#[must_use]
pub fn login_code_from_request(request: &str) -> Option<String> {
    let target = request.lines().next()?.split_whitespace().nth(1)?;
    let url = url::Url::parse(&format!("http://127.0.0.1{target}")).ok()?;
    url.query_pairs()
        .find(|(key, _)| key == "login_code")
        .map(|(_, value)| value.into_owned())
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    use super::{LoginListener, login_code_from_request};

    #[test]
    fn a_login_code_is_read_from_the_request_line() {
        assert_eq!(
            login_code_from_request(
                "GET /?login_code=abc123&state=xyz HTTP/1.1\r\nHost: x\r\n\r\n"
            ),
            Some("abc123".to_owned())
        );
        assert_eq!(
            login_code_from_request("GET /callback?state=xyz HTTP/1.1\r\n\r\n"),
            None
        );
        assert_eq!(login_code_from_request(""), None);
    }

    #[test]
    fn the_listener_receives_a_code_and_answers_the_browser() {
        let listener = LoginListener::start().expect("bind a loopback port");
        let redirect = listener.redirect();
        assert!(redirect.starts_with("http://127.0.0.1:"), "{redirect}");
        let port: u16 = redirect
            .trim_start_matches("http://127.0.0.1:")
            .trim_end_matches('/')
            .parse()
            .expect("the port");

        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        stream
            .write_all(b"GET /?login_code=one-time HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
            .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
        assert!(response.contains("Signed in"), "{response}");

        for _ in 0..40 {
            if let Some(result) = listener.poll() {
                assert_eq!(result.as_deref(), Ok("one-time"));
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!("the listener did not deliver the code");
    }
}
