//! One session for native windows and WebViews.
//!
//! Either side can open the other and both see the same events. The session
//! does not start an event loop. A Tauri plugin drains [`HostAction`]s and
//! creates the OS windows. `native::run` does not: it already owns a
//! `winit` loop, and Tauri cannot share that thread.
//!
//! Inside a Tauri process a native window is a Tauri window whose pixels come
//! from the software renderer. Tauri does not deliver cursor or keyboard
//! events for a window with no WebView, so the shell page forwards pointer and
//! keys onto this session. A normal WebView uses the same commands.

#[cfg(feature = "native-ui")]
use std::cell::RefCell;
#[cfg(feature = "native-ui")]
use std::collections::HashMap;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, Weak};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::windows::{ContentMode, WindowConfig, WindowManager};

const EVENT_CAP: usize = 256;

/// Who produced an event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Origin {
    /// The process, not a particular window.
    Host,
    /// A native widget tree.
    Native {
        /// Window id.
        window: String,
    },
    /// A WebView.
    Webview {
        /// Window id.
        window: String,
    },
}

/// A fact both kinds of window can observe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppEvent {
    /// Monotonic id. [`Session::events_since`] uses it as a cursor.
    pub id: u64,
    /// Producer.
    pub origin: Origin,
    /// Short name, such as `click` or `theme`.
    pub name: String,
    /// JSON payload. `null` when the sender had nothing to add.
    pub payload: Value,
}

/// Work the host still has to do on the OS.
#[derive(Clone, Debug)]
pub enum HostAction {
    /// Create a WebView for this config. The session already tracks the id.
    OpenWebview(WindowConfig),
    /// Create the shell window for this native id. The tree is already mounted.
    OpenNative(String),
    /// Close the OS window. The session has already dropped it.
    Close(String),
    /// Deliver `event` to every WebView.
    Broadcast(AppEvent),
}

/// How a pointer event is interpreted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointerPhase {
    /// Move, including hover.
    Move,
    /// Primary button down.
    Down,
    /// Primary button up. A down and up on the same widget clicks it.
    Up,
    /// Wheel. Positive `dy` scrolls content upward.
    Scroll {
        /// Logical pixels.
        dy: f32,
    },
}

type Handler = Arc<dyn Fn(&AppEvent) + Send + Sync>;

#[cfg(feature = "native-ui")]
type Scene = Arc<dyn Fn(WindowConfig) -> Result<crate::native::NativeApp> + Send + Sync>;

#[cfg(feature = "native-ui")]
thread_local! {
    static TREES: RefCell<HashMap<usize, HashMap<String, crate::native::NativeApp>>> =
        RefCell::new(HashMap::new());
}

struct Inner {
    windows: WindowManager,
    events: VecDeque<AppEvent>,
    next_id: u64,
    actions: VecDeque<HostAction>,
    handlers: Vec<Handler>,
    #[cfg(feature = "native-ui")]
    scenes: HashMap<String, Scene>,
    /// Latest PNG for each native window, so a WebView thread can paint
    /// without touching the tree. The tree itself is not `Send` (Taffy packs
    /// values into raw pointers) and stays on the thread that created it.
    #[cfg(feature = "native-ui")]
    frames: HashMap<String, Vec<u8>>,
    #[cfg(feature = "native-ui")]
    regions: HashMap<String, serde_json::Value>,
}

/// Shared native and WebView state.
///
/// Clone is cheap. Dropping every clone drops the windows.
#[derive(Clone)]
pub struct Session {
    inner: Arc<Mutex<Inner>>,
}

/// Handle stored on a native tree so a widget can reach the session
/// without keeping the session alive by itself.
#[derive(Clone)]
pub struct Link {
    inner: Weak<Mutex<Inner>>,
    window: String,
}

