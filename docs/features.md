# Feature flags

| Feature | Dependencies | In `default` | In `all` |
| --- | --- | --- | --- |
| `router` | none | yes | yes |
| `windows` | `bincode` | yes | yes |
| `themes` | none | yes | yes |
| `themes-github` | `themes`, `reqwest` (rustls) | no | yes |
| `templates` | `handlebars`, `walkdir` | yes | yes |
| `native-ui` | `windows`, `taffy`, `tiny-skia`, `fontdue`, `png` | yes | yes |
| `native-window` | `native-ui`, `winit`, `softbuffer` | no | no |
| `webview` | `router`, `windows`, `tauri`, build-dep `tauri-plugin` | no | no |

## Why `all` is not everything

`--all-features` is the switch people put in CI. If it included `webview`, every CI machine would need WebKit headers, and a native-only contributor could not run the suite. `all` is the portable closure. Enable the OS features by name:

```bash
cargo check --features webview
cargo check --features native-window
```

## Independence

These must compile on their own:

```bash
cargo check --no-default-features
cargo check --no-default-features --features router
cargo check --no-default-features --features windows
cargo check --no-default-features --features themes
cargo check --no-default-features --features themes-github
cargo check --no-default-features --features templates
cargo check --no-default-features --features native-ui
```

`native-ui` implies `windows` because a native app carries a `WindowConfig`. `themes-github` implies `themes`. `webview` implies `router` and `windows`.

GitHub **URL construction** is part of `themes`, so you can test paths without HTTP. The actual GET is compiled only with `themes-github`.

## docs.rs

`package.metadata.docs.rs` builds the portable features and sets `--cfg docsrs`, so feature badges show up on items. It does not build `webview` or `native-window`.
