// SPDX-License-Identifier: AGPL-3.0-or-later
//! Small platform shims.
//!
//! Only browser-specific glue lives behind `cfg(target_arch = "wasm32")`.
//! Everything else is shared: the UI, the API client, and the event reducer.

use smutje_protocol::Platform;

use crate::api::DEFAULT_SERVER;

/// Returns the platform this client reports to the server.
#[must_use]
pub const fn platform() -> Platform {
    #[cfg(target_arch = "wasm32")]
    {
        Platform::Web
    }
    #[cfg(all(not(target_arch = "wasm32"), target_os = "macos"))]
    {
        Platform::Macos
    }
    #[cfg(all(not(target_arch = "wasm32"), target_os = "linux"))]
    {
        Platform::Linux
    }
    #[cfg(all(not(target_arch = "wasm32"), target_os = "windows"))]
    {
        Platform::Windows
    }
    #[cfg(all(not(target_arch = "wasm32"), target_os = "android"))]
    {
        Platform::Android
    }
    #[cfg(all(not(target_arch = "wasm32"), target_os = "ios"))]
    {
        Platform::Ios
    }
    #[cfg(all(
        not(target_arch = "wasm32"),
        not(any(
            target_os = "macos",
            target_os = "linux",
            target_os = "windows",
            target_os = "android",
            target_os = "ios"
        ))
    ))]
    {
        Platform::Unknown
    }
}

/// Human readable platform name for device registration and the status bar.
#[must_use]
pub const fn platform_label() -> &'static str {
    match platform() {
        Platform::Macos => "macOS",
        Platform::Linux => "Linux",
        Platform::Windows => "Windows",
        Platform::Android => "Android",
        Platform::Ios => "iOS",
        Platform::Web => "web",
        Platform::Server => "server",
        Platform::Unknown => "unknown",
    }
}

/// Default device name shown in the device registry.
#[must_use]
pub fn default_device_name() -> String {
    match platform() {
        Platform::Web => "Web browser".to_owned(),
        other => format!("{} desktop", platform_label_for(other)),
    }
}

fn platform_label_for(platform: Platform) -> &'static str {
    match platform {
        Platform::Macos => "macOS",
        Platform::Linux => "Linux",
        Platform::Windows => "Windows",
        Platform::Android => "Android",
        Platform::Ios => "iOS",
        Platform::Web => "Web",
        Platform::Server => "Server",
        Platform::Unknown => "Unknown",
    }
}

/// Default server URL: the page origin on the web, localhost on native.
#[must_use]
pub fn default_server_url() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(origin) = current_origin()
            && (origin.starts_with("http://") || origin.starts_with("https://"))
        {
            return origin;
        }
    }
    DEFAULT_SERVER.to_owned()
}

/// Origin of the page the client is served from, if any.
#[must_use]
#[cfg(target_arch = "wasm32")]
pub fn current_origin() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let window = web_sys::window()?;
        let location = window.location();
        location.origin().ok()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

/// URL the identity provider should redirect back to.
///
/// Web only: the native client binds a loopback listener instead
/// (`crate::login_listener`).
#[cfg(target_arch = "wasm32")]
#[must_use]
pub fn app_redirect() -> Option<String> {
    current_origin().map(|origin| format!("{}/", origin.trim_end_matches('/')))
}

/// Opens an authorization URL in the platform browser.
pub fn open_auth(url: &str) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    {
        let window = web_sys::window().ok_or_else(|| "no browser window".to_owned())?;
        window
            .location()
            .assign(url)
            .map_err(|_| "the browser refused the sign-in redirect".to_owned())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        webbrowser::open(url)
            .map(|_| ())
            .map_err(|error| format!("could not open the browser: {error}"))
    }
}

/// Reads and removes the one-time `login_code` query parameter on the web.
///
/// Returns `None` on native and when the parameter is absent.
#[must_use]
pub fn take_login_code() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let window = web_sys::window()?;
        let location = window.location();
        let href = location.href().ok()?;
        let url = url::Url::parse(&href).ok()?;
        let mut code = None;
        let remaining: Vec<(String, String)> = url
            .query_pairs()
            .filter_map(|(key, value)| {
                if key == "login_code" {
                    code = Some(value.into_owned());
                    None
                } else {
                    Some((key.into_owned(), value.into_owned()))
                }
            })
            .collect();

        if code.is_none() {
            return None;
        }

        if let Ok(mut clean) = url::Url::parse(&href) {
            clean.set_query(None);
            if !remaining.is_empty() {
                clean.query_pairs_mut().extend_pairs(remaining);
            }
            if let Ok(history) = window.history() {
                let _ = history.replace_state_with_url(
                    &wasm_bindgen::JsValue::NULL,
                    "",
                    Some(clean.as_str()),
                );
            }
        }
        code
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}
