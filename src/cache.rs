//! Message history on disk: JSON Lines, one `{"server": ..., "msg": ...}` per line, oldest first.

use crate::ntfy::Message;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::path::PathBuf;

/// Messages kept unless the setting says otherwise.
pub const DEFAULT_LIMIT: usize = 100;
/// Choices in the settings.
pub const LIMITS: [usize; 5] = [50, 100, 250, 500, 1000];

/// The setting made safe: a hand-edited 0 or huge value must not empty or bloat the history.
pub fn limit(setting: usize) -> usize {
    setting.clamp(10, 10_000)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Server base URL as in the config.
    pub server: String,
    pub msg: Message,
}

pub struct Cache {
    path: PathBuf,
    lines: usize,
    /// Messages kept; older ones drop out.
    limit: usize,
    /// Id of the last message received per server URL, or the Unix time of the first connection
    /// while there is none. Kept apart from the history: with deleted
    /// messages gone from it, resuming after its newest entry would fetch them again.
    seen: HashMap<String, String>,
    /// The file ends in the middle of a line (crash or full disk while appending).
    torn: bool,
}

impl Cache {
    /// Reads the file; returns up to `limit` entries, newest first.
    /// A missing file is empty and a broken line is skipped, so this never fails.
    pub fn open(path: PathBuf, limit: usize) -> (Self, VecDeque<Entry>) {
        // Lossy: one damaged byte must cost one line, not the whole history.
        let text = std::fs::read(&path).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        crate::private::restrict(&path); // files of older versions were created world-readable
        let lines = text.lines().count();
        let torn = !text.is_empty() && !text.ends_with('\n');
        let mut entries: VecDeque<Entry> = text
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect();
        entries.make_contiguous().reverse();
        let limit = self::limit(limit);
        entries.truncate(limit);
        let mut seen = newest_ids(&entries); // first start after an update: no file yet
        let stored = std::fs::read(seen_path(&path)).unwrap_or_default();
        seen.extend(serde_json::from_slice::<HashMap<_, _>>(&stored).unwrap_or_default());
        let cache = Self {
            path,
            lines,
            limit,
            seen,
            torn,
        };
        (cache, entries)
    }

    /// Where to resume per server URL: the last message received, even if deleted since.
    pub fn seen(&self) -> HashMap<String, String> {
        self.seen.clone()
    }

    fn save_seen(&self) -> std::io::Result<()> {
        let path = seen_path(&self.path);
        let tmp = path.with_extension("json.tmp");
        // Not synced to disk: runs for every message, and `open` copes with a damaged file.
        crate::private::write(&tmp, serde_json::to_string(&self.seen)?)?;
        std::fs::rename(tmp, path)
    }

    /// Remembers the first connection to a server as the point to resume from until a message
    /// arrives (ntfy takes a Unix time as well as an id). Without it, everything sent to a quiet
    /// topic while the app is closed would be skipped at the next start.
    pub fn connected(&mut self, server: &str, unix: i64) -> std::io::Result<()> {
        if self.seen.contains_key(server) {
            return Ok(());
        }
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        self.seen.insert(server.to_string(), unix.to_string());
        self.save_seen()
    }

    pub fn append(&mut self, entry: &Entry) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut line = serde_json::to_string(entry)?;
        line.push('\n');
        if self.torn {
            line.insert(0, '\n'); // or both messages would be one broken line
        }
        self.torn = true; // until the write went through
        crate::private::options()
            .create(true)
            .append(true)
            .open(&self.path)?
            .write_all(line.as_bytes())?;
        self.torn = false;
        self.lines += 1;
        self.seen.insert(entry.server.clone(), entry.msg.id.clone());
        self.save_seen()
    }

    /// The file is compacted once it holds twice the limit in lines.
    pub fn needs_compact(&self) -> bool {
        self.lines >= 2 * self.limit
    }

    /// Changes the limit; the caller trims its list to `limit()` and rewrites the file.
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = self::limit(limit);
    }

    pub fn limit(&self) -> usize {
        self.limit
    }

    /// Replaces the file with `entries` (newest first), via a temp file so a crash keeps the old one.
    pub fn rewrite(&mut self, entries: &VecDeque<Entry>) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut text = String::new();
        for e in entries.iter().rev() {
            text.push_str(&serde_json::to_string(e)?);
            text.push('\n');
        }
        let tmp = self.path.with_extension("jsonl.tmp");
        crate::private::replace(&self.path, &tmp, text)?;
        self.lines = entries.len();
        self.torn = false;
        Ok(())
    }
}

/// Removes the message with this id from `server`; true if it was there.
pub fn remove(entries: &mut VecDeque<Entry>, server: &str, id: &str) -> bool {
    let before = entries.len();
    entries.retain(|e| !(e.server == server && e.msg.id == id));
    entries.len() != before
}

fn seen_path(cache: &std::path::Path) -> PathBuf {
    cache.with_extension("seen.json")
}

