//! On-disk window geometry.
//!
//! The 0.1 store had three bugs this type is regression-tested against:
//!
//! 1. Plugin setup always rewrote an empty file, wiping the previous session.
//! 2. Restoring position read the size tuple by mistake.
//! 3. `set` ignored unknown labels, and `check` inserted duplicates instead of
//!    updating an existing record.

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use bincode::{Decode, Encode};

use crate::error::{Error, Result};
use crate::windows::WindowConfig;

const MAGIC: &[u8; 4] = b"TXW2";
const VERSION: u32 = 2;
/// Upper bound on decoded data, so a damaged length cannot exhaust memory.
const DECODE_LIMIT: usize = 4 * 1024 * 1024;

/// One persisted window.
#[derive(Clone, Debug, PartialEq, Eq, Encode, Decode)]
pub struct PersistedWindow {
    /// Window id.
    pub id: String,
    /// Left edge, if known.
    pub x: Option<i32>,
    /// Top edge, if known.
    pub y: Option<i32>,
    /// Width in physical or logical pixels, as stored by the caller.
    pub width: Option<u32>,
    /// Height.
    pub height: Option<u32>,
    /// Whether the window was maximized.
    pub maximized: bool,
}

/// Partial update. `None` leaves the stored field untouched.
#[derive(Clone, Debug, Default)]
pub struct WindowStatePatch {
    /// New left edge.
    pub x: Option<i32>,
    /// New top edge.
    pub y: Option<i32>,
    /// New width.
    pub width: Option<u32>,
    /// New height.
    pub height: Option<u32>,
    /// New maximized flag.
    pub maximized: Option<bool>,
}

#[derive(Encode, Decode)]
struct FileBody {
    version: u32,
    windows: Vec<PersistedWindow>,
}

#[derive(Decode)]
struct LegacyWindow {
    label: String,
    pos: Option<(i32, i32)>,
    size: Option<(u32, u32)>,
}

#[derive(Decode)]
struct LegacyFile(Vec<LegacyWindow>);

/// Geometry store. The file is created on [`Self::save`], never on open.
#[derive(Debug)]
pub struct WindowStateStore {
    path: PathBuf,
    windows: Vec<PersistedWindow>,
}

impl WindowStateStore {
    /// Open `path`. A missing file yields an empty store and does not create it.
    /// An existing file is loaded and left byte-for-byte unchanged.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self> {
        let path = path.into();
        if !path.exists() {
            return Ok(Self {
                path,
                windows: Vec::new(),
            });
        }
        let mut bytes = Vec::new();
        File::open(&path)?.read_to_end(&mut bytes)?;
        let windows = decode_windows(&bytes)?;
        Ok(Self { path, windows })
    }

    /// Path passed to [`Self::open`].
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Borrow every record.
    pub fn windows(&self) -> &[PersistedWindow] {
        &self.windows
    }

    /// Find a record by id.
    pub fn get(&self, id: &str) -> Option<&PersistedWindow> {
        self.windows.iter().find(|w| w.id == id)
    }

    /// Insert or replace a full record. Duplicate ids in memory are collapsed.
    pub fn upsert(&mut self, window: PersistedWindow) {
        if let Some(existing) = self.windows.iter_mut().find(|w| w.id == window.id) {
            *existing = window;
        } else {
            self.windows.push(window);
        }
    }

    /// Update only the fields set on `patch`, creating a record if needed.
    pub fn update(&mut self, id: &str, patch: WindowStatePatch) {
        if let Some(existing) = self.windows.iter_mut().find(|w| w.id == id) {
            apply_patch(existing, &patch);
        } else {
            let mut window = PersistedWindow {
                id: id.to_string(),
                x: None,
                y: None,
                width: None,
                height: None,
                maximized: false,
            };
            apply_patch(&mut window, &patch);
            self.windows.push(window);
        }
    }

    /// Copy stored position and size onto a config.
    ///
    /// Position is read from `x`/`y`. Size is read from `width`/`height`.
    /// They are never swapped.
    pub fn apply_to_config(&self, config: &mut WindowConfig) {
        let Some(state) = self.get(&config.id) else {
            return;
        };
        if let (Some(x), Some(y)) = (state.x, state.y) {
            config.x = Some(x);
            config.y = Some(y);
        }
        if let (Some(width), Some(height)) = (state.width, state.height) {
            config.width = width.max(1) as f32;
            config.height = height.max(1) as f32;
        }
        if state.maximized {
            config.fullscreen = false;
        }
    }

    /// Atomically replace the file. The previous file remains if the write fails.
    pub fn save(&self) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let body = FileBody {
            version: VERSION,
            windows: self.windows.clone(),
        };
        let payload = bincode::encode_to_vec(&body, bincode::config::standard())
            .map_err(|err| Error::Persist(err.to_string()))?;
        let mut bytes = Vec::with_capacity(4 + payload.len());
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&payload);
        let tmp = temp_path(&self.path);
        let written = File::create(&tmp)
            .and_then(|mut file| {
                file.write_all(&bytes)?;
                file.sync_all()
            })
            .and_then(|()| std::fs::rename(&tmp, &self.path));
        if written.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        Ok(written?)
    }
}

/// A sibling of `path` that no other file or concurrent save uses.
fn temp_path(path: &Path) -> PathBuf {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    name.push(format!(".{}-{sequence}.tmp", std::process::id()));
    path.with_file_name(name)
}

