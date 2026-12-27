# Errors

`tauri_extensions::Result<T>` is `Result<T, Error>`. The variants:

| Variant | When |
| --- | --- |
| `Io` | Filesystem, including theme files and PNG output |
| `Json` | `serde_json`, including theme documents and request bodies |
| `WindowNotFound` | Manager lookup missed |
| `WindowExists` | `create` with a duplicate id |
| `WindowClosed` | Command after `close` |
| `DuplicateWindowState` | Decoded file has two records for one id |
| `CorruptState` | Magic, version, or bincode does not match |
| `ThemeNotFound` | Registry miss |
| `InvalidTheme` | Name or color failed validation |
| `Github` | Repository string or download |
| `Template` | Handlebars register or render |
| `InvalidRoute` | Bad pattern or unknown method token |
| `Layout` | Taffy rejected the style |
| `Native` | Renderer, window backend, or a refused mode mix |
| `WidgetNotFound` | `set_text` could not find that id. `rect_of` returns `Ok(None)` instead |
| `Persist` | Encode failure or a poisoned state lock |
| `Tauri` | Tauri's error. Compiled only with `webview` |

Library functions do not panic on these. `expect` in the examples is limited to the demo's own ids after a layout that just succeeded.

`Response::json` and the URI scheme adapter turn header or serialization problems into error responses instead of unwinding.

If you add a fallible path, extend `Error`. Do not return `Box<dyn Error>` from the public API.
