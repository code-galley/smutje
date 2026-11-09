// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shared child-process execution with timeout and output truncation.

use std::{process::Stdio, time::Duration};

use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Command,
};

use crate::{ExecOutput, SandboxError};

/// Runs a prepared command, killing it when `timeout` elapses.
pub(crate) async fn run_command(
    mut command: Command,
    timeout: Duration,
    max_output_bytes: usize,
) -> Result<ExecOutput, SandboxError> {
    command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = command
        .spawn()
        .map_err(|error| SandboxError::Spawn(error.to_string()))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| SandboxError::Spawn("failed to capture stdout".to_owned()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| SandboxError::Spawn("failed to capture stderr".to_owned()))?;

    let stdout_task = tokio::spawn(read_capped(stdout, max_output_bytes));
    let stderr_task = tokio::spawn(read_capped(stderr, max_output_bytes));

    let wait_result = tokio::time::timeout(timeout, child.wait()).await;
    let (exit_code, timed_out) = match wait_result {
        Ok(Ok(status)) => (status.code(), false),
        Ok(Err(error)) => return Err(SandboxError::Io(error)),
        Err(_elapsed) => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            (None, true)
        }
    };

    let (stdout, stdout_truncated) = join_reader(stdout_task).await?;
    let (stderr, stderr_truncated) = join_reader(stderr_task).await?;

    Ok(ExecOutput {
        stdout,
        stderr,
        exit_code,
        timed_out,
        truncated: stdout_truncated || stderr_truncated,
    })
}

async fn join_reader(
    task: tokio::task::JoinHandle<std::io::Result<(String, bool)>>,
) -> Result<(String, bool), SandboxError> {
    task.await
        .map_err(|error| SandboxError::Other(error.to_string()))?
        .map_err(SandboxError::Io)
}

/// Reads a stream to EOF while retaining at most `cap` bytes.
async fn read_capped<R>(mut reader: R, cap: usize) -> std::io::Result<(String, bool)>
where
    R: AsyncRead + Unpin,
{
    let mut collected = Vec::new();
    let mut truncated = false;
    let mut buffer = [0_u8; 8192];

    loop {
        let read = reader.read(&mut buffer).await?;
        if read == 0 {
            break;
        }

        if collected.len() < cap {
            let remaining = cap - collected.len();
            let take = remaining.min(read);
            collected.extend_from_slice(&buffer[..take]);
            if take < read {
                truncated = true;
            }
        } else {
            truncated = true;
        }
    }

    Ok((String::from_utf8_lossy(&collected).into_owned(), truncated))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn truncates_and_drains_stream() {
        let mut command = Command::new("sh");
        command.arg("-c").arg("printf abcdefghij");
        let output = run_command(command, Duration::from_secs(5), 4)
            .await
            .unwrap();
        assert_eq!(output.stdout, "abcd");
        assert!(output.truncated);
    }
}
