// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cooperative cancellation for a running turn.
//!
//! The token is a flag plus a wake-up: the agent loop checks the flag at step
//! boundaries and races its provider stream against [`Cancellation::cancelled`]
//! so a cancel mid-stream stops promptly. Existing callers get a token that is
//! never cancelled, so `AgentLoop::new` and every test keep their behaviour.

use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::Notify;

/// A one-way "stop" signal shared by a turn's server task and the agent loop.
///
/// `Default` is never cancelled. Calling [`Cancellation::cancel`] is
/// idempotent; every waiter is woken even when the flag was already set.
#[derive(Debug, Default)]
pub struct Cancellation {
    cancelled: AtomicBool,
    notify: Notify,
}

impl Cancellation {
    /// Creates a token that has not been cancelled.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Signals cancellation and wakes every waiter.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        // `notify_waiters` only wakes futures registered *now*; the flag above
        // is what makes a later `cancelled()` return immediately, and the
        // `cancelled` implementation re-checks after registering. Together they
        // close the check-then-await race.
        self.notify.notify_waiters();
    }

    /// Whether cancellation has been signalled.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// Resolves when cancellation is signalled, or immediately when it already
    /// was. Safe to call repeatedly.
    pub async fn cancelled(&self) {
        loop {
            if self.is_cancelled() {
                return;
            }
            let notified = self.notify.notified();
            tokio::pin!(notified);
            // Register before the last check so a cancel between the first
            // check and the await cannot be lost.
            notified.as_mut().enable();
            if self.is_cancelled() {
                return;
            }
            notified.await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_token_is_not_cancelled() {
        let cancellation = Cancellation::new();
        assert!(!cancellation.is_cancelled());
    }

    #[test]
    fn cancelling_is_idempotent_and_sticky() {
        let cancellation = Cancellation::new();
        cancellation.cancel();
        cancellation.cancel();
        assert!(cancellation.is_cancelled());
    }

    #[tokio::test]
    async fn cancelled_returns_immediately_when_already_signalled() {
        let cancellation = Cancellation::new();
        cancellation.cancel();
        cancellation.cancelled().await;
    }

    #[tokio::test]
    async fn cancelled_wakes_on_a_later_cancel() {
        let cancellation = std::sync::Arc::new(Cancellation::new());
        let waiter = cancellation.clone();
        let handle = tokio::spawn(async move {
            waiter.cancelled().await;
        });

        // Let the waiter register before signalling.
        tokio::task::yield_now().await;
        cancellation.cancel();
        tokio::time::timeout(std::time::Duration::from_secs(1), handle)
            .await
            .expect("the waiter was not woken by cancel")
            .expect("the waiter task panicked");
    }
}
