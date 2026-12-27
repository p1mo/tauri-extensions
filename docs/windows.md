# Windows

`windows` is the shared model. It does not open an OS window.

## Config

```rust
use tauri_extensions::windows::{ContentMode, WindowConfig};

let config = WindowConfig::new("settings")
    .title("Settings")
    .content_mode(ContentMode::Native)
    .size(960.0, 600.0)
    .min_size(640.0, 400.0)
    .position(40, 40)
    .resizable(true)
    .always_on_top(true)
    .fullscreen(false)
    .url("index.html");
```

`size` clamps non-finite and sub-1 values to 1. `url` is ignored by native mode. The id is the Tauri label in WebView mode.

`platform_label("main")` returns `desktop-main` or `mobile-main`. The 0.1 helper used `not(all(android, ios))`, which is true for every real target, including phones. The new helper matches either mobile OS.

## Manager

`WindowManager` tracks phase for many windows: created, visible, minimized, maximized, hidden, closed. `focus` moves the id to the front of the z-order. `close` returns the record; later commands for that id return `Error::WindowNotFound`. `set_size` ignores non-finite sizes.

This is bookkeeping you can test. The WebView backend and the native app are responsible for applying it to a real window.

## State file

```rust
use tauri_extensions::windows::{WindowStatePatch, WindowStateStore};

let mut store = WindowStateStore::open("windows.bin")?;
store.update("main", WindowStatePatch {
    x: Some(10),
    y: Some(20),
    width: None,
    height: None,
    maximized: None,
});
store.save()?;

let mut config = WindowConfig::new("main").size(800.0, 600.0);
store.apply_to_config(&mut config);
assert_eq!(config.x, Some(10));
assert_eq!(config.width, 800.0);
```

Rules that 0.1 got wrong, and that tests cover:

- `open` on an existing file does not rewrite it.
- A patch that sets only `x` does not clear `width`.
- Position is restored from `x` and `y`. Size is restored from `width` and `height`.
- A second record with the same id is an error when decoding, and `upsert` collapses duplicates in memory.
- A corrupt file returns `Error::CorruptState` and leaves the previous file untouched.
- Save is write-temp-then-rename.

The on-disk layout is the ASCII magic `TXW2`, then bincode 2. Version 2 records use string ids. Version 0.1 files (a bare list of `{label, pos, size}`) still decode.
