//! Headless native window: layout, input, and rendered frames.

use std::sync::Arc;

use crate::error::Result;
use crate::native::color::Color;
use crate::native::geom::Rect;
use crate::native::render::{self, Frame};
use crate::native::text::TextEngine;
use crate::native::tree::Interface;
use crate::native::widget::{El, Key, Ui, Value};
use crate::windows::{ContentMode, WindowConfig};

/// A native UI window that can render and take input without a display server.
pub struct NativeApp {
    config: WindowConfig,
    ui: Interface,
}

/// Builder for [`NativeApp`].
pub struct NativeAppBuilder {
    config: WindowConfig,
    background: Color,
    content: Option<El>,
}

impl NativeApp {
    /// Start a builder. The window id defaults to `"main"` and the content mode is native.
    pub fn builder() -> NativeAppBuilder {
        NativeAppBuilder {
            config: WindowConfig::new("main")
                .content_mode(ContentMode::Native)
                .size(960.0, 600.0),
            background: Color::rgb(16, 20, 24),
            content: None,
        }
    }

    /// Window configuration.
    pub fn config(&self) -> &WindowConfig {
        &self.config
    }

    /// Title.
    pub fn title(&self) -> &str {
        &self.config.title
    }

    /// Logical width.
    pub fn width(&self) -> f32 {
        self.ui.width
    }

    /// Logical height.
    pub fn height(&self) -> f32 {
        self.ui.height
    }

    /// Whether the window is resizable.
    pub fn resizable(&self) -> bool {
        self.config.resizable
    }

    /// Whether decorations were requested.
    pub fn decorations(&self) -> bool {
        self.config.decorations
    }

    /// Lay out and paint.
    pub fn render(&mut self) -> Result<Frame> {
        render::render(&mut self.ui)
    }

    /// Move the pointer. Updates hover and, while the button is held, drag.
    pub fn pointer_move(&mut self, x: f32, y: f32) -> Result<()> {
        self.ui.pointer_move(x, y)
    }

    /// Press the primary button.
    pub fn pointer_down(&mut self, x: f32, y: f32) -> Result<()> {
        self.ui.pointer_down(x, y)
    }

    /// Release the primary button. A press and release on the same widget clicks it.
    pub fn pointer_up(&mut self, x: f32, y: f32) -> Result<()> {
        self.ui.pointer_up(x, y)
    }

    /// Click at a point.
    pub fn click_at(&mut self, x: f32, y: f32) -> Result<()> {
        self.pointer_move(x, y)?;
        self.pointer_down(x, y)?;
        self.pointer_up(x, y)
    }

    /// Scroll. Positive `dy` moves content upward (increases the scroll offset).
    pub fn scroll_at(&mut self, x: f32, y: f32, dy: f32) -> Result<()> {
        self.ui.scroll_wheel(x, y, dy)
    }

    /// Deliver a key to the focused widget.
    pub fn key(&mut self, key: Key) -> Result<()> {
        self.ui.key_down(key)
    }

    /// Change the viewport and relayout.
    pub fn resize(&mut self, width: f32, height: f32) -> Result<()> {
        if !self.config.resizable {
            return Ok(());
        }
        self.config.width = width.max(1.0);
        self.config.height = height.max(1.0);
        self.ui.resize(width, height);
        self.ui.ensure()
    }

    /// Border-box of a widget after layout.
    pub fn rect_of(&mut self, id: &str) -> Result<Option<Rect>> {
        self.ui.rect_of(id)
    }

    /// Text of a widget.
    pub fn text_of(&self, id: &str) -> Option<&str> {
        self.ui.text(id)
    }

    /// Replace the text of a text, text-input, or button label.
    pub fn set_text(&mut self, id: &str, text: &str) -> Result<()> {
        self.ui.set_text(id, text)
    }

    /// Stored value.
    pub fn value(&self, key: &str) -> Option<&Value> {
        self.ui.value(key)
    }

    /// Last pointer position in logical pixels.
    pub fn pointer(&self) -> (f32, f32) {
        self.ui.pointer()
    }

    /// Whether a handler requested close.
    pub fn close_requested(&self) -> bool {
        self.ui.close_requested()
    }

    /// Mark the app closed.
    pub fn close(&mut self) {
        self.ui.close();
    }

