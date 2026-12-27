//! Tauri 2 plugin, WebView windows, and the shared session.
//!
//! Enable with `--features webview`. This module is **not** part of `all`:
//! it links the platform WebView (WebKitGTK on Linux, WebView2 on Windows,
//! WKWebView on macOS).
//!
//! A native window opened through [`crate::bridge::Session`] uses this same
//! process. Tauri does not deliver pointer events for a window that has no
//! WebView, so the plugin serves a small shell page: it shows the software
//! renderer's PNG and posts clicks, drags, and keys back onto the session.
//! A normal WebView uses the same commands, so either window can open the other.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::plugin::{Builder, TauriPlugin};
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewUrl, WebviewWindowBuilder};

use crate::bridge::{HostAction, Origin, Session};
use crate::error::{Error, Result};
use crate::router::{Method, Request as RouteRequest, Router};
use crate::windows::{ContentMode, WindowConfig, WindowStatePatch, WindowStateStore};

/// Geometry store installed by the plugin. Opening it never truncates the file.
pub struct PluginState {
    /// On-disk window records.
    pub store: Mutex<WindowStateStore>,
    scheme: String,
}

/// Configure the plugin before it is registered on a Tauri builder.
pub struct PluginBuilder {
    state_path: PathBuf,
    scheme: String,
    router: Option<Router<()>>,
    session: Option<Session>,
}

impl PluginBuilder {
    /// Persist geometry at `state_path` and serve no custom scheme yet.
    ///
    /// The file is created on the first move, resize, or close — not during setup.
    pub fn new(state_path: impl Into<PathBuf>) -> Self {
        Self {
            state_path: state_path.into(),
            scheme: "ext".into(),
            router: None,
            session: None,
        }
    }

    /// Custom URI scheme name, without `://`. Default is `ext`.
    pub fn scheme(mut self, scheme: impl Into<String>) -> Self {
        self.scheme = scheme.into();
        self
    }

    /// Router invoked for every request on the custom scheme that the shell
    /// page does not handle.
    ///
    /// Handlers are `Router<()>`. Close over your own state with an `Arc` if
    /// you need more than the unit state.
    pub fn router(mut self, router: Router<()>) -> Self {
        self.router = Some(router);
        self
    }

    /// Session that native windows and WebViews share.
    ///
    /// When this is omitted the plugin creates an empty session. Register
    /// scenes before opening a window, either on this value or on the
    /// [`Session`] managed by the app in `setup`.
    pub fn session(mut self, session: Session) -> Self {
        self.session = Some(session);
        self
    }

    /// Build the plugin.
    ///
    /// Register this before any WebView is created so the scheme exists.
    pub fn build<R: Runtime>(self) -> TauriPlugin<R> {
        let state_path = self.state_path;
        let scheme_name = self.scheme.clone();
        let session = self.session.unwrap_or_default();
        let scheme_session = session.clone();
        let router = self.router.map(Arc::new);
        let mut plugin = Builder::<R>::new("tauri-extensions")
            .js_init_script(include_str!("chrome.js").replace("__EXT_OS__", std::env::consts::OS))
            .invoke_handler(tauri::generate_handler![
                window_action,
                show_window,
                emit,
                open_webview,
                open_native,
                pointer,
                key,
            ]);
        if router.is_some() || cfg!(feature = "native-ui") {
            plugin =
                plugin.register_uri_scheme_protocol(scheme_name.clone(), move |_ctx, request| {
                    #[cfg(feature = "native-ui")]
                    if let Some(response) = native_scheme(&scheme_session, &request) {
                        return response;
                    }
                    let _ = &scheme_session;
                    if let Some(router) = &router {
                        return scheme_response(router, &request);
                    }
                    fallback_response(404, b"not found")
                });
        }
        plugin
            .setup(move |app, _api| {
                let store = WindowStateStore::open(&state_path)
                    .map_err(|err| std::io::Error::other(err.to_string()))?;
                app.manage(PluginState {
                    store: Mutex::new(store),
                    scheme: scheme_name,
                });
                app.manage(session);
                Ok(())
            })
            .on_event(|app, event| {
                if let Err(err) = remember_window_event(app, event) {
                    eprintln!("tauri-extensions: {err}");
                }
                if let Err(err) = realize(app) {
                    eprintln!("tauri-extensions: {err}");
                }
            })
            .build()
    }
}

