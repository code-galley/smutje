// SPDX-License-Identifier: AGPL-3.0-or-later
//! Native pseudo-terminal sessions.
//!
//! This module is compiled only for non-wasm targets. It owns no sandbox
//! policy: callers build the command from the sandbox's
//! `interactive_command()` and pass it in a [`PtySpec`].

use std::{collections::BTreeMap, io::Write as _, path::PathBuf, sync::Mutex, thread::JoinHandle};

use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use tokio::sync::mpsc::{Receiver, Sender, channel};

use crate::TerminalError;

/// Describes the program to run inside a new PTY.
#[derive(Debug, Clone)]
pub struct PtySpec {
    /// Program to execute, for example `sh` or `podman`.
    pub program: String,
    /// Arguments passed to the program.
    pub args: Vec<String>,
    /// Working directory for the child process.
    pub cwd: Option<PathBuf>,
    /// Extra environment variables for the child process.
    pub env: BTreeMap<String, String>,
    /// Initial columns.
    pub cols: u16,
    /// Initial rows.
    pub rows: u16,
}

/// A spawned PTY with an output stream, writer, and child handle.
pub struct PtyTerminal {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn std::io::Write + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    reader: Option<JoinHandle<()>>,
    output: Mutex<Option<Receiver<Vec<u8>>>>,
}

impl PtyTerminal {
    /// Opens a PTY and spawns `spec.program` inside it.
    ///
    /// `TERM=xterm-256color` and `COLORTERM=truecolor` are set before
    /// `spec.env`, so callers can still override them explicitly.
    pub fn spawn(spec: PtySpec) -> Result<Self, TerminalError> {
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: spec.rows,
                cols: spec.cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|error| TerminalError::Spawn(error.to_string()))?;

        let mut command = CommandBuilder::new(&spec.program);
        command.args(&spec.args);
        if let Some(cwd) = &spec.cwd {
            command.cwd(cwd);
        }
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        for (key, value) in &spec.env {
            command.env(key, value);
        }

        let child = pair
            .slave
            .spawn_command(command)
            .map_err(|error| TerminalError::Spawn(error.to_string()))?;
        drop(pair.slave);

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|error| TerminalError::Spawn(error.to_string()))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|error| TerminalError::Spawn(error.to_string()))?;

        let (sender, receiver) = channel(1024);
        let reader = std::thread::Builder::new()
            .name("smutje-pty-reader".to_owned())
            .spawn(move || pump(&mut reader, &sender))
            .map_err(|error| TerminalError::Spawn(error.to_string()))?;

        Ok(Self {
            master: pair.master,
            writer,
            child,
            reader: Some(reader),
            output: Mutex::new(Some(receiver)),
        })
    }

    /// Writes raw bytes (keystrokes or paste) to the PTY.
    pub fn write(&mut self, bytes: &[u8]) -> Result<(), TerminalError> {
        self.writer.write_all(bytes).map_err(TerminalError::Io)?;
        self.writer.flush().map_err(TerminalError::Io)
    }

    /// Resizes the PTY and notifies the child.
    pub fn resize(&mut self, cols: u16, rows: u16) -> Result<(), TerminalError> {
        self.master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|error| TerminalError::Resize(error.to_string()))
    }

    /// Terminates the child process.
    pub fn kill(&mut self) -> Result<(), TerminalError> {
        self.child
            .kill()
            .map_err(|error| TerminalError::Kill(error.to_string()))
    }

    /// Takes the output stream of this PTY.
    ///
    /// A receiver can only be handed out once. Calling this again returns a
    /// disconnected receiver rather than panicking.
    pub fn output(&self) -> Receiver<Vec<u8>> {
        let taken = self.output.lock().ok().and_then(|mut slot| slot.take());
        taken.unwrap_or_else(|| {
            let (_sender, receiver) = channel(1);
            receiver
        })
    }

    /// Polls the child without blocking.
    ///
    /// Returns the exit code when the child has terminated, or `None` while
    /// it is still running.
    pub fn wait(&mut self) -> Option<i32> {
        match self.child.try_wait() {
            Ok(Some(status)) => Some(i32::try_from(status.exit_code()).unwrap_or(1)),
            _ => None,
        }
    }
}

impl Drop for PtyTerminal {
    fn drop(&mut self) {
        // Closing the master would eventually signal the child; killing is
        // explicit and immediate. The reader thread sees EOF once the PTY is
        // torn down and exits on its own.
        let _ = self.child.kill();
        if let Some(reader) = self.reader.take() {
            drop(reader);
        }
    }
}

fn pump(reader: &mut dyn std::io::Read, sender: &Sender<Vec<u8>>) {
    let mut buffer = [0_u8; 8192];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => {
                if sender.blocking_send(buffer[..read].to_vec()).is_err() {
                    break;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        process::Stdio,
        time::{Duration, Instant},
    };

    use super::*;

    fn shell_available() -> bool {
        std::process::Command::new("sh")
            .arg("-c")
            .arg("exit 0")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    #[cfg(unix)]
    #[test]
    fn spawns_shell_streams_output_and_exits() {
        if !shell_available() {
            eprintln!("skipping PTY test: sh is not available");
            return;
        }

        let mut terminal = PtyTerminal::spawn(PtySpec {
            program: "sh".to_owned(),
            args: Vec::new(),
            cwd: None,
            env: BTreeMap::new(),
            cols: 80,
            rows: 24,
        })
        .expect("spawn sh");

        // Adjacent shell quotes keep the literal "hello" out of the echoed
        // command line while the executed printf still prints it.
        terminal.write(b"printf 'hel''lo\\n'\n").expect("write");

        let mut output = terminal.output();
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut seen = Vec::new();
        while Instant::now() < deadline {
            while let Ok(chunk) = output.try_recv() {
                seen.extend(chunk);
            }
            if String::from_utf8_lossy(&seen).contains("hello") {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(
            String::from_utf8_lossy(&seen).contains("hello"),
            "did not see shell output: {:?}",
            String::from_utf8_lossy(&seen)
        );

        terminal.resize(40, 10).expect("resize");
        terminal.kill().expect("kill");

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut code = None;
        while Instant::now() < deadline {
            if let Some(exit) = terminal.wait() {
                code = Some(exit);
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(code.is_some(), "child did not exit after kill");
    }

    #[cfg(unix)]
    #[test]
    fn output_can_only_be_taken_once() {
        if !shell_available() {
            eprintln!("skipping PTY test: sh is not available");
            return;
        }

        let terminal = PtyTerminal::spawn(PtySpec {
            program: "sh".to_owned(),
            args: Vec::new(),
            cwd: None,
            env: BTreeMap::new(),
            cols: 80,
            rows: 24,
        })
        .expect("spawn sh");

        let _first = terminal.output();
        let _second = terminal.output();
    }
}
