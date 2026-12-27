//! Native UI that does not embed a WebView.
//!
//! Layout is [Taffy](https://docs.rs/taffy) 0.17 (`TaffyTree`). Painting is a
//! software renderer that consumes those rectangles. Input is
//! hit-tested against the same rectangles.
//!
//! Taffy does not open windows or draw pixels. Presentation to an OS window
//! is a separate optional backend (`run`, feature `native-window`)
//! using `winit` and `softbuffer`. That backend has its own event loop and is
//! **not** driven by Tauri's loop — mixing the two on one thread is unsafe on
//! several platforms, so they stay explicit.
//!
//! Headless use (`NativeApp::render`, `click_at`, `key`) works without a
//! display. That is what the tests and the `native_counter` example exercise.
//!
//! # Limits
//!
//! * Text is rasterized with `fontdue` from the bundled Liberation Sans font.
//!   There is no HarfBuzz shaping, so complex scripts and emoji are not
//!   supported. Missing glyphs leave a gap the width of the font's advance.
//! * No accessibility tree, IME, or system clipboard.
//! * The software renderer clips to rectangles. Rounded corners are drawn, but
//!   a scroll clip cuts them with a hard edge.
//! * `native-window` needs a display server plus the usual X11/Wayland dev
//!   headers. It is not part of the default or `all` features.

/// Window-level behavior assigned to a native element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAction {
    /// Maximize button with a snap layout picker.
    Snap,
    /// System window drag region.
    Drag,
    /// Minimize the hosting window.
    Minimize,
    /// Request a close of the hosting window.
    Close,
}

mod app;
mod color;
mod geom;
mod render;
mod style;
mod text;
mod tree;
mod widget;

#[cfg(feature = "native-window")]
mod os_window;

pub use app::NativeApp;
pub use color::Color;
pub use geom::Rect;
pub use render::Frame;
pub use style::{fraction, px, Align, Dim, Edges, Justify, Track};
pub use text::TextEngine;
pub use widget::{
    block, button, column, flow, grid, image_rgba, panel, row, scroll, text, text_input, El, Key,
    Ui, Value,
};

/// Run `app` on a real OS window.
///
/// Only available with the `native-window` feature. Must be called on the
/// main thread. Returns when the window closes.
#[cfg(feature = "native-window")]
#[cfg_attr(docsrs, doc(cfg(feature = "native-window")))]
pub fn run(app: NativeApp) -> crate::Result<()> {
    os_window::run(app)
}

/// Launch the standalone Android presenter from the NativeActivity entry point.
#[cfg(all(target_os = "android", feature = "native-window"))]
pub fn run_android(
    app: NativeApp,
    activity: winit::platform::android::activity::AndroidApp,
) -> crate::Result<()> {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    let event_loop = winit::event_loop::EventLoop::builder()
        .with_android_app(activity)
        .build()
        .map_err(|e| crate::Error::Native(e.to_string()))?;
    os_window::run_loop(app, event_loop)
}
