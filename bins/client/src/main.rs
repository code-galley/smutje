// SPDX-License-Identifier: AGPL-3.0-or-later
//! Smutje client: one egui/eframe codebase for desktop and the browser.

#![forbid(unsafe_code)]

mod api;
mod app;
mod chat_stream;
mod editor_util;
#[cfg(not(target_arch = "wasm32"))]
mod executor;
mod live;
#[cfg(not(target_arch = "wasm32"))]
mod login_listener;
mod platform;
mod reducer;
// The route seam lands in plan 02-01 and its consumers — the shell dispatch
// and the panel mount — arrive in the rest of the wave. Until they do, the
// bin target legitimately has no caller for these items.
#[allow(dead_code)]
mod router;
mod state;
mod task;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod test_server;
mod theme;
mod ui;
mod ui_agent_chat;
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

/// Replace a device descriptor's requested limits with the adapter's own.
///
/// egui-wgpu's default descriptor asks for a 8192 px 2D texture so a depth
/// buffer can cover a 4K-plus surface. That is a hard failure on hardware
/// whose adapter tops out at 4096 (the Raspberry Pi's V3D, for example):
/// wgpu rejects the device request with `LimitsExceeded` before the first
/// frame. Asking for exactly what the adapter reports can never exceed the
/// hardware, and egui still gets the largest texture it can create.
#[cfg(not(target_arch = "wasm32"))]
fn limits_from_adapter(
    descriptor: eframe::wgpu::DeviceDescriptor<'static>,
    adapter_limits: eframe::wgpu::Limits,
) -> eframe::wgpu::DeviceDescriptor<'static> {
    eframe::wgpu::DeviceDescriptor {
        required_limits: adapter_limits,
        ..descriptor
    }
}

/// wgpu options whose device request follows the selected adapter's limits.
#[cfg(not(target_arch = "wasm32"))]
fn wgpu_options() -> eframe::egui_wgpu::WgpuConfiguration {
    let mut configuration = eframe::egui_wgpu::WgpuConfiguration::default();
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut configuration.wgpu_setup {
        // The device request follows the selected adapter's own limits (see
        // limits_from_adapter), so a 4096-capable Pi never fails with
        // LimitsExceeded again.
        let default_descriptor = std::sync::Arc::clone(&setup.device_descriptor);
        setup.device_descriptor = std::sync::Arc::new(move |adapter| {
            limits_from_adapter(default_descriptor(adapter), adapter.limits())
        });
        // Keep the platform primary backends (Metal on Apple, Vulkan on Linux, D3D12
        // on Windows) plus GL, then prefer the GL adapter below. GL-only is wrong: on
        // macOS without ANGLE wgpu has no usable GL backend, so the instance ends up
        // with zero backends and create_surface fails with an empty
        // FailedToCreateSurfaceForAnyBackend. On the Pi the GL adapter is still
        // preferred, and Vulkan is unusable there anyway (a stale NVIDIA ICD with no
        // drivers), so keeping PRIMARY cannot reintroduce the old Vulkan
        // Device(Lost). The display handle is left None so eframe injects it.
        setup.instance_descriptor.backends = renderer_backends();
        // The Pi's Vulkan driver is effectively exclusive: one app holds the
        // V3D device and a second request_device is rejected with
        // Device(Lost). The OpenGL/EGL adapter uses shared contexts instead,
        // so coexistence there is far safer than a direct Vulkan collision.
        // Prefer it; fall back to the first adapter where GL is absent.
        if setup.native_adapter_selector.is_none() {
            setup.native_adapter_selector = Some(std::sync::Arc::new(|adapters, _| {
                let info: Vec<_> = adapters.iter().map(|adapter| adapter.get_info()).collect();
                let pick = choose_adapter(&info, 0);
                adapters
                    .get(pick)
                    .cloned()
                    .or_else(|| adapters.first().cloned())
                    .ok_or_else(|| "no wgpu adapter found".to_string())
            }));
        }
    }
    configuration
}

