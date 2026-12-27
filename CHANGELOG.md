# Changelog

## 0.2.0

A new crate layout. 0.1 did not build, and several of its behaviors were wrong. This release replaces that code rather than preserving broken signatures.

### Added

- `WindowConfig` with `ContentMode::WebView` and `ContentMode::Native`.
- In-memory `WindowManager` (show, hide, minimize, maximize, restore, focus, close).
- `WindowStateStore`: `TXW2` file, atomic replace, partial updates, legacy 0.1 decode.
- Path router with sync and async handlers, parameters, trailing wildcards, query decoding, and 405 responses.
- Theme parser that accepts an object or an array, rejects unsafe color strings, and emits JSON-encoded JavaScript.
- GitHub contents URL builder, with HTTP behind `themes-github`.
- Handlebars `TemplateEngine` in strict mode. Extensions `.hbs` and `hbs` both load.
- Native UI: widget tree, Taffy 0.17 flex, grid, and block layout, hit testing, click, hover, keyboard, scroll, drag, and a tiny-skia renderer.
- Optional `winit` + `softbuffer` presenter behind `native-window`.
- Tauri 2 plugin behind `webview`: `show_window`, custom URI scheme, theme injection, state restore. No `process::exit`.
- Examples: `router_demo`, `window_state`, `native_counter`.

### Fixed

- Plugin setup no longer truncates the state file.
- Restored position comes from `x`/`y`. Restored size comes from `width`/`height`.
- `not(all(android, ios))` was true on every real target. Platform labels now use `any(android, ios)`.
- Theme JSON errors surface as `Error::Json` instead of being forced through `io::Error`.
- Template extensions are normalized before the suffix is compared.
- A missing measure context no longer zeros out a leaf that already has a definite size.

### Removed

- The `_old`, `___old`, and `fdsfsf` scratch modules.
- The unconditional Tauri dependency. WebView code is a feature.
- The copied "minimize / toggle-maximize" permission text. Permissions describe `show_window`.

## 0.1.0

Unreleased sketch. Not maintained.