    pub(crate) fn attach(&mut self, link: crate::bridge::Link) {
        self.ui.attach(link);
    }
}

impl NativeAppBuilder {
    /// Window id.
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.config.id = id.into();
        self
    }

    /// Title.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.config.title = title.into();
        self
    }

    /// Logical size.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.config = self.config.size(width, height);
        self
    }

    /// Resizable flag.
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.config.resizable = resizable;
        self
    }

    /// Decorations flag.
    pub fn decorations(mut self, decorations: bool) -> Self {
        self.config.decorations = decorations;
        self
    }

    /// Clear color behind the widget tree.
    pub fn background(mut self, color: Color) -> Self {
        self.background = color;
        self
    }

    /// Root widget.
    pub fn content(mut self, content: El) -> Self {
        self.content = Some(content);
        self
    }

    /// Mount the tree. Uses the bundled Liberation Sans font.
    pub fn build(self) -> Result<NativeApp> {
        let engine = Arc::new(TextEngine::bundled()?);
        let content = self.content.unwrap_or_else(crate::native::column);
        let ui = Interface::mount(
            content,
            self.config.width,
            self.config.height,
            self.background,
            engine,
        )?;
        Ok(NativeApp {
            config: self.config,
            ui,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::{
        block, button, column, grid, px, row, scroll, text, text_input, Key, Track, Value,
    };

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() <= 1.5
    }

    #[test]
    fn column_gap_and_padding() {
        let mut app = NativeApp::builder()
            .size(200.0, 200.0)
            .content(
                column()
                    .padding(5.0)
                    .gap(10.0)
                    .child(block().id("a").width(px(80.0)).height(px(20.0)))
                    .child(block().id("b").width(px(80.0)).height(px(30.0))),
            )
            .build()
            .unwrap();
        let a = app.rect_of("a").unwrap().unwrap();
        let b = app.rect_of("b").unwrap().unwrap();
        assert!(near(a.y, 5.0), "a={a:?} b={b:?}");
        assert!(near(a.width, 80.0), "a.w={}", a.width);
        assert!(near(a.height, 20.0));
        assert!(near(b.y, 35.0), "b.y={}", b.y);
    }

    #[test]
    fn grid_places_cells() {
        let mut app = NativeApp::builder()
            .size(150.0, 80.0)
            .content(
                grid()
                    .columns([Track::px(50.0), Track::px(40.0)])
                    .rows([Track::px(30.0), Track::px(20.0)])
                    .child(block().id("a"))
                    .child(block().id("b"))
                    .child(block().id("c")),
            )
            .build()
            .unwrap();
        let a = app.rect_of("a").unwrap().unwrap();
        let b = app.rect_of("b").unwrap().unwrap();
        let c = app.rect_of("c").unwrap().unwrap();
        assert!(near(a.x, 0.0) && near(a.y, 0.0), "{a:?}");
        assert!(near(a.width, 50.0) && near(a.height, 30.0), "{a:?}");
        assert!(near(b.x, 50.0) && near(b.y, 0.0), "{b:?}");
        assert!(near(c.x, 0.0) && near(c.y, 30.0), "{c:?}");
    }

    #[test]
    fn fraction_width_follows_resize() {
        let mut app = NativeApp::builder()
            .size(200.0, 100.0)
            .content(
                row().child(
                    block()
                        .id("half")
                        .width(crate::native::fraction(0.5))
                        .height(px(10.0)),
                ),
            )
            .build()
            .unwrap();
        let first = app.rect_of("half").unwrap().unwrap();
        assert!(near(first.width, 100.0), "{first:?}");
        app.resize(400.0, 100.0).unwrap();
        let second = app.rect_of("half").unwrap().unwrap();
        assert!(near(second.width, 200.0), "{second:?}");
    }

    #[test]
    fn click_hover_keyboard_and_pixels() {
        let mut app = NativeApp::builder()
            .size(320.0, 200.0)
            .background(Color::rgb(16, 20, 24))
            .content(
                column()
                    .padding(16.0)
                    .gap(12.0)
                    .child(text("0").id("count"))
                    .child(button("Click me").id("go").radius(0.0).on_click(|ui| {
                        let next = ui.value("n").and_then(Value::as_int).unwrap_or(0) + 1;
                        ui.set_value("n", Value::Int(next));
                        ui.set_text("count", &next.to_string()).ok();
                    })),
            )
            .build()
            .unwrap();
        let button_rect = app.rect_of("go").unwrap().unwrap();
        let (x, y) = button_rect.center();
        let before = app.render().unwrap();
        let pixel = before.pixel(x as u32, y as u32).unwrap();
        assert!(
            pixel[1] > pixel[2] && pixel[1] > 80,
            "button pixel {pixel:?}"
        );
        let count = app.rect_of("count").unwrap().unwrap();
        let text_pixel = sample_non_bg(&before, count, Color::rgb(16, 20, 24));
        assert!(text_pixel, "text should paint coverage inside its box");
        app.pointer_move(x, y).unwrap();
        app.click_at(x, y).unwrap();
        app.key(Key::Tab).unwrap();
        app.key(Key::Enter).unwrap();
        assert_eq!(app.value("n").and_then(Value::as_int), Some(2));
        assert_eq!(app.text_of("count"), Some("2"));
        let after = app.render().unwrap();
        assert_ne!(before.pixels, after.pixels);
    }

    #[test]
    fn miss_does_not_click_and_drag_reports_delta() {
        let mut app = NativeApp::builder()
            .size(200.0, 120.0)
            .content(
                column().child(
                    block()
                        .id("pad")
                        .height(px(40.0))
                        .on_drag(|ui, dx, dy| {
                            let x = ui.value("dx").and_then(Value::as_int).unwrap_or(0) + dx as i64;
                            let y = ui.value("dy").and_then(Value::as_int).unwrap_or(0) + dy as i64;
                            ui.set_value("dx", Value::Int(x));
                            ui.set_value("dy", Value::Int(y));
                        })
                        .on_click(|ui| {
                            ui.set_value("hit", Value::Bool(true));
                        }),
                ),
            )
            .build()
            .unwrap();
        app.click_at(10.0, 100.0).unwrap();
        assert!(app.value("hit").is_none());
        app.pointer_down(10.0, 10.0).unwrap();
        app.pointer_move(25.0, 18.0).unwrap();
        app.pointer_up(25.0, 18.0).unwrap();
        assert_eq!(app.value("dx").and_then(Value::as_int), Some(15));
        assert_eq!(app.value("dy").and_then(Value::as_int), Some(8));
        assert_eq!(app.value("hit").and_then(Value::as_bool), Some(true));
    }

    #[test]
    fn scroll_moves_children_and_text_input_edits() {
        let mut app = NativeApp::builder()
            .size(180.0, 160.0)
            .content(
                column()
                    .gap(8.0)
                    .child(
                        scroll().id("sc").height(px(50.0)).child(
                            column()
                                .child(block().id("i0").height(px(40.0)))
                                .child(block().id("i1").height(px(40.0)))
                                .child(block().id("i2").height(px(40.0))),
                        ),
                    )
                    .child(text_input("Name").id("field")),
            )
            .build()
            .unwrap();
        let before = app.rect_of("i1").unwrap().unwrap();
        let sc = app.rect_of("sc").unwrap().unwrap();
        app.scroll_at(sc.center().0, sc.center().1, 30.0).unwrap();
        let after = app.rect_of("i1").unwrap().unwrap();
        assert!(
            after.y < before.y - 20.0,
            "before {before:?} after {after:?}"
        );
        let field = app.rect_of("field").unwrap().unwrap();
        app.click_at(field.center().0, field.center().1).unwrap();
        app.key(Key::Char('A')).unwrap();
        app.key(Key::Char('d')).unwrap();
        app.key(Key::Backspace).unwrap();
        assert_eq!(app.text_of("field"), Some("A"));
    }

    fn sample_non_bg(frame: &Frame, rect: Rect, bg: Color) -> bool {
        let x0 = rect.x.max(0.0) as u32;
        let y0 = rect.y.max(0.0) as u32;
        let x1 = (rect.x + rect.width).min(frame.width as f32) as u32;
        let y1 = (rect.y + rect.height).min(frame.height as f32) as u32;
        for y in y0..y1 {
            for x in x0..x1 {
                if let Some(px) = frame.pixel(x, y) {
                    if px[0] != bg.r || px[1] != bg.g || px[2] != bg.b {
                        return true;
                    }
                }
            }
        }
        false
    }
}
