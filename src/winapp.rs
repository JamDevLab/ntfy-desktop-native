//! Windows: registers our AppUserModelID so toasts show the app name and logo instead of
//! "Windows PowerShell" (notify-rust's fallback ID). No installer or shortcut needed.

pub const AUMID: &str = "JamDevLab.NtfyDesktopNative";

const LOGO_256: &[u8] = include_bytes!("../assets/icon-256.png");

/// Where `register` puts the logo PNG; used for `IconUri` and inside each toast.
pub fn logo_path() -> Option<std::path::PathBuf> {
    let dirs = directories::ProjectDirs::from("de", "JamDevLab", "ntfy-desktop-native")?;
    Some(dirs.data_dir().join("icon.png"))
}

/// Writes the logo PNG (if missing or different) and returns its path.
fn write_logo() -> Option<std::path::PathBuf> {
    let path = logo_path()?;
    if std::fs::read(&path).ok().as_deref() != Some(LOGO_256) {
        std::fs::create_dir_all(path.parent()?).ok()?;
        std::fs::write(&path, LOGO_256).ok()?;
    }
    Some(path)
}

pub fn register(app_name: &str) {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let path = format!(r"Software\Classes\AppUserModelId\{AUMID}");
    let result = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(path)
        .and_then(|(key, _)| {
            key.set_value("DisplayName", &app_name)?;
            if let Some(icon) = write_logo() {
                key.set_value("IconUri", &icon.to_string_lossy().as_ref())?;
            }
            Ok(())
        });
    if let Err(e) = result {
        // Toasts still work, just under the fallback name.
        eprintln!("registering AppUserModelID failed: {e}");
    }
}
