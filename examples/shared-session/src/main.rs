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
mod scenes;
use scenes::{home_scene, notes_scene, window};
use tauri_extensions::webview::{realize, PluginBuilder};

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
    let builder = tauri::Builder::default();
    #[cfg(windows)]
    let builder = builder.plugin(tauri_plugin_snap_layout::init().build());
    builder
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
                window("home").title("Home").size(960.0, 640.0),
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
