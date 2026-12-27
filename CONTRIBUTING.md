# Contributing

Bugs, tests, and docs are welcome. Please keep a change reviewable: one behavior, the test that locks it in, and a doc line if the public API moved.

## Setup

Rust 1.88 or newer (1.97 for `webview`). `rustfmt` and `clippy` from the same toolchain.

```bash
rustup component add rustfmt clippy
```

You do not need WebKit or a display server to work on the default features.

## Checks

Run these before opening a pull request:

```bash
cargo fmt --all -- --check
cargo test --features all --all-targets
cargo clippy --features all --all-targets -- -D warnings
cargo doc --features all --no-deps
```

`all` is the portable superset. Also try the slice you touched with `--no-default-features --features <name>` so an optional crate did not leak into a feature that should not use it.

`webview` and `native-window` are separate. On Linux they need the packages named in [installation](docs/installation.md). Do not add them to `all`.

## Style

- No `unsafe`. The crate forbids it.
- Library paths return [`tauri_extensions::Error`](src/error.rs). Do not `unwrap` or `expect` on input, I/O, or layout.
- `#[deny(missing_docs)]` is on. Public items need a real sentence, not a restatement of the name.
- Feature gates go on the module and on the dependency. A WebView-only import must not compile into `native-ui`.
- Do not hide a second event loop behind a trait that pretends it is Tauri. `native::run` stays explicit.

## Tests

Prefer a regression next to the module that failed. Window state, routing, themes, and the native tree already have table-style tests. A layout test should assert a rectangle, not only that `layout()` returned `Ok`.

The native example must keep producing PNGs:

```bash
cargo run --example native_counter --features native-ui
```

## Pull requests

Use the pull request template. Note breaking changes in [CHANGELOG.md](CHANGELOG.md).
