//! In-memory window lifecycle.
//!
//! The manager is the book of record for ids, visibility, focus, and z-order.
//! A backend (Tauri or `winit`) is expected to mirror these transitions onto
//! a real window. Tests exercise the book directly.

use std::collections::HashMap;

use crate::error::{Error, Result};
use crate::windows::{ContentMode, WindowConfig};

/// Visibility of a live window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowPhase {
    /// Created but not shown.
    Hidden,
    /// Shown at its normal size.
    Shown,
    /// Minimized.
    Minimized,
    /// Maximized.
    Maximized,
    /// Fullscreen.
    Fullscreen,
}

/// One tracked window.
#[derive(Clone, Debug)]
pub struct WindowRecord {
    /// Configuration, updated when geometry changes.
    pub config: WindowConfig,
    /// Current phase.
    pub phase: WindowPhase,
    /// Whether this window is the focused one.
    pub focused: bool,
}

/// Tracks many windows without opening them.
#[derive(Debug, Default)]
pub struct WindowManager {
    windows: HashMap<String, WindowRecord>,
    order: Vec<String>,
    focus: Option<String>,
}

impl WindowManager {
    /// Empty manager.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a window. Fails if the id already exists.
    pub fn create(&mut self, config: WindowConfig) -> Result<&WindowRecord> {
        if self.windows.contains_key(&config.id) {
            return Err(Error::WindowExists(config.id));
        }
        let id = config.id.clone();
        let phase = if config.visible {
            WindowPhase::Shown
        } else {
            WindowPhase::Hidden
        };
        let fullscreen = config.fullscreen;
        self.windows.insert(
            id.clone(),
            WindowRecord {
                config,
                phase,
                focused: false,
            },
        );
        self.order.push(id.clone());
        // A hidden window stays hidden and enters fullscreen when it is shown.
        if fullscreen && phase != WindowPhase::Hidden {
            self.set_fullscreen(&id, true)?;
        }
        Ok(self.windows.get(&id).expect("just inserted"))
    }

    /// Borrow a window.
    pub fn get(&self, id: &str) -> Result<&WindowRecord> {
        self.windows
            .get(id)
            .ok_or_else(|| Error::WindowNotFound(id.to_string()))
    }

    /// Ids from back to front.
    pub fn z_order(&self) -> &[String] {
        &self.order
    }

    /// Currently focused id, if any.
    pub fn focused(&self) -> Option<&str> {
        self.focus.as_deref()
    }

    /// Number of live windows.
    pub fn len(&self) -> usize {
        self.windows.len()
    }

    /// Whether no windows are registered.
    pub fn is_empty(&self) -> bool {
        self.windows.is_empty()
    }

    /// Windows with a given content mode.
    pub fn ids_with_mode(&self, mode: ContentMode) -> Vec<&str> {
        self.order
            .iter()
            .filter(|id| {
                self.windows
                    .get(*id)
                    .is_some_and(|w| w.config.content_mode == mode)
            })
            .map(String::as_str)
            .collect()
    }

    /// Show a hidden, minimized, or restored window.
    pub fn show(&mut self, id: &str) -> Result<()> {
        self.phase(id, WindowPhase::Shown)
    }

    /// Hide a window.
    pub fn hide(&mut self, id: &str) -> Result<()> {
        self.phase(id, WindowPhase::Hidden)
    }

    /// Minimize a window.
    pub fn minimize(&mut self, id: &str) -> Result<()> {
        self.phase(id, WindowPhase::Minimized)
    }

    /// Maximize a window.
    pub fn maximize(&mut self, id: &str) -> Result<()> {
        self.phase(id, WindowPhase::Maximized)
    }

    /// Leave maximized, fullscreen, or minimized and show the window.
    pub fn restore(&mut self, id: &str) -> Result<()> {
        let record = self
            .windows
            .get_mut(id)
            .ok_or_else(|| Error::WindowNotFound(id.to_string()))?;
        record.config.fullscreen = false;
        record.phase = WindowPhase::Shown;
        Ok(())
    }

    /// Focus `id` and raise it to the front. Hidden windows are shown first.
    pub fn focus(&mut self, id: &str) -> Result<()> {
        if !self.windows.contains_key(id) {
            return Err(Error::WindowNotFound(id.to_string()));
        }
        if self
            .windows
            .get(id)
            .is_some_and(|w| w.phase == WindowPhase::Hidden)
        {
            self.show(id)?;
        }
        for (key, record) in &mut self.windows {
            record.focused = key == id;
        }
        self.focus = Some(id.to_string());
        if let Some(pos) = self.order.iter().position(|item| item == id) {
            self.order.remove(pos);
            self.order.push(id.to_string());
        }
        Ok(())
    }

