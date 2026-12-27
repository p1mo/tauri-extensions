//! Tauri application for the shared session.
//!
//! Starts on the native Home window. A button there opens the Desk WebView.
//! The Desk page can open Notes, a second native window, and both sides
//! publish on the same event stream.
//!
//! Run from the crate root:
//!
//! ```text
//! cargo run --manifest-path examples/shared-session/Cargo.toml
//! ```
//!
//! Linux needs WebKitGTK 4.1. Windows needs WebView2. macOS uses WKWebView.
//! `native::run` is not used: Tauri already owns the process thread.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use tauri_extensions::bridge::{AppEvent, Origin, Session};
use tauri_extensions::native::{
    button, column, panel, row, text, text_input, Color, NativeApp, Value,
};
use tauri_extensions::webview::{realize, PluginBuilder};
use tauri_extensions::windows::WindowConfig;
use tauri_extensions::Result;

fn main() -> Result<()> {
    let session = Session::new();
    session.register_scene("home", home_scene)?;
    session.register_scene("notes", notes_scene)?;

    let events = session.clone();
    session.on_event(move |event| {
        // A click on Home runs while that tree is borrowed. Skip it here;
        // the click handler already updated the label.
        if matches!(&event.origin, Origin::Native { window } if window == "home") {
            return;
        }
        let line = heard_line(event);
        let _ = events.with_native("home", |app| {
            let _ = app.set_text("heard", &line);
        });
    });

    let session_for_setup = session.clone();
    tauri::Builder::default()
        .plugin(
            PluginBuilder::new(state_path())
                .scheme("ext")
                .session(session)
                .build(),
        )
        .setup(move |app| {
            session_for_setup.open_native(
                Origin::Host,
                "home",
                WindowConfig::new("home").title("Home").size(960.0, 640.0),
            )?;
            realize(app.handle())?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .map_err(|err| tauri_extensions::Error::Native(err.to_string()))?;
    Ok(())
}

fn state_path() -> PathBuf {
    if let Some(path) = std::env::var_os("SHARED_SESSION_STATE") {
        return PathBuf::from(path);
    }
    std::env::temp_dir().join("tauri-extensions-shared-session.bin")
}

fn heard_line(event: &AppEvent) -> String {
    let who = match &event.origin {
        Origin::Host => "host".to_string(),
        Origin::Native { window } => format!("native {window}"),
        Origin::Webview { window } => format!("webview {window}"),
    };
    let payload = event.payload.to_string();
    let payload = if payload.chars().count() > 72 {
        let end = payload
            .char_indices()
            .nth(72)
            .map(|(index, _)| index)
            .unwrap_or(payload.len());
        format!("{}…", &payload[..end])
    } else {
        payload
    };
    format!("{who}  {}  {payload}", event.name)
}

fn home_scene(config: WindowConfig) -> Result<NativeApp> {
    let ink = Color::hex("#101418")?;
    let muted = Color::hex("#9aa8a6")?;
    let surface = Color::hex("#1c242c")?;
    Ok(NativeApp::builder()
        .id(config.id)
        .title(config.title)
        .size(config.width, config.height)
        .background(ink)
        .content(
            column()
                .padding(28.0)
                .gap(16.0)
                .child(text("Home").font_size(32.0))
                .child(
                    text("Native window. Open the Desk WebView from here, or Notes.").color(muted),
                )
                .child(
                    row()
                        .gap(12.0)
                        .child(button("Open desk").on_click(|ui| {
                            let _ = ui.set_text("heard", "Opening the desk");
                            if let Err(err) = ui.open_webview(
                                WindowConfig::new("desk")
                                    .title("Desk")
                                    .size(880.0, 640.0)
                                    .url("index.html"),
                            ) {
                                let _ = ui.set_text("heard", &err.to_string());
                            }
                        }))
                        .child(button("Open notes").on_click(|ui| {
                            if let Err(err) = ui.open_native(
                                "notes",
                                WindowConfig::new("notes").title("Notes").size(440.0, 560.0),
                            ) {
                                let _ = ui.set_text("heard", &err.to_string());
                            }
                        })),
                )
                .child(panel().background(surface).child(row().gap(12.0).child(
                    button("Count").on_click(|ui| {
                        let next = ui.value("n").and_then(Value::as_int).unwrap_or(0) + 1;
                        ui.set_value("n", Value::Int(next));
                        let _ = ui.set_text("count", &format!("Clicks: {next}"));
                        let _ = ui.emit("counted", serde_json::json!({ "n": next }));
                    }),
                )))
                .child(text("Clicks: 0").id("count").font_size(20.0))
                .child(text_input("Type, then look at the desk").id("field"))
                .child(text("Waiting for the desk.").id("heard").color(muted)),
        )
        .build())
}

fn notes_scene(config: WindowConfig) -> Result<NativeApp> {
    let ink = Color::hex("#101418")?;
    let muted = Color::hex("#9aa8a6")?;
    Ok(NativeApp::builder()
        .id(config.id)
        .title(config.title)
        .size(config.width, config.height)
        .background(ink)
        .content(
            column()
                .padding(22.0)
                .gap(14.0)
                .child(text("Notes").font_size(28.0))
                .child(
                    text("Second native window. Send publishes on the shared session.")
                        .color(muted),
                )
                .child(text_input("A note for the desk").id("field"))
                .child(button("Send to desk").on_click(|ui| {
                    let note = ui.text("field").unwrap_or("").to_string();
                    let _ = ui.emit("note", serde_json::json!({ "text": note }));
                }))
                .child(button("Open desk").on_click(|ui| {
                    let _ = ui.open_webview(
                        WindowConfig::new("desk")
                            .title("Desk")
                            .size(880.0, 640.0)
                            .url("index.html"),
                    );
                })),
        )
        .build())
}
