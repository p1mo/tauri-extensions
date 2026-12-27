#![cfg(feature = "native-ui")]

#[path = "../examples/shared-session/src/scenes.rs"]
mod scenes;

use tauri_extensions::bridge::{Origin, PointerPhase, Session};

#[test]
fn preview_routes_buttons_and_focus_after_resize() {
    let s = Session::new();
    s.register_scene("home", scenes::home_scene).unwrap();
    s.register_scene("notes", scenes::notes_scene).unwrap();
    s.open_native(
        Origin::Host,
        "home",
        scenes::window("home").size(960., 640.),
    )
    .unwrap();
    for width in [960., 740.] {
        s.resize("home", width, 640.).unwrap();
        let center = |name| {
            s.with_native("home", |app| {
                let (x, y) = app.rect_of(name).unwrap().unwrap().center();
                assert!(app
                    .window_regions()
                    .unwrap()
                    .iter()
                    .all(|(_, r)| !r.contains(x, y)));
                (x, y)
            })
            .unwrap()
        };
        let (x, y) = center("increment");
        let before = s.frame_png("home").unwrap();
        s.pointer("home", x, y, PointerPhase::Move).unwrap();
        assert_ne!(before, s.frame_png("home").unwrap());
        s.pointer("home", x, y, PointerPhase::Down).unwrap();
        s.pointer("home", -1., -1., PointerPhase::Up).unwrap();
        s.pointer("home", x, y, PointerPhase::Down).unwrap();
        s.pointer("home", x, y, PointerPhase::Up).unwrap();
        s.key("home", "Enter").unwrap();
        let (x, y) = center("field");
        s.pointer("home", x, y, PointerPhase::Down).unwrap();
        s.pointer("home", x, y, PointerPhase::Up).unwrap();
        s.key("home", "A").unwrap();
    }
    s.with_native("home", |app| {
        assert_eq!(app.text_of("count"), Some("Clicks: 4"));
        assert_eq!(app.text_of("field"), Some("AA"));
    })
    .unwrap();
    for id in ["open-desk", "open-notes"] {
        let (x, y) = s
            .with_native("home", |app| app.rect_of(id).unwrap().unwrap().center())
            .unwrap();
        s.pointer("home", x, y, PointerPhase::Down).unwrap();
        s.pointer("home", x, y, PointerPhase::Up).unwrap();
    }
    assert!(s.window("desk").is_ok());
    assert!(s.window("notes").is_ok());
}
