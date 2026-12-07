//! Update check: compare our version with the latest GitHub release. Pure logic; the worker
//! does the request and the UI only shows a notice, nothing is ever downloaded or installed.

use serde::Deserialize;

/// Where the worker asks for the newest release.
pub const LATEST_URL: &str =
    "https://api.github.com/repos/JamDevLab/ntfy-desktop-native/releases/latest";
const RELEASE_PAGE: &str = "https://github.com/";

#[derive(Debug, PartialEq, Eq)]
pub struct Release {
    /// Version without the `v` prefix.
    pub version: String,
    /// Release page, always on github.com.
    pub url: String,
}

#[derive(Deserialize)]
struct Raw {
    tag_name: String,
    html_url: String,
}

/// `major.minor.patch` (missing parts are 0) and whether it is a pre-release; build metadata
/// (`+...`) is dropped. None if it is not a version at all.
fn parse(v: &str) -> Option<([u64; 3], bool)> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let v = v.split('+').next()?;
    let (core, pre) = match v.split_once('-') {
        Some((c, _)) => (c, true),
        None => (v, false),
    };
    let mut out = [0; 3];
    let mut parts = core.split('.');
    for slot in &mut out {
        match parts.next() {
            Some(p) => *slot = p.parse().ok()?,
            None => break,
        }
    }
    parts.next().is_none().then_some((out, pre))
}

/// True if `latest` is a newer stable release than `current`. A pre-release is never offered;
/// a pre-release build of the same number counts as older than the release.
pub fn is_newer(current: &str, latest: &str) -> bool {
    let (Some((cur, cur_pre)), Some((new, new_pre))) = (parse(current), parse(latest)) else {
        return false;
    };
    !new_pre && (new > cur || (new == cur && cur_pre))
}

/// Reads the GitHub "latest release" answer; None if it lacks the fields or the page is not on
/// github.com (the link is opened by the user, so it must not point elsewhere).
pub fn parse_release(json: &str) -> Option<Release> {
    let raw: Raw = serde_json::from_str(json).ok()?;
    raw.html_url
        .to_ascii_lowercase()
        .starts_with(RELEASE_PAGE)
        .then(|| Release {
            version: raw
                .tag_name
                .trim()
                .trim_start_matches(['v', 'V'])
                .to_string(),
            url: raw.html_url,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_numbers_not_text() {
        assert!(is_newer("1.0.0", "1.0.10"));
        assert!(is_newer("0.1.0", "v0.2.0"));
        assert!(is_newer("1.9.0", "1.10.0"));
        assert!(!is_newer("1.0.10", "1.0.9"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(is_newer("1.0", "1.0.1"));
    }

    #[test]
    fn prerelease_is_never_offered_and_older_than_its_release() {
        assert!(!is_newer("1.0.0", "1.1.0-rc1"));
        assert!(is_newer("1.1.0-rc1", "1.1.0"));
        assert!(!is_newer("1.1.0", "1.1.0-rc1"));
        assert!(is_newer("1.0.0", "1.0.1+build5"));
    }

    #[test]
    fn garbage_is_not_newer() {
        assert!(!is_newer("1.0.0", "nightly"));
        assert!(!is_newer("1.0.0", "1.2.3.4"));
        assert!(!is_newer("x", "2.0.0"));
        assert!(!is_newer("1.0.0", ""));
    }

    #[test]
    fn release_json_needs_a_github_link() {
        let ok = r#"{"tag_name":"v1.2.0","html_url":"https://github.com/JamDevLab/ntfy-desktop-native/releases/tag/v1.2.0","x":1}"#;
        let r = parse_release(ok).unwrap();
        assert_eq!(r.version, "1.2.0");
        assert!(r.url.ends_with("v1.2.0"));
        let evil = r#"{"tag_name":"v9.0.0","html_url":"https://evil.example/github.com/"}"#;
        assert_eq!(parse_release(evil), None);
        assert_eq!(parse_release(r#"{"message":"Not Found"}"#), None);
        assert_eq!(parse_release("nope"), None);
    }
}