/// Plugin with geometry stored at `window-state.bin` in the process working directory.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    PluginBuilder::new("window-state.bin").build()
}

/// Show and focus an existing WebView window.
///
/// This does not create a window and does not terminate the process.
#[tauri::command]
fn show_window<R: Runtime>(app: AppHandle<R>, label: String) -> std::result::Result<(), String> {
    let window = app
        .get_webview_window(&label)
        .ok_or_else(|| format!("window '{label}' was not found"))?;
    window.show().map_err(|err| err.to_string())?;
    window.set_focus().map_err(|err| err.to_string())?;
    Ok(())
}

/// Publish an event from the WebView that called the command.
#[tauri::command]
async fn emit<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    name: String,
    payload: Option<serde_json::Value>,
) -> std::result::Result<(), String> {
    let origin = Origin::Webview {
        window: window.label().to_string(),
    };
    run_on_main(&app, move |app| {
        let session = session_of(app)?;
        session.emit(origin, name, payload.unwrap_or(serde_json::Value::Null))?;
        realize(app)
    })
    .await
}

/// Open a WebView from any window.
#[tauri::command]
async fn open_webview<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: String,
    title: String,
    url: Option<String>,
    width: Option<f32>,
    height: Option<f32>,
) -> std::result::Result<(), String> {
    let mut config = WindowConfig::new(id).title(title);
    if let Some(url) = url {
        config = config.url(url);
    }
    if let (Some(width), Some(height)) = (width, height) {
        config = config.size(width, height);
    }
    let session_origin = Origin::Webview {
        window: window.label().to_string(),
    };
    run_on_main(&app, move |app| {
        let session = session_of(app)?;
        session.open_webview(session_origin, config)?;
        realize(app)
    })
    .await
}

/// Open a native scene registered on the session.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // Flat IPC fields preserve existing callers.
async fn open_native<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    scene: String,
    custom_titlebar: Option<bool>,
    id: String,
    title: Option<String>,
    width: Option<f32>,
    height: Option<f32>,
) -> std::result::Result<(), String> {
    #[cfg(not(feature = "native-ui"))]
    {
        let _ = (
            app,
            window,
            scene,
            custom_titlebar,
            id,
            title,
            width,
            height,
        );
        Err("enable the native-ui feature to open a native window".into())
    }
    #[cfg(feature = "native-ui")]
    {
        let mut config = WindowConfig::new(id).content_mode(ContentMode::Native);
        if custom_titlebar.unwrap_or(false) {
            config = config
                .decorations(cfg!(target_os = "macos"))
                .macos_traffic_lights(true)
                .rounded_corners(true);
        }
        if let Some(title) = title {
            config = config.title(title);
        }
        if let (Some(width), Some(height)) = (width, height) {
            config = config.size(width, height);
        }
        let origin = Origin::Webview {
            window: window.label().to_string(),
        };
        run_on_main(&app, move |app| {
            let session = session_of(app)?;
            session.open_native(origin, &scene, config)?;
            realize(app)
        })
        .await
    }
}

/// Pointer event from the native shell page, or from any WebView.
#[tauri::command]
async fn pointer<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    x: f32,
    y: f32,
    phase: String,
    dy: Option<f32>,
) -> std::result::Result<(), String> {
    #[cfg(not(feature = "native-ui"))]
    {
        let _ = (app, id, x, y, phase, dy);
        Err("enable the native-ui feature to drive a native window".into())
    }
    #[cfg(feature = "native-ui")]
    {
        use crate::bridge::PointerPhase;
        let phase = match phase.as_str() {
            "down" => PointerPhase::Down,
            "up" => PointerPhase::Up,
            "scroll" => PointerPhase::Scroll {
                dy: dy.unwrap_or(0.0),
            },
            _ => PointerPhase::Move,
        };
        run_on_main(&app, move |app| {
            let session = session_of(app)?;
            session.pointer(&id, x, y, phase)?;
            realize(app)
        })
        .await
    }
}

