//! Shared by the standalone winit example and the Tauri-hosted Rust scenes.
use tauri_extensions::native::{button, px, row, text, Align, Color, El, WindowAction};

pub fn titlebar(title: &str) -> El {
    let mut bar = row()
        .align(Align::Center)
        .padding_xy(10., 6.)
        .gap(6.)
        .background(Color::rgb(28, 36, 44));
    // Reserve room on the left for the system traffic lights.
    if cfg!(target_os = "macos") {
        bar = bar.child(text("").width(px(80.)));
    }
    let title = row()
        .height(px(36.))
        .align(Align::Center)
        .grow(1.)
        .child(text(title).font_size(17.));
    if cfg!(any(target_os = "android", target_os = "ios")) {
        return bar.child(title);
    }
    bar = bar.child(title.window_drag());
    if cfg!(target_os = "macos") {
        return bar;
    }
    let control = |label: &str, action| {
        button(label)
            .padding_xy(9., 6.)
            .background(Color::rgb(42, 54, 60))
            .window_action(action)
    };
    bar.child(control("−", WindowAction::Minimize))
        .child(control("Layouts", WindowAction::Snap))
        .child(control("×", WindowAction::Close).background(Color::rgb(109, 49, 59)))
}
