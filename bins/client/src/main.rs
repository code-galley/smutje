// SPDX-License-Identifier: AGPL-3.0-or-later
//! Smutje client: one egui/eframe codebase for desktop and the browser.

#![forbid(unsafe_code)]

mod api;
mod app;
mod components;
mod editor_util;
mod live;
mod platform;
mod reducer;
mod state;
mod task;
mod theme;
mod ui_context;
mod ui_editor;
mod ui_login;
mod ui_main;
mod ui_session;
mod ui_settings;
mod ui_terminal;

use app::ClientApp;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([420.0, 540.0])
            .with_title("Smutje"),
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
