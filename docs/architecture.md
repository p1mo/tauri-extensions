# Architecture

```text
Session                                         (feature "windows")
        |                                    |
        | WebView                            | Native
        v                                    v
webview::open_window                    native::NativeApp
        |                                    |
        +-- Tauri WebviewWindow              +-- widget tree (El)
        +-- URI scheme → Router              +-- TaffyTree
        +-- theme JavaScript                 +-- hit testing
        +-- state on move/resize/close       +-- software renderer (Frame)
                                             +-- inside Tauri: shell page shows the PNG
                                             +-- without Tauri: optional winit loop
```

## Why the split

Tauri's event loop and winit's event loop both want the main thread. Nesting them is undefined on macOS and unreliable elsewhere. The library does not start a second loop. When a WebView exists, Tauri is the host. [`bridge::Session`](../src/bridge/mod.rs) is the shared book: a native widget can `open_webview`, a WebView command can `open_native`, and both sides `emit` onto one stream. The plugin applies that work on Tauri's main thread.

A native window in that process is a Tauri window. Tauri does not deliver cursor or keyboard events for a window with no WebView, so the shell page forwards them. `native::run` stays the path for an app that never opens a WebView. Call it from `main`, not from a Tauri command.

Headless `NativeApp` needs neither loop. Tests and the PNG example use `render`, `click_at`, and `key`.

## What each layer owns

| Layer | Owns | Does not own |
| --- | --- | --- |
| `windows` | Ids, phase, desired geometry, the state file | Pixels, WebView handles |
| `bridge` | Shared session, events, host actions | The OS event loop |
| `webview` | Tauri plugin, scheme adapter, shell page, JS theme injection | Layout |
| `native::widget` | Declarative `El` builders and callbacks | Coordinates |
| `native::tree` | Arena, Taffy nodes, hit testing, focus, scroll offsets | How pixels are packed |
| `native::render` | Pixmap and PNG | Input |
| `native::os_window` | winit window, softbuffer blit | Widget semantics |
| `router` | Match, methods, query, async | Sockets |
| `themes` | Parse, validate, CSS and JS text | Download, unless `themes-github` |
| `templates` | Handlebars registry | HTTP |

## Measure function

Taffy 0.17 asks a leaf for its size with `LayoutInput`. If both axes are already known, the measure function returns those known dimensions. Returning zero there deletes the width and height you set in style. Text and images measure only when an axis is indefinite. That behavior is tested.

## State file

Magic `TXW2`, then a bincode 2 payload, version 2. `open` reads. It does not create or truncate. `save` writes `path.tmp` and renames. A partial `update` leaves unspecified fields alone. Legacy 0.1 records (`label`, `pos`, `size`) still decode.

## Errors

One `Error` enum (`thiserror`). I/O and JSON have transparent sources. Tauri errors convert only when `webview` is enabled. See [errors](errors.md).
