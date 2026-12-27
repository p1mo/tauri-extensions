//! JSON color themes for WebView injection.
//!
//! Two file shapes are accepted:
//!
//! ```json
//! { "--bg": "#101418", "--fg": "#e7ece8" }
//! ```
//!
//! ```json
//! [{ "name": "--bg", "value": "#101418" }]
//! ```
//!
//! Values are validated before they are turned into CSS or JavaScript so a
//! theme file cannot break out of a `setProperty` string.

mod github;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

pub use github::{
    contents_url, parse_rate_limit, parse_theme_listing, rate_limit_url, GithubContent,
    GithubThemeSource, RateLimit,
};

use crate::error::{Error, Result};

/// One named palette.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    /// Theme name, usually the file stem.
    pub name: String,
    /// CSS custom properties (`--token`) and their validated values.
    pub colors: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct ColorItem {
    name: String,
    value: String,
}

impl Theme {
    /// Parse a theme document.
    pub fn parse(name: impl Into<String>, json: &str) -> Result<Self> {
        let name = name.into();
        let value: Value = serde_json::from_str(json)?;
        let mut colors = BTreeMap::new();
        match value {
            Value::Object(map) => {
                for (key, item) in map {
                    let Some(text) = item.as_str() else {
                        return Err(invalid(&name, format!("'{key}' must be a string")));
                    };
                    colors.insert(key, text.to_string());
                }
            }
            Value::Array(_) => {
                let items: Vec<ColorItem> = serde_json::from_str(json)?;
                for item in items {
                    colors.insert(item.name, item.value);
                }
            }
            _ => return Err(invalid(&name, "expected an object or an array")),
        }
        let theme = Self { name, colors };
        theme.validate()?;
        Ok(theme)
    }

    /// Validate property names and color values.
    pub fn validate(&self) -> Result<()> {
        if self.colors.is_empty() {
            return Err(invalid(&self.name, "theme has no colors"));
        }
        for (name, value) in &self.colors {
            if !valid_property(name) {
                return Err(invalid(
                    &self.name,
                    format!("property '{name}' must look like --token"),
                ));
            }
            if !valid_color(value) {
                return Err(invalid(
                    &self.name,
                    format!("value of '{name}' is not a safe color"),
                ));
            }
        }
        Ok(())
    }

    /// CSS `:root` block.
    pub fn to_css(&self) -> Result<String> {
        self.validate()?;
        let mut css = String::from(":root {\n");
        for (name, value) in &self.colors {
            css.push_str("  ");
            css.push_str(name);
            css.push_str(": ");
            css.push_str(value);
            css.push_str(";\n");
        }
        css.push_str("}\n");
        Ok(css)
    }

    /// JavaScript that assigns each token on `document.documentElement`.
    ///
    /// Names and values are JSON-encoded before interpolation.
    pub fn to_javascript(&self) -> Result<String> {
        self.validate()?;
        let mut js = String::from("(function(){\n  var root = document.documentElement;\n");
        for (name, value) in &self.colors {
            let name = serde_json::to_string(name)?;
            let value = serde_json::to_string(value)?;
            js.push_str(&format!("  root.style.setProperty({name}, {value});\n"));
        }
        js.push_str("})();\n");
        Ok(js)
    }
}

fn invalid(name: &str, reason: impl Into<String>) -> Error {
    Error::InvalidTheme {
        name: name.to_string(),
        reason: reason.into(),
    }
}

fn valid_property(name: &str) -> bool {
    let mut chars = name.chars();
    if chars.next() != Some('-') || chars.next() != Some('-') {
        return false;
    }
    let rest: String = chars.collect();
    let mut rest_chars = rest.chars();
    match rest_chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    rest_chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn valid_color(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty()
        || value.chars().any(|c| {
            c.is_control() || matches!(c, ';' | '{' | '}' | '<' | '>' | '\\' | '\'' | '"' | '`')
        })
    {
        return false;
    }
    if is_hex(value)
        || is_named(value)
        || is_func(value, "rgb")
        || is_func(value, "rgba")
        || is_func(value, "hsl")
        || is_func(value, "hsla")
    {
        return true;
    }
    if let Some(inner) = value.strip_prefix("var(").and_then(|s| s.strip_suffix(')')) {
        return valid_property(inner.trim());
    }
    false
}

fn is_hex(value: &str) -> bool {
    let Some(hex) = value.strip_prefix('#') else {
        return false;
    };
    matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit())
}

fn is_named(value: &str) -> bool {
    matches!(
        value.to_ascii_lowercase().as_str(),
        "transparent"
            | "black"
            | "white"
            | "red"
            | "green"
            | "blue"
            | "gray"
            | "grey"
            | "orange"
            | "yellow"
            | "teal"
            | "navy"
            | "silver"
    )
}

fn is_func(value: &str, name: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix(name) else {
        return false;
    };
    let Some(inner) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) else {
        return false;
    };
    !inner.is_empty()
        && inner
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ' ' | ',' | '.' | '%' | '/' | '+' | '-'))
}

/// Loaded themes plus the name applied when a window initializes.
#[derive(Clone, Debug, Default)]
pub struct ThemeRegistry {
    themes: BTreeMap<String, Theme>,
    default_name: String,
}

impl ThemeRegistry {
    /// Registry whose default theme name is `default_name` (it does not have to exist yet).
    pub fn new(default_name: impl Into<String>) -> Self {
        Self {
            themes: BTreeMap::new(),
            default_name: default_name.into(),
        }
    }

