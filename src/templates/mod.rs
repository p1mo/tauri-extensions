//! Handlebars template registry.
//!
//! Enable with the `templates` feature. Templates are loaded from a directory
//! or registered from strings. Render errors are returned, not panicked.

use std::path::Path;

use handlebars::Handlebars;
use serde::Serialize;
use walkdir::WalkDir;

use crate::error::{Error, Result};

/// Owned Handlebars registry.
pub struct TemplateEngine {
    registry: Handlebars<'static>,
}

impl Default for TemplateEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for TemplateEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TemplateEngine")
            .field(
                "templates",
                &self.registry.get_templates().keys().collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl TemplateEngine {
    /// Empty registry. Dev mode (template reload) is enabled in debug builds.
    pub fn new() -> Self {
        let mut registry = Handlebars::new();
        registry.set_strict_mode(true);
        #[cfg(debug_assertions)]
        registry.set_dev_mode(true);
        Self { registry }
    }

    /// Register a template from a string. `name` is the render key.
    pub fn register_string(&mut self, name: &str, source: &str) -> Result<()> {
        self.registry
            .register_template_string(name, source)
            .map_err(Error::template)
    }

    /// Load every file with `extension` under `dir`.
    ///
    /// `extension` may be `hbs` or `.hbs`. The 0.1 helper tried to strip a dot
    /// only when the string did not contain one, which did nothing. This
    /// normalizes both forms and compares them to the file extension without
    /// the dot.
    ///
    /// The template name is the path relative to `dir`, using `/` separators.
    /// Returns how many templates were registered.
    pub fn load_dir(&mut self, dir: impl AsRef<Path>, extension: &str) -> Result<usize> {
        let dir = dir.as_ref();
        let extension = normalize_extension(extension)?;
        if !dir.is_dir() {
            return Err(Error::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("template directory not found: {}", dir.display()),
            )));
        }
        let mut count = 0;
        for entry in WalkDir::new(dir).follow_links(true) {
            let entry = entry.map_err(|err| Error::Io(err.into()))?;
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if ext != extension {
                continue;
            }
            let rel = path.strip_prefix(dir).unwrap_or(path);
            let name = rel.to_string_lossy().replace('\\', "/");
            let name = name.trim_start_matches('/');
            self.registry
                .register_template_file(name, path)
                .map_err(Error::template)?;
            count += 1;
        }
        Ok(count)
    }

    /// Whether `name` is registered.
    pub fn contains(&self, name: &str) -> bool {
        self.registry.has_template(name)
    }

    /// Render `name` with `data`.
    pub fn render<T: Serialize>(&self, name: &str, data: &T) -> Result<String> {
        self.registry.render(name, data).map_err(Error::template)
    }
}

fn normalize_extension(extension: &str) -> Result<&str> {
    let ext = extension.trim().trim_start_matches('.');
    if ext.is_empty() || ext.contains('.') || ext.contains('/') || ext.contains('\\') {
        return Err(Error::template(format!(
            "invalid template extension '{extension}'"
        )));
    }
    Ok(ext)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Serialize;
    use std::fs;

    #[derive(Serialize)]
    struct Page {
        title: String,
    }

    #[test]
    fn renders_string_and_directory() {
        let mut engine = TemplateEngine::new();
        engine.register_string("inline", "Hello {{title}}").unwrap();
        assert_eq!(
            engine
                .render(
                    "inline",
                    &Page {
                        title: "Ada".into()
                    }
                )
                .unwrap(),
            "Hello Ada"
        );

        let dir = std::env::temp_dir().join(format!(
            "tpl-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(dir.join("pages")).unwrap();
        fs::write(dir.join("pages/home.hbs"), "<h1>{{title}}</h1>").unwrap();
        fs::write(dir.join("pages/skip.txt"), "nope").unwrap();
        assert_eq!(engine.load_dir(&dir, ".hbs").unwrap(), 1);
        assert!(engine.contains("pages/home.hbs"));
        assert_eq!(
            engine
                .render(
                    "pages/home.hbs",
                    &Page {
                        title: "Home".into()
                    }
                )
                .unwrap(),
            "<h1>Home</h1>"
        );
        assert!(engine
            .render("missing", &Page { title: "x".into() })
            .is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_empty_extension() {
        let mut engine = TemplateEngine::new();
        assert!(engine.load_dir(".", ".").is_err());
    }
}