/// Key event from the native shell page. `key` is a DOM `KeyboardEvent.key`.
#[tauri::command]
async fn key<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    key: String,
) -> std::result::Result<(), String> {
    #[cfg(not(feature = "native-ui"))]
    {
        let _ = (app, id, key);
        Err("enable the native-ui feature to drive a native window".into())
    }
    #[cfg(feature = "native-ui")]
    {
        run_on_main(&app, move |app| {
            let session = session_of(app)?;
            session.key(&id, &key)?;
            realize(app)
        })
        .await
    }
}

/// Run `work` on Tauri's main thread, which owns the native trees, and wait.
///
/// Commands that use this are `async`: creating a window from inside a
/// synchronous command deadlocks WebView2 on Windows.
async fn run_on_main<R: Runtime>(
    app: &AppHandle<R>,
    work: impl FnOnce(&AppHandle<R>) -> Result<()> + Send + 'static,
) -> std::result::Result<(), String> {
    let (tx, mut rx) = tauri::async_runtime::channel(1);
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = tx.try_send(work(&handle).map_err(|e| e.to_string()));
    })
    .map_err(|e| e.to_string())?;
    rx.recv()
        .await
        .ok_or_else(|| "the application closed before the command finished".to_string())?
}

/// Create every window the session has asked for since the last call.
///
/// The plugin also calls this on each Tauri event. Call it yourself at the
/// end of `setup` after the first `open_native` or `open_webview`.
pub fn realize<R: Runtime>(app: &AppHandle<R>) -> Result<()> {
    let Some(session) = app.try_state::<Session>() else {
        return Ok(());
    };
    let actions = session.drain_actions()?;
    let scheme = app
        .try_state::<PluginState>()
        .map(|state| state.scheme.clone())
        .unwrap_or_else(|| "ext".into());
    // The queue is already drained, so finish it even when one action fails.
    let mut first_error = None;
    for action in actions {
        match action {
            HostAction::OpenWebview(config) => {
                let id = config.id.clone();
                if let Err(err) = open_window(app, config) {
                    // Free the id, or it could never be opened again.
                    session.note_closed(&id)?;
                    first_error.get_or_insert(err);
                }
            }
            HostAction::OpenNative(id) => {
                if let Err(err) = open_native_shell(app, &scheme, &id) {
                    session.note_closed(&id)?;
                    first_error.get_or_insert(err);
                }
            }
            HostAction::Close(id) => {
                if let Some(window) = app.get_webview_window(&id) {
                    let _ = window.close();
                }
            }
            HostAction::Broadcast(event) => {
                let _ = app.emit("tauri-extensions:event", &event);
            }
        }
    }
    match first_error {
        Some(err) => Err(err),
        None => Ok(()),
    }
}

/// Open a WebView window from [`WindowConfig`].
///
/// Stored geometry, when the plugin is installed, replaces position and size
/// before the window is built. `x`/`y` are position. `width`/`height` are size.
///
/// [`ContentMode::Native`] is rejected. Use
/// [`Session::open_native`](crate::bridge::Session::open_native) so the native
/// window stays on this event loop.
pub fn open_window<R: Runtime>(
    app: &AppHandle<R>,
    mut config: WindowConfig,
) -> Result<tauri::WebviewWindow<R>> {
    if config.content_mode != ContentMode::WebView {
        return Err(Error::Native(
            "open_window only creates WebView windows. Use Session::open_native for a native \
             window; the plugin shows it on Tauri's event loop and shares events with WebViews"
                .into(),
        ));
    }
    if config.id.is_empty() {
        return Err(Error::Native("window id is empty".into()));
    }
    let maximized = restore_geometry(app, &mut config);
    let url = webview_url(&config)?;
    build_window(app, &config, url, maximized)
}

/// Apply stored geometry to `config`. Returns whether to start maximized.
///
/// A window that cannot be resized keeps its configured size.
fn restore_geometry<R: Runtime>(app: &AppHandle<R>, config: &mut WindowConfig) -> bool {
    let Some(state) = app.try_state::<PluginState>() else {
        return false;
    };
    let Ok(store) = state.store.lock() else {
        return false;
    };
    let configured = (config.width, config.height);
    store.apply_to_config(config);
    if !config.resizable {
        (config.width, config.height) = configured;
        return false;
    }
    store.get(&config.id).is_some_and(|window| window.maximized)
}