/// Newest message id per server URL; entries are newest first.
fn newest_ids(entries: &VecDeque<Entry>) -> HashMap<String, String> {
    let mut ids = HashMap::new();
    for e in entries {
        ids.entry(e.server.clone())
            .or_insert_with(|| e.msg.id.clone());
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(server: &str, id: &str) -> Entry {
        let json = format!(r#"{{"id":"{id}","time":1,"event":"message","topic":"t"}}"#);
        Entry {
            server: server.into(),
            msg: serde_json::from_str(&json).unwrap(),
        }
    }

    fn path(name: &str) -> PathBuf {
        // Project rule: temp files live in .tools/ (gitignored), not the system temp dir.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".tools/test");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(format!("{name}.jsonl"));
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(seen_path(&p));
        p
    }

    #[test]
    fn append_then_open_returns_newest_first() {
        let p = path("cache_roundtrip");
        let (mut c, loaded) = Cache::open(p.clone(), 100);
        assert!(loaded.is_empty());
        c.append(&entry("a", "m1")).unwrap();
        c.append(&entry("a", "m2")).unwrap();
        let (_, loaded) = Cache::open(p.clone(), 100);
        assert_eq!(loaded[0].msg.id, "m2");
        assert_eq!(loaded[1].msg.id, "m1");
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn resumes_after_the_last_message_even_when_it_was_deleted() {
        let p = path("cache_seen");
        let (mut c, _) = Cache::open(p.clone(), 100);
        c.append(&entry("a", "m1")).unwrap();
        c.append(&entry("a", "m2")).unwrap();
        c.rewrite(&[entry("a", "m1")].into()).unwrap(); // m2 deleted
        assert_eq!(c.seen()["a"], "m2");
        assert_eq!(Cache::open(p.clone(), 100).0.seen()["a"], "m2");
        std::fs::remove_file(seen_path(&p)).unwrap(); // as left by an older version
        assert_eq!(Cache::open(p, 100).0.seen()["a"], "m1");
    }

    #[test]
    fn invalid_utf8_costs_one_line() {
        let p = path("cache_utf8");
        let good = serde_json::to_string(&entry("a", "m1")).unwrap();
        std::fs::write(&p, [b"\xff\xfe\n", good.as_bytes(), b"\n"].concat()).unwrap();
        assert_eq!(Cache::open(p, 100).1.len(), 1);
    }

    #[test]
    fn broken_lines_are_skipped() {
        let p = path("cache_broken");
        let good = serde_json::to_string(&entry("a", "m1")).unwrap();
        std::fs::write(&p, format!("garbage\n{good}\n{{\"server\":1}}\n")).unwrap();
        let (_, loaded) = Cache::open(p.clone(), 100);
        assert_eq!(loaded.len(), 1);
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn open_keeps_only_the_newest_limit() {
        let p = path("cache_limit");
        let (mut c, _) = Cache::open(p.clone(), 100);
        for i in 0..2 * 100 - 1 {
            c.append(&entry("a", &format!("m{i}"))).unwrap();
        }
        assert!(!c.needs_compact());
        c.append(&entry("a", "last")).unwrap();
        assert!(c.needs_compact());
        let (mut c, loaded) = Cache::open(p.clone(), 100);
        assert_eq!(loaded.len(), 100);
        assert_eq!(loaded[0].msg.id, "last");
        c.rewrite(&loaded).unwrap();
        assert!(!c.needs_compact());
        let (_, again) = Cache::open(p.clone(), 100);
        assert_eq!(again, loaded);
        c.rewrite(&VecDeque::new()).unwrap();
        assert!(Cache::open(p.clone(), 100).1.is_empty());
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn limit_is_clamped_and_changeable() {
        assert_eq!(limit(0), 10);
        assert_eq!(limit(500), 500);
        assert_eq!(limit(usize::MAX), 10_000);
        let p = path("cache_set_limit");
        let (mut c, _) = Cache::open(p, 50);
        assert!(!c.needs_compact());
        c.set_limit(10);
        assert_eq!(c.limit(), 10);
    }

    #[test]
    fn remove_drops_one_message_and_survives_a_rewrite() {
        let p = path("cache_remove");
        let (mut c, _) = Cache::open(p.clone(), 100);
        let mut entries: VecDeque<Entry> =
            [entry("a", "m2"), entry("b", "m2"), entry("a", "m1")].into();
        c.rewrite(&entries).unwrap();
        assert!(remove(&mut entries, "a", "m2")); // same id on another server stays
        assert!(!remove(&mut entries, "a", "m2"));
        c.rewrite(&entries).unwrap();
        let (_, loaded) = Cache::open(p.clone(), 100);
        assert_eq!(loaded, entries);
        assert_eq!(loaded.len(), 2);
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn newest_ids_per_server() {
        let entries: VecDeque<Entry> =
            [entry("a", "m3"), entry("b", "m2"), entry("a", "m1")].into();
        let ids = newest_ids(&entries);
        assert_eq!(ids["a"], "m3");
        assert_eq!(ids["b"], "m2");
    }

    #[test]
    fn a_line_cut_off_by_a_crash_does_not_swallow_the_next_message() {
        let p = path("cache_torn");
        let good = serde_json::to_string(&entry("a", "m1")).unwrap();
        std::fs::write(&p, format!("{good}\n{}", &good[..good.len() / 2])).unwrap();
        let (mut c, _) = Cache::open(p.clone(), 100);
        c.append(&entry("a", "m2")).unwrap();
        let ids: Vec<_> = Cache::open(p, 100)
            .1
            .into_iter()
            .map(|e| e.msg.id)
            .collect();
        assert_eq!(ids, ["m2", "m1"]);
    }

    #[test]
    fn a_server_without_messages_resumes_from_its_first_connection() {
        let p = path("cache_quiet");
        let (mut c, _) = Cache::open(p.clone(), 100);
        c.connected("a", 1_700_000_000).unwrap();
        c.connected("a", 1_700_009_999).unwrap(); // a later connect must not skip what is in between
        let (mut c, _) = Cache::open(p, 100);
        assert_eq!(c.seen()["a"], "1700000000");
        c.append(&entry("a", "m1")).unwrap();
        c.connected("a", 1_700_010_000).unwrap();
        assert_eq!(c.seen()["a"], "m1");
    }
}
