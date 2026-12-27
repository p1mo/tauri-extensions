//! Declarative window configuration.

/// What a window draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ContentMode {
    /// HTML/CSS/JS inside a Tauri WebView. Requires the `webview` feature at runtime.
    #[default]
    WebView,
    /// Rust widgets laid out with Taffy and drawn by the native renderer.
    /// Requires the `native-ui` feature.
    Native,
}

/// Desired window. This is not Tauri's `WindowConfig`; the WebView backend
/// maps fields across when the `webview` feature is enabled.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowConfig {
    /// Stable id. Also used as the Tauri window label in WebView mode.
    pub id: String,
    /// Title bar text.
    pub title: String,
    /// Content backend.
    pub content_mode: ContentMode,
    /// Logical width.
    pub width: f32,
    /// Logical height.
    pub height: f32,
    /// Optional minimum width.
    pub min_width: Option<f32>,
    /// Optional minimum height.
    pub min_height: Option<f32>,
    /// Optional maximum width.
    pub max_width: Option<f32>,
    /// Optional maximum height.
    pub max_height: Option<f32>,
    /// Optional left position in logical pixels.
    pub x: Option<i32>,
    /// Optional top position in logical pixels.
    pub y: Option<i32>,
    /// Whether the user can resize the window.
    pub resizable: bool,
    /// Whether the window starts visible.
    pub visible: bool,
    /// Whether the window has decorations.
    pub decorations: bool,
    /// Request Windows 11 rounded corners, including on custom frames.
    pub rounded_corners: bool,
    /// Overlay the macOS title bar with native traffic lights.
    pub traffic_lights: bool,
    /// Always-on-top hint.
    pub always_on_top: bool,
    /// Start in fullscreen.
    pub fullscreen: bool,
    /// WebView entry URL or app path. Ignored by native mode.
    pub url: Option<String>,
}

impl WindowConfig {
    /// Request rounded windows where the Windows compositor supports them.
    pub fn rounded_corners(mut self, enabled: bool) -> Self {
        self.rounded_corners = enabled;
        self
    }

    /// Keep macOS traffic lights visible over full-size content.
    pub fn macos_traffic_lights(mut self, enabled: bool) -> Self {
        self.traffic_lights = enabled;
        self
    }

    /// A visible, resizable, decorated 960×600 WebView window.
    pub fn new(id: impl Into<String>) -> Self {
        let id = id.into();
        Self {
            title: id.clone(),
            id,
            content_mode: ContentMode::WebView,
            width: 960.0,
            height: 600.0,
            min_width: None,
            min_height: None,
            max_width: None,
            max_height: None,
            x: None,
            y: None,
            resizable: true,
            visible: true,
            decorations: true,
            rounded_corners: false,
            traffic_lights: false,
            always_on_top: false,
            fullscreen: false,
            url: None,
        }
    }

    /// Set the title.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Select WebView or native content.
    pub fn content_mode(mut self, mode: ContentMode) -> Self {
        self.content_mode = mode;
        self
    }

    /// Set the logical size. Non-finite or negative values are clamped to 1.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = sanitize_size(width);
        self.height = sanitize_size(height);
        self
    }

    /// Set the minimum size.
    pub fn min_size(mut self, width: f32, height: f32) -> Self {
        self.min_width = Some(sanitize_size(width));
        self.min_height = Some(sanitize_size(height));
        self
    }

    /// Set the maximum size.
    pub fn max_size(mut self, width: f32, height: f32) -> Self {
        self.max_width = Some(sanitize_size(width));
        self.max_height = Some(sanitize_size(height));
        self
    }

    /// Set the top-left position.
    pub fn position(mut self, x: i32, y: i32) -> Self {
        self.x = Some(x);
        self.y = Some(y);
        self
    }

    /// Allow or deny resizing.
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Start visible or hidden.
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Draw native decorations or not.
    pub fn decorations(mut self, decorations: bool) -> Self {
        self.decorations = decorations;
        self
    }

    /// Request always-on-top.
    pub fn always_on_top(mut self, always_on_top: bool) -> Self {
        self.always_on_top = always_on_top;
        self
    }

    /// Request fullscreen.
    pub fn fullscreen(mut self, fullscreen: bool) -> Self {
        self.fullscreen = fullscreen;
        self
    }

    /// WebView URL or path served by the asset protocol.
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }
}

fn sanitize_size(value: f32) -> f32 {
    if value.is_finite() && value >= 1.0 {
        value
    } else {
        1.0
    }
}

/// Label helper kept for configs that prefix windows per platform.
///
/// 0.1 used `#[cfg(not(all(android, ios)))]`, which is true on every real
/// target. This checks either mobile OS.
pub fn platform_label(label: &str) -> String {
    let prefix = if cfg!(any(target_os = "android", target_os = "ios")) {
        "mobile-"
    } else {
        "desktop-"
    };
    format!("{prefix}{label}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_selects_mode_and_clamps_size() {
        let cfg = WindowConfig::new("settings")
            .title("Settings")
            .content_mode(ContentMode::Native)
            .size(f32::NAN, -10.0)
            .always_on_top(true)
            .position(12, 40);
        assert_eq!(cfg.content_mode, ContentMode::Native);
        assert_eq!(cfg.width, 1.0);
        assert_eq!(cfg.height, 1.0);
        assert_eq!(cfg.x, Some(12));
        assert!(cfg.always_on_top);
        assert_eq!(cfg.title, "Settings");
    }

    #[test]
    fn platform_label_matches_host() {
        let label = platform_label("main");
        if cfg!(any(target_os = "android", target_os = "ios")) {
            assert!(label.starts_with("mobile-"));
        } else {
            assert_eq!(label, "desktop-main");
        }
    }
}
