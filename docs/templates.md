# Templates

Feature: `templates`. Handlebars 6, strict mode.

```rust
use tauri_extensions::templates::TemplateEngine;

let mut engine = TemplateEngine::new();
engine.register_string("greet", "Hello {{name}}")?;
let html = engine.render("greet", &serde_json::json!({ "name": "Ada" }))?;
```

A missing `name` is `Error::Template`, not an empty string, because strict mode is on.

## Directories

```rust
let count = engine.load_dir("templates", "hbs")?;
```

The extension may be `hbs` or `.hbs`. A leading dot is stripped before the comparison, which is the 0.1 bug: the old check compared a normalized extension to a dotted one and loaded nothing. Names are the path relative to the root, with forward slashes, without the extension. `pages/about.hbs` is `pages/about`.

Symlinks that escape the directory are not followed specially. `walkdir` walks the tree you point it at. Do not point it at untrusted paths.

## In a route

Render to a string and return `Response::html`. The engine is not tied to Tauri. See [plugin](plugin.md).