fn build_window<R: Runtime>(
    app: &AppHandle<R>,
    config: &WindowConfig,
    url: WebviewUrl,
    maximized: bool,
) -> Result<tauri::WebviewWindow<R>> {
    let mut builder = WebviewWindowBuilder::new(app, &config.id, url)
        .title(config.title.clone())
        .inner_size(f64::from(config.width), f64::from(config.height))
        .resizable(config.resizable)
        .visible(config.visible);
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        builder = builder
            .decorations(config.decorations)
            .always_on_top(config.always_on_top)
            .fullscreen(config.fullscreen)
            .maximized(maximized);
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let _ = maximized;
    if let (Some(width), Some(height)) = (config.min_width, config.min_height) {
        builder = builder.min_inner_size(f64::from(width), f64::from(height));
    }
    if let (Some(width), Some(height)) = (config.max_width, config.max_height) {
        builder = builder.max_inner_size(f64::from(width), f64::from(height));
    }
    if let (Some(x), Some(y)) = (config.x, config.y) {
        builder = builder.position(f64::from(x), f64::from(y));
    }
    #[cfg(windows)]
    if config.rounded_corners {
        builder = builder.shadow(true);
    }
    #[cfg(target_os = "macos")]
    if config.traffic_lights {
        builder = builder
            .decorations(true)
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true)
            .traffic_light_position(tauri::LogicalPosition::new(14., 18.));
    }
    builder.build().map_err(Error::from)
}

/// Evaluate a theme's JavaScript on a WebView window.
///
/// Requires the `themes` feature as well as `webview`. Values are JSON-encoded
/// by [`Theme::to_javascript`](crate::themes::Theme::to_javascript) before they
/// are interpolated, so a theme file cannot break out of the script.
#[cfg(feature = "themes")]
pub fn inject_theme<R: Runtime>(
    window: &tauri::WebviewWindow<R>,
    theme: &crate::themes::Theme,
) -> Result<()> {
    let script = theme.to_javascript()?;
    window
        .eval(script)
        .map_err(|err| Error::Native(err.to_string()))
}

fn session_of<R: Runtime>(app: &AppHandle<R>) -> Result<Session> {
    app.try_state::<Session>()
        .map(|state| state.inner().clone())
        .ok_or_else(|| Error::Native("tauri-extensions session is not installed".into()))
}

fn open_native_shell<R: Runtime>(
    app: &AppHandle<R>,
    scheme: &str,
    id: &str,
) -> Result<tauri::WebviewWindow<R>> {
    if !crate::bridge::valid_window_id(id) {
        return Err(Error::Native(format!(
            "window id '{id}' cannot be used in a shell url"
        )));
    }
    let mut config = app
        .try_state::<Session>()
        .and_then(|session| session.window(id).ok())
        .unwrap_or_else(|| WindowConfig::new(id).size(960.0, 600.0));
    let maximized = restore_geometry(app, &mut config);
    if let Some(session) = app.try_state::<Session>() {
        let _ = session.resize(id, config.width, config.height);
        if let (Some(x), Some(y)) = (config.x, config.y) {
            let _ = session.set_position(id, x, y);
        }
    }
    let url = format!("{scheme}://localhost/shell/{id}")
        .parse()
        .map_err(|err: url::ParseError| Error::Native(format!("invalid shell url: {err}")))?;
    build_window(app, &config, WebviewUrl::CustomProtocol(url), maximized)
}

#[cfg(feature = "native-ui")]
fn native_scheme(
    session: &Session,
    request: &tauri::http::Request<Vec<u8>>,
) -> Option<tauri::http::Response<Vec<u8>>> {
    let path = request.uri().path();
    if let Some(id) = path.strip_prefix("/shell/") {
        let id = id.trim_matches('/');
        let html = crate::bridge::shell_html(id).ok()?;
        return Some(bytes_response(
            200,
            "text/html; charset=utf-8",
            html.into_bytes(),
        ));
    }
    if let Some(id) = path.strip_prefix("/frame/") {
        let id = id.trim_matches('/');
        let png = session.cached_frame(id).ok()?;
        return Some(bytes_response(200, "image/png", png));
    }
    if let Some(id) = path.strip_prefix("/regions/") {
        let data = session.regions(id).ok()?;
        return Some(bytes_response(
            200,
            "application/json",
            data.to_string().into_bytes(),
        ));
    }
    if path == "/events" {
        let since = request
            .uri()
            .query()
            .and_then(|query| {
                query.split('&').find_map(|pair| {
                    let (key, value) = pair.split_once('=')?;
                    (key == "since").then_some(value)
                })
            })
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        let (cursor, events) = session.events_since(since).ok()?;
        let body = serde_json::json!({ "cursor": cursor, "events": events });
        return Some(bytes_response(
            200,
            "application/json",
            body.to_string().into_bytes(),
        ));
    }
    None
}

