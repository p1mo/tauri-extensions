# Installation

Rust **1.88** or newer (**1.97** with `webview`, set by Tauri's dependencies). Edition 2021.

```toml
[dependencies]
tauri-extensions = { version = "0.2", features = ["native-ui"] }
```

The crate is not on crates.io yet. Use a path or a git dependency until it is.

## Features you can mix

```toml
tauri-extensions = { version = "0.2", default-features = false, features = ["router", "windows"] }
```

Default features are `router`, `windows`, `themes`, `templates`, and `native-ui`.

## WebView feature

```toml
tauri-extensions = { version = "0.2", features = ["webview", "themes"] }
```

`webview` pulls `tauri` 2. You still write `tauri::Builder` and `tauri.conf.json`. The runnable app is [`examples/shared-session`](../examples/shared-session): it opens a native window first, then a WebView, on one session.

Linux packages typically required by Tauri 2:

```text
libwebkit2gtk-4.1-dev
libgtk-3-dev
libayatana-appindicator3-dev
librsvg2-dev
patchelf
```

Package names differ by distribution. Windows needs the WebView2 loader, which the Tauri tooling installs. macOS needs Xcode.

## Native window feature

```toml
tauri-extensions = { version = "0.2", default-features = false, features = ["native-window"] }
```

`native-window` implies `native-ui`. Extra packages:

```text
pkg-config
libxkbcommon-dev
libwayland-dev
```

X11 builds also want the usual `libx11-dev` / `libxi-dev` set that `winit` documents. A display server must be running to *show* the window. `cargo check` only needs the headers.

## Headless native UI

`native-ui` links no windowing library. It is what CI and the PNG example use. Font bytes are in the crate (`assets/LiberationSans-Regular.ttf`), so text layout does not look up system fonts.

## MSRV

`rust-version` is 1.88, the floor of the locked dependencies for the default features. The `webview` dependency tree needs 1.97. Do not raise it casually.
