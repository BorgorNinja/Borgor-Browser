use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use liblzma::read::XzDecoder;
use tar::Archive;

use crate::gecko_ipc::sync_autoconfig_to_app_dir;
use crate::settings::data_root_dir;

pub const BUNDLED_GECKO_TAG: &str = env!("BORGOR_GECKO_TAG");
pub const BUNDLED_GECKO_SHA256: &str = env!("BORGOR_GECKO_SHA256");

static BUNDLED_GECKO_ARCHIVE: &[u8] = include_bytes!(env!("BORGOR_GECKO_ARCHIVE_PATH"));
static EXTRACT_LOCK: Mutex<()> = Mutex::new(());

pub fn bundled_archive_len() -> usize {
    BUNDLED_GECKO_ARCHIVE.len()
}

pub fn runtime_root_dir() -> PathBuf {
    data_root_dir().join("runtime").join(BUNDLED_GECKO_TAG)
}

pub fn ensure_runtime() -> Result<PathBuf, String> {
    ensure_runtime_in(&runtime_root_dir())
}

pub fn ensure_runtime_in(runtime_dir: &Path) -> Result<PathBuf, String> {
    let app_dir = runtime_dir.join("firefox");
    let bin_path = app_dir.join("firefox");
    let marker = runtime_dir.join(".borgor-ready");

    if is_ready(&bin_path, &marker) {
        sync_autoconfig_to_app_dir(&app_dir)?;
        return Ok(bin_path);
    }

    let _guard = EXTRACT_LOCK
        .lock()
        .map_err(|_| "bundled Gecko extraction mutex poisoned".to_string())?;

    if is_ready(&bin_path, &marker) {
        sync_autoconfig_to_app_dir(&app_dir)?;
        return Ok(bin_path);
    }

    let parent = runtime_dir
        .parent()
        .ok_or_else(|| format!("invalid runtime directory: {}", runtime_dir.display()))?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("failed creating {}: {e}", parent.display()))?;

    let staging_dir = parent.join(format!(
        ".extract-{}-{}",
        BUNDLED_GECKO_TAG,
        std::process::id()
    ));
    if staging_dir.exists() {
        let _ = fs::remove_dir_all(&staging_dir);
    }
    fs::create_dir_all(&staging_dir)
        .map_err(|e| format!("failed creating {}: {e}", staging_dir.display()))?;

    let unpack_res = (|| -> Result<(), String> {
        let xz = XzDecoder::new(Cursor::new(BUNDLED_GECKO_ARCHIVE));
        let mut archive = Archive::new(xz);
        archive.set_preserve_permissions(true);
        archive.set_preserve_mtime(false);
        archive
            .unpack(&staging_dir)
            .map_err(|e| format!("failed unpacking bundled Gecko engine: {e}"))?;

        let staged_app = staging_dir.join("firefox");
        if !staged_app.join("firefox").is_file() {
            return Err("bundled Gecko archive missing firefox/firefox executable".to_string());
        }
        sync_autoconfig_to_app_dir(&staged_app)?;
        fs::write(staging_dir.join(".borgor-ready"), BUNDLED_GECKO_SHA256)
            .map_err(|e| format!("failed writing runtime ready marker: {e}"))?;
        Ok(())
    })();

    if let Err(err) = unpack_res {
        let _ = fs::remove_dir_all(&staging_dir);
        return Err(err);
    }

    if runtime_dir.exists() {
        let backup = parent.join(format!(".old-{}-{}", BUNDLED_GECKO_TAG, std::process::id()));
        if backup.exists() {
            let _ = fs::remove_dir_all(&backup);
        }
        if fs::rename(runtime_dir, &backup).is_ok() {
            let rename_res = fs::rename(&staging_dir, runtime_dir);
            let _ = fs::remove_dir_all(&backup);
            rename_res.map_err(|e| format!("failed activating bundled Gecko runtime: {e}"))?;
        } else {
            let _ = fs::remove_dir_all(&staging_dir);
            if !is_ready(&bin_path, &marker) {
                return Err(format!(
                    "failed replacing stale Gecko runtime at {}",
                    runtime_dir.display()
                ));
            }
        }
    } else if let Err(err) = fs::rename(&staging_dir, runtime_dir) {
        let _ = fs::remove_dir_all(&staging_dir);
        if !is_ready(&bin_path, &marker) {
            return Err(format!("failed installing bundled Gecko runtime: {err}"));
        }
    }

    sync_autoconfig_to_app_dir(&app_dir)?;
    Ok(bin_path)
}

fn is_ready(bin_path: &Path, marker: &Path) -> bool {
    if !bin_path.is_file() {
        return false;
    }
    match fs::read_to_string(marker) {
        Ok(contents) => contents.trim() == BUNDLED_GECKO_SHA256,
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn bundled_gecko_archive_is_embedded_and_extracts_cleanly() {
        assert!(
            bundled_archive_len() > 50 * 1024 * 1024,
            "expected full Firefox archive bundled inside binary"
        );
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("runtime");
        let bin = ensure_runtime_in(&target).unwrap();
        assert!(bin.is_file());
        assert!(target.join("firefox/defaults/pref/autoconfig.js").is_file());
        assert!(target.join("firefox/borgor.cfg").is_file());
        // Second call hits fast path without failing
        let bin2 = ensure_runtime_in(&target).unwrap();
        assert_eq!(bin, bin2);
    }
}