    /// Update size. Ignored when the window is not resizable, except for the initial call.
    pub fn set_size(&mut self, id: &str, width: f32, height: f32) -> Result<()> {
        let record = self
            .windows
            .get_mut(id)
            .ok_or_else(|| Error::WindowNotFound(id.to_string()))?;
        if !record.config.resizable || !width.is_finite() || !height.is_finite() {
            return Ok(());
        }
        record.config.width = width.max(1.0);
        record.config.height = height.max(1.0);
        if let Some(min_w) = record.config.min_width {
            record.config.width = record.config.width.max(min_w);
        }
        if let Some(min_h) = record.config.min_height {
            record.config.height = record.config.height.max(min_h);
        }
        if let Some(max_w) = record.config.max_width {
            record.config.width = record.config.width.min(max_w);
        }
        if let Some(max_h) = record.config.max_height {
            record.config.height = record.config.height.min(max_h);
        }
        Ok(())
    }

    /// Update position.
    pub fn set_position(&mut self, id: &str, x: i32, y: i32) -> Result<()> {
        let record = self
            .windows
            .get_mut(id)
            .ok_or_else(|| Error::WindowNotFound(id.to_string()))?;
        record.config.x = Some(x);
        record.config.y = Some(y);
        Ok(())
    }

    /// Enter or leave fullscreen.
    pub fn set_fullscreen(&mut self, id: &str, enabled: bool) -> Result<()> {
        let record = self
            .windows
            .get_mut(id)
            .ok_or_else(|| Error::WindowNotFound(id.to_string()))?;
        record.config.fullscreen = enabled;
        record.phase = if enabled {
            WindowPhase::Fullscreen
        } else {
            WindowPhase::Shown
        };
        Ok(())
    }

    /// Set the always-on-top flag.
    pub fn set_always_on_top(&mut self, id: &str, enabled: bool) -> Result<()> {
        let record = self
            .windows
            .get_mut(id)
            .ok_or_else(|| Error::WindowNotFound(id.to_string()))?;
        record.config.always_on_top = enabled;
        Ok(())
    }

    /// Remove the window and move focus to the next front-most window.
    pub fn close(&mut self, id: &str) -> Result<WindowRecord> {
        let record = self
            .windows
            .remove(id)
            .ok_or_else(|| Error::WindowNotFound(id.to_string()))?;
        self.order.retain(|item| item != id);
        if self.focus.as_deref() == Some(id) {
            self.focus = None;
            // Focusing shows a hidden window, so only visible ones qualify.
            let next = self.order.iter().rev().find(|item| {
                self.windows.get(*item).is_some_and(|w| {
                    !matches!(w.phase, WindowPhase::Hidden | WindowPhase::Minimized)
                })
            });
            if let Some(next) = next.cloned() {
                self.focus(&next)?;
            }
        }
        Ok(record)
    }

    fn phase(&mut self, id: &str, phase: WindowPhase) -> Result<()> {
        let record = self
            .windows
            .get_mut(id)
            .ok_or_else(|| Error::WindowNotFound(id.to_string()))?;
        if phase == WindowPhase::Shown
            && record.phase == WindowPhase::Hidden
            && record.config.fullscreen
        {
            record.phase = WindowPhase::Fullscreen;
            return Ok(());
        }
        record.phase = phase;
        if phase != WindowPhase::Fullscreen {
            record.config.fullscreen = false;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle_focus_and_modes() {
        let mut wm = WindowManager::new();
        wm.create(
            WindowConfig::new("dash")
                .content_mode(ContentMode::WebView)
                .visible(false),
        )
        .unwrap();
        wm.create(
            WindowConfig::new("settings")
                .content_mode(ContentMode::Native)
                .size(800.0, 500.0)
                .min_size(400.0, 300.0),
        )
        .unwrap();
        assert!(matches!(
            wm.create(WindowConfig::new("dash")),
            Err(Error::WindowExists(_))
        ));
        assert_eq!(wm.get("dash").unwrap().phase, WindowPhase::Hidden);
        wm.show("dash").unwrap();
        wm.focus("dash").unwrap();
        assert_eq!(wm.focused(), Some("dash"));
        assert_eq!(wm.z_order().last().map(String::as_str), Some("dash"));
        wm.minimize("dash").unwrap();
        wm.restore("dash").unwrap();
        assert_eq!(wm.get("dash").unwrap().phase, WindowPhase::Shown);
        wm.set_fullscreen("settings", true).unwrap();
        assert_eq!(wm.get("settings").unwrap().phase, WindowPhase::Fullscreen);
        wm.set_size("settings", 100.0, 100.0).unwrap();
        let settings = wm.get("settings").unwrap();
        assert_eq!(settings.config.width, 400.0);
        assert_eq!(settings.config.height, 300.0);
        assert_eq!(wm.ids_with_mode(ContentMode::Native), vec!["settings"]);
        wm.close("dash").unwrap();
        assert!(matches!(wm.get("dash"), Err(Error::WindowNotFound(_))));
        assert_eq!(wm.focused(), Some("settings"));
    }

    #[test]
    fn fixed_size_window_ignores_resize() {
        let mut wm = WindowManager::new();
        wm.create(
            WindowConfig::new("fixed")
                .resizable(false)
                .size(200.0, 100.0),
        )
        .unwrap();
        wm.set_size("fixed", 800.0, 800.0).unwrap();
        assert_eq!(wm.get("fixed").unwrap().config.width, 200.0);
    }
}
