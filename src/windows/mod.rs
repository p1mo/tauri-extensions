//! Window configuration, in-memory lifecycle, and persisted geometry.
//!
//! This module does not open an operating-system window. It is the shared
//! model used by both the WebView backend and the native UI backend, and it
//! can be tested without a display.
//!
//! # State file
//!
//! [`WindowStateStore`] writes an atomic `TXW2` file. Opening a store never
//! truncates an existing file (0.1 did, on every plugin setup). Position and
//! size are restored independently.

mod config;
mod manager;
mod state;

pub use config::{platform_label, ContentMode, WindowConfig};
pub use manager::{WindowManager, WindowPhase, WindowRecord};
pub use state::{PersistedWindow, WindowStatePatch, WindowStateStore};
