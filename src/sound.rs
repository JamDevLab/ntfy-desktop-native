//! Notification sound per priority: which names a platform offers and what a config entry means.
//!
//! Only the sounds the notification system ships can be chosen. Windows toasts of an unpackaged
//! app accept the `ms-winsoundevent` names but no sound files, and playing files ourselves
//! would need an audio library, so custom sounds are deliberately not supported.

pub const SILENT: &str = "silent";
pub const DEFAULT: &str = "default";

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
pub fn sound_for(sounds: &[String], priority: u8, windows: bool) -> &'static str {
    let priority = priority.clamp(1, 5);
    sounds
        .get(usize::from(priority - 1))
        .and_then(|s| {
            let s = s.trim();
            options(windows).iter().find(|o| o.eq_ignore_ascii_case(s))
        })
        .copied()
        .unwrap_or_else(|| default_for(priority, windows))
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
    fn silent_works_everywhere_and_priority_is_clamped() {
        let c = cfg(&["", "", "", "", "silent"]);
        assert_eq!(sound_for(&c, 5, true), SILENT);
        assert_eq!(sound_for(&c, 9, false), SILENT);
        assert_eq!(sound_for(&c, 0, false), DEFAULT);
    }
}
