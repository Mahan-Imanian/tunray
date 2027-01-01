// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Tells a crash apart from a sign-out or a restart of the computer.

/// The same for every program started in this sign-in, and another one after a restart. On Linux and macOS a sign-out
/// asks programs to end first, so only a restart changes it there. None when the system doesn't say.
#[cfg(windows)]
pub fn current() -> Option<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_STATISTICS, TokenStatistics};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: plain data that the call below fills.
    let mut stats: TOKEN_STATISTICS = unsafe { std::mem::zeroed() };
    let mut len = 0u32;
    // SAFETY: the buffer is as long as the size given, and the handle is closed before returning.
    let ok = unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let ok = GetTokenInformation(token, TokenStatistics, (&raw mut stats).cast(), size_of::<TOKEN_STATISTICS>() as u32, &mut len) != 0;
        CloseHandle(token);
        ok
    };
    // Sign-in numbers start over at a restart. With fast startup neither the boot count nor they do, and the next
    // sign-in gets a new number.
    let boot: u32 = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management\PrefetchParameters")
        .and_then(|k| k.get_value("BootId"))
        .unwrap_or(0);
    let id = stats.AuthenticationId;
    ok.then(|| format!("{boot}-{:x}-{:x}", id.HighPart, id.LowPart))
}

#[cfg(target_os = "linux")]
pub fn current() -> Option<String> {
    let id = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
    Some(id.trim().to_string())
}

#[cfg(target_os = "macos")]
pub fn current() -> Option<String> {
    let mut buf = [0u8; 64];
    let mut len = buf.len();
    // SAFETY: the buffer is as long as `len` says, and nothing is set.
    let r = unsafe { libc::sysctlbyname(c"kern.bootsessionuuid".as_ptr(), buf.as_mut_ptr().cast(), &mut len, std::ptr::null_mut(), 0) };
    let id = std::ffi::CStr::from_bytes_until_nul(&buf).ok()?.to_str().ok()?;
    (r == 0 && !id.is_empty()).then(|| id.to_string())
}

/// Android's app connects again by itself.
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn current() -> Option<String> {
    None
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    #[test]
    fn a_sign_in_has_one_id() {
        let id = super::current().expect("an id");
        assert!(id.len() > 3 && super::current() == Some(id));
    }
}
