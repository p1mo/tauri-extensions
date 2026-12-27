# Plugin setup

The Tauri integration is the `webview` feature. Read [WebView mode](webview.md) for the behavior. This page is the wiring.

## Register

```rust
use tauri_extensions::webview::{init, PluginBuilder};

// Defaults: scheme "ext", state file "window-state.bin" in the working directory.
let plugin = init::<tauri::Wry>();

// Or pick a path inside the app data directory.
let plugin = PluginBuilder::new(path).scheme("ext").build::<tauri::Wry>();
```

Put the plugin on `tauri::Builder` before `setup` creates windows.

`build.rs` calls `tauri_plugin::Builder` only when `webview` is enabled. It declares `show_window`, `emit`, `open_webview`, `open_native`, `pointer`, and `key`. The committed files under `permissions/` match those commands. The default set allows all of them.

## One session, both windows

```rust
use tauri_extensions::bridge::{Origin, Session};
use tauri_extensions::native::{button, column, NativeApp};
use tauri_extensions::webview::{realize, PluginBuilder};
use tauri_extensions::windows::WindowConfig;

let session = Session::new();
session.register_scene("home", |config| {
    NativeApp::builder()
        .id(config.id)
        .title(config.title)
        .size(config.width, config.height)
        .content(column().child(button("Docs").on_click(|ui| {
            ui.open_webview(WindowConfig::new("docs").url("index.html")).ok();
        })))
        .build()
})?;

tauri::Builder::default()
    .plugin(PluginBuilder::new(path).session(session.clone()).build())
    .setup(move |app| {
        session.open_native(Origin::Host, "home", WindowConfig::new("main").title("Home"))?;
        realize(app.handle())?;
        Ok(())
    })
    .run(tauri::generate_context!())?;
```

From the WebView:

```js
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

await invoke("plugin:tauri-extensions|open_native", {
  scene: "home",
  id: "tools",
  title: "Tools",
});
await invoke("plugin:tauri-extensions|open_webview", {
  id: "docs",
  title: "Docs",
  url: "index.html",
});
await invoke("plugin:tauri-extensions|emit", { name: "theme", payload: { id: "ink" } });
await listen("tauri-extensions:event", (event) => {
  console.log(event.payload);
});
```

`listen` receives clicks, opens, closes, and emits from either side. Start on a WebView and open native, or start on native and open a WebView. Same session. A native click that calls `open_webview` is applied on Tauri's main thread before the command returns to the shell page.

The app in [`examples/shared-session`](../examples/shared-session) is that setup, with a Desk page and a second native window. From the crate root: `cargo run --manifest-path examples/shared-session/Cargo.toml`.

## Capabilities

In your app's capability file, allow the plugin's default set or the single permission:

```json
{
  "identifier": "main",
  "windows": ["main"],
  "permissions": ["tauri-extensions:default"]
}
```

The exact prefix follows Tauri's plugin permission rules for the plugin name `tauri-extensions`.

## Frontend

```js
import { invoke } from "@tauri-apps/api/core";

await invoke("plugin:tauri-extensions|show_window", { label: "main" });
```

A missing label rejects the promise. It does not kill the process.

## Shutdown

Do not add an `ExitRequested` handler that calls `process::exit`. Let Tauri exit. The plugin saves geometry on close, move, and resize, which covers the normal path. If you need a last save on `RunEvent::Exit`, call `WindowStateStore::save` yourself from your own handler. The store lives in `PluginState`, managed on the app.

## Templates in a WebView

Templates are not a Tauri command. Render them in a route and return HTML:

```rust
let html = engine.render("page", &data)?;
Response::html(StatusCode::OK, html)
```

Strict mode is on, so a missing field is an error instead of an empty string.
