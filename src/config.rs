//! User settings, stored as TOML in the OS config dir.

use crate::filter::NotifySettings;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub servers: Vec<Server>,
    pub notify: NotifySettings,
    /// "auto", "en" or "de".
    pub language: String,
    /// Old flag, still read and written for downgrades: true means `WindowMode::Popup`.
    pub popup: bool,
    /// How the window looks and behaves. Missing in old files: derived from `popup`, see `mode`.
    pub window_mode: Option<WindowMode>,
    /// Show the corner grip in the borderless window styles.
    pub resize_handle: bool,
    /// Start with the user session (hidden in the tray).
    pub autostart: bool,
    /// Shown in the window title, tray tooltip and toasts.
    pub app_name: String,
    /// Topics shown as chips, in order. None: all topics (until the first pin change).
    /// Topics are identified by name only, like the message filter does.
    pub pinned: Option<Vec<String>>,
    /// Display label per topic name (may start with an emoji). Only changes what is shown:
    /// subscribing and filtering use the real topic name.
    pub topic_labels: BTreeMap<String, String>,
    /// Last size and position of the normal window.
    pub window: Option<WindowGeom>,
    /// Last size of the popup (its position follows the tray icon, so x and y stay empty).
    pub popup_window: Option<WindowGeom>,
    /// Card marker color per priority 1-5 as "#rrggbb"; empty or invalid entries use the default.
    pub priority_colors: Vec<String>,
    /// Load previewable image attachments when their card is drawn, without a click.
    pub auto_images: bool,
    /// Show the server name next to the topic on message cards (useful with several servers).
    pub show_server: bool,
    /// Ask GitHub once a day whether a newer release exists (shows a notice, never installs).
    pub update_check: bool,
    /// Version whose notice the user dismissed; it does not come back.
    pub dismissed_update: String,
    /// Messages kept in the history (and the cache file); see `cache::limit`.
    pub history_limit: usize,
    /// Tray icon as a white glyph (for dark taskbars) instead of the colored logo.
    pub tray_white: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowMode {
    /// Ordinary window with a title bar.
    Normal,
    /// Borderless, at the tray icon, hides when it loses focus.
    Popup,
    /// Borderless, bottom right of the screen, stays until Esc, tray or close.
    Docked,
}

impl WindowMode {
    pub fn borderless(self) -> bool {
        self != Self::Normal
    }
}

/// Window size on first start and after "Reset size" (points).
pub const DEFAULT_WINDOW: (f32, f32) = (440.0, 640.0);

/// Smallest window the UI is laid out for (points).
pub const MIN_WINDOW: (f32, f32) = (340.0, 400.0);

/// Window size and position in egui points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowGeom {
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub x: Option<f32>,
    #[serde(default)]
    pub y: Option<f32>,
}

impl WindowGeom {
    /// Sane values from a possibly stale or hand-edited file: not below the minimum size, and
    /// no negative position (monitors can't be queried here, so this is the best guard
    /// against a window left on a monitor that is gone).
    pub fn clamped(self) -> Self {
        let size = |v: f32, min: f32| {
            if v.is_finite() {
                v.clamp(min, 10_000.0)
            } else {
                min
            }
        };
        let pos = |v: Option<f32>| v.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 20_000.0));
        Self {
            width: size(self.width, MIN_WINDOW.0),
            height: size(self.height, MIN_WINDOW.1),
            x: pos(self.x),
            y: pos(self.y),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Server {
    /// Optional alias shown instead of the URL's host.
    #[serde(default)]
    pub name: String,
    /// Base URL, e.g. "https://ntfy.sh".
    pub url: String,
    pub topics: Vec<String>,
    /// Empty: the secret (if any) is an access token. Otherwise user + password login.
    /// The secret itself lives in the OS credential store, never in this file.
    pub username: String,
}

impl Config {
    pub fn mode(&self) -> WindowMode {
        self.window_mode.unwrap_or(if self.popup {
            WindowMode::Popup
        } else {
            WindowMode::Normal
        })
    }

    pub fn set_mode(&mut self, mode: WindowMode) {
        self.window_mode = Some(mode);
        self.popup = mode == WindowMode::Popup;
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            servers: vec![Server::default()],
            notify: NotifySettings::default(),
            language: "auto".into(),
            popup: false,
            window_mode: None,
            resize_handle: false,
            autostart: false,
            app_name: "ntfy Desktop Native".into(),
            pinned: None,
            topic_labels: BTreeMap::new(),
            window: None,
            popup_window: None,
            priority_colors: Vec::new(),
            auto_images: false,
            show_server: false,
            update_check: true,
            dismissed_update: String::new(),
            history_limit: crate::cache::DEFAULT_LIMIT,
            tray_white: false,
        }
    }
}

