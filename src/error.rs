//! Crate-wide error type.

#[cfg(any(feature = "themes", feature = "templates"))]
use std::fmt;

/// Library result alias.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors produced by tauri-extensions.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Filesystem failure.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// JSON (de)serialization failure.
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),

    /// A window id is not registered.
    #[error("window '{0}' was not found")]
    WindowNotFound(String),

    /// A window id is already registered.
    #[error("window '{0}' already exists")]
    WindowExists(String),

    /// The window is closed and no longer accepts commands.
    #[error("window '{0}' is closed")]
    WindowClosed(String),

    /// Persisted state contains more than one record for the same id.
    #[error("duplicate persisted state for window '{0}'")]
    DuplicateWindowState(String),

    /// The state file exists but cannot be decoded.
    #[error("window state file is corrupt: {0}")]
    CorruptState(String),

    /// Theme name was not loaded.
    #[error("theme '{0}' was not found")]
    ThemeNotFound(String),

    /// A theme file failed validation.
    #[error("invalid theme '{name}': {reason}")]
    InvalidTheme {
        /// Theme name or file stem.
        name: String,
        /// Human-readable reason.
        reason: String,
    },

    /// GitHub theme source failed.
    #[error("github theme source: {0}")]
    Github(String),

    /// Handlebars registration or render failed.
    #[error("template error: {0}")]
    Template(String),

    /// A route pattern is not usable.
    #[error("invalid route '{0}': {1}")]
    InvalidRoute(String, String),

    /// Taffy or widget layout failed.
    #[error("layout error: {0}")]
    Layout(String),

    /// Native UI operation failed.
    #[error("native ui: {0}")]
    Native(String),

    /// A referenced widget id does not exist.
    #[error("widget '{0}' was not found")]
    WidgetNotFound(String),

    /// Persistence helper failure that is not a raw I/O error.
    #[error("persistence error: {0}")]
    Persist(String),

    /// Tauri returned an error. Only available with the `webview` feature.
    #[cfg(feature = "webview")]
    #[error(transparent)]
    Tauri(#[from] tauri::Error),
}

impl Error {
    #[cfg(feature = "templates")]
    pub(crate) fn template(err: impl fmt::Display) -> Self {
        Self::Template(err.to_string())
    }

    #[cfg(feature = "themes")]
    pub(crate) fn github(err: impl fmt::Display) -> Self {
        Self::Github(err.to_string())
    }
}
