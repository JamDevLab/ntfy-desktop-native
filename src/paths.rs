//! Where config, history and the toast icon live: the OS folders, or the folder given with
//! `--data-path` (portable use, e.g. from a USB stick). Credentials always stay in the keyring.

use ntfy_desktop_native::restart;
use std::path::PathBuf;
use std::sync::OnceLock;

pub fn data_path() -> Option<&'static PathBuf> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| restart::data_path(std::env::args().skip(1)))
        .as_ref()
}

fn dirs() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from("de", "JamDevLab", "ntfy-desktop-native")
}

pub fn config_path() -> PathBuf {
    match data_path() {
        Some(dir) => dir.join("config.toml"),
        None => dirs()
            .map(|d| d.config_dir().join("config.toml"))
            .unwrap_or_else(|| PathBuf::from("ntfy-desktop-native.toml")), // no home dir: next to the binary
    }
}

pub fn cache_path() -> PathBuf {
    match data_path() {
        Some(dir) => dir.join("messages.jsonl"),
        None => dirs()
            .map(|d| d.data_dir().join("messages.jsonl"))
            .unwrap_or_else(|| PathBuf::from("ntfy-desktop-native-messages.jsonl")),
    }
}

/// The toast logo PNG written by `winapp`.
#[cfg(windows)]
pub fn logo_path() -> Option<PathBuf> {
    match data_path() {
        Some(dir) => Some(dir.join("icon.png")),
        None => dirs().map(|d| d.data_dir().join("icon.png")),
    }
}

/// True for a copy run from the Windows installer (its uninstaller sits next to the exe); only
/// those update themselves. The portable zip and Linux builds do not.
pub fn installed() -> bool {
    cfg!(windows)
        && std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|d| d.join("unins000.exe")))
            .is_some_and(|p| p.exists())
}
