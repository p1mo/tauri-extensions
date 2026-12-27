//! Route a few requests without Tauri.

use tauri_extensions::prelude::*;

fn main() -> Result<()> {
    let router = Router::new()
        .get("/hello/<name>", |_state, request| {
            let name = request.param("name").unwrap_or("world");
            Response::text(StatusCode::OK, format!("Hello {name}"))
        })?
        .post_async("/echo", |_state, request| async move {
            Response::bytes(
                StatusCode::OK,
                "application/octet-stream",
                request.body().to_vec(),
            )
        })?;

    let hello = router.dispatch_blocking(&(), Request::get("/hello/ada"));
    println!("{}", hello.body_text().unwrap_or(""));

    let echo = router.dispatch_blocking(&(), Request::post("/echo", b"ping".to_vec()));
    println!("echo status {}", echo.status.as_u16());
    Ok(())
}
