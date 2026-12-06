//! Windows: registers our AppUserModelID so toasts show the app name instead of
//! "Windows PowerShell" (notify-rust's fallback ID). No installer or shortcut needed.

pub const AUMID: &str = "JamDevLab.NtfyDesktopNative";

pub fn register() {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let path = format!(r"Software\Classes\AppUserModelId\{AUMID}");
    let result = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(path)
        .and_then(|(key, _)| key.set_value("DisplayName", &"ntfy-desktop-native"));
    if let Err(e) = result {
        // Toasts still work, just under the fallback name.
        eprintln!("registering AppUserModelID failed: {e}");
    }
}
