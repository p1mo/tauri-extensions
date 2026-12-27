# Limitations

Honest limits. None of these are "coming in the next function" unless a later changelog says so.

## Event loops

`native::run` creates a winit event loop and blocks until that window closes. It cannot open a WebView. Tauri already owns the process thread.

When both kinds of window are open, Tauri is the host. [`bridge::Session`](../src/bridge/mod.rs) is the shared book: a native widget can `open_webview`, a WebView command can `open_native`, and both sides `emit` onto one stream. The plugin applies that work on Tauri's main thread.

Tauri's public `WindowEvent` has no cursor or keyboard variants. A native window inside Tauri is therefore a Tauri window whose page shows the software renderer's PNG and posts pointer and key events back through the same commands a normal WebView uses. The pixels are still the native renderer. The OS window is Tauri's, so there is one event loop.

The winit presenter does not set always-on-top or fullscreen, even though `WindowConfig` stores those flags for the WebView backend. Native trees are not `Send` (Taffy stores packed pointers), so they stay on the thread that created them. The plugin hops commands onto Tauri's main thread for that reason.

## Rendering

- Software rendering only. No wgpu backend.
- One font: Liberation Sans Regular. No bold, italic, or fallback chain.
- No HarfBuzz. Complex scripts, combining marks, and emoji will not shape correctly. A missing glyph advances by the font's empty advance and draws nothing.
- No shadows, blurs, or nine-patch images.
- Scroll clipping is rectangular.
- Images are raw RGBA you already decoded. There is no PNG/JPEG loader in the widget API. `Frame::save_png` only writes output.
- No accessibility tree, no screen-reader names beyond the visible text, no IME, no system clipboard, no high-contrast theme.

## Input

- One pointer button (left) in the OS backend.
- No key repeat.
- Text inputs are a single unstyled line with no caret drawing. Focus is tracked, but the caret is not a painted glyph.
- Drag reports pointer deltas. It does not reorder children for you.

## WebView

- Tested by API review against Tauri 2.3, not by a WebKit build in every environment. The `webview` CI job is the place that compile runs.
- Custom schemes must be registered before webviews exist. That is a Tauri rule.
- Theme injection is `eval` of the generated script. It is not a Tauri isolation pattern, and it does not set a Content-Security-Policy for you.
- Permissions cover `window_action`, `show_window`, `emit`, `open_webview`, `open_native`, `pointer`, and `key`.

## Themes and templates

- Color validation is a syntax allowlist, not a full CSS parser. `var(--token)` is not resolved by the library.
- GitHub downloads are unauthenticated and unverified beyond HTTPS and the JSON schema.
- Handlebars strict mode does not sandbox templates. Do not render untrusted templates.

## Platforms

`native-ui` is pure Rust and is what the unit tests run. `native-window` and `webview` depend on system libraries and are excluded from `cargo test --features all` for that reason. Mobile (`android`, `ios`) is recognized by `platform_label` only. There is no mobile renderer.
