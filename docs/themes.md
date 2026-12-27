# Themes

Feature: `themes`. HTTP download is `themes-github`.

## File shapes

Both of these parse:

```json
{ "--bg": "#101418", "--fg": "#e7ece8" }
```

```json
[{ "name": "--bg", "value": "#101418" }]
```

Anything else is `Error::InvalidTheme` or `Error::Json`. A JSON error is not wrapped in `io::Error`.

## Rules

- The map must not be empty.
- Names match `--token`: two dashes, then ASCII letters, digits, `_`, or `-`.
- Values may be hex, `rgb`/`rgba`, `hsl`/`hsla`, a short list of CSS color names, or `var(--token)`.
- Values containing `;`, `{`, `}`, `<`, `>`, quotes, or control characters are rejected. That blocks a theme file from closing a CSS declaration or a JavaScript string.

`Theme::to_css` emits a `:root` block. `Theme::to_javascript` emits `setProperty` calls. Names and values in the script are `serde_json` strings, so a value that somehow passed validation still cannot break the quotes.

## Registry

`ThemeRegistry` loads a directory of `*.json` files, keyed by file stem. `get` returns `Error::ThemeNotFound`. Inserting the same name again replaces the theme.

## GitHub

URL building is compiled with `themes` and does not touch the network:

```rust
use tauri_extensions::themes::GithubThemeSource;

let source = GithubThemeSource::new("owner/name", "themes")?;
let url = source.contents_url();
```

`owner/name` must be a single slash and the characters `[A-Za-z0-9._-]`. The directory must be relative: no empty segments, no `.` or `..`, no backslashes.

`themes-github` adds a blocking reqwest client (rustls) that downloads `*.json` entries and parses them with `Theme::parse`. Tests never call it. Rate-limit URL helper: `rate_limit_url()`.
