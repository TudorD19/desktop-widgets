//! Keeps secrets (Spotify sign-in, private calendar links) encrypted on disk.
//!
//! On Windows this uses DPAPI, Windows' own protection: only your Windows account on
//! this computer can decrypt the data. Other people (or a copy of the file on another
//! computer) just see scrambled bytes.

#[cfg(windows)]
use base64::engine::general_purpose::STANDARD as B64;
#[cfg(windows)]
use base64::Engine;
use serde::{de::DeserializeOwned, Serialize};

const DPAPI_PREFIX: &str = "dpapi:";
const RAW_PREFIX: &str = "raw:";

/// Encrypts any value (as JSON) into a string that is safe to put in settings.json.
///
/// On Windows this returns None if DPAPI fails: callers must then keep the secret out
/// of settings.json rather than store it in plain text.
pub fn encrypt<T: Serialize>(value: &T) -> Option<String> {
    let json = serde_json::to_vec(value).ok()?;
    #[cfg(windows)]
    {
        let bytes = dpapi::protect(&json)?;
        Some(format!("{DPAPI_PREFIX}{}", B64.encode(bytes)))
    }
    // Only used when running from source on Linux/macOS during development.
    #[cfg(not(windows))]
    {
        Some(format!("{RAW_PREFIX}{}", String::from_utf8_lossy(&json)))
    }
}

/// The opposite of `encrypt`. Returns None if the value is missing or can't be read.
pub fn decrypt<T: DeserializeOwned>(value: Option<&str>) -> Option<T> {
    let v = value?;
    if let Some(rest) = v.strip_prefix(DPAPI_PREFIX) {
        #[cfg(windows)]
        {
            let bytes = B64.decode(rest).ok()?;
            let plain = dpapi::unprotect(&bytes)?;
            return serde_json::from_slice(&plain).ok();
        }
        #[cfg(not(windows))]
        {
            let _ = rest;
            return None;
        }
    }
    if let Some(rest) = v.strip_prefix(RAW_PREFIX) {
        return serde_json::from_str(rest).ok();
    }
    None
}

#[cfg(windows)]
pub mod dpapi {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    fn run(input: &[u8], protect: bool) -> Option<Vec<u8>> {
        let len = u32::try_from(input.len()).ok()?;
        let in_blob = CRYPT_INTEGER_BLOB { cbData: len, pbData: input.as_ptr() as *mut u8 };
        let mut out_blob = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
        // SAFETY: the input blob points at a live slice for the whole call, and the
        // output buffer allocated by Windows is copied and then freed with LocalFree.
        unsafe {
            let ok = if protect {
                CryptProtectData(&in_blob, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out_blob)
            } else {
                CryptUnprotectData(&in_blob, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out_blob)
            };
            if ok == 0 || out_blob.pbData.is_null() {
                return None;
            }
            let out = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize).to_vec();
            LocalFree(out_blob.pbData as _);
            Some(out)
        }
    }

    pub fn protect(data: &[u8]) -> Option<Vec<u8>> {
        run(data, true)
    }

    pub fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
        run(data, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let v = vec!["https://example.com/a.ics".to_string()];
        let enc = encrypt(&v).unwrap();
        assert!(!enc.contains("example.com") || enc.starts_with(RAW_PREFIX));
        let back: Vec<String> = decrypt(Some(&enc)).unwrap();
        assert_eq!(back, v);
    }

    #[test]
    fn garbage_is_none() {
        assert!(decrypt::<Vec<String>>(Some("enc:zzz")).is_none());
        assert!(decrypt::<Vec<String>>(None).is_none());
    }
}