impl Session {
    /// Empty session. No windows, no scenes.
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                windows: WindowManager::new(),
                events: VecDeque::new(),
                next_id: 0,
                actions: VecDeque::new(),
                handlers: Vec::new(),
                #[cfg(feature = "native-ui")]
                scenes: HashMap::new(),
                #[cfg(feature = "native-ui")]
                frames: HashMap::new(),
                #[cfg(feature = "native-ui")]
                regions: HashMap::new(),
            })),
        }
    }

    /// Call `handler` after every event, outside the session lock.
    pub fn on_event<F>(&self, handler: F)
    where
        F: Fn(&AppEvent) + Send + Sync + 'static,
    {
        if let Ok(mut guard) = self.inner.lock() {
            guard.handlers.push(Arc::new(handler));
        }
    }

    /// Publish an event and queue a broadcast for the host.
    pub fn emit(
        &self,
        origin: Origin,
        name: impl Into<String>,
        payload: Value,
    ) -> Result<AppEvent> {
        emit_on(&self.inner, origin, name.into(), payload)
    }

    /// Events with `id` greater than `cursor`, and the newest id (or `cursor` if none).
    ///
    /// The buffer keeps the last 256 events. A cursor older than that skips the gap.
    pub fn events_since(&self, cursor: u64) -> Result<(u64, Vec<AppEvent>)> {
        let guard = self.lock()?;
        let events: Vec<_> = guard
            .events
            .iter()
            .filter(|event| event.id > cursor)
            .cloned()
            .collect();
        let next = events.last().map(|event| event.id).unwrap_or(cursor);
        Ok((next, events))
    }

    /// Take the queued host work. The queue is empty afterwards.
    pub fn drain_actions(&self) -> Result<Vec<HostAction>> {
        let mut guard = self.lock()?;
        Ok(guard.actions.drain(..).collect())
    }

    /// Ids from back to front.
    pub fn windows(&self) -> Result<Vec<String>> {
        Ok(self.lock()?.windows.z_order().to_vec())
    }

    /// Content mode of a live window.
    pub fn content_mode(&self, id: &str) -> Result<ContentMode> {
        Ok(self.lock()?.windows.get(id)?.config.content_mode)
    }

    /// Copy of the tracked config.
    pub fn window(&self, id: &str) -> Result<WindowConfig> {
        Ok(self.lock()?.windows.get(id)?.config.clone())
    }

    /// Record a WebView and ask the host to create it.
    ///
    /// `config.content_mode` is forced to [`ContentMode::WebView`].
    pub fn open_webview(&self, origin: Origin, mut config: WindowConfig) -> Result<()> {
        config.content_mode = ContentMode::WebView;
        if config.id.is_empty() {
            return Err(Error::Native("window id is empty".into()));
        }
        let id = config.id.clone();
        let title = config.title.clone();
        {
            let mut guard = self.lock()?;
            guard.windows.create(config.clone())?;
            guard.actions.push_back(HostAction::OpenWebview(config));
        }
        emit_on(
            &self.inner,
            origin,
            "window-opened".into(),
            serde_json::json!({ "window": id, "mode": "webview", "title": title }),
        )?;
        Ok(())
    }

    /// Register a native scene. A later [`open_native`](Self::open_native) calls it
    /// with the requested [`WindowConfig`].
    #[cfg(feature = "native-ui")]
    pub fn register_scene<F>(&self, name: impl Into<String>, build: F) -> Result<()>
    where
        F: Fn(WindowConfig) -> Result<crate::native::NativeApp> + Send + Sync + 'static,
    {
        let name = name.into();
        if name.is_empty() {
            return Err(Error::Native("scene name is empty".into()));
        }
        self.lock()?.scenes.insert(name, Arc::new(build));
        Ok(())
    }

    /// Mount `scene` as a native window and ask the host to show it.
    ///
    /// The builder should use `config.id`, `config.title`, and `config.width` /
    /// `config.height`. The session attaches itself so widget callbacks can
    /// open windows and emit.
    #[cfg(feature = "native-ui")]
    pub fn open_native(&self, origin: Origin, scene: &str, mut config: WindowConfig) -> Result<()> {
        if scene.is_empty() {
            return Err(Error::Native("scene name is empty".into()));
        }
        if config.id.is_empty() {
            return Err(Error::Native("window id is empty".into()));
        }
        config.content_mode = ContentMode::Native;
        let build =
            {
                let guard = self.lock()?;
                if guard.windows.get(&config.id).is_ok() {
                    return Err(Error::WindowExists(config.id));
                }
                guard.scenes.get(scene).cloned().ok_or_else(|| {
                    Error::Native(format!("native scene '{scene}' is not registered"))
                })?
            };
        let mut app = build(config.clone())?;
        app.attach(self.link(&config.id));
        let id = config.id.clone();
        let title = config.title.clone();
        // Claim the id before storing anything under it, so a duplicate cannot
        // overwrite a live window.
        self.lock()?.windows.create(config)?;
        if let Err(err) = self.remember_frame(&id, &mut app) {
            self.lock()?.windows.close(&id)?;
            return Err(err);
        }
        self.insert_native(&id, app);
        {
            let mut guard = self.lock()?;
            guard.actions.push_back(HostAction::OpenNative(id.clone()));
        }
        emit_on(
            &self.inner,
            origin,
            "window-opened".into(),
            serde_json::json!({ "window": id, "mode": "native", "scene": scene, "title": title }),
        )?;
        Ok(())
    }

    /// Drop a window and ask the host to close the OS window.
    pub fn close(&self, origin: Origin, id: &str) -> Result<()> {
        {
            let mut guard = self.lock()?;
            guard.windows.close(id)?;
            guard.actions.push_back(HostAction::Close(id.to_string()));
        }
        #[cfg(feature = "native-ui")]
        self.remove_native(id);
        emit_on(
            &self.inner,
            origin,
            "window-closed".into(),
            serde_json::json!({ "window": id }),
        )?;
        Ok(())
    }

    /// Forward a pointer event to a native window.
    ///
    /// The tree is taken out of the map first, so a click handler can emit or
    /// open a window without deadlocking.
    #[cfg(feature = "native-ui")]
    pub fn pointer(&self, id: &str, x: f32, y: f32, phase: PointerPhase) -> Result<()> {
        let mut app = self.take_native(id)?;
        let result = match phase {
            PointerPhase::Move => app.pointer_move(x, y),
            PointerPhase::Down => app.pointer_down(x, y),
            PointerPhase::Up => app.pointer_up(x, y),
            PointerPhase::Scroll { dy } => app.scroll_at(x, y, dy),
        };
        let requested = app.close_requested();
        let kept = self.finish_native(id, app);
        result?;
        self.close_if_requested(id, kept? && requested);
        Ok(())
    }

    /// Forward a key to the focused widget. Names match DOM `KeyboardEvent.key`
    /// (`"Enter"`, `"Backspace"`, `"a"`).
    #[cfg(feature = "native-ui")]
    pub fn key(&self, id: &str, key: &str) -> Result<()> {
        let Some(key) = key_from_name(key) else {
            return Ok(());
        };
        let mut app = self.take_native(id)?;
        let result = app.key(key);
        let requested = app.close_requested();
        let kept = self.finish_native(id, app);
        result?;
        self.close_if_requested(id, kept? && requested);
        Ok(())
    }

    /// Update the tracked size. A native tree on this thread relayouts and
    /// caches a new PNG. Non-resizable windows keep their current size.
    pub fn resize(&self, id: &str, width: f32, height: f32) -> Result<()> {
        let config = {
            let mut guard = self.lock()?;
            guard.windows.set_size(id, width, height)?;
            guard.windows.get(id)?.config.clone()
        };
        #[cfg(feature = "native-ui")]
        if config.content_mode == ContentMode::Native && config.resizable {
            if let Some(mut app) = self.borrow_native(id) {
                // Use the tracked size, which honours the min and max limits.
                let result = app.resize(config.width, config.height);
                self.finish_native(id, app)?;
                result?;
            }
        }
        #[cfg(not(feature = "native-ui"))]
        let _ = config;
        Ok(())
    }

    /// Update the tracked position. Does not move an OS window by itself.
    pub fn set_position(&self, id: &str, x: i32, y: i32) -> Result<()> {
        self.lock()?.windows.set_position(id, x, y)
    }

    /// The OS window is already closing.
    ///
    /// Drops it from the session and emits `window-closed`. Does not queue
    /// [`HostAction::Close`], which would ask the host to close it again.
    /// A second call for the same id is a no-op.
    pub fn note_closed(&self, id: &str) -> Result<()> {
        let origin = {
            let mut guard = self.lock()?;
            let mode = match guard.windows.get(id) {
                Ok(record) => record.config.content_mode,
                Err(_) => return Ok(()),
            };
            guard.windows.close(id)?;
            match mode {
                ContentMode::Native => Origin::Native {
                    window: id.to_string(),
                },
                ContentMode::WebView => Origin::Webview {
                    window: id.to_string(),
                },
            }
        };
        #[cfg(feature = "native-ui")]
        self.remove_native(id);
        emit_on(
            &self.inner,
            origin,
            "window-closed".into(),
            serde_json::json!({ "window": id }),
        )?;
        Ok(())
    }

    /// Borrow a native window.
    ///
    /// The cached PNG is refreshed afterwards, so a change made here shows up
    /// in a Tauri shell window on the next paint.
    #[cfg(feature = "native-ui")]
    pub fn with_native<T>(
        &self,
        id: &str,
        f: impl FnOnce(&mut crate::native::NativeApp) -> T,
    ) -> Result<T> {
        let mut app = self.take_native(id)?;
        let value = f(&mut app);
        self.finish_native(id, app)?;
        Ok(value)
    }

    #[cfg(all(feature = "webview", feature = "native-ui"))]
    pub(crate) fn regions(&self, id: &str) -> Result<serde_json::Value> {
        Ok(self.lock()?.regions.get(id).cloned().unwrap_or_default())
    }

    #[cfg(all(feature = "native-ui", feature = "webview"))]
    pub(crate) fn cached_frame(&self, id: &str) -> Result<Vec<u8>> {
        self.lock()?
            .frames
            .get(id)
            .cloned()
            .ok_or_else(|| Error::Native(format!("No frame for {id}")))
    }

    /// PNG of the current native frame.
    ///
    /// Uses the live tree when called on the thread that created it, and the
    /// last rendered bytes otherwise.
    #[cfg(feature = "native-ui")]
    pub fn frame_png(&self, id: &str) -> Result<Vec<u8>> {
        self.lock()?.windows.get(id)?;
        if let Some(app) = self.borrow_native(id) {
            self.finish_native(id, app)?;
        }
        self.lock()?
            .frames
            .get(id)
            .cloned()
            .ok_or_else(|| Error::Native(format!("window '{id}' is not on this thread")))
    }

    #[cfg(feature = "native-ui")]
    fn link(&self, window: &str) -> Link {
        Link {
            inner: Arc::downgrade(&self.inner),
            window: window.to_string(),
        }
    }

    #[cfg(feature = "native-ui")]
    fn slot(&self) -> usize {
        Arc::as_ptr(&self.inner) as usize
    }

    #[cfg(feature = "native-ui")]
    fn borrow_native(&self, id: &str) -> Option<crate::native::NativeApp> {
        let slot = self.slot();
        TREES.with(|trees| trees.borrow_mut().get_mut(&slot)?.remove(id))
    }

    #[cfg(feature = "native-ui")]
    fn insert_native(&self, id: &str, app: crate::native::NativeApp) {
        let slot = self.slot();
        TREES.with(|trees| {
            trees
                .borrow_mut()
                .entry(slot)
                .or_default()
                .insert(id.to_string(), app);
        });
    }

    /// Return a borrowed tree and refresh its cached frame.
    ///
    /// A callback may have closed the window, or reopened the id, while the
    /// tree was out. The old tree is dropped then and `false` is returned.
    #[cfg(feature = "native-ui")]
    fn finish_native(&self, id: &str, mut app: crate::native::NativeApp) -> Result<bool> {
        let slot = self.slot();
        let replaced = TREES.with(|trees| {
            trees
                .borrow()
                .get(&slot)
                .is_some_and(|map| map.contains_key(id))
        });
        if replaced || self.lock()?.windows.get(id).is_err() {
            return Ok(false);
        }
        let painted = self.remember_frame(id, &mut app);
        self.insert_native(id, app);
        painted.map(|()| true)
    }

    #[cfg(feature = "native-ui")]
    fn close_if_requested(&self, id: &str, requested: bool) {
        if requested {
            let origin = Origin::Native {
                window: id.to_string(),
            };
            // Already closed is the outcome that was asked for.
            let _ = self.close(origin, id);
        }
    }

    #[cfg(feature = "native-ui")]
    fn remove_native(&self, id: &str) {
        let slot = self.slot();
        TREES.with(|trees| {
            if let Some(map) = trees.borrow_mut().get_mut(&slot) {
                map.remove(id);
            }
        });
        if let Ok(mut guard) = self.inner.lock() {
            guard.frames.remove(id);
            guard.regions.remove(id);
        }
    }

    #[cfg(feature = "native-ui")]
    fn remember_frame(&self, id: &str, app: &mut crate::native::NativeApp) -> Result<()> {
        let png = app.render()?.png_bytes()?;
        let regions = app
            .window_regions()?
            .into_iter()
            .map(|(action, r)| {
                serde_json::json!([
                    match action {
                        crate::native::WindowAction::Snap => "snap",
                        crate::native::WindowAction::Drag => "drag",
                        crate::native::WindowAction::Minimize => "minimize",
                        crate::native::WindowAction::Close => "close",
                    },
                    r.x,
                    r.y,
                    r.width,
                    r.height
                ])
            })
            .collect::<Vec<_>>();
        let mut guard = self.lock()?;
        guard
            .regions
            .insert(id.to_string(), serde_json::Value::Array(regions));
        guard.frames.insert(id.to_string(), png);
        Ok(())
    }

    #[cfg(feature = "native-ui")]
    fn take_native(&self, id: &str) -> Result<crate::native::NativeApp> {
        let _ = self.lock()?.windows.get(id)?;
        self.borrow_native(id)
            .ok_or_else(|| Error::Native(format!("window '{id}' is not on this thread")))
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Inner>> {
        self.inner
            .lock()
            .map_err(|_| Error::Native("session lock poisoned".into()))
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        #[cfg(feature = "native-ui")]
        if Arc::strong_count(&self.inner) == 1 {
            let slot = Arc::as_ptr(&self.inner) as usize;
            TREES.with(|trees| {
                trees.borrow_mut().remove(&slot);
            });
        }
    }
}

