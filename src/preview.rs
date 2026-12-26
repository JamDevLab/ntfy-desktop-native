//! Image attachment previews: when a fetched image may carry our login, and decoding it safely.

use crate::ntfy::Attachment;
use std::io::Cursor;

/// Larger attachments are not previewed (bandwidth and RAM); the link stays.
pub const MAX_BYTES: usize = 2 * 1024 * 1024;
/// Previews are shrunk to fit this many pixels per side, so the texture stays small.
const THUMB: u32 = 800;
/// A small file can still claim a huge canvas; refuse those instead of allocating it.
const MAX_SIDE: u32 = 4096;

impl Attachment {
    /// Whether to offer a preview button: a PNG or JPEG of known-small or unknown size.
    /// External attachments (`Attach:` header, e.g. from Seerr) carry no type; the file
    /// extension decides then. The worker's 2 MB read limit still applies.
    pub fn is_previewable(&self) -> bool {
        let image = match self.mime.as_deref() {
            Some(m) => matches!(m.trim(), "image/png" | "image/jpeg"), // all `decode` reads
            None => {
                let path = self.url.split(['?', '#']).next().unwrap_or("");
                let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
                matches!(ext.as_str(), "png" | "jpg" | "jpeg")
            }
        };
        image && self.size.is_none_or(|s| s <= MAX_BYTES as u64)
    }
}

/// Parsed URL, refusing strings that parsers disagree on (backslashes, whitespace, controls):
/// `https://evil\@ntfy.sh/` goes to evil for reqwest but looks like ntfy.sh to naive splitting.
fn parse(url: &str) -> Option<reqwest::Url> {
    if url
        .chars()
        .any(|c| c == '\\' || c.is_whitespace() || c.is_control())
    {
        return None;
    }
    reqwest::Url::parse(url).ok()
}

/// True if both URLs have the same scheme, host and port. The scheme counts, so a login for an
/// https server never goes out over plain http.
pub fn same_host(a: &str, b: &str) -> bool {
    match (parse(a.trim()), parse(b.trim())) {
        (Some(x), Some(y)) => {
            x.scheme() == y.scheme()
                && x.host_str().is_some()
                && x.host_str() == y.host_str()
                && x.port_or_known_default() == y.port_or_known_default()
        }
        _ => false,
    }
}

/// True if the server login may be sent with a request to `url`: same origin as the server and an
/// attachment path (`<server path>/file/...`), so a message cannot make the client call other
/// endpoints of the user's own server (e.g. publish via GET) as the user.
pub fn login_allowed(server: &str, url: &str) -> bool {
    let (Some(s), Some(u)) = (parse(server.trim()), parse(url.trim())) else {
        return false;
    };
    let prefix = format!("{}/file/", s.path().trim_end_matches('/'));
    same_host(server, url) && u.path().starts_with(&prefix)
}

/// True if an image may load without a click. Every loaded URL is a request a sender can trigger,
/// so addresses in the local network need the click, except attachments on the message's own server.
pub fn auto_allowed(server: &str, url: &str) -> bool {
    !crate::ntfy::is_local_target(url) || login_allowed(server, url)
}

