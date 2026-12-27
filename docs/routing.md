# Routing

Feature: `router`. No Tauri types.

```rust
use tauri_extensions::router::{Method, Request, Response, Router, StatusCode};

let router = Router::new()
    .get("/hello/<name>", |_state, request| {
        let name = request.param("name").unwrap_or("world");
        Response::text(StatusCode::OK, format!("Hello {name}"))
    })?
    .post_async("/echo", |_state, request| async move {
        Response::bytes(StatusCode::OK, "application/octet-stream", request.body().to_vec())
    })?;

let response = router.dispatch_blocking(&(), Request::get("/hello/ada"));
```

Patterns:

| Pattern | Matches |
| --- | --- |
| `/health` | That path only |
| `/users/<id>` or `/users/:id` | One segment, captured as `id` |
| `/files/*path` | The remainder, including slashes |

Routes are tried in registration order. First match wins. A path match with the wrong method is skipped, and if nothing else matches, the response is 405 with an `Allow` header. No path match is 404.

## Normalization

`Request::new` splits the query, percent-decodes the path, collapses duplicate slashes, and resolves `.` and `..`. `..` that would escape the root stays at `/`. Query decoding treats `+` as a space. Later duplicate query keys replace earlier ones.

## State

`Router<S>` passes `&S` to sync handlers and a clone of `S` to async handlers, so `S: Clone + Send + Sync + 'static` for async routes. The default is `Router<()>`, which is what the WebView scheme adapter stores.

Async handlers return a `'static` future. `dispatch` is async. `dispatch_blocking` uses a small executor in `util::block_on` so the crate does not depend on Tokio.

## Responses

`Response::text`, `html`, `json`, and `bytes`. `json` turns a serialization failure into a 500 text body instead of panicking. CORS `Access-Control-Allow-Origin: *` is added unless you built the router with `.cors(false)` or the handler already set that header.

## WebView

With the `webview` feature, `PluginBuilder::router` serves this table on the custom scheme. See [WebView mode](webview.md).
