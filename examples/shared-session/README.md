# Shared Session

A Tauri 2 application. It does not use `native::run`.

Home is a native window (the software renderer, shown by Tauri). **Open desk** creates a WebView. The desk can open Notes, a second native window, and send a ping that Home paints into its status line. Clicks, opens, and emits are one stream.

```bash
cargo run --manifest-path examples/shared-session/Cargo.toml
```

Run that from the `tauri-extensions` directory. The first build needs a WebView SDK:

- Linux: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `patchelf`
- Windows: WebView2
- macOS: Xcode

Window geometry is remembered in the temp file `tauri-extensions-shared-session.bin`. Set `SHARED_SESSION_STATE` to use another path.

The Desk page is `ui/index.html`. No Node toolchain. The native shell is served on the `ext` scheme and only forwards pointer and keys; the pixels are still the Rust renderer.

## Interactive preview

Hover **Count** on Home, click it, and press Enter to repeat. Type into the field. Open Desk and Notes to check that each window responds independently. Try resizing Home before clicking again.

The native scenes in [scenes.rs](src/scenes.rs) use [the shared Rust title bar](../common/titlebar.rs). Desk uses the matching markup in [index.html](ui/index.html). Drag the title to move the window. Windows and Linux have minimize, layout and close controls. macOS uses the system traffic lights. See [platform setup](../../docs/window-controls.md) for Windows Snap Layouts.

For a standalone interactive example run `cargo run --features native-window --example window_controls`. The PNGs written by `native_counter` are static snapshots. Pass `--features native-window --example native_counter -- --window` to `cargo run` to interact with that example.
