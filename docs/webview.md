# WebView mode

Feature: `webview`. Not included in `all` or in the default set.

The module is `tauri_extensions::webview`. It compiles against Tauri 2.3.

## What it is

A Tauri plugin named `tauri-extensions` plus helpers:

- `PluginBuilder` registers the plugin, optionally a `Router<()>` on a URI scheme, and a `WindowStateStore`.
- `open_window` builds a `WebviewWindow` from `WindowConfig`.
- `show_window` is the command the frontend may call to show and focus an existing label.
- `inject_theme` (also needs `themes`) evals the theme script on one window.

## What it is not

`open_window` rejects `ContentMode::Native`. A native window inside a Tauri process is opened with `Session::open_native`, which the plugin shows on Tauri's event loop. The page is a shell: it displays the software renderer's PNG and posts pointer, hover, keys, and scroll back onto the same session. The pixels are the native renderer. The OS window is Tauri's, so there is one event loop.

`native::run` must not be called from plugin setup or from a command. On macOS the process will deadlock or abort. That function is the display path when the app has no WebView at all. It cannot open a WebView. When you want both, Tauri hosts, and either window opens the other through the session.

## Minimal plugin

```rust
use tauri_extensions::router::{Response, Router, StatusCode};
use tauri_extensions::webview::PluginBuilder;
use tauri_extensions::windows::{ContentMode, WindowConfig};

fn router() -> tauri_extensions::Result<Router> {
    Router::new().get("/ping", |_state, _request| {
        Response::text(StatusCode::OK, "pong")
    })
}

fn setup(app: &tauri::AppHandle) -> tauri_extensions::Result<()> {
    let config = WindowConfig::new("main")
        .content_mode(ContentMode::WebView)
        .title("Dashboard")
        .size(1100.0, 720.0)
        .url("index.html");
    tauri_extensions::webview::open_window(app, config)?;
    Ok(())
}

// tauri::Builder::default()
//     .plugin(PluginBuilder::new(state_path).scheme("ext").router(router()?).build())
//     .setup(|app| setup(app.handle()).map_err(|err| err.into()))
```

Requests to `ext://localhost/ping` are dispatched through the router. The path and query are normalized the same way as direct `Router::dispatch` calls. The response status, headers, and body are copied onto the scheme response. A header the `http` crate rejects becomes a 500 text body instead of a panic.

## Geometry

If the plugin is installed, `open_window` applies the stored record before building the window. Later:

- `WindowEvent::Moved` writes logical `x` and `y` and saves.
- `WindowEvent::Resized` writes logical `width` and `height` and saves.
- `CloseRequested` saves and lets the window close.

A move does not clear the stored size. Setup does not create an empty file over a good one. `ExitRequested` is ignored. The old plugin called `std::process::exit(0)` there, which skipped destructors and looked like a successful shutdown even when the runtime wanted to cancel the exit.

## Permissions

`permissions/default.toml` allows `show_window`, `emit`, `open_webview`, `open_native`, `pointer`, and `key`. `show_window` shows a window. It does not minimize, maximize, or close, and the permission text says so. The JavaScript names are `plugin:tauri-extensions|show_window` and the same prefix for the other commands.

## Themes

With features `webview` and `themes`:

```rust
tauri_extensions::webview::inject_theme(&window, &theme)?;
```

The script assigns custom properties on `document.documentElement`. It is not string-concatenated from raw theme values.

## Capability note

Register the plugin before creating WebViews. Tauri only attaches custom schemes to webviews created afterwards.
