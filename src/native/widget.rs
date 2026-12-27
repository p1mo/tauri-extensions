//! Widget builders.
//!
//! Custom widgets are functions or types that produce an [`El`]. The tree is
//! mounted once; later changes go through [`Ui`] (`set_text`, `set_value`).

use std::sync::Arc;

use crate::error::Result;
use crate::native::color::Color;
use crate::native::style::{px, Align, BoxStyle, Dim, Edges, Justify, LayoutKind, Track};
use crate::windows::WindowConfig;

/// Values stored on the UI, independent of widget text.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// Boolean.
    Bool(bool),
    /// Integer.
    Int(i64),
    /// Float.
    Float(f64),
    /// Text.
    Text(String),
}

impl Value {
    /// Borrow as `i64`.
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(value) => Some(*value),
            _ => None,
        }
    }

    /// Borrow as text.
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(value) => Some(value),
            _ => None,
        }
    }

    /// Borrow as bool.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }
}

/// Keys the host delivers to a focused widget or via [`crate::native::NativeApp::key`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// A printable character.
    Char(char),
    /// Enter.
    Enter,
    /// Backspace.
    Backspace,
    /// Tab. Moves focus.
    Tab,
    /// Escape.
    Escape,
    /// Arrow up.
    Up,
    /// Arrow down.
    Down,
    /// Arrow left.
    Left,
    /// Arrow right.
    Right,
}

/// Context passed to click and drag handlers.
pub trait Ui {
    /// Replace the text of a text, text-input, or button label.
    fn set_text(&mut self, id: &str, text: &str) -> Result<()>;
    /// Current text of a widget.
    fn text(&self, id: &str) -> Option<&str>;
    /// Store an auxiliary value.
    fn set_value(&mut self, key: &str, value: Value);
    /// Read an auxiliary value.
    fn value(&self, key: &str) -> Option<&Value>;
    /// Ask the window to close.
    fn close(&mut self);
    /// Publish an event on the shared session. Both native windows and WebViews observe it.
    fn emit(&mut self, name: &str, payload: serde_json::Value) -> Result<()> {
        let _ = (name, payload);
        Err(crate::error::Error::Native(
            "this widget is not attached to a session".into(),
        ))
    }
    /// Open a WebView from this native window. Requires a [`crate::bridge::Session`].
    fn open_webview(&mut self, config: WindowConfig) -> Result<()> {
        let _ = config;
        Err(crate::error::Error::Native(
            "this widget is not attached to a session".into(),
        ))
    }
    /// Open another native scene. Requires a [`crate::bridge::Session`].
    fn open_native(&mut self, scene: &str, config: WindowConfig) -> Result<()> {
        let _ = (scene, config);
        Err(crate::error::Error::Native(
            "this widget is not attached to a session".into(),
        ))
    }
}

pub(crate) type Click = Arc<dyn Fn(&mut dyn Ui) + Send + Sync>;
pub(crate) type Drag = Arc<dyn Fn(&mut dyn Ui, f32, f32) + Send + Sync>;

/// A widget that has not been mounted yet.
pub struct El {
    pub(crate) id: Option<String>,
    pub(crate) style: BoxStyle,
    pub(crate) kind: LayoutKind,
    pub(crate) text: Option<String>,
    pub(crate) placeholder: Option<String>,
    pub(crate) image: Option<ImageData>,
    pub(crate) children: Vec<El>,
    pub(crate) on_click: Option<Click>,
    pub(crate) on_drag: Option<Drag>,
    pub(crate) chrome: Option<super::WindowAction>,
    pub(crate) focusable: bool,
}

pub(crate) struct ImageData {
    pub width: f32,
    pub height: f32,
    pub rgba: Vec<u8>,
}

impl El {
    /// Assign a host window control to this element.
    pub fn window_action(mut self, action: super::WindowAction) -> Self {
        self.chrome = Some(action);
        self
    }

    /// Use the visible bounds of this element as a maximize / snap target.
    pub fn snaplayouts(mut self) -> Self {
        self.chrome = Some(super::WindowAction::Snap);
        self
    }

    /// Start a system window move when this element is pressed.
    pub fn window_drag(mut self) -> Self {
        self.chrome = Some(super::WindowAction::Drag);
        self
    }

    fn new(kind: LayoutKind) -> Self {
        Self {
            id: None,
            style: BoxStyle::default(),
            kind,
            text: None,
            placeholder: None,
            image: None,
            children: Vec::new(),
            on_click: None,
            on_drag: None,
            chrome: None,
            focusable: false,
        }
    }

    /// Stable id used by [`Ui::set_text`] and hit-test queries.
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Padding on every edge.
    pub fn padding(mut self, value: f32) -> Self {
        self.style.padding = Edges::all(value);
        self
    }

    /// Horizontal and vertical padding.
    pub fn padding_xy(mut self, x: f32, y: f32) -> Self {
        self.style.padding = Edges::xy(y, x);
        self
    }

    /// Margin on every edge.
    pub fn margin(mut self, value: f32) -> Self {
        self.style.margin = Edges::all(value);
        self
    }

    /// Gap between children.
    pub fn gap(mut self, value: f32) -> Self {
        self.style.gap = value;
        self
    }

    /// Background fill.
    pub fn background(mut self, color: Color) -> Self {
        self.style.background = Some(color);
        self
    }

    /// Text color.
    pub fn color(mut self, color: Color) -> Self {
        self.style.color = color;
        self
    }

    /// Corner radius.
    pub fn radius(mut self, radius: f32) -> Self {
        self.style.radius = radius;
        self
    }

    /// Uniform border.
    pub fn border(mut self, width: f32, color: Color) -> Self {
        self.style.border = Edges::all(width);
        self.style.border_color = Some(color);
        self
    }

