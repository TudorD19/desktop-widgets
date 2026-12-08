//! One-time import from the old Electron version (v1.x).
//!
//! The old app kept its settings in `%APPDATA%\Desktop Widgets\settings.json`. On the
//! first start of this version we copy over the city, units, widget positions, photos,
//! calendar links and Spotify sign-in, so nobody has to set things up again.
//! Anything that can't be read is simply skipped.

use crate::store::{Settings, Store};
use std::path::{Path, PathBuf};

pub fn old_app_dir(roaming_app_data: &Path) -> PathBuf {
    roaming_app_data.join("Desktop Widgets")
}

/// Imports the old app's settings into `store` if this is the first run.
pub fn run(store: &Store, old_dir: &Path, new_photos_dir: &Path) {
    if store.get().migrated {
        return;
    }
    let imported = import(store, old_dir, new_photos_dir);
    store.update(|s| s.migrated = true);
    if imported {
        remove_old_autostart_entries();
    }
}

fn import(store: &Store, old_dir: &Path, new_photos_dir: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(old_dir.join("settings.json")) else {
        return false;
    };
    let Ok(mut old) = serde_json::from_str::<Settings>(&text) else {
        return false;
    };
    old.normalize();

    #[cfg(windows)]
    let key = electron::master_key(old_dir);
    #[cfg(not(windows))]
    let key: Option<Vec<u8>> = None;
    let reencrypt = |v: &Option<String>| -> Option<String> {
        let v = v.as_deref()?;
        let json: serde_json::Value = if let Some(raw) = v.strip_prefix("raw:") {
            serde_json::from_str(raw).ok()?
        } else if let Some(enc) = v.strip_prefix("enc:") {
            let plain = electron::decrypt(key.as_deref()?, enc)?;
            serde_json::from_slice(&plain).ok()?
        } else {
            return None;
        };
        crate::secret::encrypt(&json)
    };
    let spotify_tokens = reencrypt(&old.spotify_tokens);
    let calendars = reencrypt(&old.calendars);

    // Copy photos into the new app's own folder.
    let mut photos = Vec::new();
    if std::fs::create_dir_all(new_photos_dir).is_ok() {
        for (i, p) in old.photos.iter().enumerate() {
            let src = Path::new(p);
            if !src.is_file() {
                continue;
            }
            let ext = src
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_else(|| "jpg".into());
            let dest = new_photos_dir.join(format!("imported-{i}.{ext}"));
            if std::fs::copy(src, &dest).is_ok() {
                photos.push(dest.to_string_lossy().into_owned());
            }
        }
    }

    store.update(|s| {
        s.units = old.units.clone();
        s.city = old.city.clone();
        s.spotify_client_id = old.spotify_client_id.clone();
        s.spotify_tokens = spotify_tokens;
        s.calendars = calendars;
        s.photos = photos;
        s.photo_interval = old.photo_interval;
        s.start_with_windows = old.start_with_windows;
        s.locked = old.locked;
        for (kind, w) in &old.widgets {
            // Only the six widgets the old app had; new widgets keep their defaults.
            if ["spotify", "weather", "battery", "photo", "claude", "calendar"].contains(&kind.as_str()) {
                *s.widget_mut(kind) = w.clone();
            }
        }
        s.normalize();
    });
    true
}

/// The old app registered itself to start with Windows under a different name.
/// Remove that entry so the old version doesn't start next to the new one.
fn remove_old_autostart_entries() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Registry::{RegDeleteKeyValueW, HKEY_CURRENT_USER};
        let key = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        for name in ["com.desktopwidgets.app", "electron.app.Desktop Widgets"] {
            let value = wide(name);
            // SAFETY: both strings are NUL-terminated UTF-16 buffers that outlive the call.
            unsafe {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr());
            }
        }
    }
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Reads values that Electron's `safeStorage` encrypted.
///
/// Electron (like Chrome) keeps a random AES-256 key in the "Local State" file, itself
/// protected with DPAPI. Each value is "v10" + 12-byte nonce + AES-GCM ciphertext.
mod electron {
    use aes_gcm::aead::Aead;
    use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
    use base64::engine::general_purpose::STANDARD as B64;
    use base64::Engine;

    #[cfg(windows)]
    pub fn master_key(old_dir: &std::path::Path) -> Option<Vec<u8>> {
        let text = std::fs::read_to_string(old_dir.join("Local State")).ok()?;
        let json: serde_json::Value = serde_json::from_str(&text).ok()?;
        let enc = B64.decode(json["os_crypt"]["encrypted_key"].as_str()?).ok()?;
        let blob = enc.strip_prefix(b"DPAPI")?;
        let key = crate::secret::dpapi::unprotect(blob)?;
        (key.len() == 32).then_some(key)
    }

    pub fn decrypt(key: &[u8], b64: &str) -> Option<Vec<u8>> {
        let data = B64.decode(b64).ok()?;
        let rest = data.strip_prefix(b"v10")?;
        if rest.len() < 12 + 16 {
            return None;
        }
        let (nonce, ct) = rest.split_at(12);
        let cipher = Aes256Gcm::new_from_slice(key).ok()?;
        cipher.decrypt(Nonce::from_slice(nonce), ct).ok()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn decrypts_electron_format() {
            let key = [7u8; 32];
            let cipher = Aes256Gcm::new_from_slice(&key).unwrap();
            let nonce = [1u8; 12];
            let ct = cipher.encrypt(Nonce::from_slice(&nonce), b"[\"x\"]".as_ref()).unwrap();
            let mut blob = b"v10".to_vec();
            blob.extend_from_slice(&nonce);
            blob.extend_from_slice(&ct);
            let out = decrypt(&key, &B64.encode(&blob)).unwrap();
            assert_eq!(out, b"[\"x\"]");
            assert!(decrypt(&[0u8; 32], &B64.encode(&blob)).is_none());
        }
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
/// Finds copies of the old version (1.x) that are still running. They have the same
/// program name as this version but live in a different folder.
pub fn old_version_running() -> Vec<sysinfo::Pid> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let me = std::process::id();
    let my_exe = std::env::current_exe().ok().and_then(|p| p.canonicalize().ok());
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    sys.processes()
        .iter()
        .filter(|(pid, p)| {
            pid.as_u32() != me
                && p.name().to_string_lossy().eq_ignore_ascii_case("Desktop Widgets.exe")
                && match (p.exe().and_then(|e| e.canonicalize().ok()), &my_exe) {
                    (Some(theirs), Some(mine)) => theirs != *mine,
                    // Can't tell where it lives: leave it alone.
                    _ => false,
                }
        })
        .map(|(pid, _)| *pid)
        .collect()
}

#[cfg_attr(not(windows), allow(dead_code))]
/// Closes the old version's processes.
pub fn close_old_version(pids: &[sysinfo::Pid]) {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(pids), true, ProcessRefreshKind::nothing());
    for pid in pids {
        if let Some(p) = sys.process(*pid) {
            p.kill();
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn does_not_find_itself() {
        assert!(super::old_version_running().is_empty());
    }
}