impl Link {
    /// Window this tree belongs to.
    pub fn window(&self) -> &str {
        &self.window
    }

    /// Emit as this native window.
    pub fn emit(&self, name: &str, payload: Value) -> Result<()> {
        let inner = self.upgrade()?;
        emit_on(
            &inner,
            Origin::Native {
                window: self.window.clone(),
            },
            name.to_string(),
            payload,
        )?;
        Ok(())
    }

    /// Ask the host to open a WebView.
    pub fn open_webview(&self, config: WindowConfig) -> Result<()> {
        let inner = self.upgrade()?;
        let session = Session { inner };
        session.open_webview(
            Origin::Native {
                window: self.window.clone(),
            },
            config,
        )
    }

    /// Ask the host to open a registered native scene.
    #[cfg(feature = "native-ui")]
    pub fn open_native(&self, scene: &str, config: WindowConfig) -> Result<()> {
        let inner = self.upgrade()?;
        let session = Session { inner };
        session.open_native(
            Origin::Native {
                window: self.window.clone(),
            },
            scene,
            config,
        )
    }

    fn upgrade(&self) -> Result<Arc<Mutex<Inner>>> {
        self.inner
            .upgrade()
            .ok_or_else(|| Error::Native("session has been dropped".into()))
    }
}

fn emit_on(
    inner: &Arc<Mutex<Inner>>,
    origin: Origin,
    name: String,
    payload: Value,
) -> Result<AppEvent> {
    let (event, handlers) = {
        let mut guard = inner
            .lock()
            .map_err(|_| Error::Native("session lock poisoned".into()))?;
        guard.next_id += 1;
        let event = AppEvent {
            id: guard.next_id,
            origin,
            name,
            payload,
        };
        guard.events.push_back(event.clone());
        while guard.events.len() > EVENT_CAP {
            guard.events.pop_front();
        }
        guard
            .actions
            .push_back(HostAction::Broadcast(event.clone()));
        // Without a host that drains them, old broadcasts would pile up forever.
        let is_broadcast = |action: &HostAction| matches!(action, HostAction::Broadcast(_));
        if guard.actions.iter().filter(|a| is_broadcast(a)).count() > EVENT_CAP {
            if let Some(oldest) = guard.actions.iter().position(is_broadcast) {
                guard.actions.remove(oldest);
            }
        }
        (event, guard.handlers.clone())
    };
    for handler in handlers {
        handler(&event);
    }
    Ok(event)
}

