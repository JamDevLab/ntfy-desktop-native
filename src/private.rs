//! Files that only the owner should read (messages, settings): mode 0600 on Unix. Windows
//! profile folders are already private to the user.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

/// Options for creating a file readable by the owner only (the mode applies to new files).
pub fn options() -> OpenOptions {
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut o = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o
}

/// Tightens an existing file, e.g. one an older version created with the default mode.
pub fn restrict(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// `std::fs::write` for a private file.
pub fn write(path: &Path, data: impl AsRef<[u8]>) -> std::io::Result<()> {
    options()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)?
        .write_all(data.as_ref())?;
    restrict(path); // a leftover temp file may have the old mode
    Ok(())
}

/// Replaces `path` in one step, so a crash or power cut leaves either the old or the new file.
/// The data must be on disk before the rename: some file systems store the rename first.
pub fn replace(path: &Path, tmp: &Path, data: impl AsRef<[u8]>) -> std::io::Result<()> {
    write(tmp, data)?;
    OpenOptions::new().write(true).open(tmp)?.sync_all()?;
    std::fs::rename(tmp, path)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn written_files_are_owner_only() {
        let dir = std::env::temp_dir().join(format!("ntfy-private-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("f");
        std::fs::write(&p, "old").unwrap(); // default mode, as an old version left it
        write(&p, "new").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "new");
        assert_eq!(
            std::fs::metadata(&p).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let q = dir.join("g");
        options().create(true).append(true).open(&q).unwrap();
        assert_eq!(
            std::fs::metadata(&q).unwrap().permissions().mode() & 0o777,
            0o600
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