impl Default for Server {
    fn default() -> Self {
        Self {
            name: String::new(),
            url: "https://ntfy.sh".into(),
            topics: Vec::new(),
            username: String::new(),
        }
    }
}

impl Server {
    /// The alias if set, else the host of the URL (no scheme, path or trailing slash).
    pub fn display_name(&self) -> String {
        let name = self.name.trim();
        if !name.is_empty() {
            return name.to_string();
        }
        let url = self.url.trim();
        let rest = url.split_once("://").map_or(url, |(_, r)| r);
        rest.split('/').next().unwrap_or(rest).to_string()
    }

    /// Stream URL for all topics, or None if there is nothing to subscribe to.
    pub fn stream_url(&self, since: Option<&str>) -> Option<String> {
        let topics: Vec<&str> = self
            .topics
            .iter()
            .map(|t| t.trim())
            .filter(|t| !t.is_empty())
            .collect();
        if topics.is_empty() || self.url.trim().is_empty() {
            return None;
        }
        let base = self.url.trim().trim_end_matches('/');
        let mut url = format!("{base}/{}/json", topics.join(","));
        if let Some(id) = since {
            url.push_str("?since=");
            url.push_str(id);
        }
        Some(url)
    }
}

/// A change of the pinned topic list.
pub enum PinOp<'a> {
    Pin(&'a str),
    Unpin(&'a str),
    /// Move to this index among the pinned topics (clamped).
    MoveTo(&'a str, usize),
}

/// Splits `topics` into (pinned in order, unpinned). Names in `pinned` that are no longer topics are dropped.
pub fn split_pinned(topics: &[&str], pinned: Option<&[String]>) -> (Vec<String>, Vec<String>) {
    let Some(list) = pinned else {
        return (topics.iter().map(|t| t.to_string()).collect(), Vec::new());
    };
    let mut shown: Vec<String> = Vec::new();
    for t in list {
        if topics.contains(&t.as_str()) && !shown.contains(t) {
            shown.push(t.clone());
        }
    }
    let rest = topics
        .iter()
        .filter(|t| !shown.iter().any(|s| s == *t))
        .map(|t| t.to_string())
        .collect();
    (shown, rest)
}

/// The new pinned list after `op` (turns the implicit "all pinned" into an explicit list).
pub fn apply_pin_op(topics: &[&str], pinned: Option<&[String]>, op: PinOp) -> Vec<String> {
    let (mut list, _) = split_pinned(topics, pinned);
    match op {
        PinOp::Pin(t) if topics.contains(&t) && !list.iter().any(|p| p == t) => {
            list.push(t.to_string());
        }
        PinOp::Unpin(t) => list.retain(|p| p != t),
        PinOp::MoveTo(t, to) => {
            if let Some(from) = list.iter().position(|p| p == t) {
                let item = list.remove(from);
                list.insert(to.min(list.len()), item);
            }
        }
        PinOp::Pin(_) => {}
    }
    list
}

impl Config {
    /// The label the user gave the topic, else the topic name.
    pub fn display_topic<'a>(&'a self, topic: &'a str) -> &'a str {
        self.topic_labels.get(topic).map_or(topic, String::as_str)
    }

    /// Missing file means first start: defaults. A broken file is an error so it is not overwritten.
    pub fn load(path: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str::<Self>(&text)
                .map(|mut c| {
                    // The settings UI indexes priority names by this value.
                    c.notify.min_priority = c.notify.min_priority.clamp(1, 5);
                    c
                })
                .map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// Writes to a temp file first so a crash never leaves a half-written config.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        let tmp = path.with_extension("toml.tmp");
        crate::private::write(&tmp, text)?;
        std::fs::rename(tmp, path)
    }
}

/// Parses "#rrggbb" (the "#" is optional).
pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

pub fn to_hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(url: &str, topics: &[&str]) -> Server {
        Server {
            name: String::new(),
            url: url.into(),
            topics: topics.iter().map(|t| t.to_string()).collect(),
            username: String::new(),
        }
    }

    fn test_dir(name: &str) -> std::path::PathBuf {
        // Project rule: temp files live in .tools/ (gitignored), not the system temp dir.
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".tools/test")
            .join(name)
    }

    #[test]
    fn load_clamps_min_priority() {
        let dir = test_dir("min_priority");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        for (raw, want) in [(0, 1), (9, 5), (3, 3)] {
            std::fs::write(&path, format!("[notify]\nmin_priority = {raw}\n")).unwrap();
            assert_eq!(Config::load(&path).unwrap().notify.min_priority, want);
        }
    }

    #[test]
    fn old_files_keep_the_colored_tray_icon() {
        let cfg: Config = toml::from_str("").unwrap();
        assert!(!cfg.tray_white);
        let cfg: Config = toml::from_str("tray_white = true\n").unwrap();
        assert!(cfg.tray_white);
    }

    #[test]
    fn old_files_get_the_default_history_limit() {
        let cfg: Config = toml::from_str("update_check = false\n").unwrap();
        assert_eq!(cfg.history_limit, 100);
        let cfg: Config = toml::from_str("history_limit = 250\n").unwrap();
        assert_eq!(cfg.history_limit, 250);
    }

    #[test]
    fn old_files_check_for_updates() {
        let cfg: Config = toml::from_str("[notify]\ndnd = true\n").unwrap();
        assert!(cfg.update_check && cfg.dismissed_update.is_empty());
        let cfg: Config = toml::from_str("update_check = false\n").unwrap();
        assert!(!cfg.update_check);
    }

    #[test]
    fn old_files_get_sound_and_image_defaults() {
        let cfg: Config = toml::from_str("[notify]\ndnd = true\n").unwrap();
        assert!(cfg.notify.dnd && cfg.notify.sounds.is_empty() && !cfg.auto_images);
        let cfg: Config = toml::from_str(
            "auto_images = true\n[notify]\nsounds = [\"\", \"\", \"\", \"\", \"silent\"]\n",
        )
        .unwrap();
        assert!(cfg.auto_images && cfg.notify.sounds[4] == "silent");
    }

    #[test]
    fn display_name_prefers_alias_else_host() {
        let mut s = server("https://ntfy.example.org:8443/sub/", &[]);
        assert_eq!(s.display_name(), "ntfy.example.org:8443");
        s.name = "  Home ".into();
        assert_eq!(s.display_name(), "Home");
    }

    #[test]
    fn old_config_without_server_name_loads() {
        let cfg: Config = toml::from_str("[[servers]]\nurl = \"https://a.b\"\n").unwrap();
        assert_eq!(cfg.servers[0].name, "");
    }

    #[test]
    fn window_geometry_roundtrips_and_old_config_loads() {
        let old: Config = toml::from_str("popup = true\n").unwrap();
        assert_eq!(old.window, None);
        let cfg = Config {
            window: Some(WindowGeom {
                width: 500.0,
                height: 700.0,
                x: Some(40.0),
                y: Some(30.0),
            }),
            popup_window: Some(WindowGeom {
                width: 420.0,
                height: 600.0,
                x: None,
                y: None,
            }),
            ..Config::default()
        };
        let path = test_dir("geom").join("config.toml");
        cfg.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), cfg);
    }

    #[test]
    fn window_mode_derives_from_old_popup_flag() {
        let mode = |t: &str| toml::from_str::<Config>(t).unwrap().mode();
        assert_eq!(mode(""), WindowMode::Normal);
        assert!(!toml::from_str::<Config>("").unwrap().resize_handle);
        assert_eq!(mode("popup = true\n"), WindowMode::Popup);
        assert_eq!(
            mode("popup = true\nwindow_mode = \"docked\"\n"),
            WindowMode::Docked
        );
        assert_eq!(
            mode("popup = true\nwindow_mode = \"normal\"\n"),
            WindowMode::Normal
        );
    }

    #[test]
    fn set_mode_keeps_old_flag_in_step_and_roundtrips() {
        let mut cfg = Config::default();
        cfg.set_mode(WindowMode::Popup);
        assert!(cfg.popup);
        cfg.set_mode(WindowMode::Docked);
        assert!(!cfg.popup);
        let path = test_dir("mode").join("config.toml");
        cfg.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap().mode(), WindowMode::Docked);
    }

    #[test]
    fn geometry_is_clamped() {
        let g = WindowGeom {
            width: 10.0,
            height: f32::NAN,
            x: Some(-1200.0),
            y: Some(5.0),
        }
        .clamped();
        assert_eq!((g.width, g.height), MIN_WINDOW);
        assert_eq!((g.x, g.y), (Some(0.0), Some(5.0)));
    }

    #[test]
    fn display_topic_uses_label_when_set() {
        let mut cfg: Config = toml::from_str("popup = true\n").unwrap(); // old file: no labels
        assert_eq!(cfg.display_topic("movies"), "movies");
        cfg.topic_labels.insert("movies".into(), "🎬 Filme".into());
        assert_eq!(cfg.display_topic("movies"), "🎬 Filme");
        assert_eq!(cfg.display_topic("other"), "other");
        let path = test_dir("labels").join("config.toml");
        cfg.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), cfg);
    }

    #[test]
    fn stream_url_joins_topics_and_trims() {
        let s = server("https://ntfy.sh/", &["alerts", " backup ", ""]);
        assert_eq!(
            s.stream_url(None).unwrap(),
            "https://ntfy.sh/alerts,backup/json"
        );
        assert_eq!(
            s.stream_url(Some("abc")).unwrap(),
            "https://ntfy.sh/alerts,backup/json?since=abc"
        );
    }

    #[test]
    fn stream_url_none_without_topics() {
        assert_eq!(server("https://ntfy.sh", &[" "]).stream_url(None), None);
        assert_eq!(server("", &["a"]).stream_url(None), None);
    }

    #[test]
    fn save_load_roundtrip_and_missing_file() {
        let dir = test_dir("roundtrip");
        let path = dir.join("config.toml");
        assert_eq!(Config::load(&path).unwrap(), Config::default());

        let mut cfg = Config::default();
        cfg.servers
            .push(server("https://ntfy.example.com", &["home"]));
        cfg.notify.quiet_hours = Some((1320, 420));
        cfg.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), cfg);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn older_config_without_new_keys_still_loads() {
        let old = "language = \"de\"\n[[servers]]\nurl = \"https://ntfy.sh\"\ntopics = [\"a\"]\n";
        let cfg: Config = toml::from_str(old).unwrap();
        assert_eq!(cfg.servers[0].username, "");
        assert!(!cfg.popup);
        assert!(!cfg.autostart);
        assert_eq!(cfg.app_name, "ntfy Desktop Native");
    }

    #[test]
    fn config_without_pinned_loads_as_all_pinned() {
        let cfg: Config = toml::from_str("language = \"de\"\n").unwrap();
        assert_eq!(cfg.pinned, None);
        let topics = ["a", "b"];
        assert_eq!(
            split_pinned(&topics, cfg.pinned.as_deref()),
            (vec!["a".into(), "b".into()], vec![])
        );
    }

    #[test]
    fn pinned_roundtrips_through_toml() {
        let cfg = Config {
            pinned: Some(vec!["b".into(), "a".into()]),
            ..Config::default()
        };
        let back: Config = toml::from_str(&toml::to_string_pretty(&cfg).unwrap()).unwrap();
        assert_eq!(back.pinned, cfg.pinned);
    }

    #[test]
    fn split_keeps_order_drops_missing_and_lists_rest() {
        let topics = ["a", "b", "c", "d"];
        let pinned: Vec<String> = ["c", "gone", "a", "c"].map(String::from).into();
        let (shown, rest) = split_pinned(&topics, Some(&pinned));
        assert_eq!(shown, ["c", "a"]);
        assert_eq!(rest, ["b", "d"]);
        assert_eq!(split_pinned(&topics, Some(&[])).1, topics);
    }

    #[test]
    fn pin_ops() {
        let topics = ["a", "b", "c"];
        // First change turns None into an explicit list.
        assert_eq!(apply_pin_op(&topics, None, PinOp::Unpin("b")), ["a", "c"]);
        let p: Vec<String> = vec!["a".into(), "c".into()];
        assert_eq!(
            apply_pin_op(&topics, Some(&p), PinOp::Pin("b")),
            ["a", "c", "b"]
        );
        assert_eq!(apply_pin_op(&topics, Some(&p), PinOp::Pin("a")), ["a", "c"]);
        assert_eq!(
            apply_pin_op(&topics, Some(&p), PinOp::Pin("zz")),
            ["a", "c"]
        );
        assert_eq!(
            apply_pin_op(&topics, Some(&p), PinOp::MoveTo("a", 1)),
            ["c", "a"]
        );
        assert_eq!(
            apply_pin_op(&topics, Some(&p), PinOp::MoveTo("c", 0)),
            ["c", "a"]
        );
        assert_eq!(
            apply_pin_op(&topics, Some(&p), PinOp::MoveTo("a", 99)),
            ["c", "a"]
        );
    }

    #[test]
    fn broken_file_is_an_error() {
        let dir = test_dir("broken");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "servers = 5").unwrap();
        assert!(Config::load(&path).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn hex_colors_round_trip() {
        assert_eq!(parse_hex("#2f7d6d"), Some([0x2f, 0x7d, 0x6d]));
        assert_eq!(parse_hex(" D13B3B "), Some([0xd1, 0x3b, 0x3b]));
        assert_eq!(to_hex([0x2f, 0x7d, 0x6d]), "#2f7d6d");
        for bad in ["", "#12345", "#1234567", "#gggggg", "#ä1234"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
    }
}
