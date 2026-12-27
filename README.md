<p align="center">
  <img src="docs/frames/01-welcome.png" width="820" alt="Native window painted by the software renderer: welcome, a button, a grid, a text field">
</p>

<h1 align="center">tauri-extensions</h1>

<p align="center">
  Tauri 2 windows.<br>
  Or skip the WebView — Taffy lays out the widgets, tiny-skia paints the pixels.
</p>

[Window controls and platform setup](docs/window-controls.md)


<p align="center">
  <img alt="Rust 1.88+" src="https://img.shields.io/badge/rust-1.88%2B-c4552a">
  <img alt="Tauri 2.3" src="https://img.shields.io/badge/tauri-2.3-24c8b0">
  <img alt="Taffy 0.17" src="https://img.shields.io/badge/layout-taffy_0.17-3d9a8b">
  <img alt="version 0.2.0" src="https://img.shields.io/badge/version-0.2.0-1c242c">
  <img alt="MIT or Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-6b7280">
</p>

<p align="center">
  <img src="docs/frames/01-welcome.png" width="23%" alt="First paint">
  <img src="docs/frames/02-hover.png" width="23%" alt="Button hover">
  <img src="docs/frames/03-clicked.png" width="23%" alt="After two clicks">
  <img src="docs/frames/04-typed.png" width="23%" alt="After typing">
</p>

<p align="center"><sub>Those four frames are the output of <code>native_counter</code>. No display server.</sub></p>

Not published. No crates.io badge and no CI badge until a repository runs [`.github/workflows/ci.yml`](.github/workflows/ci.yml).

## Install

```toml
tauri-extensions = { path = "../tauri-extensions" }
```

Default features: `router`, `windows`, `themes`, `templates`, `native-ui`.
`webview` and `native-window` stay off — they need a WebView SDK or a display.

```bash
cargo run --example native_counter --features native-ui
cargo run --example window_state --features windows
cargo run --example router_demo --features router
```

## Both windows, one session

Tauri hosts the process. A native window and a WebView share a [`Session`](src/bridge/mod.rs): either one can open the other, and both see the same events. `native::run` stays the display-server path when there is no WebView at all.

```rust
session.register_scene("home", |config| {
    NativeApp::builder()
        .id(config.id)
        .title(config.title)
        .size(config.width, config.height)
        .content(column().child(button("Docs").on_click(|ui| {
            ui.open_webview(WindowConfig::new("docs").url("index.html")).ok();
            ui.emit("opened", serde_json::json!({ "from": "home" })).ok();
        })))
        .build()
})?;

session.open_native(Origin::Host, "home", WindowConfig::new("main"))?;
```

```js
await invoke("plugin:tauri-extensions|open_native", {
  scene: "home", id: "tools", title: "Tools",
});
await invoke("plugin:tauri-extensions|emit", { name: "ping", payload: { n: 1 } });
```

Inside Tauri the native window is a Tauri window painted by the software renderer. The page forwards clicks and keys onto the session, because Tauri does not deliver those events for a window with no WebView. Details in [limitations](docs/limitations.md).

```bash
cargo run --manifest-path examples/shared-session/Cargo.toml
```

That is a full Tauri app. Home opens first. **Open desk** creates the WebView. The desk can open Notes. Needs a WebView SDK. See [examples/shared-session](examples/shared-session/README.md).

## Native UI

```rust
use tauri_extensions::native::{button, column, text, Color, NativeApp};

let mut app = NativeApp::builder()
    .id("main")
    .title("My Native Application")
    .size(960.0, 640.0)
    .background(Color::hex("#101418")?)
    .content(
        column()
            .padding(28.0)
            .gap(18.0)
            .child(text("Welcome").font_size(32.0))
            .child(button("Click me").id("inc").on_click(|ui| {
                ui.set_text("status", "Clicked").ok();
            }))
            .child(text("Ready").id("status")),
    )
    .build()?;

app.render()?.save_png("welcome.png")?;
```

## Click, type, scroll

```rust
use tauri_extensions::native::Key;

let rect = app.rect_of("inc")?.expect("button");
let (x, y) = rect.center();
app.click_at(x, y)?;
app.key(Key::Char('R'))?;
app.scroll_at(x, y, -24.0)?;
app.render()?.save_png("after.png")?;
```

