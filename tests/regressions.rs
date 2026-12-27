#![cfg(all(feature = "native-ui", feature = "router", feature = "themes"))]
//! Regression tests for behavior that used to be wrong.

use tauri_extensions::bridge::{Origin, Session};
use tauri_extensions::native::*;
use tauri_extensions::prelude::{Method, Request, Response, Router, StatusCode, ThemeRegistry};
use tauri_extensions::themes::GithubThemeSource;
use tauri_extensions::windows::*;

fn app(content: El) -> NativeApp {
    NativeApp::builder()
        .size(300.0, 200.0)
        .content(content)
        .build()
        .unwrap()
}

fn rect(app: &mut NativeApp, id: &str) -> Rect {
    app.rect_of(id).unwrap().unwrap()
}

fn tmp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("txr-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn text_leaf_honours_padding_and_min_size() {
    let mut a = app(row()
        .align(Align::Start)
        .child(text("abc").id("plain"))
        .child(text("abc").id("padded").padding(20.0))
        .child(text("abc").id("min").min_width(px(100.0))));
    let plain = rect(&mut a, "plain");
    let padded = rect(&mut a, "padded");
    assert!(
        (padded.width - plain.width - 40.0).abs() <= 1.0,
        "{plain:?} {padded:?}"
    );
    assert!(
        (padded.height - plain.height - 40.0).abs() <= 1.0,
        "{plain:?} {padded:?}"
    );
    assert_eq!(rect(&mut a, "min").width, 100.0);
}

#[test]
fn multiline_text_is_measured_as_multiple_lines() {
    let mut a = app(row()
        .align(Align::Start)
        .child(text("a").id("one"))
        .child(text("a\nb\nc").id("three")));
    let one = rect(&mut a, "one").height;
    assert!(rect(&mut a, "three").height > one * 2.5);
    assert!(rect(&mut a, "three").width <= rect(&mut a, "one").width + 1.0);
}

#[test]
fn text_input_in_a_row_is_as_wide_as_its_placeholder() {
    let mut a = app(row().child(text_input("A fairly long placeholder").id("f")));
    assert!(rect(&mut a, "f").width > 100.0);
}

#[test]
fn scroll_with_direct_children_scrolls_and_clamps_after_resize() {
    let item = |id: &str| block().id(id).height(px(40.0));
    let mut a = app(scroll()
        .id("s")
        .padding(10.0)
        .child(item("a"))
        .child(item("b"))
        .child(item("c")));
    a.resize(300.0, 60.0).unwrap();
    assert_eq!(
        rect(&mut a, "a").height,
        40.0,
        "children must not shrink to fit"
    );
    a.scroll_at(5.0, 5.0, 1000.0).unwrap();
    // 120 content + 20 padding - 60 viewport
    assert_eq!(rect(&mut a, "a").y, 10.0 - 80.0);
    a.resize(300.0, 200.0).unwrap();
    assert_eq!(
        rect(&mut a, "a").y,
        10.0,
        "offset must be clamped when the viewport grows"
    );
}

#[test]
fn transparent_image_pixels_keep_the_background() {
    let mut a = NativeApp::builder()
        .size(10.0, 10.0)
        .background(Color::rgb(200, 0, 0))
        .content(column().align(Align::Start).child(image_rgba(
            2,
            1,
            vec![0, 255, 0, 0, 0, 0, 255, 128],
        )))
        .build()
        .unwrap();
    let frame = a.render().unwrap();
    assert_eq!(frame.pixel(0, 0), Some([200, 0, 0, 255]));
    let [r, _, b, alpha] = frame.pixel(1, 0).unwrap();
    assert!(alpha == 255 && r > 80 && b > 80, "{r} {b} {alpha}");
}

#[test]
fn translucent_text_keeps_an_opaque_frame() {
    let mut a = app(text("WWWW").color(Color::rgba(255, 255, 255, 128)));
    assert!(a.render().unwrap().pixels.chunks(4).all(|p| p[3] == 255));
}

#[test]
fn bad_hex_colors_are_errors_not_panics() {
    for bad in ["a\u{e9}bcd", "\u{e9}1", "+f+f+f", "##fff"] {
        assert!(Color::hex(bad).is_err(), "{bad}");
    }
}

#[test]
fn close_does_not_reveal_hidden_windows() {
    let mut wm = WindowManager::new();
    wm.create(WindowConfig::new("a")).unwrap();
    wm.create(WindowConfig::new("hidden").visible(false))
        .unwrap();
    wm.create(WindowConfig::new("c")).unwrap();
    wm.focus("c").unwrap();
    wm.close("c").unwrap();
    assert_eq!(wm.get("hidden").unwrap().phase, WindowPhase::Hidden);
    assert_eq!(wm.focused(), Some("a"));
    wm.create(WindowConfig::new("fs").visible(false).fullscreen(true))
        .unwrap();
    assert_eq!(wm.get("fs").unwrap().phase, WindowPhase::Hidden);
}

