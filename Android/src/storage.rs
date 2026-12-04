use std::path::{Path, PathBuf};

use crate::models::{LibraryItem, Settings};
use crate::paths;

const LIBRARY_FILE: &str = "library.json";
const SETTINGS_FILE: &str = "settings.json";

fn file_path(name: &str) -> PathBuf {
    paths::data_dir().join(name)
}

pub fn load_library() -> Vec<LibraryItem> {
    read_json::<Vec<LibraryItem>>(&file_path(LIBRARY_FILE)).unwrap_or_default()
}

pub fn save_library(items: &[LibraryItem]) {
    let _ = write_json(&file_path(LIBRARY_FILE), items);
}

pub fn load_settings() -> Settings {
    read_json::<Settings>(&file_path(SETTINGS_FILE)).unwrap_or_default()
}

pub fn save_settings(settings: &Settings) {
    let _ = write_json(&file_path(SETTINGS_FILE), settings);
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn delete_download(path: &str) -> std::io::Result<()> {
    let path = Path::new(path);
    if path.exists() {
        std::fs::remove_file(path)
    } else {
        Ok(())
    }
}

/// Total size, in bytes, of all files currently in the downloads directory.
pub fn downloads_size() -> u64 {
    let dir = paths::downloads_dir();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };

    entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.metadata().ok())
        .filter(|meta| meta.is_file())
        .map(|meta| meta.len())
        .sum()
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let data = std::fs::read(path).ok()?;
    serde_json::from_slice(&data).ok()
}

fn write_json<T: serde::Serialize + ?Sized>(path: &Path, value: &T) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        paths::ensure_dir(parent)?;
    }

    let data = serde_json::to_vec_pretty(value).map_err(std::io::Error::other)?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}
