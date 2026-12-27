//! Extensions for Tauri 2 applications.
//!
//! The crate is split so a WebView app and a native Rust UI can coexist
//! without forcing each other's dependencies:
//!
//! * [`router`] — method-aware path routing for custom URI schemes
//!   and plain Rust services.
//! * [`windows`] — window configuration, lifecycle, and state
//!   persistence that does not need a live window.
//! * [`bridge`] — one session so a native window and a WebView can open
//!   each other and share events.
//! * [`themes`] — JSON theme loading, validation, and safe CSS/JS
//!   emission. Optional GitHub download via `themes-github`.
//! * [`templates`] — Handlebars templates (`templates` feature).
//! * [`native`] — widgets, [Taffy](https://docs.rs/taffy) layout,
//!   input, and a real software renderer (`native-ui`). An OS window backend is
//!   optional (`native-window`) because it needs a display server and system
//!   headers.
//! * [`webview`] — Tauri 2 plugin, WebView windows, and the URI
//!   scheme bridge (`webview` feature, requires WebKitGTK or the platform
//!   WebView SDK).
//!
//! # Feature flags
//!
//! | Feature | What it enables |
//! | --- | --- |
//! | `router` | Path router |
//! | `windows` | Window model, bincode state store, shared session |
//! | `themes` | Theme registry |
//! | `themes-github` | GitHub directory client for themes |
//! | `templates` | Handlebars engine |
//! | `native-ui` | Taffy layout, widgets, software renderer |
//! | `native-window` | `winit` + `softbuffer` presenter |
//! | `webview` | Tauri 2 integration |
//! | `all` | Every feature that builds without system UI libraries |
//!
//! `webview` and `native-window` are **not** part of `all`. They link platform
//! libraries (WebKitGTK, X11/Wayland) that are not portable to test on every
//! machine. Enable them explicitly in your application.
//!
//! # Modes
//!
//! ```text
//! Session
//!     ├─ ContentMode::WebView   → Tauri WebviewWindow  (feature = "webview")
//!     └─ ContentMode::Native    → NativeApp
//!            ├─ widget tree
//!            ├─ TaffyTree layout
//!            ├─ input / hit testing
//!            └─ software renderer → pixmap
//!                  ├─ inside Tauri: a shell WebView shows the pixmap and
//!                  │    forwards pointer and keys onto the same Session
//!                  └─ without Tauri: winit + softbuffer (feature = "native-window")
//! ```
//!
//! Taffy computes rectangles. It does not draw pixels. Drawing is done by the
//! software renderer in [`native::render`](crate::native::render).

#![deny(missing_docs)]
#![forbid(unsafe_code)]
#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod error;
pub mod util;

#[cfg(feature = "router")]
#[cfg_attr(docsrs, doc(cfg(feature = "router")))]
pub mod router;

#[cfg(feature = "windows")]
#[cfg_attr(docsrs, doc(cfg(feature = "windows")))]
pub mod windows;

#[cfg(feature = "windows")]
#[cfg_attr(docsrs, doc(cfg(feature = "windows")))]
pub mod bridge;

#[cfg(feature = "themes")]
#[cfg_attr(docsrs, doc(cfg(feature = "themes")))]
pub mod themes;

#[cfg(feature = "templates")]
#[cfg_attr(docsrs, doc(cfg(feature = "templates")))]
pub mod templates;

#[cfg(feature = "native-ui")]
#[cfg_attr(docsrs, doc(cfg(feature = "native-ui")))]
pub mod native;

#[cfg(feature = "webview")]
#[cfg_attr(docsrs, doc(cfg(feature = "webview")))]
pub mod webview;

pub use error::{Error, Result};

/// Common imports for the features enabled on this build.
pub mod prelude {
    pub use crate::error::{Error, Result};

    #[cfg(feature = "router")]
    pub use crate::router::{Method, Request, Response, Router, StatusCode};

    #[cfg(feature = "windows")]
    pub use crate::windows::{ContentMode, WindowConfig, WindowManager, WindowStateStore};

    #[cfg(feature = "windows")]
    pub use crate::bridge::{AppEvent, Origin, Session};

    #[cfg(feature = "themes")]
    pub use crate::themes::{Theme, ThemeRegistry};

    #[cfg(feature = "templates")]
    pub use crate::templates::TemplateEngine;

    #[cfg(feature = "native-ui")]
    pub use crate::native::{
        button, column, grid, image_rgba, panel, px, row, scroll, text, text_input, Color, Dim, El,
        Frame, Key, NativeApp, Value,
    };
}
