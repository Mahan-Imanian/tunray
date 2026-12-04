// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Who is on the other end of the engine pipe. The pipe name is per user but not secret, so another
//! account on the same PC could try to create it first. These checks keep each side to its own user.

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows_sys::Win32::Security::{EqualSid, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};

/// The token's user SID, kept in the buffer it lives in.
struct TokenSid(Vec<u8>);

impl TokenSid {
    fn of_process(process: HANDLE) -> Option<Self> {
        let mut token: HANDLE = std::ptr::null_mut();
        // SAFETY: plain Win32 calls, and every handle opened here is closed before returning.
        unsafe {
            if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
                return None;
            }
            let mut len = 0u32;
            GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut len);
            let mut buf = vec![0u8; len as usize];
            let ok = len > 0 && GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), len, &mut len) != 0;
            CloseHandle(token);
            ok.then_some(Self(buf))
        }
    }

    fn sid(&self) -> *mut core::ffi::c_void {
        // SAFETY: the buffer was filled by GetTokenInformation(TokenUser), so it starts with a TOKEN_USER.
        unsafe { (*(self.0.as_ptr() as *const TOKEN_USER)).User.Sid }
    }
}

/// The current user's SID as a string such as "S-1-5-21-…", for building pipe permissions.
pub fn current_user_sid() -> Option<String> {
    // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing.
    let me = TokenSid::of_process(unsafe { GetCurrentProcess() })?;
    let mut text: *mut u16 = std::ptr::null_mut();
    // SAFETY: on success the string is allocated by the system and freed with LocalFree below.
    unsafe {
        if ConvertSidToStringSidW(me.sid(), &mut text) == 0 {
            return None;
        }
        let len = (0..).take_while(|&i| *text.add(i) != 0).count();
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
        LocalFree(text.cast());
        Some(s)
    }
}

/// True when the process serving this pipe runs as the same user as this one.
pub fn pipe_server_is_same_user(pipe: &impl std::os::windows::io::AsRawHandle) -> bool {
    let mut pid = 0u32;
    // SAFETY: plain Win32 calls, and the process handle is closed before returning.
    unsafe {
        if GetNamedPipeServerProcessId(pipe.as_raw_handle() as HANDLE, &mut pid) == 0 {
            return false;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }
        let theirs = TokenSid::of_process(process);
        CloseHandle(process);
        let (Some(theirs), Some(mine)) = (theirs, TokenSid::of_process(GetCurrentProcess())) else { return false };
        EqualSid(theirs.sid(), mine.sid()) != 0
    }
}
