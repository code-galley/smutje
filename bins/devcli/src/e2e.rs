// SPDX-License-Identifier: AGPL-3.0-or-later
//! End-to-end flow: create project/session, post messages, and verify live
//! delivery plus replay correctness after a reconnect.

use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail, ensure};
use chrono::Utc;
use smutje_protocol::{Event, EventId, ServerMessage};
use tokio::time::timeout;
use uuid::Uuid;

use crate::{
    api::ApiClient,
    events::{events_at_or_before, find_message_event, message_created},
    url::session_ws_url,
    ws,
};

const E2E_TIMEOUT: Duration = Duration::from_secs(10);

/// Runs the end-to-end scenario and returns an error on any assertion failure.
pub async fn run(api: &ApiClient, base: &str, token: &str, name: Option<&str>) -> Result<()> {
    let millis = Utc::now().timestamp_millis();
    let project_name = name.map_or_else(|| format!("e2e-{millis}"), str::to_owned);

    let project = api
        .create_project(&project_name, Some("smutje-devcli end-to-end test"))
        .await
        .context("creating the e2e project")?;
    println!("e2e: created project {} ({project_name})", project.id);

    let title = format!("e2e session {millis}");
    let session = api
        .create_session(project.id, Some(&title))
        .await
        .context("creating the e2e session")?;
    println!("e2e: created session {} ({title})", session.id);

    let first_text = format!("e2e message one {}", Uuid::new_v4());
    let second_text = format!("e2e message two {}", Uuid::new_v4());

    // 2. Subscribe before posting so the first event cannot be missed.
    let ws_url = session_ws_url(base, session.id, token, EventId::new(0))?;
    let mut socket = ws::connect(&ws_url)
        .await
        .context("opening the websocket")?;

    // 3. Post the first message and wait for its live event.
    api.post_message(session.id, &first_text)
        .await
        .context("posting the first message")?;
    let first_event = await_message(&mut socket, &first_text, "first message").await?;
    let first_id = first_event.id;
    println!("e2e: first event id {first_id}");

    // 5. Close and resume from the first event id.
    ws::close(&mut socket)
        .await
        .context("closing the first websocket")?;
    drop(socket);

    let ws_url = session_ws_url(base, session.id, token, first_id)?;
    let mut socket = ws::connect(&ws_url)
        .await
        .context("reconnecting the websocket")?;

    // 6. Post the second message on the resumed connection.
    api.post_message(session.id, &second_text)
        .await
        .context("posting the second message")?;

    // 7. Wait for the second event, checking replay correctness as we go.
    let (second_event, seen) = await_second(&mut socket, &second_text, first_id, &first_text)
        .await
        .context("waiting for the second message after reconnect")?;
    ensure!(
        second_event.id > first_id,
        "second event id {} is not greater than the resume point {first_id}",
        second_event.id
    );

    let stale = events_at_or_before(&seen, first_id);
    ensure!(
        stale.is_empty(),
        "replay correctness violated: received event(s) at or before id {first_id}: {:?}",
        stale.iter().map(|event| event.id.get()).collect::<Vec<_>>()
    );
    ensure!(
        find_message_event(&seen, &first_text).is_none(),
        "the first message was replayed after reconnecting at id {first_id}"
    );

    ws::close(&mut socket)
        .await
        .context("closing the resumed websocket")?;

    println!(
        "e2e success: project {} session {} first_event {} second_event {}",
        project.id, session.id, first_id, second_event.id
    );
    Ok(())
}

async fn await_message(socket: &mut ws::SessionSocket, text: &str, what: &str) -> Result<Event> {
    let wait = async {
        loop {
            match ws::next_message(socket).await? {
                Some(ServerMessage::Event { event }) => {
                    if message_created(&event).is_some_and(|message| message.text() == text) {
                        return Ok(event);
                    }
                }
                Some(ServerMessage::Error { code, message }) => {
                    bail!("server error while waiting for the {what}: {code}: {message}");
                }
                Some(ServerMessage::Hello { .. }) => {
                    bail!("unexpected extra hello frame while waiting for the {what}");
                }
                None => bail!("websocket closed before the {what} event arrived"),
            }
        }
    };

    timeout(E2E_TIMEOUT, wait).await.map_err(|_| {
        anyhow!(
            "timed out after {}s waiting for the {what} event",
            E2E_TIMEOUT.as_secs()
        )
    })?
}

async fn await_second(
    socket: &mut ws::SessionSocket,
    text: &str,
    resume_after: EventId,
    first_text: &str,
) -> Result<(Event, Vec<Event>)> {
    let wait = async {
        let mut seen = Vec::new();
        loop {
            match ws::next_message(socket).await? {
                Some(ServerMessage::Event { event }) => {
                    ensure!(
                        event.id > resume_after,
                        "replay correctness violated: received event {} at or before the resume point {resume_after}",
                        event.id
                    );
                    if message_created(&event).is_some_and(|message| message.text() == first_text) {
                        bail!(
                            "the first message was replayed as event {} after resuming at {resume_after}",
                            event.id
                        );
                    }
                    seen.push(event.clone());
                    if message_created(&event).is_some_and(|message| message.text() == text) {
                        return Ok((event, seen));
                    }
                }
                Some(ServerMessage::Error { code, message }) => {
                    bail!("server error while waiting for the second message: {code}: {message}");
                }
                Some(ServerMessage::Hello { .. }) => {
                    bail!("unexpected extra hello frame while waiting for the second message");
                }
                None => bail!("websocket closed before the second message event arrived"),
            }
        }
    };

    timeout(E2E_TIMEOUT, wait).await.map_err(|_| {
        anyhow!(
            "timed out after {}s waiting for the second message event",
            E2E_TIMEOUT.as_secs()
        )
    })?
}