#[test]
fn state_store_rejects_trailing_garbage_and_keeps_unrelated_tmp_files() {
    let dir = tmp("state");
    let bad = dir.join("bad.bin");
    std::fs::write(&bad, [0u8; 16]).unwrap();
    assert!(WindowStateStore::open(&bad).is_err());

    let other = dir.join("windows.tmp");
    std::fs::write(&other, b"mine").unwrap();
    WindowStateStore::open(dir.join("windows.bin"))
        .unwrap()
        .save()
        .unwrap();
    assert_eq!(std::fs::read(&other).unwrap(), b"mine");
}

#[test]
fn state_store_survives_absurd_lengths() {
    let dir = tmp("huge");
    let path = dir.join("w.bin");
    let mut bytes = b"TXW2\x02".to_vec();
    bytes.push(253); // u64 length follows
    bytes.extend_from_slice(&u64::MAX.to_le_bytes());
    std::fs::write(&path, bytes).unwrap();
    assert!(WindowStateStore::open(&path).is_err());
}

#[test]
fn cors_preflight_and_header_case() {
    let router = Router::new()
        .post("/x", |_, _| {
            Response::text(StatusCode::OK, "").header("Access-Control-Allow-Origin", "https://a")
        })
        .unwrap()
        .route(Method::Post, "/<any>", |_, _| {
            Response::text(StatusCode::OK, "")
        })
        .unwrap();
    let ok = router.dispatch_blocking(&(), Request::post("/x", vec![]));
    let origins = ok
        .headers
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case("access-control-allow-origin"));
    assert_eq!(origins.count(), 1);
    let pre = router.dispatch_blocking(&(), Request::new(Method::Options, "/x"));
    assert_eq!(pre.status, StatusCode::NO_CONTENT);
    let denied = router.dispatch_blocking(&(), Request::get("/x"));
    assert!(
        denied.headers.contains(&("allow".into(), "POST".into())),
        "{:?}",
        denied.headers
    );
}

#[test]
fn failed_theme_reload_keeps_the_loaded_themes() {
    let dir = tmp("themes");
    std::fs::write(dir.join("a.json"), r##"{"--bg":"#000"}"##).unwrap();
    let mut reg = ThemeRegistry::new("a");
    reg.load_dir(&dir).unwrap();
    std::fs::write(dir.join("0.json"), "not json").unwrap();
    assert!(reg.reload_dir(&dir).is_err());
    assert_eq!(reg.list(), vec!["a"]);
}

#[test]
fn github_source_validation() {
    assert!(GithubThemeSource::new("owner/repo", "").is_ok());
    assert!(GithubThemeSource::new("../..", "x").is_err());
    assert!(GithubThemeSource::new("owner/repo", "a?ref=evil").is_err());
}

fn session() -> Session {
    let s = Session::new();
    s.register_scene("s", |c| {
        NativeApp::builder()
            .id(c.id)
            .size(c.width, c.height)
            .build()
    })
    .unwrap();
    s
}

#[test]
fn native_resize_follows_the_tracked_constraints() {
    let s = session();
    s.open_native(
        Origin::Host,
        "s",
        WindowConfig::new("m")
            .size(300.0, 200.0)
            .min_size(200.0, 100.0),
    )
    .unwrap();
    s.resize("m", 50.0, 50.0).unwrap();
    let size = s.with_native("m", |a| (a.width(), a.height())).unwrap();
    assert_eq!(size, (200.0, 100.0));
}

#[test]
fn closing_a_window_while_its_tree_is_borrowed_does_not_resurrect_it() {
    let s = session();
    s.open_native(Origin::Host, "s", WindowConfig::new("m"))
        .unwrap();
    let again = s.clone();
    s.with_native("m", |_| again.close(Origin::Host, "m").unwrap())
        .unwrap();
    assert!(s.with_native("m", |_| ()).is_err());
    assert!(s.frame_png("m").is_err());
    s.open_native(Origin::Host, "s", WindowConfig::new("m"))
        .unwrap();
}

#[test]
fn reopening_an_id_while_the_old_tree_is_borrowed_keeps_the_new_tree() {
    let s = session();
    s.open_native(Origin::Host, "s", WindowConfig::new("m").size(100.0, 100.0))
        .unwrap();
    let again = s.clone();
    s.with_native("m", |_| {
        again.close(Origin::Host, "m").unwrap();
        again
            .open_native(Origin::Host, "s", WindowConfig::new("m").size(200.0, 100.0))
            .unwrap();
    })
    .unwrap();
    assert_eq!(s.with_native("m", |a| a.width()).unwrap(), 200.0);
}

#[test]
fn undrained_broadcasts_are_bounded() {
    let s = Session::new();
    for _ in 0..1000 {
        s.emit(Origin::Host, "tick", serde_json::Value::Null)
            .unwrap();
    }
    assert!(s.drain_actions().unwrap().len() <= 256);
}

/// Tauri reads `<plugin>:default` only from a `[default]` table. A set that
/// happens to be named "default" grants nothing, so every command was denied.
#[test]
fn default_permission_grants_every_command() {
    let toml = include_str!("../permissions/default.toml");
    assert!(toml.lines().any(|line| line == "[default]"));
    for command in include_str!("../build.rs")
        .lines()
        .filter_map(|line| line.trim().strip_prefix('"')?.strip_suffix("\","))
    {
        let permission = format!("\"allow-{}\"", command.replace('_', "-"));
        assert!(toml.contains(&permission), "{permission}");
    }
}