/// RGBA pixels of a PNG or JPEG, shrunk to at most 800x800: (width, height, pixels).
pub fn decode(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    // A few KB of PNG can still need hundreds of MB once decoded.
    limits.max_alloc = Some(64 << 20);
    reader.limits(limits);
    let img = reader.decode().map_err(|e| e.to_string())?;
    // `thumbnail` would also enlarge small images.
    let img = if img.width() > THUMB || img.height() > THUMB {
        img.thumbnail(THUMB, THUMB)
    } else {
        img
    };
    let rgba = img.into_rgba8();
    Ok((
        rgba.width() as usize,
        rgba.height() as usize,
        rgba.into_raw(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded(format: image::ImageFormat, w: u32, h: u32) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(w, h)
            .write_to(&mut out, format)
            .unwrap();
        out.into_inner()
    }

    #[test]
    fn decodes_png_and_jpeg_and_shrinks_big_ones() {
        let (w, h, px) = decode(&encoded(image::ImageFormat::Png, 4, 2)).unwrap();
        assert_eq!((w, h, px.len()), (4, 2, 4 * 2 * 4));
        let (w, h, _) = decode(&encoded(image::ImageFormat::Jpeg, 1600, 400)).unwrap();
        assert_eq!((w, h), (800, 200));
        assert!(decode(b"not an image").is_err());
    }

    #[test]
    fn refuses_huge_canvas() {
        assert!(decode(&encoded(image::ImageFormat::Png, MAX_SIDE + 1, 1)).is_err());
    }

    #[test]
    fn login_goes_only_to_the_same_host() {
        assert!(same_host(
            "https://ntfy.example.com",
            "https://NTFY.example.com/file/x.png?a=b"
        ));
        assert!(!same_host(
            "https://ntfy.example.com",
            "https://ntfy.example.com:8443/x"
        ));
        assert!(!same_host(
            "https://ntfy.example.com",
            "https://cdn.example.com/x"
        ));
        assert!(!same_host(
            "https://ntfy.example.com",
            "https://ntfy.example.com@evil.test/x"
        ));
        assert!(!same_host(
            "https://ntfy.example.com",
            "https://ntfy.example.com.evil.test/x"
        ));
        assert!(!same_host("https://ntfy.example.com", "not a url"));
        // Backslash: reqwest connects to evil.test, so this must never count as the same host.
        assert!(!same_host(
            "https://ntfy.example.com",
            "https://evil.test\\@ntfy.example.com/x.png"
        ));
        assert!(same_host(
            "https://ntfy.example.com",
            "https://NTFY.example.com:443/f"
        ));
        assert!(!same_host(
            "https://ntfy.example.com",
            "http://ntfy.example.com/x.png"
        ));
    }

    #[test]
    fn previewable_needs_image_type_and_small_size() {
        let a = |mime: &str, size| Attachment {
            name: "x".into(),
            url: "https://h/x".into(),
            mime: Some(mime.into()),
            size,
        };
        assert!(a("image/png", Some(1000)).is_previewable());
        assert!(a("image/jpeg", None).is_previewable());
        assert!(!a("image/png", Some(MAX_BYTES as u64 + 1)).is_previewable());
        assert!(!a("text/plain", Some(10)).is_previewable());
        let ext = |url: &str| Attachment {
            name: "x".into(),
            url: url.into(),
            mime: None,
            size: None,
        };
        assert!(ext("https://image.tmdb.org/t/p/w600/poster.JPG?x=1").is_previewable());
        assert!(!ext("https://example.com/file.zip").is_previewable());
        assert!(!ext("https://example.com/").is_previewable());
    }

    #[test]
    fn local_images_need_a_click_unless_on_the_own_server() {
        let srv = "http://192.168.1.5:8080";
        assert!(auto_allowed(srv, "http://192.168.1.5:8080/file/a.png"));
        assert!(!auto_allowed(srv, "http://192.168.1.5:8080/topic/send?x"));
        assert!(!auto_allowed(srv, "http://192.168.1.1/reboot.png"));
        assert!(auto_allowed(srv, "https://image.example.com/a.png"));
    }

    #[test]
    fn login_only_for_attachment_paths() {
        let srv = "https://ntfy.example.com";
        assert!(login_allowed(srv, "https://ntfy.example.com/file/abc.png"));
        assert!(!login_allowed(
            srv,
            "https://ntfy.example.com/topic/send?message=x"
        ));
        assert!(!login_allowed(
            srv,
            "https://other.example.com/file/abc.png"
        ));
        let sub = "https://example.com/ntfy/";
        assert!(login_allowed(sub, "https://example.com/ntfy/file/a.jpg"));
        assert!(!login_allowed(sub, "https://example.com/file/a.jpg"));
    }

    #[test]
    fn only_formats_we_can_decode_are_offered() {
        let att = |mime: &str| Attachment {
            name: "a".into(),
            url: "https://x/a".into(),
            mime: Some(mime.into()),
            size: None,
        };
        assert!(att("image/png").is_previewable());
        assert!(att("image/jpeg").is_previewable());
        assert!(!att("image/svg+xml").is_previewable());
        assert!(!att("image/webp").is_previewable());
    }
}