#[cfg(not(target_arch = "wasm32"))]
fn choose_adapter(adapters: &[eframe::wgpu::AdapterInfo], fallback: usize) -> usize {
    adapters
        .iter()
        .position(|info| info.backend == eframe::wgpu::Backend::Gl)
        .unwrap_or(fallback)
}

/// The wgpu backends the instance enumerates on native.
///
/// The platform's primary backends (`Backends::PRIMARY`: Metal on Apple, Vulkan
/// on Linux, D3D12 on Windows) **plus** the GL family. GL must never be the only
/// backend: `wgpu` has no usable GL backend on macOS without ANGLE, so a GL-only
/// instance has zero backends and `create_surface` fails with an empty
/// `FailedToCreateSurfaceForAnyBackend` map. The GL adapter is still preferred by
/// the selector where one exists (the Pi).
#[cfg(not(target_arch = "wasm32"))]
fn renderer_backends() -> eframe::wgpu::Backends {
    eframe::wgpu::Backends::PRIMARY | eframe::wgpu::Backends::GL
}

/// The renderer the native client draws with.
///
/// wgpu over EGL (the composited `GL` path) is the default. A `--glow` argv
/// flag or `SMUTJE_USE_GLOW=1` env switches to native glow (direct OpenGL) as a
/// fallback so a denied GPU still paints: if the compositor *also* drops the
/// EGL device, glow on the same render node via GLx is the second launch path.
#[cfg(not(target_arch = "wasm32"))]
fn renderer_mode() -> eframe::Renderer {
    renderer_mode_with(
        std::env::args(),
        std::env::var("SMUTJE_USE_GLOW").ok().as_deref(),
    )
}

/// The pure, testable core of [`renderer_mode`]: `--glow` in the argv or
/// `low_env == "1"` selects glow, otherwise wgpu. Kept separate so the env and
/// argv reads are injected during tests rather than polluting the live ones.
#[cfg(not(target_arch = "wasm32"))]
fn renderer_mode_with<I: IntoIterator<Item = String>>(
    args: I,
    low_env: Option<&str>,
) -> eframe::Renderer {
    let args: Vec<String> = args.into_iter().collect();
    let fallback = args.iter().any(|argument| argument == "--glow") || low_env == Some("1");
    if fallback {
        eframe::Renderer::Glow
    } else {
        eframe::Renderer::Wgpu
    }
}

/// Pick a local X display (`:N`) from the socket names in `/tmp/.X11-unix`,
/// preferring the lowest number (`:0` on a desktop, `:1` on the uConsole). Names
/// that do not look like `X<digits>` are ignored. Pure, so it is unit-tested on
/// every native target rather than only on Linux.
#[cfg(all(not(target_arch = "wasm32"), any(test, target_os = "linux")))]
fn preferred_x_display<'a, I: IntoIterator<Item = &'a str>>(sockets: I) -> Option<String> {
    let mut best: Option<u32> = None;
    for name in sockets {
        let Some(digits) = name.strip_prefix('X') else {
            continue;
        };
        let Ok(number) = digits.parse::<u32>() else {
            continue;
        };
        best = Some(best.map_or(number, |current| current.min(number)));
    }
    best.map(|number| format!(":{number}"))
}

/// The local X display to fall back to when nothing is selected, read from the
/// X server sockets under `/tmp/.X11-unix`. Linux only — that is where the bare
/// uConsole/Xorg runs the client with no `DISPLAY` in an SSH session.
#[cfg(all(target_os = "linux", not(target_arch = "wasm32")))]
fn local_x_display() -> Option<String> {
    let entries = std::fs::read_dir("/tmp/.X11-unix").ok()?;
    let names: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    preferred_x_display(names.iter().map(String::as_str))
}

