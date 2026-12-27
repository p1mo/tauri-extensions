## What changed

## Why

## Checks

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo test --features all --all-targets`
- [ ] `cargo clippy --features all --all-targets -- -D warnings`
- [ ] Docs updated if the public API changed
- [ ] `webview` / `native-window` left feature-gated if this change touches them