/// Decode a value that must span all of `bytes`.
fn decode_all<T: Decode<()>>(bytes: &[u8]) -> std::result::Result<T, String> {
    let config = bincode::config::standard().with_limit::<DECODE_LIMIT>();
    let (value, read) = bincode::decode_from_slice(bytes, config).map_err(|err| err.to_string())?;
    if read != bytes.len() {
        return Err("unexpected data after the records".into());
    }
    Ok(value)
}

fn apply_patch(window: &mut PersistedWindow, patch: &WindowStatePatch) {
    if let Some(x) = patch.x {
        window.x = Some(x);
    }
    if let Some(y) = patch.y {
        window.y = Some(y);
    }
    if let Some(width) = patch.width {
        window.width = Some(width);
    }
    if let Some(height) = patch.height {
        window.height = Some(height);
    }
    if let Some(maximized) = patch.maximized {
        window.maximized = maximized;
    }
}

fn decode_windows(bytes: &[u8]) -> Result<Vec<PersistedWindow>> {
    if bytes.starts_with(MAGIC) {
        let body: FileBody = decode_all(&bytes[MAGIC.len()..]).map_err(Error::CorruptState)?;
        if body.version != VERSION {
            return Err(Error::CorruptState(format!(
                "unsupported version {}",
                body.version
            )));
        }
        ensure_unique(&body.windows)?;
        return Ok(body.windows);
    }
    if let Ok(legacy) = decode_all::<LegacyFile>(bytes) {
        let windows = legacy
            .0
            .into_iter()
            .map(|old| PersistedWindow {
                id: old.label,
                x: old.pos.map(|p| p.0),
                y: old.pos.map(|p| p.1),
                width: old.size.map(|s| s.0),
                height: old.size.map(|s| s.1),
                maximized: false,
            })
            .collect::<Vec<_>>();
        ensure_unique(&windows)?;
        return Ok(windows);
    }
    Err(Error::CorruptState("unrecognized window state file".into()))
}

fn ensure_unique(windows: &[PersistedWindow]) -> Result<()> {
    for (index, window) in windows.iter().enumerate() {
        if windows
            .iter()
            .skip(index + 1)
            .any(|other| other.id == window.id)
        {
            return Err(Error::DuplicateWindowState(window.id.clone()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn scratch(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("txw-{name}-{nanos}"))
    }

    #[test]
    fn open_does_not_clobber_existing_file() {
        let path = scratch("keep");
        let mut store = WindowStateStore::open(&path).unwrap();
        store.upsert(PersistedWindow {
            id: "main".into(),
            x: Some(10),
            y: Some(20),
            width: Some(800),
            height: Some(600),
            maximized: false,
        });
        store.save().unwrap();
        let before = std::fs::read(&path).unwrap();
        let reopened = WindowStateStore::open(&path).unwrap();
        let after = std::fs::read(&path).unwrap();
        assert_eq!(before, after);
        assert_eq!(reopened.get("main").unwrap().x, Some(10));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn position_is_not_taken_from_size() {
        let mut store = WindowStateStore::open(scratch("nosuch")).unwrap();
        store.update(
            "main",
            WindowStatePatch {
                x: Some(4),
                y: Some(5),
                width: Some(300),
                height: Some(200),
                maximized: None,
            },
        );
        store.update(
            "main",
            WindowStatePatch {
                width: Some(301),
                ..WindowStatePatch::default()
            },
        );
        let state = store.get("main").unwrap();
        assert_eq!(state.x, Some(4));
        assert_eq!(state.y, Some(5));
        assert_eq!(state.width, Some(301));
        assert_eq!(state.height, Some(200));
        assert_eq!(store.windows().len(), 1);

        let mut cfg = WindowConfig::new("main").size(10.0, 10.0);
        store.apply_to_config(&mut cfg);
        assert_eq!(cfg.x, Some(4));
        assert_eq!(cfg.y, Some(5));
        assert_eq!(cfg.width, 301.0);
        assert_eq!(cfg.height, 200.0);
    }

    #[test]
    fn reads_legacy_bincode_and_rejects_duplicates() {
        #[derive(Encode)]
        struct Old {
            label: String,
            pos: Option<(i32, i32)>,
            size: Option<(u32, u32)>,
        }
        #[derive(Encode)]
        struct OldFile(Vec<Old>);
        let legacy = OldFile(vec![Old {
            label: "dash".into(),
            pos: Some((8, 9)),
            size: Some((640, 480)),
        }]);
        let bytes = bincode::encode_to_vec(&legacy, bincode::config::standard()).unwrap();
        let windows = decode_windows(&bytes).unwrap();
        assert_eq!(windows[0].id, "dash");
        assert_eq!(windows[0].x, Some(8));
        assert_eq!(windows[0].width, Some(640));

        let dup = OldFile(vec![
            Old {
                label: "a".into(),
                pos: None,
                size: None,
            },
            Old {
                label: "a".into(),
                pos: None,
                size: None,
            },
        ]);
        let bytes = bincode::encode_to_vec(&dup, bincode::config::standard()).unwrap();
        assert!(matches!(
            decode_windows(&bytes),
            Err(Error::DuplicateWindowState(_))
        ));
    }

    #[test]
    fn corrupt_file_is_an_error() {
        let path = scratch("bad");
        std::fs::write(&path, b"nope").unwrap();
        assert!(matches!(
            WindowStateStore::open(&path),
            Err(Error::CorruptState(_))
        ));
        let _ = std::fs::remove_file(&path);
    }
}