/// Re-exec the client against the machine's own X server when no display is
/// selected, so `mbx run`/`cargo run` from any shell — or a service — lands on
/// the local `:N` instead of failing in winit with "neither WAYLAND_DISPLAY nor
/// DISPLAY is set".
///
/// `std::env::set_var` is unsafe in edition 2024 and the crate forbids unsafe
/// code, so the display is injected by re-executing `current_exe()` with
/// `DISPLAY` set; the process then exits with the child's status. An explicit
/// `DISPLAY`/`WAYLAND_DISPLAY`, the headless `--executor`, or an unset local
/// display are all left untouched.
#[cfg(all(target_os = "linux", not(target_arch = "wasm32")))]
fn ensure_display() {
    if std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return;
    }
    if std::env::args().any(|argument| argument == "--executor") {
        return;
    }
    // Guard against any re-exec loop should the environment fail to apply.
    if std::env::var_os("SMUTJE_DISPLAY_RESOLVED").is_some() {
        return;
    }
    let Some(display) = local_x_display() else {
        return;
    };
    let Ok(executable) = std::env::current_exe() else {
        return;
    };
    eprintln!("smutje-client: no DISPLAY set; launching on {display}");
    if let Ok(status) = std::process::Command::new(executable)
        .env("DISPLAY", &display)
        .env("SMUTJE_DISPLAY_RESOLVED", "1")
        .args(std::env::args_os().skip(1))
        .status()
    {
        std::process::exit(status.code().unwrap_or(1));
    }
    // If the re-exec could not start, fall through to the normal path so the
    // real error is reported rather than silently swallowed.
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    // With no display selected (an SSH session on the uConsole), re-exec onto
    // the local X server so the window still appears instead of winit failing.
    #[cfg(target_os = "linux")]
    ensure_display();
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
        renderer: renderer_mode(),
        wgpu_options: wgpu_options(),
        ..Default::default()
    };
    eframe::run_native(
        "Smutje",
        options,
        Box::new(|cc| Ok(Box::new(ClientApp::new(cc)))),
    )
}

