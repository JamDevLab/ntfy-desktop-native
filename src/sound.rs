//! Notification sound per priority: which names a platform offers and what a config entry means.
//!
//! Besides the sounds the notification system ships, an entry can be `file:<path>` to a WAV file.
//! Windows toasts of an unpackaged app accept no sound files, so there the toast is silent and
//! the app plays the file itself (`PlaySoundW`, WAV only); Linux hands the path to the server.

pub const SILENT: &str = "silent";
pub const DEFAULT: &str = "default";
/// Config entry prefix for a custom sound file.
pub const FILE_PREFIX: &str = "file:";

/// The path of a `file:<path>` entry (trimmed), if it is one.
pub fn custom_path(entry: &str) -> Option<&str> {
    let e = entry.trim();
    e.get(..FILE_PREFIX.len())
        .filter(|p| p.eq_ignore_ascii_case(FILE_PREFIX))
        .map(|_| e[FILE_PREFIX.len()..].trim())
}

/// `.wav` extension, any case. Content is not checked: a broken file just plays nothing.
pub fn is_wav(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("wav"))
}

/// A custom file we can try to play: a `.wav` that exists. The UI shows anything else in red.
pub fn file_usable(path: &str) -> bool {
    is_wav(path) && std::path::Path::new(path).is_file()
}

/// Names understood by `tauri_winrt_notification::Sound::try_from`, plus ours.
const WINDOWS: &[&str] = &[
    DEFAULT, "IM", "Mail", "Reminder", "SMS", "Alarm", "Alarm2", "Call", "Call2", SILENT,
];

/// Freedesktop sound theme names (the notification server needs the theme installed).
const LINUX: &[&str] = &[
    DEFAULT,
    "message-new-instant",
    "dialog-warning",
    "alarm-clock-elapsed",
    "complete",
    "bell",
    SILENT,
];

pub fn options(windows: bool) -> &'static [&'static str] {
    if windows { WINDOWS } else { LINUX }
}

/// Used when the config has no (or an unknown) entry: what the app did before sounds were
/// configurable. Windows: min priority silent, the rest the default sound. Linux: the server's.
pub fn default_for(priority: u8, windows: bool) -> &'static str {
    if windows && priority == 1 {
        SILENT
    } else {
        DEFAULT
    }
}

/// The sound for `priority` (1-5): the config entry at index priority - 1 if this platform
/// offers it, else the default. Entries from another OS or typos fall back, never fail.
/// A `file:` entry comes back as `file:<path>` if the file is usable (see `file_usable`), else
/// the default: a deleted file must not make notifications silent.
pub fn sound_for(sounds: &[String], priority: u8, windows: bool) -> String {
    let priority = priority.clamp(1, 5);
    let entry = sounds
        .get(usize::from(priority - 1))
        .map_or("", |s| s.trim());
    if let Some(path) = custom_path(entry) {
        if file_usable(path) {
            return format!("{FILE_PREFIX}{path}");
        }
    } else if let Some(o) = options(windows)
        .iter()
        .find(|o| o.eq_ignore_ascii_case(entry))
    {
        return (*o).to_string();
    }
    default_for(priority, windows).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn empty_config_keeps_the_old_behavior() {
        assert_eq!(sound_for(&[], 1, true), SILENT);
        assert_eq!(sound_for(&[], 5, true), DEFAULT);
        assert_eq!(sound_for(&[], 1, false), DEFAULT);
    }

    #[test]
    fn entry_is_picked_by_priority_and_empty_means_default() {
        let c = cfg(&["", "", "", "mail", "Alarm"]);
        assert_eq!(sound_for(&c, 4, true), "Mail"); // case-insensitive, canonical name back
        assert_eq!(sound_for(&c, 5, true), "Alarm");
        assert_eq!(sound_for(&c, 1, true), SILENT);
        assert_eq!(sound_for(&c, 3, true), DEFAULT);
    }

    #[test]
    fn unknown_or_foreign_entries_fall_back() {
        let c = cfg(&["bell", "Alarm", "nonsense"]);
        assert_eq!(sound_for(&c, 1, true), SILENT); // "bell" is Linux only
        assert_eq!(sound_for(&c, 1, false), "bell");
        assert_eq!(sound_for(&c, 2, false), DEFAULT); // "Alarm" is Windows only
        assert_eq!(sound_for(&c, 3, true), DEFAULT);
    }

    #[test]
    fn custom_entries_parse() {
        assert_eq!(custom_path("file:/a/b.wav"), Some("/a/b.wav"));
        assert_eq!(custom_path(" FILE: C:\\x\\y.wav "), Some("C:\\x\\y.wav"));
        assert_eq!(custom_path("file:"), Some(""));
        assert_eq!(custom_path("bell"), None);
        assert_eq!(custom_path("fi"), None);
        assert_eq!(custom_path("fileé:x"), None); // no panic on a char boundary
        assert!(is_wav("a.WAV") && !is_wav("a.mp3") && !is_wav("wav"));
    }

    #[test]
    fn custom_file_needs_to_exist_else_default() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/.tools/sound-test");
        std::fs::create_dir_all(dir).unwrap();
        let ok = format!("{dir}/a.wav");
        std::fs::write(&ok, b"RIFF").unwrap();
        let c = cfg(&[
            &format!("file:{ok}"),
            &format!("file:{dir}/missing.wav"),
            "file:",
            &format!("file:{dir}"),
        ]);
        assert_eq!(sound_for(&c, 1, true), format!("file:{ok}"));
        assert_eq!(sound_for(&c, 2, true), DEFAULT);
        assert_eq!(sound_for(&c, 3, false), DEFAULT);
        assert_eq!(sound_for(&c, 4, false), DEFAULT);
    }

    #[test]
    fn silent_works_everywhere_and_priority_is_clamped() {
        let c = cfg(&["", "", "", "", "silent"]);
        assert_eq!(sound_for(&c, 5, true), SILENT);
        assert_eq!(sound_for(&c, 9, false), SILENT);
        assert_eq!(sound_for(&c, 0, false), DEFAULT);
    }
}
