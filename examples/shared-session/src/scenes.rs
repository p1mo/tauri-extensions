use tauri_extensions::native::{
    button, column, panel, row, text, text_input, Color, NativeApp, Value,
};
use tauri_extensions::windows::WindowConfig;
use tauri_extensions::Result;

#[path = "../../common/titlebar.rs"]
mod titlebar;

pub fn window(id: &str) -> WindowConfig {
    WindowConfig::new(id)
        .decorations(cfg!(target_os = "macos"))
        .rounded_corners(true)
        .macos_traffic_lights(true)
}

pub fn home_scene(config: WindowConfig) -> Result<NativeApp> {
    let ink = Color::hex("#101418")?;
    let muted = Color::hex("#9aa8a6")?;
    let surface = Color::hex("#1c242c")?;
    NativeApp::builder()
        .id(config.id)
        .title(config.title)
        .size(config.width, config.height)
        .background(ink)
        .content(
            column()
                .padding(12.0)
                .gap(16.0)
                .child(titlebar::titlebar("Home"))
                .child(
                    text("Native window. Open the Desk WebView from here, or Notes.").color(muted),
                )
                .child(
                    row()
                        .gap(12.0)
                        .child(button("Open desk").id("open-desk").on_click(|ui| {
                            let _ = ui.set_text("heard", "Opening the desk");
                            if let Err(err) = ui.open_webview(
                                window("desk")
                                    .title("Desk")
                                    .size(880.0, 640.0)
                                    .url("index.html"),
                            ) {
                                let _ = ui.set_text("heard", &err.to_string());
                            }
                        }))
                        .child(button("Open notes").id("open-notes").on_click(|ui| {
                            if let Err(err) = ui.open_native(
                                "notes",
                                window("notes").title("Notes").size(440.0, 560.0),
                            ) {
                                let _ = ui.set_text("heard", &err.to_string());
                            }
                        })),
                )
                .child(
                    panel().background(surface).child(row().gap(12.0).child(
                        button("Count").id("increment").on_click(|ui| {
                            let next = ui.value("n").and_then(Value::as_int).unwrap_or(0) + 1;
                            ui.set_value("n", Value::Int(next));
                            let _ = ui.set_text("count", &format!("Clicks: {next}"));
                            let _ = ui.emit("counted", serde_json::json!({ "n": next }));
                        }),
                    )),
                )
                .child(text("Clicks: 0").id("count").font_size(20.0))
                .child(text_input("Type, then look at the desk").id("field"))
                .child(text("Waiting for the desk.").id("heard").color(muted)),
        )
        .build()
}

pub fn notes_scene(config: WindowConfig) -> Result<NativeApp> {
    let ink = Color::hex("#101418")?;
    let muted = Color::hex("#9aa8a6")?;
    NativeApp::builder()
        .id(config.id)
        .title(config.title)
        .size(config.width, config.height)
        .background(ink)
        .content(
            column()
                .padding(12.0)
                .gap(14.0)
                .child(titlebar::titlebar("Notes"))
                .child(
                    text("Second native window. Send publishes on the shared session.")
                        .color(muted),
                )
                .child(text_input("A note for the desk").id("field"))
                .child(button("Send to desk").on_click(|ui| {
                    let note = ui.text("field").unwrap_or("").to_string();
                    let _ = ui.emit("note", serde_json::json!({ "text": note }));
                }))
                .child(button("Open desk").id("open-desk").on_click(|ui| {
                    let _ = ui.open_webview(
                        window("desk")
                            .title("Desk")
                            .size(880.0, 640.0)
                            .url("index.html"),
                    );
                })),
        )
        .build()
}