## OS window

`native-window`. Own event loop, for an app that never opens a WebView. Do not call this from a Tauri callback. A native window and a WebView in one process use the session above; Tauri hosts both.

```rust
tauri_extensions::native::run(app)?;
```

```bash
cargo run --example native_counter --features native-window -- --window
```

## WebView

`webview`.

```rust
use tauri_extensions::webview::PluginBuilder;
use tauri_extensions::windows::{ContentMode, WindowConfig};

tauri::Builder::default()
    .plugin(PluginBuilder::new(app_data.join("windows.bin")).build())
    .setup(|app| {
        let config = WindowConfig::new("main")
            .title("Dashboard")
            .content_mode(ContentMode::WebView)
            .size(1100.0, 720.0)
            .url("index.html");
        tauri_extensions::webview::open_window(app.handle(), config)?;
        Ok(())
    })
    .run(tauri::generate_context!())?;
```

## Remember where it was

Position and size are separate fields. `open` does not truncate the file. Close does not call `process::exit`.

```rust
use tauri_extensions::windows::{ContentMode, WindowConfig, WindowStatePatch, WindowStateStore};

let mut store = WindowStateStore::open("windows.bin")?;
store.update("main", WindowStatePatch {
    x: Some(40),
    y: Some(60),
    width: None,      // leave the saved width alone
    height: None,
    maximized: None,
});
store.save()?;

let mut config = WindowConfig::new("main").size(800.0, 600.0);
store.apply_to_config(&mut config);
```

## Router

Sync or async. `<name>` is a path param. With `webview`, the same router can sit on a custom scheme.

```rust
use tauri_extensions::router::{Request, Response, Router, StatusCode};

let router = Router::new()
    .get("/hello/<name>", |_state, request| {
        let name = request.param("name").unwrap_or("world");
        Response::text(StatusCode::OK, format!("Hello {name}"))
    })?
    .post_async("/echo", |_state, request| async move {
        Response::bytes(StatusCode::OK, "application/octet-stream", request.body().to_vec())
    })?;

let hello = router.dispatch_blocking(&(), Request::get("/hello/ada"));
assert_eq!(hello.body_text().unwrap_or(""), "Hello ada");
```

## Themes

Names must look like `--token`. Quotes, braces, and angle brackets are rejected.

```rust
use tauri_extensions::themes::{Theme, ThemeRegistry};

let theme = Theme::parse("ink", r#"{ "--bg": "#101418", "--fg": "#e7ece8" }"#)?;
let css = theme.to_css()?;

let mut themes = ThemeRegistry::new("ink");
themes.insert(theme);
let js = themes.default_javascript()?;
```

## Templates

Handlebars, strict mode. A missing variable is an error.

```rust
use tauri_extensions::templates::TemplateEngine;

let mut templates = TemplateEngine::new();
templates.register_string("hello", "Hello {{name}}")?;
let html = templates.render("hello", &serde_json::json!({ "name": "Ada" }))?;
```

Load a directory the same way: `templates.load_dir("templates", "hbs")?`.

## Features

| Feature | You get | System libraries |
| --- | --- | --- |
| `router` | Path router | — |
| `windows` | `WindowConfig`, TXW2 state | — |
| `themes` | Palette, CSS, JS | — |
| `themes-github` | Download themes (rustls) | — |
| `templates` | Handlebars | — |
| `native-ui` | Widgets, Taffy, renderer | — |
| `native-window` | `winit` + `softbuffer` | Display, xkbcommon |
| `webview` | Tauri 2 plugin | WebView SDK |
| `all` | The portable set | — |

`all` does not enable `webview` or `native-window`.

## Docs

[Overview](docs/overview.md) · [Native UI](docs/native-ui.md) · [Windows](docs/windows.md) · [Limitations](docs/limitations.md)

```bash
cargo doc --features all --no-deps --open
```

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.

The bundled face is Liberation Sans, SIL Open Font License. See [`assets/LICENSE-LIBERATION.txt`](assets/LICENSE-LIBERATION.txt).
