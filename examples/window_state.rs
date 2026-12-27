//! Persist window geometry and restore it onto a config.
//!
//! Run with a path argument: `cargo run --example window_state -- /tmp/windows.bin`

use tauri_extensions::prelude::*;

fn main() -> Result<()> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "windows.bin".into());
    let mut store = WindowStateStore::open(&path)?;
    store.update(
        "main",
        tauri_extensions::windows::WindowStatePatch {
            x: Some(40),
            y: Some(60),
            width: Some(1024),
            height: Some(700),
            maximized: None,
        },
    );
    store.save()?;

    let mut config = WindowConfig::new("main")
        .title("Restored")
        .content_mode(ContentMode::WebView)
        .size(800.0, 600.0);
    store.apply_to_config(&mut config);
    println!(
        "{} at {:?},{:?} size {}x{}",
        config.id, config.x, config.y, config.width, config.height
    );
    Ok(())
}
