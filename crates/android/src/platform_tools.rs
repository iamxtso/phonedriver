//! Google's Android SDK Platform-Tools, downloaded once into the phonedriver home when the person agrees to Google's
//! terms and no adb is installed (decision D146). Pinned to one release and checked against its SHA-256.

use std::path::PathBuf;

use phonedriver_core::error::Error;
use sha2::{Digest, Sha256};

pub const VERSION: &str = "37.0.3";
pub const TERMS: &str = "https://developer.android.com/studio/terms";
const BASE: &str = "https://dl.google.com/android/repository";

/// The archive for this machine, its size in bytes and its SHA-256, taken on 2026-11-28 (the SHA-1 of each matched
/// Google's `repository2-3.xml`). Google publishes Linux builds for x86-64 only.
pub fn archive() -> Option<(&'static str, u64, &'static str)> {
    if cfg!(target_os = "macos") {
        Some((
            "platform-tools_r37.0.3-darwin.zip",
            16_597_626,
            "df21339b9371fef9b19264404338dc686f59a88a1dce634b963da344909001d6",
        ))
    } else if cfg!(windows) {
        Some((
            "platform-tools_r37.0.3-win.zip",
            8_188_601,
            "89d108360a3bf2924d3bea837239edaccc22fd6ff5befd3787c4348a9fe4f09d",
        ))
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some((
            "platform-tools_r37.0.3-linux.zip",
            9_571_024,
            "214548146cadb2ca3508143d8a1d4be4c59de5bb837253e3ede89ed74cf450d1",
        ))
    } else {
        None
    }
}

pub fn url(file: &str) -> String {
    format!("{BASE}/{file}")
}

pub fn adb(home: &(impl phonedriver_core::home::Home + ?Sized)) -> PathBuf {
    phonedriver_core::home::platform_tools_dir(home).join(if cfg!(windows) {
        "adb.exe"
    } else {
        "adb"
    })
}

pub fn offer(home: &(impl phonedriver_core::home::Home + ?Sized)) -> Option<String> {
    let (file, size, _) = archive()?;
    Some(format!(
        "phonedriver can download Android SDK Platform-Tools {VERSION} from Google ({}, {:.1} MB) into {}. Installing it means you accept Google's Android SDK License Agreement: {TERMS}",
        url(file),
        size as f64 / 1_000_000.0,
        phonedriver_core::home::platform_tools_dir(home).display()
    ))
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Checks `bytes` against the pinned archive and unpacks its `platform-tools` folder into `home`, replacing one that
/// is there.
pub fn unpack(
    home: &(impl phonedriver_core::home::Home + ?Sized),
    bytes: &[u8],
    expected: &str,
) -> Result<PathBuf, Error> {
    let failed = |detail: String| Error::Transport { detail };
    let got = sha256_hex(bytes);
    if got != expected {
        return Err(failed(format!(
            "the download is not the pinned Platform-Tools {VERSION} (SHA-256 {got}, expected {expected}); nothing was installed"
        )));
    }
    let part = phonedriver_core::home::cache(home).join("platform-tools.part");
    let _ = std::fs::remove_dir_all(&part);
    phonedriver_core::home::create_dir_private(&part)
        .map_err(|e| failed(format!("cannot create {}: {e}", part.display())))?;
    zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .and_then(|mut z| z.extract(&part))
        .map_err(|e| failed(format!("cannot unpack Platform-Tools {VERSION}: {e}")))?;
    let unpacked = part.join("platform-tools");
    let dest = phonedriver_core::home::platform_tools_dir(home);
    let _ = std::fs::remove_dir_all(&dest);
    std::fs::rename(&unpacked, &dest)
        .map_err(|e| failed(format!("cannot write {}: {e}", dest.display())))?;
    let _ = std::fs::remove_dir_all(&part);
    let _ = phonedriver_core::home::own_tree(&dest);
    let adb = adb(home);
    if !adb.is_file() {
        return Err(failed(format!(
            "Platform-Tools {VERSION} holds no {}",
            adb.display()
        )));
    }
    Ok(adb)
}

/// Downloads the pinned archive with `curl` (Windows 10 and later, macOS and Linux all ship it) and unpacks it.
/// Only a person's yes in `doctor` or `init`, or `doctor --install-adb`, calls this.
pub async fn download(
    home: &(impl phonedriver_core::home::Home + ?Sized),
) -> Result<PathBuf, Error> {
    let failed = |detail: String| Error::Transport { detail };
    let Some((file, _, hash)) = archive() else {
        return Err(failed(
            "Google publishes Platform-Tools for macOS, Windows and Linux on x86-64 only; install your system's adb package"
                .into(),
        ));
    };
    let cache = phonedriver_core::home::cache(home);
    phonedriver_core::home::create_dir_private(&cache)
        .map_err(|e| failed(format!("cannot create {}: {e}", cache.display())))?;
    let zip = phonedriver_core::home::cache(home).join(format!("{file}.part"));
    let out = tokio::process::Command::new("curl")
        .args(["--fail", "--silent", "--show-error", "--location"])
        .args(["--proto", "=https", "--output"])
        .arg(&zip)
        .arg(url(file))
        .output()
        .await
        .map_err(|e| failed(format!("cannot run curl: {e}")))?;
    if !out.status.success() {
        let _ = std::fs::remove_file(&zip);
        return Err(failed(format!(
            "downloading {} failed: {}",
            url(file),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&zip, std::fs::Permissions::from_mode(0o600));
    }
    let bytes = std::fs::read(&zip);
    let _ = std::fs::remove_file(&zip);
    let bytes = bytes.map_err(|e| failed(format!("cannot read {}: {e}", zip.display())))?;
    unpack(home, &bytes, hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive_with(entries: &[(&str, &[u8], u32)]) -> Vec<u8> {
        use std::io::Write;
        let mut out = std::io::Cursor::new(Vec::new());
        let mut z = zip::ZipWriter::new(&mut out);
        for (name, body, mode) in entries {
            let options = zip::write::SimpleFileOptions::default().unix_permissions(*mode);
            z.start_file(*name, options).unwrap();
            z.write_all(body).unwrap();
        }
        z.finish().unwrap();
        out.into_inner()
    }

    #[test]
    fn an_archive_with_another_hash_installs_nothing() {
        let home = tempfile::tempdir().unwrap();
        let bytes = archive_with(&[("platform-tools/adb", b"x", 0o755)]);
        let err = unpack(home.path(), &bytes, &"0".repeat(64)).unwrap_err();
        assert!(err.to_string().contains("not the pinned"), "{err}");
        assert!(!phonedriver_core::home::platform_tools_dir(home.path()).exists());
    }
}