    /// Insert or replace a theme.
    pub fn insert(&mut self, theme: Theme) {
        self.themes.insert(theme.name.clone(), theme);
    }

    /// Parse and insert.
    pub fn insert_json(&mut self, name: impl Into<String>, json: &str) -> Result<()> {
        self.insert(Theme::parse(name, json)?);
        Ok(())
    }

    /// Load every `*.json` file in `dir`. An invalid file fails the whole call
    /// and leaves the registry unchanged. The theme name is the file stem.
    pub fn load_dir(&mut self, dir: impl AsRef<Path>) -> Result<usize> {
        let themes = read_dir_themes(dir.as_ref())?;
        let count = themes.len();
        for theme in themes {
            self.insert(theme);
        }
        Ok(count)
    }

    /// Load one JSON file.
    pub fn load_file(&mut self, path: impl AsRef<Path>) -> Result<()> {
        self.insert(read_theme(path.as_ref())?);
        Ok(())
    }

    /// Replace every theme with the contents of `dir`. The current themes are
    /// kept when this fails.
    pub fn reload_dir(&mut self, dir: impl AsRef<Path>) -> Result<usize> {
        let themes = read_dir_themes(dir.as_ref())?;
        let count = themes.len();
        self.themes.clear();
        for theme in themes {
            self.insert(theme);
        }
        Ok(count)
    }

    /// Default theme name.
    pub fn default_name(&self) -> &str {
        &self.default_name
    }

    /// Change the default theme name. The theme must already be loaded.
    pub fn set_default(&mut self, name: impl Into<String>) -> Result<()> {
        let name = name.into();
        if !self.themes.contains_key(&name) {
            return Err(Error::ThemeNotFound(name));
        }
        self.default_name = name;
        Ok(())
    }

    /// Borrow a theme.
    pub fn get(&self, name: &str) -> Result<&Theme> {
        self.themes
            .get(name)
            .ok_or_else(|| Error::ThemeNotFound(name.to_string()))
    }

    /// Borrow the default theme.
    pub fn default_theme(&self) -> Result<&Theme> {
        self.get(&self.default_name)
    }

    /// Sorted theme names.
    pub fn list(&self) -> Vec<&str> {
        self.themes.keys().map(String::as_str).collect()
    }

    /// JavaScript for one theme.
    pub fn javascript(&self, name: &str) -> Result<String> {
        self.get(name)?.to_javascript()
    }

    /// JavaScript for the default theme.
    pub fn default_javascript(&self) -> Result<String> {
        self.default_theme()?.to_javascript()
    }
}

fn read_theme(path: &Path) -> Result<Theme> {
    let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("theme");
    Theme::parse(name, &fs::read_to_string(path)?)
}

fn read_dir_themes(dir: &Path) -> Result<Vec<Theme>> {
    if !dir.is_dir() {
        return Err(Error::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("theme directory not found: {}", dir.display()),
        )));
    }
    let mut paths = fs::read_dir(dir)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    paths.retain(|path| path.extension().and_then(|e| e.to_str()) == Some("json"));
    paths.sort();
    paths.iter().map(|path| read_theme(path)).collect()
}

/// Resolve a user theme directory next to an optional override.
pub fn theme_paths(internal: impl Into<PathBuf>, user: Option<PathBuf>) -> Vec<PathBuf> {
    let mut paths = vec![internal.into()];
    if let Some(user) = user {
        paths.push(user);
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_both_shapes_and_escapes_js() {
        let object = Theme::parse(
            "dark",
            r##"{ "--bg": "#101418", "--fg": "rgb(231, 236, 232)" }"##,
        )
        .unwrap();
        assert_eq!(
            object.colors.get("--bg").map(String::as_str),
            Some("#101418")
        );
        let array = Theme::parse("light", r##"[{"name":"--bg","value":"#ffffff"}]"##).unwrap();
        let js = array.to_javascript().unwrap();
        assert!(js.contains(r##"setProperty("--bg", "#ffffff")"##));
        let css = object.to_css().unwrap();
        assert!(css.contains("--bg: #101418;"));
    }

    #[test]
    fn rejects_injection_and_bad_names() {
        let err = Theme::parse(
            "evil",
            r##"{ "--bg": "#fff; } body { background: url(http://evil)" }"##,
        );
        assert!(matches!(err, Err(Error::InvalidTheme { .. })));
        let err = Theme::parse("bad", r##"{ "bg": "#fff" }"##);
        assert!(matches!(err, Err(Error::InvalidTheme { .. })));
        let err = Theme::parse("empty", "{}");
        assert!(matches!(err, Err(Error::InvalidTheme { .. })));
    }

    #[test]
    fn loads_a_directory_and_tracks_default() {
        let dir = std::env::temp_dir().join(format!(
            "themes-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("dark.json"), r##"{ "--bg": "#111111" }"##).unwrap();
        fs::write(dir.join("notes.txt"), "ignore me").unwrap();
        let mut registry = ThemeRegistry::new("dark");
        assert_eq!(registry.load_dir(&dir).unwrap(), 1);
        assert_eq!(registry.list(), vec!["dark"]);
        assert!(registry.default_javascript().unwrap().contains("#111111"));
        assert!(matches!(
            registry.set_default("missing"),
            Err(Error::ThemeNotFound(_))
        ));
        let _ = fs::remove_dir_all(&dir);
    }
}
