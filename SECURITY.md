# Security

## What this crate is careful about

- `unsafe` is forbidden.
- Theme values are checked before they become CSS or JavaScript. The script emitter runs names and values through `serde_json`, so a quote in a color cannot close the string.
- The custom URI scheme dispatches into your router. Treat route handlers as network code: they see paths, queries, and bodies from the WebView.
- Window state is a local file written with a temp file and rename. It is not encrypted and it is not a place for secrets.
- `show_window` only shows a window that already exists. It does not eval attacker-controlled script.
- The plugin does not call `process::exit`.

## What this crate does not do

- No sandbox around native widget callbacks. An `on_click` closure is your code.
- No HTML sanitizer. If a route returns HTML, you decide what is in it.
- No cryptographic verification of GitHub theme downloads. `themes-github` fetches JSON over HTTPS and then runs it through the same theme validator.
- Text shaping does not claim to be safe against weird Unicode rendering tricks. It is a rasterizer, not a security boundary.

## Reporting

Open a private report with the maintainers of the repository you cloned. There is no separate security mailbox in this tree. Please include a feature list, a short input that triggers the bug, and whether it is reachable from a WebView.
