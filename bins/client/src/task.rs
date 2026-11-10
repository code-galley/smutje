// SPDX-License-Identifier: AGPL-3.0-or-later
//! Async task spawning shared by the native and web builds.
//!
//! Native runs a small multi-threaded tokio runtime; the browser uses
//! `wasm_bindgen_futures::spawn_local`. Both return a `poll_promise::Promise`
//! that the UI polls once per frame, so no UI code ever blocks.

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use std::{future::Future, sync::OnceLock};

    use poll_promise::Promise;
    use tokio::runtime::Runtime;

    static RUNTIME: OnceLock<Option<Runtime>> = OnceLock::new();

    /// Starts the shared runtime. Safe to call more than once.
    pub fn init() -> Result<(), String> {
        match RUNTIME.get_or_init(|| Runtime::new().ok()) {
            Some(_) => Ok(()),
            None => Err("could not start the async runtime".to_owned()),
        }
    }

    /// Spawns a future on the shared runtime.
    pub fn spawn<T: Send + 'static>(
        future: impl Future<Output = T> + Send + 'static,
    ) -> Option<Promise<T>> {
        let runtime = RUNTIME.get().and_then(Option::as_ref)?;
        let (sender, promise) = Promise::new();
        runtime.spawn(async move {
            sender.send(future.await);
        });
        Some(promise)
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use std::future::Future;

    use poll_promise::Promise;

    /// The browser needs no runtime setup.
    pub fn init() -> Result<(), String> {
        Ok(())
    }

    /// Spawns a future on the current browser event loop.
    pub fn spawn<T: Send + 'static>(
        future: impl Future<Output = T> + 'static,
    ) -> Option<Promise<T>> {
        let (sender, promise) = Promise::new();
        wasm_bindgen_futures::spawn_local(async move {
            sender.send(future.await);
        });
        Some(promise)
    }
}

pub use imp::{init, spawn};

/// Polls a promise slot and takes the value when it is ready.
///
/// Returns `None` while pending. A promise is never polled after it completed.
pub fn take_ready<T: Send + 'static>(slot: &mut Option<poll_promise::Promise<T>>) -> Option<T> {
    let ready = slot
        .as_ref()
        .is_some_and(|promise| promise.poll().is_ready());
    if !ready {
        return None;
    }
    let promise = slot.take()?;
    match promise.try_take() {
        Ok(value) => Some(value),
        Err(pending) => {
            *slot = Some(pending);
            None
        }
    }
}
