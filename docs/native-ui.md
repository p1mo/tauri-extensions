# Native UI

Feature: `native-ui`. This is a real widget tree, not a Taffy demo that returns node ids.

```rust
use tauri_extensions::native::{button, column, text, text_input, Color, Key, NativeApp, Value};

let mut app = NativeApp::builder()
    .id("main")
    .title("My Native Application")
    .size(960.0, 640.0)
    .resizable(true)
    .background(Color::hex("#101418")?)
    .content(
        column()
            .padding(28.0)
            .gap(18.0)
            .child(text("Welcome").font_size(32.0))
            .child(button("Click me").id("inc").on_click(|ui| {
                let next = ui.value("clicks").and_then(|v| v.as_int()).unwrap_or(0) + 1;
                ui.set_value("clicks", Value::Int(next));
                ui.set_text("count", &format!("Clicks: {next}")).ok();
            }))
            .child(text("Clicks: 0").id("count"))
            .child(text_input("Type here").id("field")),
    )
    .build()?;

app.render()?.save_png("welcome.png")?;
let rect = app.rect_of("inc")?.expect("button laid out");
app.click_at(rect.center().0, rect.center().1)?;
app.key(Key::Char('R'))?;
```

`NativeAppBuilder::build` mounts the tree, loads Liberation Sans, and runs layout at the configured size. `render` returns a straight RGBA `Frame`.

## Example

```bash
cargo run --example native_counter --features native-ui
```

Writes `examples/output/01-welcome.png`, `02-hover.png`, `03-clicked.png`, and `04-typed.png`. Override the directory with `NATIVE_UI_OUT`. The example then prints the click count and the text field.

```bash
cargo run --example native_counter --features native-window -- --window
```

Opens an OS window instead of writing PNGs. That feature is not part of `all` and needs the packages in [installation](installation.md). The window loop is `native::run`. Do not call it from a Tauri command. To open a native window and a WebView in one process, register the scene on a [`Session`](plugin.md) and let the Tauri plugin host both.

## Custom widgets

An `El` is a node plus style plus optional callbacks. You do not subclass a trait object to add a control. Write a function that returns an `El`:

```rust
fn tile(title: &str, body: &str) -> tauri_extensions::native::El {
    tauri_extensions::native::panel()
        .child(tauri_extensions::native::text(title).font_size(18.0))
        .child(tauri_extensions::native::text(body))
}
```

Callbacks are `FnMut(&mut Ui)`. `Ui` can change text, values, and scroll offsets. When the tree is attached to a session it can also `emit`, `open_webview`, and `open_native`. After a callback, the tree is laid out again before the next paint. A standalone `NativeApp` that was never attached returns an error from those three methods.

## Values

`Ui::set_value` / `value` store `Value::Int`, `Value::Text`, or `Value::Bool` on the app, keyed by string. They are not widgets. Use them for counters and flags that more than one callback reads.

## Window fields

The builder sets the same facts as `WindowConfig`: id, title, size, resizable, decorations. `native::run` copies title, size, resizable, and decorations onto the winit window. Always-on-top and fullscreen are stored on `WindowConfig` for the WebView backend; the winit presenter in this version does not apply them. See [limitations](limitations.md).
