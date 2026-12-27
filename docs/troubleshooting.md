# Troubleshooting

## `cargo test --features all` cannot find WebKit or X11

That is expected. `all` does not enable `webview` or `native-window`. If you passed `--all-features` and the build script died in `webkit2gtk`, you asked for the OS feature. Use `--features all` (the crate feature named `all`) or `--no-default-features --features native-ui`.

## `native-window` fails in `pkg-config`

Install `pkg-config`, `libxkbcommon-dev`, and `libwayland-dev` (and X11 headers if winit selects X11). Then `cargo check --features native-window`. A successful check does not mean a window appeared. `native::run` needs a display.

## The PNG example shows empty text

The font is embedded. If text is missing, the widget has no string or the color matches the background. `TextEngine::bundled` fails only if the bytes in the binary are truncated; that is `Error::Native`, not a silent fallback to a system font.

## Layout size is 0

A leaf with indefinite width and height and no text or image measures as 0. Give it `width` / `height`, or put text in it. Percentage sizes need a parent with a definite size. The root follows the `NativeApp` size.

## Clicks do nothing

`click_at` uses layout coordinates, origin top-left of the window. Use `rect_of("id")` after `render` or any input call that lays out. Clicks outside the node, or on a node covered by a later sibling, miss. The handler must be on the node or an ancestor.

## State file is empty after restart

`open` does not create a file. `save` does. If the path's parent directory is not writable, `save` returns `Error::Io` and the previous file stays. A second process writing the same path can race; the rename is atomic on one machine, but two writers do not merge.

## Restored window has the wrong origin

Check you are not reading a 0.1 file that stored size in the position slot. 0.2 decodes `pos` as position and `size` as size. New files store the fields separately. `apply_to_config` will not copy a missing axis.

## Theme rejected

`InvalidTheme` names the property. The usual causes are a missing `--` prefix, a color name outside the allowlist (`rebeccapurple` is rejected; `teal` is accepted), or a value copied from CSS with `!important` or a semicolon.

## Route 404 for a URL that looks right

The router sees the path only. A scheme URL `ext://localhost/hello` has path `/hello`. A missing leading slash is normalized. A trailing slash is a different path unless you registered it. Percent-encoded dots are decoded before `..` is resolved.

## Method 405

The path matched a different method. The `Allow` header lists the methods that matched the path. `Method::Any` matches every method and will shadow later routes for that path because first match wins.

## `process::exit` on quit

That was 0.1. 0.2 does not exit the process from the plugin. If the app still dies immediately, the call is in your own `on_event` handler.

## Docs fail with missing `webview`

`cargo doc --features all` does not document the Tauri module, because that feature is not in `all`. Documenting it requires WebKit headers: `cargo doc --features webview --no-deps`.
