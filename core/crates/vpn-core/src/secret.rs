// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Secrets kept on disk, protected with Windows DPAPI for the current user: only this Windows account on this PC can
//! read them back. Stored as `dpapi:` + base64.

use anyhow::{Result, bail};
#[cfg(windows)]
use base64::Engine;

const PREFIX: &str = "dpapi:";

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

#[cfg(not(windows))]
pub fn protect(_plain: &str) -> Result<String> {
    bail!("Protected secrets need Windows")
}

#[cfg(not(windows))]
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
