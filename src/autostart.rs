//! Start with the user session: a Run registry value on Windows, an XDG autostart entry on Linux.

const NAME: &str = "ntfy-desktop-native";

#[cfg(windows)]
pub fn set(enabled: bool) -> Result<(), String> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let run = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .map(|(key, _)| key)
        .map_err(|e| e.to_string())?;
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        run.set_value(NAME, &format!("\"{}\" --minimized", exe.display()))
    } else {
        match run.delete_value(NAME) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    }
    .map_err(|e| e.to_string())
}

#[cfg(not(windows))]
pub fn set(enabled: bool) -> Result<(), String> {
    let path = directories::BaseDirs::new()
        .ok_or("no home directory")?
        .config_dir()
        .join(format!("autostart/{NAME}.desktop"));
    if !enabled {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let entry = desktop_entry(&exe.display().to_string())?;
    std::fs::create_dir_all(path.parent().ok_or("bad autostart path")?)
        .and_then(|()| std::fs::write(&path, entry))
        .map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn desktop_entry(exe: &str) -> Result<String, String> {
    // shortcut: no escaping of these characters in Exec, refuse instead; revisit if anyone installs there.
    if exe.contains(['"', '\\', '$', '`', '\n']) {
        return Err(format!("unsupported character in path {exe}"));
    }
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName={NAME}\nExec=\"{}\" --minimized\n",
        exe.replace('%', "%%") // a single % starts a field code
    ))
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    #[test]
    fn desktop_entry_quotes_the_path() {
        let e = desktop_entry("/opt/my apps/ntfy").unwrap();
        assert!(e.contains("Exec=\"/opt/my apps/ntfy\" --minimized\n"));
        assert!(desktop_entry("/opt/a\"b").is_err());
    }

    #[test]
    fn percent_signs_are_not_field_codes() {
        let e = desktop_entry("/opt/100%free/ntfy").unwrap();
        assert!(e.contains("Exec=\"/opt/100%%free/ntfy\""));
    }
}
