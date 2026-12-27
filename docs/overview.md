# Overview

`tauri-extensions` is a Rust library for Tauri 2 applications that also works without Tauri.

It covers five jobs:

1. Describe a window (`WindowConfig`) and remember where it was.
2. Open that window as a Tauri WebView, when the `webview` feature is on.
3. Or build the interface in Rust: widgets, Taffy layout, input, and a software renderer.
4. Route custom URI scheme requests, including async handlers.
5. Load themes and Handlebars templates without letting a theme file inject script.

The crates are split so a WebView app does not compile Taffy, and a native app does not compile Tauri. See [features](features.md).

Version 0.2.0 replaces the 0.1 sketch. The old plugin called `process::exit` on shutdown, wiped the state file during setup, and restored position from the size fields. Those bugs have regression tests. The scratch directories (`_old`, `fdsfsf`) are gone.

## Two ways to put a window on screen

**WebView.** HTML, CSS, and JavaScript inside Tauri. Use this when you already have a frontend. The library creates the window, restores geometry, injects a validated theme, and can answer a custom scheme with the router.

**Native.** You build a tree of `El` values, Taffy lays them out, and tiny-skia paints a pixmap. The `native_counter` example writes that pixmap to PNG with no display server. Inside a Tauri app the same pixmap is shown in a Tauri window and shares events with WebViews. `native-window` presents the pixmap in a `winit` window, and that loop cannot open a WebView.

You pick the mode per window, and when Tauri is hosting they share one session:

```rust
session.open_native(Origin::Host, "home", WindowConfig::new("main"))?;
// a native button can call ui.open_webview(...)
// a WebView can invoke open_native for another scene
```

`ContentMode` is data. It does not open anything by itself. `Session::open_webview` and `Session::open_native` ask the host to create the window. `webview::open_window` accepts only `WebView`. `native::run` is only for an app with no WebView. See [plugin](plugin.md).

## Further reading

- [Architecture](architecture.md)
- [Installation](installation.md)
- [Native UI](native-ui.md)
- [WebView plugin](plugin.md)
- [Limitations](limitations.md)
- [Troubleshooting](troubleshooting.md)
