//! User settings, stored as TOML in the OS config dir.

use crate::filter::NotifySettings;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub servers: Vec<Server>,
    pub notify: NotifySettings,
    /// "auto", "en" or "de".
    pub language: String,
    /// Borderless window that opens next to the tray icon and hides when it loses focus.
    pub popup: bool,
    /// Start with the user session (hidden in the tray).
    pub autostart: bool,
    /// Shown in the window title, tray tooltip and toasts.
    pub app_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Server {
    /// Base URL, e.g. "https://ntfy.sh".
    pub url: String,
    pub topics: Vec<String>,
    /// Empty: the secret (if any) is an access token. Otherwise user + password login.
    /// The secret itself lives in the OS credential store, never in this file.
    pub username: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            servers: vec![Server::default()],
            notify: NotifySettings::default(),
            language: "auto".into(),
            popup: false,
            autostart: false,
            app_name: "ntfy Desktop Native".into(),
        }
    }
}

impl Default for Server {
    fn default() -> Self {
        Self {
            url: "https://ntfy.sh".into(),
            topics: Vec::new(),
            username: String::new(),
        }
    }
}

impl Server {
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

impl Config {
    /// Missing file means first start: defaults. A broken file is an error so it is not overwritten.
    pub fn load(path: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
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
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(url: &str, topics: &[&str]) -> Server {
        Server {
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
    fn broken_file_is_an_error() {
        let dir = test_dir("broken");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "servers = 5").unwrap();
        assert!(Config::load(&path).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
