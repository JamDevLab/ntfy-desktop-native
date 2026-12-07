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
    /// Whether to offer a preview button: an image of known-small or unknown size.
    /// External attachments (`Attach:` header, e.g. from Seerr) carry no type; the file
    /// extension decides then. The worker's 2 MB read limit still applies.
    pub fn is_previewable(&self) -> bool {
        let image = match self.mime.as_deref() {
            Some(m) => m.starts_with("image/"),
            None => {
                let path = self.url.split(['?', '#']).next().unwrap_or("");
                let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
                matches!(ext.as_str(), "png" | "jpg" | "jpeg")
            }
        };
        image && self.size.is_none_or(|s| s <= MAX_BYTES as u64)
    }
}

/// `scheme://host:port` of a URL, without the user info, lowercase. The scheme counts, so a
/// login for an https server never goes out over plain http.
fn authority(url: &str) -> Option<String> {
    let (scheme, rest) = url.trim().split_once("://")?;
    let auth = rest.split(['/', '?', '#']).next()?;
    // `https://ntfy.sh@evil.example/` really goes to evil.example.
    let host = auth.rsplit('@').next()?;
    (!host.is_empty()).then(|| format!("{scheme}://{host}").to_ascii_lowercase())
}

/// True if both URLs point to the same host and port: only then the server login may be sent.
pub fn same_host(a: &str, b: &str) -> bool {
    matches!((authority(a), authority(b)), (Some(x), Some(y)) if x == y)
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
}
