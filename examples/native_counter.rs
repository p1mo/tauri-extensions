//! Interactive native UI, rendered without a WebView.
//!
//! Writes PNGs and prints widget state. Set `NATIVE_UI_OUT` to a directory
//! (default: `examples/output`). With `--features native-window` and a display,
//! pass `--window` to open a real OS window instead.

use tauri_extensions::native::{
    button, column, grid, panel, row, text, text_input, Color, Key, NativeApp, Track, Value,
};
use tauri_extensions::Result;

fn demo() -> Result<NativeApp> {
    NativeApp::builder()
        .id("main")
        .title("My Native Application")
        .size(960.0, 640.0)
        .background(Color::hex("#101418")?)
        .content(
            column()
                .padding(28.0)
                .gap(18.0)
                .child(text("Welcome").font_size(32.0))
                .child(
                    panel()
                        .child(text("A Taffy layout, drawn with the software renderer.").id("body"))
                        .child(
                            row()
                                .gap(12.0)
                                .child(button("Click me").id("inc").on_click(|ui| {
                                    let next =
                                        ui.value("clicks").and_then(Value::as_int).unwrap_or(0) + 1;
                                    ui.set_value("clicks", Value::Int(next));
                                    ui.set_text("count", &format!("Clicks: {next}")).ok();
                                }))
                                .child(
                                    button("Reset")
                                        .id("reset")
                                        .background(Color::hex("#243038")?)
                                        .on_click(|ui| {
                                            ui.set_value("clicks", Value::Int(0));
                                            ui.set_text("count", "Clicks: 0").ok();
                                        }),
                                ),
                        )
                        .child(text("Clicks: 0").id("count").font_size(20.0)),
                )
                .child(
                    grid()
                        .columns([Track::fr(1.0), Track::fr(1.0), Track::px(180.0)])
                        .rows([Track::px(72.0)])
                        .gap(12.0)
                        .child(tile("Layout", "Flex, grid, block"))
                        .child(tile("Input", "Click, keys, scroll"))
                        .child(tile("Paint", "No WebView")),
                )
                .child(text_input("Type here").id("field")),
        )
        .build()
}

fn tile(title: &str, body: &str) -> tauri_extensions::native::El {
    panel()
        .background(Color::rgb(22, 29, 34))
        .child(text(title).font_size(18.0))
        .child(text(body).font_size(14.0).color(Color::rgb(154, 168, 166)))
}

fn main() -> Result<()> {
    let mut app = demo()?;
    if std::env::args().any(|arg| arg == "--window") {
        #[cfg(feature = "native-window")]
        {
            println!("opening an OS window");
            return tauri_extensions::native::run(app);
        }
        #[cfg(not(feature = "native-window"))]
        {
            eprintln!("rebuild with --features native-window to open an OS window");
        }
    }

    let dir = std::env::var("NATIVE_UI_OUT").unwrap_or_else(|_| "examples/output".into());
    std::fs::create_dir_all(&dir)?;
    app.render()?.save_png(format!("{dir}/01-welcome.png"))?;

    let button = app.rect_of("inc")?.expect("button");
    let (x, y) = button.center();
    app.pointer_move(x, y)?;
    app.render()?.save_png(format!("{dir}/02-hover.png"))?;

    app.click_at(x, y)?;
    app.click_at(x, y)?;
    app.render()?.save_png(format!("{dir}/03-clicked.png"))?;

    let field = app.rect_of("field")?.expect("field");
    app.click_at(field.center().0, field.center().1)?;
    for ch in ['R', 'u', 's', 't'] {
        app.key(Key::Char(ch))?;
    }
    app.render()?.save_png(format!("{dir}/04-typed.png"))?;
    println!(
        "clicks={} field={}",
        app.value("clicks").and_then(Value::as_int).unwrap_or(0),
        app.text_of("field").unwrap_or("")
    );
    Ok(())
}