    /// Preferred width.
    pub fn width(mut self, dim: Dim) -> Self {
        self.style.width = Some(dim);
        self
    }

    /// Preferred height.
    pub fn height(mut self, dim: Dim) -> Self {
        self.style.height = Some(dim);
        self
    }

    /// Minimum width.
    pub fn min_width(mut self, dim: Dim) -> Self {
        self.style.min_width = Some(dim);
        self
    }

    /// Minimum height.
    pub fn min_height(mut self, dim: Dim) -> Self {
        self.style.min_height = Some(dim);
        self
    }

    /// Maximum width.
    pub fn max_width(mut self, dim: Dim) -> Self {
        self.style.max_width = Some(dim);
        self
    }

    /// Maximum height.
    pub fn max_height(mut self, dim: Dim) -> Self {
        self.style.max_height = Some(dim);
        self
    }

    /// Flex grow.
    pub fn grow(mut self, grow: f32) -> Self {
        self.style.grow = grow;
        self
    }

    /// Font size in logical pixels.
    pub fn font_size(mut self, size: f32) -> Self {
        self.style.font_size = size.max(1.0);
        self
    }

    /// Cross-axis alignment of children.
    pub fn align(mut self, align: Align) -> Self {
        self.style.align = Some(align);
        self
    }

    /// Main-axis distribution of children.
    pub fn justify(mut self, justify: Justify) -> Self {
        self.style.justify = Some(justify);
        self
    }

    /// Grid columns. Ignored unless this element is a [`grid`].
    pub fn columns<I>(mut self, tracks: I) -> Self
    where
        I: IntoIterator<Item = Track>,
    {
        if let LayoutKind::Grid { columns, .. } = &mut self.kind {
            *columns = tracks.into_iter().collect();
        }
        self
    }

    /// Grid rows. Ignored unless this element is a [`grid`].
    pub fn rows<I>(mut self, tracks: I) -> Self
    where
        I: IntoIterator<Item = Track>,
    {
        if let LayoutKind::Grid { rows, .. } = &mut self.kind {
            *rows = tracks.into_iter().collect();
        }
        self
    }

    /// Append a child.
    pub fn child(mut self, child: impl Into<El>) -> Self {
        self.children.push(child.into());
        self
    }

    /// Append many children.
    pub fn children<I>(mut self, children: I) -> Self
    where
        I: IntoIterator<Item = El>,
    {
        self.children.extend(children);
        self
    }

    /// Click handler. The widget becomes focusable so Enter can activate it.
    pub fn on_click<F>(mut self, handler: F) -> Self
    where
        F: Fn(&mut dyn Ui) + Send + Sync + 'static,
    {
        self.on_click = Some(Arc::new(handler));
        self.focusable = true;
        self
    }

    /// Drag handler. `dx` and `dy` are the pointer delta since the last move.
    pub fn on_drag<F>(mut self, handler: F) -> Self
    where
        F: Fn(&mut dyn Ui, f32, f32) + Send + Sync + 'static,
    {
        self.on_drag = Some(Arc::new(handler));
        self
    }
}

/// Vertical flex container.
pub fn column() -> El {
    El::new(LayoutKind::Column)
}

/// Horizontal flex container.
pub fn row() -> El {
    El::new(LayoutKind::Row)
}

/// CSS grid container. Set tracks with [`El::columns`] and [`El::rows`].
pub fn grid() -> El {
    El::new(LayoutKind::Grid {
        columns: vec![Track::fr(1.0)],
        rows: Vec::new(),
    })
}

/// Rectangular box. Implemented as a column so explicit width and height
/// participate in flex and grid layout. Use [`flow`] for CSS block layout.
pub fn block() -> El {
    El::new(LayoutKind::Column)
}

/// CSS block container. Children stack in block flow.
pub fn flow() -> El {
    El::new(LayoutKind::Block)
}

/// Padded surface used as a section.
pub fn panel() -> El {
    column()
        .padding(16.0)
        .gap(12.0)
        .radius(12.0)
        .background(Color::rgb(28, 36, 44))
}

/// Text leaf. Its measured size participates in layout.
pub fn text(value: impl Into<String>) -> El {
    let mut el = El::new(LayoutKind::Leaf);
    el.text = Some(value.into());
    el
}

/// Button with a centered label. Clicks bubble from the label to the button.
pub fn button(label: impl Into<String>) -> El {
    let label = label.into();
    El::new(LayoutKind::Button)
        .padding_xy(16.0, 10.0)
        .radius(8.0)
        .min_height(px(36.0))
        .background(Color::rgb(61, 154, 139))
        .color(Color::WHITE)
        .child(text(label).font_size(16.0).color(Color::WHITE))
}

/// Scroll container. Wheel input over the widget moves its children.
pub fn scroll() -> El {
    El::new(LayoutKind::Scroll)
}

/// Single-line text field. Focus it with a click or Tab, then send [`Key`]s.
pub fn text_input(placeholder: impl Into<String>) -> El {
    let mut el = El::new(LayoutKind::Leaf);
    el.placeholder = Some(placeholder.into());
    el.text = Some(String::new());
    el.focusable = true;
    el.padding_xy(10.0, 8.0)
        .height(px(36.0))
        .radius(6.0)
        .background(Color::rgb(16, 20, 24))
        .border(1.0, Color::rgb(60, 72, 78))
}

/// Image from straight RGBA8 pixels. `rgba.len()` should be `width * height * 4`.
pub fn image_rgba(width: u32, height: u32, rgba: Vec<u8>) -> El {
    let mut el = El::new(LayoutKind::Leaf);
    el.image = Some(ImageData {
        width: width as f32,
        height: height as f32,
        rgba,
    });
    el.width(px(width as f32)).height(px(height as f32))
}
