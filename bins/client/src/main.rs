// SPDX-License-Identifier: AGPL-3.0-or-later
//! Smutje client: one egui/eframe codebase for desktop and the browser.

#![forbid(unsafe_code)]

mod api;
mod app;
mod components;
mod editor_util;
#[cfg(not(target_arch = "wasm32"))]
mod executor;
mod live;
mod platform;
mod reducer;
mod state;
mod task;
mod theme;
mod ui;
mod ui_context;
mod ui_editor;
mod ui_executor;
mod ui_login;
mod ui_main;
mod ui_session;
mod ui_settings;
mod ui_terminal;

use app::ClientApp;

/// The Smutje avatar on its navy tile, embedded so the binary needs no asset
/// directory at runtime. 256 px is the largest size any desktop platform asks
/// for; window managers downscale it themselves.
#[cfg(not(target_arch = "wasm32"))]
const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/branding/smutje-app-icon-256.png");

/// Decode the embedded icon into the RGBA buffer eframe expects.
///
/// A broken icon must never stop the client from starting, so a decode failure
/// just means the platform default icon.
///
/// macOS ignores the window icon: there the Dock icon comes from the `.app`
/// bundle's `smutje.icns` (see `scripts/bundle-macos.sh`). Windows and X11 use
/// this one.
#[cfg(not(target_arch = "wasm32"))]
fn app_icon() -> Option<egui::IconData> {
    let image = image::load_from_memory(APP_ICON_PNG).ok()?.into_rgba8();
    let (width, height) = image.dimensions();
    Some(egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    // `--executor` runs the same executor role the settings switch starts,
    // without the window, so a headless machine can serve sessions.
    if std::env::args()
        .skip(1)
        .any(|argument| argument == "--executor")
    {
        let settings = executor::headless::ExecutorSettings::from_env().unwrap_or_else(|error| {
            eprintln!("smutje-client --executor: {error}");
            std::process::exit(2);
        });
        executor::headless::run(settings);
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([420.0, 540.0])
        .with_title("Smutje");
    if let Some(icon) = app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Smutje",
        options,
        Box::new(|cc| Ok(Box::new(ClientApp::new(cc)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast as _;

    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let Some(element) = document.get_element_by_id("smutje-canvas") else {
        return;
    };
    let Ok(canvas) = element.dyn_into::<web_sys::HtmlCanvasElement>() else {
        return;
    };

    let options = eframe::WebOptions {
        // WebGL2 is available in every target browser; wgpu needs WebGPU.
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    wasm_bindgen_futures::spawn_local(async move {
        let _ = eframe::WebRunner::new()
            .start(
                canvas,
                options,
                Box::new(|cc| Ok(Box::new(ClientApp::new(cc)))),
            )
            .await;
    });
}
