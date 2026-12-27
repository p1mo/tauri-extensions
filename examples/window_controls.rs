//! Run with cargo run --example window_controls --features native-window
#[path = "common/titlebar.rs"]
mod titlebar;
use tauri_extensions::native::{button, column, run, text, NativeApp, Value};

fn main() -> tauri_extensions::Result<()> {
    let app = NativeApp::builder()
        .title("Window controls")
        .size(700., 420.)
        .decorations(cfg!(target_os = "macos"))
        .rounded_corners(true)
        .macos_traffic_lights(true)
        .content(
            column()
                .padding(12.)
                .gap(24.)
                .child(titlebar::titlebar("Window controls"))
                .child(button("Count").on_click(|ui| {
                    let n = ui.value("n").and_then(Value::as_int).unwrap_or(0) + 1;
                    ui.set_value("n", Value::Int(n));
                    let _ = ui.set_text("count", &format!("Clicks: {n}"));
                }))
                .child(text("Clicks: 0").id("count"))
                .child(text(
                    "Hover Layouts on Windows 11 or click for window controls.",
                )),
        )
        .build()?;
    run(app)
}