/// Map a DOM `KeyboardEvent.key` value onto the native key enum.
#[cfg(feature = "native-ui")]
pub fn key_from_name(raw: &str) -> Option<crate::native::Key> {
    use crate::native::Key;
    match raw {
        "Enter" => Some(Key::Enter),
        "Backspace" => Some(Key::Backspace),
        "Tab" => Some(Key::Tab),
        "Escape" => Some(Key::Escape),
        "ArrowUp" => Some(Key::Up),
        "ArrowDown" => Some(Key::Down),
        "ArrowLeft" => Some(Key::Left),
        "ArrowRight" => Some(Key::Right),
        other => {
            let mut chars = other.chars();
            match (chars.next(), chars.next()) {
                (Some(ch), None) if !ch.is_control() => Some(Key::Char(ch)),
                _ => None,
            }
        }
    }
}

/// HTML shell for a native window hosted by Tauri.
///
/// The page shows `/frame/{id}` and posts pointer and key events back through
/// the plugin commands. `id` is JSON-encoded before it is interpolated.
#[cfg(feature = "native-ui")]
pub fn shell_html(id: &str) -> Result<String> {
    if !valid_window_id(id) {
        return Err(Error::Native(format!(
            "window id '{id}' cannot be used in a shell url"
        )));
    }
    Ok(include_str!("shell.html").replace("__WINDOW_ID__", &serde_json::to_string(id)?))
}