#[cfg(feature = "native-ui")]
fn bytes_response(status: u16, mime: &str, body: Vec<u8>) -> tauri::http::Response<Vec<u8>> {
    tauri::http::Response::builder()
        .status(status)
        .header("content-type", mime)
        .header("cache-control", "no-store")
        .body(body)
        .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
}

fn webview_url(config: &WindowConfig) -> Result<WebviewUrl> {
    match config.url.as_deref() {
        Some(raw) if raw.contains("://") => {
            let parsed = raw
                .parse()
                .map_err(|err: url::ParseError| Error::Native(format!("invalid url: {err}")))?;
            Ok(WebviewUrl::External(parsed))
        }
        Some(path) => Ok(WebviewUrl::App(path.into())),
        None => Ok(WebviewUrl::App("index.html".into())),
    }
}

fn scheme_response(
    router: &Router<()>,
    request: &tauri::http::Request<Vec<u8>>,
) -> tauri::http::Response<Vec<u8>> {
    let Ok(method) = request.method().as_str().parse::<Method>() else {
        return fallback_response(501, b"method not implemented");
    };
    let target = request
        .uri()
        .path_and_query()
        .map(|pq| pq.as_str())
        .unwrap_or("/");
    let mut route = RouteRequest::new(method, target).with_body(request.body().clone());
    for (name, value) in request.headers() {
        if let Ok(text) = value.to_str() {
            route = route.with_header(name.as_str(), text);
        }
    }
    let response = router.dispatch_blocking(&(), route);
    let mut builder = tauri::http::Response::builder().status(response.status.as_u16());
    for (name, value) in &response.headers {
        builder = builder.header(name, value);
    }
    match builder.body(response.body) {
        Ok(built) => built,
        Err(_) => fallback_response(500, b"invalid response headers"),
    }
}

fn fallback_response(status: u16, body: &[u8]) -> tauri::http::Response<Vec<u8>> {
    tauri::http::Response::builder()
        .status(status)
        .header("content-type", "text/plain; charset=utf-8")
        .body(body.to_vec())
        .unwrap_or_else(|_| tauri::http::Response::new(body.to_vec()))
}

fn remember_window_event<R: Runtime>(app: &AppHandle<R>, event: &tauri::RunEvent) -> Result<()> {
    let tauri::RunEvent::WindowEvent { label, event, .. } = event else {
        return Ok(());
    };
    let Some(state) = app.try_state::<PluginState>() else {
        return Ok(());
    };
    let session = app.try_state::<Session>();
    let save_patch = |patch: Option<WindowStatePatch>| -> Result<()> {
        let mut store = state
            .store
            .lock()
            .map_err(|_| Error::Persist("window state lock poisoned".into()))?;
        if let Some(patch) = patch {
            store.update(label, patch);
        }
        store.save()
    };
    match event {
        tauri::WindowEvent::Destroyed => {
            // CloseRequested can be canceled by the application.
            if let Some(session) = session {
                session.note_closed(label)?;
            }
            return Ok(());
        }
        tauri::WindowEvent::CloseRequested { .. } => return save_patch(None),
        tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) => {}
        _ => return Ok(()),
    }
    let mut patch = WindowStatePatch::default();
    let window = app.get_webview_window(label);
    let scale = window
        .as_ref()
        .and_then(|w| w.scale_factor().ok())
        .unwrap_or(1.0);
    let is = |query: fn(&tauri::WebviewWindow<R>) -> tauri::Result<bool>| {
        window.as_ref().and_then(|w| query(w).ok()).unwrap_or(false)
    };
    // Minimized windows report bogus positions (-32000 on Windows).
    if is(|w| w.is_minimized()) {
        return Ok(());
    }
    patch.maximized = window.as_ref().and_then(|w| w.is_maximized().ok());
    // Only normal geometry is stored, so leaving maximized or fullscreen after
    // a restart returns to it. The session still follows the live window.
    let normal = patch.maximized != Some(true) && !is(|w| w.is_fullscreen());
    match event {
        tauri::WindowEvent::Moved(position) => {
            let logical = position.to_logical::<f64>(scale);
            let x = logical.x.round() as i32;
            let y = logical.y.round() as i32;
            if normal {
                patch.x = Some(x);
                patch.y = Some(y);
            }
            if let Some(session) = session {
                let _ = session.set_position(label, x, y);
            }
        }
        tauri::WindowEvent::Resized(size) => {
            let Some((width, height)) = logical_dimensions(*size, scale) else {
                return Ok(());
            };
            if normal {
                patch.width = Some(width);
                patch.height = Some(height);
            }
            if let Some(session) = session {
                let _ = session.resize(label, width as f32, height as f32);
            }
        }
        _ => return Ok(()),
    }
    save_patch(Some(patch))
}