/// Installs a panic hook that paints the panic where a browser user can see it.
///
/// A wasm panic otherwise writes to the console and leaves a blank canvas: the
/// boot splash has no `z-index` and the canvas sits above it (D-23, Pitfall 5).
/// So the hook appends a new `<pre>` at `z-index: 3` and removes the splash,
/// leaving one explanation rather than a splash behind a message.
///
/// The payload is `PanicHookInfo` and nothing else — no environment, no argv,
/// no request or token data — and it reaches the page through
/// `set_text_content`, so markup inside a panic message renders as text.
#[cfg(target_arch = "wasm32")]
fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let text = format!("smutje panicked\n\n{info}");
        web_sys::console::error_1(&wasm_bindgen::JsValue::from_str(&text));
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        if let Some(boot) = document.get_element_by_id("boot") {
            boot.remove();
        }
        let Ok(pre) = document.create_element("pre") else {
            return;
        };
        let _ = pre.set_attribute("id", "smutje-panic");
        let _ = pre.set_attribute(
            "style",
            "position:fixed;inset:0;z-index:3;margin:0;padding:24px;overflow:auto;\
             background:#0b0e10;color:#f08a80;white-space:pre-wrap;\
             font:12px/1.5 ui-monospace,SFMono-Regular,Menlo,Consolas,monospace",
        );
        pre.set_text_content(Some(&text));
        if let Some(body) = document.body() {
            let _ = body.append_child(&pre);
        }
    }));
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast as _;

    // First, so a failure in the DOM lookups below is still visible.
    install_panic_hook();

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

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use eframe::wgpu;

    #[test]
    fn the_device_request_asks_for_the_adapter_limits() {
        // egui-wgpu asks for 8192; a Pi-class adapter allows only 4096.
        let egui_default = wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits {
                max_texture_dimension_2d: 8192,
                ..wgpu::Limits::default()
            },
            ..Default::default()
        };
        let adapter = wgpu::Limits {
            max_texture_dimension_2d: 4096,
            ..wgpu::Limits::default()
        };

        let descriptor = super::limits_from_adapter(egui_default, adapter.clone());

        assert_eq!(descriptor.required_limits, adapter);
        assert_eq!(descriptor.required_limits.max_texture_dimension_2d, 4096);
    }

    #[test]
    fn the_client_prefers_the_egl_adapter_over_exclusive_vulkan() {
        // Vulkan holds the Pi's device exclusively; a GL/EGL adapter shares it.
        let vulkan = wgpu::AdapterInfo {
            name: "Vulkan".into(),
            vendor: 0,
            device: 0,
            device_type: wgpu::DeviceType::IntegratedGpu,
            device_pci_bus_id: "0000:00:00.0".into(),
            driver: "mesa".into(),
            driver_info: "mesa".into(),
            backend: wgpu::Backend::Vulkan,
            subgroup_min_size: 32,
            subgroup_max_size: 32,
            transient_saves_memory: Some(false),
            limit_bucket: None,
        };
        let egl = wgpu::AdapterInfo {
            backend: wgpu::Backend::Gl,
            ..vulkan.clone()
        };

        // GL present -> choose it (index 1); absent -> fall back to index 0.
        assert_eq!(super::choose_adapter(&[vulkan.clone(), egl.clone()], 0), 1);
        assert_eq!(
            super::choose_adapter(&[vulkan.clone(), vulkan.clone()], 0),
            0
        );
    }

    #[test]
    fn the_instance_keeps_a_usable_backend_besides_gl() {
        // GL must never be the only backend: wgpu has no usable GL backend on
        // macOS without ANGLE, so a GL-only instance has zero backends and
        // create_surface fails with an empty FailedToCreateSurfaceForAnyBackend.
        // Enumerate the platform primary backends plus GL, and let the selector
        // prefer the GL adapter where one exists (the Pi).
        let backends = super::renderer_backends();
        assert!(backends.contains(eframe::wgpu::Backends::GL));
        assert!(
            backends.contains(eframe::wgpu::Backends::PRIMARY),
            "PRIMARY keeps Metal/Vulkan/D3D12 available so GL is never the only backend"
        );
        assert_ne!(
            backends,
            eframe::wgpu::Backends::GL,
            "a GL-only instance has no backends on macOS (no ANGLE) and surfaces fail"
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_native_switches_to_glow_on_request() {
        // The default is wgpu over EGL; a `--glow` flag or `SMUTJE_USE_GLOW=1` env
        // falls back to native glow so a denied GPU still paints.
        let live_args: Vec<String> = std::env::args().collect();
        // On this test process there is no `--glow` and the env is unset.
        assert_eq!(
            super::renderer_mode_with(std::iter::empty::<String>(), None),
            eframe::Renderer::Wgpu
        );
        assert_eq!(
            super::renderer_mode_with(live_args.clone(), None),
            eframe::Renderer::Wgpu
        );
        // A `--glow` argv flag selects glow.
        let with_flag = super::renderer_mode_with(
            ["--glow".to_string()].into_iter().chain(live_args.clone()),
            None,
        );
        assert_eq!(with_flag, eframe::Renderer::Glow);
        // An env value of "1" selects glow even without the flag.
        let with_env = super::renderer_mode_with(live_args, Some("1"));
        assert_eq!(with_env, eframe::Renderer::Glow);
    }

    #[test]
    fn the_fallback_display_is_the_lowest_local_x_socket() {
        use super::preferred_x_display;
        assert_eq!(preferred_x_display(["X1"]), Some(":1".to_string()));
        assert_eq!(preferred_x_display(["X1", "X0"]), Some(":0".to_string()));
        assert_eq!(preferred_x_display(["X10", "X2"]), Some(":2".to_string()));
        // Non-display entries and malformed names are ignored.
        assert_eq!(preferred_x_display(["Xjunk", ".X11-unix", "X"]), None);
        assert_eq!(preferred_x_display(std::iter::empty()), None);
    }
}
