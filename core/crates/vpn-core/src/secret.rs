// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Secrets kept on disk, protected with Windows DPAPI for the current user: only this Windows account on this PC can
//! read them back. Stored as `dpapi:` + base64. On Linux and macOS they are encrypted with a key kept beside the data,
//! readable only by this account, and stored as `local:` + base64.

use anyhow::{Result, bail};
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
use base64::Engine;

const PREFIX: &str = if cfg!(windows) { "dpapi:" } else { "local:" };

pub fn is_protected(s: &str) -> bool {
    s.starts_with(PREFIX)
}

#[cfg(windows)]
pub fn protect(plain: &str) -> Result<String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData};
    let input = CRYPT_INTEGER_BLOB { cbData: plain.len() as u32, pbData: plain.as_ptr() as *mut u8 };
    let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    // SAFETY: both blobs point to valid memory for their stated lengths, and the output buffer is freed with LocalFree.
    unsafe {
        if CryptProtectData(&input, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output) == 0 {
            bail!("Windows couldn't protect the secret: {}", std::io::Error::last_os_error());
        }
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Ok(format!("{PREFIX}{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
    }
}

#[cfg(windows)]
pub fn unprotect(stored: &str) -> Result<String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData};
    let Some(b64) = stored.strip_prefix(PREFIX) else { bail!("The secret isn't protected") };
    let data = base64::engine::general_purpose::STANDARD.decode(b64)?;
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    // SAFETY: as in protect().
    unsafe {
        if CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output) == 0 {
            bail!("The saved password can't be read on this Windows account. Please enter it again");
        }
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Ok(String::from_utf8(bytes)?)
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod local {
    use super::*;
    use aes::cipher::{KeyIvInit, StreamCipher};
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    use std::io::{Read, Write};
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::Path;

    type Cipher = ctr::Ctr128BE<aes::Aes256>;

    /// The key file: 32 bytes for the cipher and 32 for the check, made on first use.
    fn key(dir: &Path) -> Result<[u8; 64]> {
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let path = dir.join("secret.key");
        let mut key = [0u8; 64];
        match std::fs::read(&path) {
            Ok(bytes) if bytes.len() == key.len() => {
                key.copy_from_slice(&bytes);
                return Ok(key);
            }
            // Cut short by a power loss. Nothing can be read with it any more.
            Ok(_) => std::fs::remove_file(&path)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        std::fs::create_dir_all(dir)?;
        rand::fill(&mut key[..]);
        // Written whole beside its place first, so nobody ever reads half a key.
        let new = dir.join(format!("secret.{:016x}.new", rand::random::<u64>()));
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new)?;
        let placed = f.write_all(&key).and_then(|()| f.sync_all()).and_then(|()| std::fs::hard_link(&new, &path));
        let _ = std::fs::remove_file(&new);
        match placed {
            Ok(()) => Ok(key),
            // Another program made it first.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                std::fs::File::open(&path)?.read_exact(&mut key)?;
                Ok(key)
            }
            Err(e) => Err(e.into()),
        }
    }

    fn check(key: &[u8; 64], data: &[u8]) -> Hmac<Sha256> {
        let mut m = <Hmac<Sha256> as Mac>::new_from_slice(&key[32..]).expect("any key length works");
        m.update(data);
        m
    }

    pub fn protect(dir: &Path, plain: &str) -> Result<String> {
        let key = key(dir)?;
        let iv: [u8; 16] = rand::random();
        let mut data = plain.as_bytes().to_vec();
        Cipher::new_from_slices(&key[..32], &iv).expect("fixed sizes").apply_keystream(&mut data);
        let mut out = iv.to_vec();
        out.extend(data);
        let tag = check(&key, &out).finalize().into_bytes();
        out.extend(tag);
        Ok(format!("{PREFIX}{}", base64::engine::general_purpose::STANDARD.encode(out)))
    }

    pub fn unprotect(dir: &Path, stored: &str) -> Result<String> {
        let Some(b64) = stored.strip_prefix(PREFIX) else { bail!("The secret isn't protected") };
        let all = base64::engine::general_purpose::STANDARD.decode(b64)?;
        let unreadable = "The saved password can't be read on this account. Please enter it again";
        if all.len() < 48 {
            bail!(unreadable);
        }
        let key = key(dir)?;
        let (body, tag) = all.split_at(all.len() - 32);
        if check(&key, body).verify_slice(tag).is_err() {
            bail!(unreadable);
        }
        let mut data = body[16..].to_vec();
        Cipher::new_from_slices(&key[..32], &body[..16]).expect("fixed sizes").apply_keystream(&mut data);
        Ok(String::from_utf8(data)?)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn round_trips_and_refuses_another_key() {
            let d = std::env::temp_dir().join(format!("tunray-secret-{}", std::process::id()));
            let (a, b) = (d.join("a"), d.join("b"));
            let p = protect(&a, "hunter2 with spaces").unwrap();
            assert!(is_protected(&p) && !p.contains("hunter2"));
            assert_eq!(unprotect(&a, &p).unwrap(), "hunter2 with spaces");
            std::fs::create_dir_all(&b).unwrap();
            std::fs::write(b.join("secret.key"), "half").unwrap();
            assert!(unprotect(&b, &p).is_err() && unprotect(&a, "plain").is_err());
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(a.join("secret.key")).unwrap().permissions().mode() & 0o777, 0o600);
            let _ = std::fs::remove_dir_all(d);
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn protect(plain: &str) -> Result<String> {
    local::protect(&crate::paths::data_dir(), plain)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn unprotect(stored: &str) -> Result<String> {
    local::unprotect(&crate::paths::data_dir(), stored)
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn protect(_plain: &str) -> Result<String> {
    bail!("Protected secrets need Windows")
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn unprotect(_stored: &str) -> Result<String> {
    bail!("Protected secrets need Windows")
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_hides_the_text() {
        let p = protect("hunter2 with spaces").unwrap();
        assert!(is_protected(&p) && !p.contains("hunter2"));
        assert_eq!(unprotect(&p).unwrap(), "hunter2 with spaces");
        assert!(unprotect("plain").is_err());
    }
}
