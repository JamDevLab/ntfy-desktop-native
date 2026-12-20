//! Update check and install rules: compare our version with the latest GitHub release, build the
//! asset URLs and verify the installer's minisign signature. Pure logic; the worker does the
//! requests. Installed Windows copies download the signed setup and run it; everything else
//! only shows a notice with a link.

use serde::Deserialize;

/// Where the worker asks for the newest release.
pub const LATEST_URL: &str =
    "https://api.github.com/repos/JamDevLab/ntfy-desktop-native/releases/latest";
/// Minisign public key (the base64 line of the `.pub` file) that signs the release installers.
/// PLACEHOLDER until the maintainer generates the key pair; CI refuses to release with it.
/// Changing it breaks updating for every installed version.
pub const PUBLIC_KEY: &str = "RWSgyRWP3Nn40cbW4tFRJ1otPhxyMJRcEbg8kwr2BgbmBFAFbsJLGAso";
const DOWNLOAD_BASE: &str = "https://github.com/JamDevLab/ntfy-desktop-native/releases/download";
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

fn setup_name(version: &str) -> String {
    format!("ntfy-desktop-native-{version}-windows-x64-setup.exe")
}

/// Download URL of the Windows installer of a release.
pub fn setup_url(version: &str) -> String {
    format!("{DOWNLOAD_BASE}/v{version}/{}", setup_name(version))
}

/// Download URL of the minisign signature of that installer.
pub fn signature_url(version: &str) -> String {
    format!("{}.minisig", setup_url(version))
}

/// Checks the signature of the installer bytes against `pubkey` and that the signed trusted
/// comment names exactly this version's setup file, so an older signed installer cannot be
/// replayed as an update.
pub fn verify(installer: &[u8], sig: &str, pubkey: &str, version: &str) -> Result<(), String> {
    use minisign_verify::{PublicKey, Signature};
    let key = PublicKey::from_base64(pubkey.trim()).map_err(|e| format!("public key: {e}"))?;
    let sig = Signature::decode(sig).map_err(|e| format!("signature: {e}"))?;
    let want = format!("file:{}", setup_name(version));
    if !sig.trusted_comment().split_whitespace().any(|t| t == want) {
        return Err("signature is for a different file".into());
    }
    key.verify(installer, &sig, false)
        .map_err(|e| format!("signature check failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Throwaway test key pair (secret key not kept); signs `installer.bin` as version 1.2.3.
    const TEST_KEY: &str = "RWTASD7WP/MdNxKwM4CFW12ObIyue5UykB9vDlqjauGZFeHN4YOjbziq";
    const OTHER_KEY: &str = "RWQq4ewTojSkMmCfIIqYbBYLof8M9Ev04GdLal/j0nEwEGPfiDCgbexS";
    const DATA: &[u8] = include_bytes!("../tests/fixtures/installer.bin");
    const SIG: &str = include_str!("../tests/fixtures/installer.bin.minisig");

    #[test]
    fn good_signature_passes() {
        assert_eq!(verify(DATA, SIG, TEST_KEY, "1.2.3"), Ok(()));
    }

    #[test]
    fn tampered_data_fails() {
        let mut bad = DATA.to_vec();
        bad[0] ^= 1;
        assert!(verify(&bad, SIG, TEST_KEY, "1.2.3").is_err());
    }

    #[test]
    fn wrong_key_fails() {
        assert!(verify(DATA, SIG, OTHER_KEY, "1.2.3").is_err());
    }

    #[test]
    fn signature_for_another_version_is_a_replay() {
        assert!(verify(DATA, SIG, TEST_KEY, "1.2.4").is_err());
        assert!(verify(DATA, SIG, TEST_KEY, "1.2.30").is_err());
    }

    #[test]
    fn placeholder_key_and_garbage_fail() {
        assert!(verify(DATA, SIG, "PLACEHOLDER", "1.2.3").is_err());
        assert!(verify(DATA, "nope", TEST_KEY, "1.2.3").is_err());
    }

    #[test]
    fn asset_urls() {
        assert_eq!(
            setup_url("1.2.3"),
            "https://github.com/JamDevLab/ntfy-desktop-native/releases/download/v1.2.3/ntfy-desktop-native-1.2.3-windows-x64-setup.exe"
        );
        assert!(signature_url("1.2.3").ends_with("-setup.exe.minisig"));
    }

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