/// Ids that can appear in a shell path.
pub fn valid_window_id(id: &str) -> bool {
    let mut chars = id.chars();
    match chars.next() {
        Some(ch) if ch.is_ascii_alphanumeric() => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn webview_open_is_visible_to_the_other_side() {
        let session = Session::new();
        session
            .open_webview(
                Origin::Host,
                WindowConfig::new("docs").title("Docs").url("index.html"),
            )
            .unwrap();
        assert_eq!(session.content_mode("docs").unwrap(), ContentMode::WebView);
        let (cursor, events) = session.events_since(0).unwrap();
        assert!(events.iter().any(|event| event.name == "window-opened"));
        session
            .emit(
                Origin::Webview {
                    window: "docs".into(),
                },
                "theme",
                json!({"id": "ink"}),
            )
            .unwrap();
        let (_, more) = session.events_since(cursor).unwrap();
        assert_eq!(more[0].name, "theme");
        assert_eq!(more[0].payload, json!({"id": "ink"}));
        let actions = session.drain_actions().unwrap();
        assert!(actions.iter().any(
            |action| matches!(action, HostAction::OpenWebview(config) if config.id == "docs")
        ));
        assert!(session.drain_actions().unwrap().is_empty());
    }

    #[cfg(feature = "native-ui")]
    #[test]
    fn native_and_webview_open_each_other() {
        use crate::native::{button, column, text, text_input, Color};

        let session = Session::new();
        session
            .register_scene("home", |config| {
                crate::native::NativeApp::builder()
                    .id(config.id)
                    .title(config.title)
                    .size(config.width, config.height)
                    .background(Color::hex("#101418").unwrap())
                    .content(column().padding(12.0).gap(8.0).child(
                        button("Open docs").id("docs").on_click(|ui| {
                            ui.open_webview(
                                WindowConfig::new("docs").title("Docs").url("index.html"),
                            )
                            .ok();
                        }),
                    ))
                    .build()
            })
            .unwrap();
        session
            .register_scene("tools", |config| {
                crate::native::NativeApp::builder()
                    .id(config.id)
                    .title(config.title)
                    .size(config.width, config.height)
                    .content(
                        column()
                            .padding(12.0)
                            .gap(8.0)
                            .child(text("Tools").id("label"))
                            .child(text_input("").id("field")),
                    )
                    .build()
            })
            .unwrap();

        session
            .open_native(
                Origin::Host,
                "home",
                WindowConfig::new("main").title("Home").size(480.0, 320.0),
            )
            .unwrap();
        assert_eq!(session.content_mode("main").unwrap(), ContentMode::Native);

        let (x, y) = session
            .with_native("main", |app| {
                let rect = app.rect_of("docs").unwrap().expect("button");
                rect.center()
            })
            .unwrap();
        session.pointer("main", x, y, PointerPhase::Down).unwrap();
        session.pointer("main", x, y, PointerPhase::Up).unwrap();

        assert_eq!(session.content_mode("docs").unwrap(), ContentMode::WebView);
        let (_, events) = session.events_since(0).unwrap();
        assert!(events
            .iter()
            .any(|event| { event.name == "window-opened" && event.payload["window"] == "docs" }));
        assert!(events.iter().any(|event| event.name == "click"));

        session
            .open_native(
                Origin::Webview {
                    window: "docs".into(),
                },
                "tools",
                WindowConfig::new("tools").title("Tools").size(400.0, 240.0),
            )
            .unwrap();
        let (x, y) = session
            .with_native("tools", |app| {
                let rect = app.rect_of("field").unwrap().expect("field");
                rect.center()
            })
            .unwrap();
        session.pointer("tools", x, y, PointerPhase::Down).unwrap();
        session.pointer("tools", x, y, PointerPhase::Up).unwrap();
        session.key("tools", "R").unwrap();
        session.key("tools", "u").unwrap();
        let text = session
            .with_native("tools", |app| {
                app.text_of("field").unwrap_or("").to_string()
            })
            .unwrap();
        assert_eq!(text, "Ru");

        session
            .emit(
                Origin::Webview {
                    window: "docs".into(),
                },
                "ping",
                json!({"n": 1}),
            )
            .unwrap();
        let saw = std::sync::Arc::new(std::sync::Mutex::new(false));
        let flag = std::sync::Arc::clone(&saw);
        session.on_event(move |event| {
            if event.name == "pong" {
                *flag.lock().unwrap() = true;
            }
        });
        session
            .emit(
                Origin::Native {
                    window: "tools".into(),
                },
                "pong",
                json!(null),
            )
            .unwrap();
        assert!(*saw.lock().unwrap());

        let png = session.frame_png("main").unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        assert!(shell_html("main")
            .unwrap()
            .contains("plugin:tauri-extensions|"));
        assert!(shell_html("../etc").is_err());
    }

    #[cfg(feature = "native-ui")]
    #[test]
    fn resize_and_os_close_update_the_shared_book() {
        use crate::native::{button, column, Color};

        let session = Session::new();
        session
            .register_scene("home", |config| {
                crate::native::NativeApp::builder()
                    .id(config.id)
                    .title(config.title)
                    .size(config.width, config.height)
                    .background(Color::hex("#101418").unwrap())
                    .content(column().child(button("Open docs")))
                    .build()
            })
            .unwrap();
        session
            .open_native(
                Origin::Host,
                "home",
                WindowConfig::new("main").size(200.0, 120.0),
            )
            .unwrap();
        session.drain_actions().unwrap();

        session.resize("main", 320.0, 180.0).unwrap();
        session.set_position("main", 40, 24).unwrap();
        let config = session.window("main").unwrap();
        assert_eq!(config.width, 320.0);
        assert_eq!(config.height, 180.0);
        assert_eq!(config.x, Some(40));
        let png = session.frame_png("main").unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
        assert_eq!((width, height), (320, 180));

        session.note_closed("main").unwrap();
        assert!(session.window("main").is_err());
        assert!(session
            .drain_actions()
            .unwrap()
            .iter()
            .all(|action| !matches!(action, HostAction::Close(_))));
        let (_, events) = session.events_since(0).unwrap();
        assert!(events.iter().any(|event| event.name == "window-closed"));
        session.note_closed("main").unwrap();
    }
}