fn logical_dimensions(size: tauri::PhysicalSize<u32>, scale: f64) -> Option<(u32, u32)> {
    // A minimized window can report zero area. Keep its last usable size.
    if size.width == 0 || size.height == 0 {
        return None;
    }
    let logical = size.to_logical::<f64>(scale);
    Some((
        logical.width.round().max(1.0) as u32,
        logical.height.round().max(1.0) as u32,
    ))
}

/// Only operate on the invoking window. Never accept a target label or arbitrary bounds.
#[tauri::command]
fn window_action<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    action: String,
) -> std::result::Result<(), String> {
    #[cfg(any(target_os = "ios", target_os = "android"))]
    {
        let _ = (window, action);
        Err("desktop window actions unavailable".into())
    }
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    desktop_action(&window, &action).map_err(|e| e.to_string())
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn desktop_action<R: Runtime>(window: &tauri::WebviewWindow<R>, action: &str) -> Result<()> {
    if action == "minimize" {
        return Ok(window.minimize()?);
    }
    if action == "close" {
        return Ok(window.close()?);
    }
    if action == "drag" {
        return Ok(window.start_dragging()?);
    }
    if !window.is_resizable()? || window.is_fullscreen()? {
        return Ok(());
    }
    if action == "maximize" {
        if window.is_maximized()? {
            window.unmaximize()?;
        } else {
            window.maximize()?;
        }
        return Ok(());
    }
    if !matches!(action, "left" | "right") {
        return Err(Error::Native("unknown window action".into()));
    }
    let Some(monitor) = window.current_monitor()? else {
        return Ok(());
    };
    let area = monitor.work_area();
    if window.is_maximized()? {
        window.unmaximize()?;
    }
    let outer = window.outer_size()?;
    let inner = window.inner_size()?;
    let split = area.size.width / 2;
    let (offset, width) = if action == "right" {
        (split, area.size.width - split)
    } else {
        (0, split)
    };
    window.set_size(tauri::PhysicalSize::new(
        width
            .saturating_sub(outer.width.saturating_sub(inner.width))
            .max(1),
        area.size
            .height
            .saturating_sub(outer.height.saturating_sub(inner.height))
            .max(1),
    ))?;
    window.set_position(tauri::PhysicalPosition::new(
        area.position.x + offset as i32,
        area.position.y,
    ))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::logical_dimensions;
    use tauri::PhysicalSize;

    #[test]
    fn resize_preserves_axes_and_rounds_at_display_scale() {
        assert_eq!(
            logical_dimensions(PhysicalSize::new(1601, 900), 2.0),
            Some((801, 450))
        );
        assert_eq!(
            logical_dimensions(PhysicalSize::new(1, 3), 3.0),
            Some((1, 1))
        );
    }

    #[test]
    fn zero_area_does_not_replace_restorable_dimensions() {
        assert_eq!(logical_dimensions(PhysicalSize::new(0, 900), 2.0), None);
        assert_eq!(logical_dimensions(PhysicalSize::new(800, 0), 2.0), None);
    }
}
