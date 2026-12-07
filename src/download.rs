//! Saving an attachment to disk: a safe file name, a name that is not taken yet, and the size cap.
//! The worker does the I/O; the rules live here so they can be tested.

use std::path::{Path, PathBuf};

/// Larger attachments are refused (and a stream that exceeds it is cut off).
pub const MAX_BYTES: u64 = 100 * 1024 * 1024;
/// Longest file name we write, in characters; filesystems allow 255 bytes.
const MAX_NAME_CHARS: usize = 120;
const FALLBACK: &str = "attachment";

/// Device names Windows refuses as file names, with or without extension.
fn is_reserved(stem: &str) -> bool {
    let s = stem.to_ascii_uppercase();
    matches!(s.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (s.len() == 4
            && (s.starts_with("COM") || s.starts_with("LPT"))
            && s.as_bytes()[3].is_ascii_digit()
            && s.as_bytes()[3] != b'0')
}

/// A file name that is safe to create inside a directory we choose: the server controls the
/// input. Only the last path component stays; separators, `..`, control characters and the
/// characters Windows forbids are dropped; no leading dots, trailing dots or spaces, no
/// reserved device names. Never empty.
pub fn sanitize_file_name(raw: &str) -> String {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let mut name: String = last
        .chars()
        .filter(|c| !c.is_control() && !"<>:\"|?*".contains(*c))
        .collect();
    while name.contains("..") {
        name = name.replace("..", ".");
    }
    let name = name
        .trim_start_matches(['.', ' '])
        .chars()
        .take(MAX_NAME_CHARS)
        .collect::<String>();
    let name = name.trim_end_matches(['.', ' ']);
    if name.is_empty() {
        return FALLBACK.to_string();
    }
    let stem = name.split('.').next().unwrap_or(name);
    if is_reserved(stem) {
        format!("_{name}")
    } else {
        name.to_string()
    }
}

/// Extensions that run or install something when opened; the file gets ".download" appended so
/// a double click opens nothing by accident (rename to use it).
const RISKY: &[&str] = &[
    "exe", "msi", "bat", "cmd", "com", "scr", "ps1", "vbs", "js", "jse", "wsf", "lnk", "reg",
    "hta", "cpl", "jar", "desktop", "sh", "appimage",
];

/// `name`, or `name.download` if its extension is in `RISKY`.
pub fn defuse_risky(name: &str) -> String {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    if ext.is_some_and(|e| RISKY.contains(&e.as_str())) {
        format!("{name}.download")
    } else {
        name.to_string()
    }
}

/// Content of the `Zone.Identifier` stream Windows reads as "downloaded from the internet"
/// (Mark of the Web: SmartScreen and Office protected view then check the file).
pub fn zone_identifier(url: &str) -> String {
    let url: String = url.chars().filter(|c| !c.is_control()).collect();
    format!("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl={url}\r\n")
}

/// `dir/name`, or `dir/stem (1).ext`, `(2)`, ... for the first one `taken` does not report.
pub fn unique_path(dir: &Path, name: &str, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let first = dir.join(name);
    if !taken(&first) {
        return first;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    (1u32..)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|p| !taken(p))
        .expect("an unbounded counter always finds a free name")
}

/// The temporary name a download is written to before the final rename.
pub fn part_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_component_stays() {
        assert_eq!(sanitize_file_name("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_file_name("C:\\Windows\\evil.exe"), "evil.exe");
        assert_eq!(sanitize_file_name("a/b/report.pdf"), "report.pdf");
        assert_eq!(sanitize_file_name("..\\..\\x.txt"), "x.txt");
        assert_eq!(sanitize_file_name("dir/"), FALLBACK);
    }

    #[test]
    fn dots_controls_and_forbidden_characters_go() {
        assert_eq!(sanitize_file_name("..."), FALLBACK);
        assert_eq!(sanitize_file_name(".bashrc"), "bashrc");
        assert_eq!(sanitize_file_name("a..b.txt"), "a.b.txt");
        assert_eq!(sanitize_file_name("name.txt. . "), "name.txt");
        assert_eq!(sanitize_file_name("a\0b\nc\x1b.txt"), "abc.txt");
        assert_eq!(sanitize_file_name("a<b>:\"|?*.txt"), "ab.txt");
        assert_eq!(sanitize_file_name(""), FALLBACK);
        assert_eq!(sanitize_file_name("  "), FALLBACK);
    }

    #[test]
    fn reserved_windows_names_are_defused() {
        for n in ["CON", "nul.txt", "Com1.log", "LPT9", "aux.tar.gz", "PRN"] {
            let s = sanitize_file_name(n);
            assert!(s.starts_with('_'), "{n} -> {s}");
        }
        assert_eq!(sanitize_file_name("COM0.txt"), "COM0.txt");
        assert_eq!(sanitize_file_name("console.txt"), "console.txt");
        assert_eq!(sanitize_file_name("COM10"), "COM10");
    }

    #[test]
    fn long_names_are_cut_by_characters() {
        let s = sanitize_file_name(&"ä".repeat(500));
        assert_eq!(s.chars().count(), MAX_NAME_CHARS);
    }

    #[test]
    fn result_never_escapes_the_directory() {
        for n in [
            "../x",
            "..",
            "/abs",
            "a/../../b",
            "\\\\host\\share\\f",
            "~/x",
            "%2e%2e",
        ] {
            let s = sanitize_file_name(n);
            assert!(!s.contains(['/', '\\']) && !s.contains(".."), "{n} -> {s}");
            assert_eq!(Path::new(&s).components().count(), 1, "{n} -> {s}");
        }
    }

    #[test]
    fn existing_files_are_not_overwritten() {
        let dir = Path::new("/d");
        let taken = |taken: &'static [&'static str]| {
            move |p: &Path| taken.iter().any(|t| p == Path::new("/d").join(t))
        };
        assert_eq!(unique_path(dir, "a.txt", taken(&[])), dir.join("a.txt"));
        assert_eq!(
            unique_path(dir, "a.txt", taken(&["a.txt"])),
            dir.join("a (1).txt")
        );
        assert_eq!(
            unique_path(dir, "a.txt", taken(&["a.txt", "a (1).txt"])),
            dir.join("a (2).txt")
        );
        assert_eq!(
            unique_path(dir, "noext", taken(&["noext"])),
            dir.join("noext (1)")
        );
        assert_eq!(
            unique_path(dir, "x.tar.gz", taken(&["x.tar.gz"])),
            dir.join("x.tar (1).gz")
        );
    }

    #[test]
    fn risky_extensions_get_a_suffix() {
        assert_eq!(defuse_risky("setup.EXE"), "setup.EXE.download");
        assert_eq!(defuse_risky("run.sh"), "run.sh.download");
        assert_eq!(defuse_risky("app.AppImage"), "app.AppImage.download");
        assert_eq!(defuse_risky("a.tar.gz"), "a.tar.gz");
        assert_eq!(defuse_risky("report.pdf"), "report.pdf");
        assert_eq!(defuse_risky("exe"), "exe");
        assert_eq!(defuse_risky("noext"), "noext");
    }

    #[test]
    fn zone_identifier_marks_the_internet_zone() {
        assert_eq!(
            zone_identifier("https://x/f\r\nZoneId=0"),
            "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://x/fZoneId=0\r\n"
        );
    }

    #[test]
    fn part_file_sits_next_to_the_target() {
        assert_eq!(part_path(Path::new("/d/a.txt")), Path::new("/d/a.txt.part"));
    }
}
