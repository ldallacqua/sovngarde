//! The setup window: no Windows frame, a shadow and rounded corners, and the UI (React, `src/setup/`) in WebView2.
//! It only shows once the page says it is ready, so it never flashes white.
//!
//! Page to Rust: `window.ipc.postMessage(JSON)`. Rust to page: `window.__setup.receive(obj)`.
use std::borrow::Cow;
use std::path::PathBuf;

use serde_json::{Value, json};
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::run_return::EventLoopExtRunReturn;
use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Icon, WindowBuilder};
use wry::http::{Response, header::CONTENT_TYPE};
use wry::{WebContext, WebViewBuilder};

use crate::{system, ui};

const BACKGROUND: (u8, u8, u8, u8) = (5, 7, 11, 255); // ink-950, the app's background
const ORIGIN: &str = "http://sovngarde.localhost";
const MISSING_UI: &str = "<!doctype html><meta charset=utf-8><body style=\"background:#05070b;color:#c9d3e0;font:14px \
Segoe UI;display:grid;place-items:center;height:100vh;margin:0\"><p>The setup's UI wasn't built. Run <code>pnpm build</code>, \
then build the setup again.</p><script>window.ipc.postMessage('{\"t\":\"ready\"}')</script>";

pub enum UserEvent {
    Js(String),
    Message(Value),
    Show,
    Close,
}

/// Talks to the window from any thread.
#[derive(Clone)]
pub struct Control {
    proxy: EventLoopProxy<UserEvent>,
}

impl Control {
    /// Sends an object to the page.
    pub fn send(&self, v: Value) {
        let _ = self.proxy.send_event(UserEvent::Js(format!("window.__setup&&window.__setup.receive({v})")));
    }

    pub fn close(&self) {
        let _ = self.proxy.send_event(UserEvent::Close);
    }
}

pub struct Options {
    pub title: String,
    pub width: f64,
    pub height: f64,
    /// `window.__SETUP_INIT__` for the page: mode, language, versions, folder...
    pub init: Value,
    /// WebView2's data folder (in %TEMP%, deleted on exit).
    pub webview_data: PathBuf,
}

fn mime(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
}

fn serve(path: &str) -> Response<Cow<'static, [u8]>> {
    let path = path.trim_start_matches('/');
    let path = if path.is_empty() || path == "index.html" { "setup.html" } else { path };
    let body = match ui::asset(path) {
        Some(bytes) => Some(Cow::Borrowed(bytes)),
        None if path == "setup.html" => Some(Cow::Borrowed(MISSING_UI.as_bytes())),
        None => None,
    };
    match body {
        Some(body) => Response::builder().header(CONTENT_TYPE, mime(path)).body(body),
        None => Response::builder().status(404).body(Cow::Borrowed(&b""[..])),
    }
    .unwrap_or_else(|_| Response::new(Cow::Borrowed(&b""[..])))
}

/// Opens the window and stays in it until it closes. `on_message` gets the page's messages that are not about
/// the window itself (dragging, minimizing, the folder picker).
pub fn run<F>(options: Options, mut on_message: F) -> Result<(), String>
where
    F: FnMut(Value, &Control) + 'static,
{
    let mut event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let control = Control { proxy: event_loop.create_proxy() };
    let icon = Icon::from_resource(1, None).ok();
    let window = WindowBuilder::new()
        .with_title(&options.title)
        .with_inner_size(LogicalSize::new(options.width, options.height))
        .with_resizable(false)
        .with_decorations(false)
        .with_undecorated_shadow(true)
        .with_visible(false)
        .with_window_icon(icon.clone())
        .with_taskbar_icon(icon)
        .build(&event_loop)
        .map_err(|e| e.to_string())?;
    system::round_corners(window.hwnd());
    if let Some(monitor) = window.current_monitor().or_else(|| event_loop.primary_monitor()) {
        let (size, position, outer) = (monitor.size(), monitor.position(), window.outer_size());
        window.set_outer_position(PhysicalPosition::new(
            position.x + (size.width as i32 - outer.width as i32) / 2,
            position.y + (size.height as i32 - outer.height as i32) / 2,
        ));
    }

    let _ = std::fs::create_dir_all(&options.webview_data);
    let mut context = WebContext::new(Some(options.webview_data.clone()));
    let proxy = event_loop.create_proxy();
    let init = format!("window.__SETUP_INIT__ = {};", options.init);
    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_custom_protocol("sovngarde".into(), |_, request| serve(request.uri().path()))
        .with_url(format!("{ORIGIN}/"))
        .with_initialization_script(init)
        .with_background_color(BACKGROUND)
        .with_devtools(cfg!(debug_assertions))
        .with_hotkeys_zoom(false)
        .with_accept_first_mouse(true)
        .with_ipc_handler(move |request| {
            if let Ok(v) = serde_json::from_str::<Value>(request.body()) {
                let _ = proxy.send_event(UserEvent::Message(v));
            }
        })
        // Links open outside; the page never navigates away.
        .with_navigation_handler(|url| url.starts_with(ORIGIN) || url.starts_with("about:"))
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .build(&window)
        .map_err(|e| e.to_string())?;

    // Fallback: show the window after 3 s even if the page never says it is ready.
    {
        let proxy = event_loop.create_proxy();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let _ = proxy.send_event(UserEvent::Show);
        });
    }

    let mut shown = false;
    let mut show = |window: &tao::window::Window| {
        if !shown {
            shown = true;
            window.set_visible(true);
            window.set_focus();
        }
    };
    event_loop.run_return(|event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Js(js)) => {
                let _ = webview.evaluate_script(&js);
            }
            Event::UserEvent(UserEvent::Show) => show(&window),
            Event::UserEvent(UserEvent::Message(v)) => match v.get("t").and_then(Value::as_str).unwrap_or("") {
                "ready" => show(&window),
                "drag" => {
                    let _ = window.drag_window();
                }
                "minimize" => window.set_minimized(true),
                "pickDir" => {
                    // Modal over the window (the dialog owns the message loop meanwhile).
                    let mut dialog = rfd::FileDialog::new().set_parent(&window);
                    if let Some(title) = v.get("title").and_then(Value::as_str) {
                        dialog = dialog.set_title(title);
                    }
                    if let Some(start) = v.get("start").and_then(Value::as_str) {
                        let mut p = PathBuf::from(start);
                        while !p.exists() && p.pop() {}
                        if p.exists() {
                            dialog = dialog.set_directory(p);
                        }
                    }
                    match dialog.pick_folder() {
                        Some(dir) => on_message(json!({"t": "dirPicked", "dir": dir}), &control),
                        None => control.send(json!({"t": "dirCancelled"})),
                    }
                }
                _ => on_message(v, &control),
            },
            Event::UserEvent(UserEvent::Close) => *flow = ControlFlow::Exit,
            // Alt+F4: the page decides (it refuses while installing).
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                on_message(json!({"t": "close"}), &control)
            }
            _ => {}
        }
    });
    drop(webview);
    drop(window);
    Ok(())
}

/// Deletes the window's WebView2 folder after it closed (its processes take a moment to let go).
pub fn clean_webview_data(dir: &std::path::Path) {
    for _ in 0..20 {
        if std::fs::remove_dir_all(dir).is_ok() || !dir.exists() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
}
