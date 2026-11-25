//! Security descriptors, the service's own data folder, and owner checks.

use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetNamedSecurityInfoW, GetSecurityInfo, SDDL_REVISION_1, SE_FILE_OBJECT, SE_KERNEL_OBJECT, SetNamedSecurityInfoW,
};
use windows_sys::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, GetSecurityDescriptorDacl, GetSecurityDescriptorOwner, IsWellKnownSid, OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SECURITY_ATTRIBUTES, WinBuiltinAdministratorsSid, WinLocalSystemSid,
};
use windows_sys::Win32::Storage::FileSystem::CreateDirectoryW;

/// SYSTEM and Administrators get full control. Interactive users may connect, read and write,
/// but not create pipe instances (FILE_CREATE_PIPE_INSTANCE, 0x4, is left out of 0x12018B), so
/// no other user can stand up a fake server beside ours. The owner (OW) needs that right to open
/// further instances; when run as a service the owner is SYSTEM or Administrators anyway.
pub const PIPE_SDDL: &str = "D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;OW)(A;;0x12018b;;;IU)";

/// The data folder: SYSTEM and Administrators only, not even readable by users, because the
/// generated config holds server credentials.
pub const DIR_SDDL: &str = "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)";

pub fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

pub struct SecurityAttributes {
    sd: PSECURITY_DESCRIPTOR,
    sa: SECURITY_ATTRIBUTES,
}

// The descriptor is owned and only read after creation.
unsafe impl Send for SecurityAttributes {}
unsafe impl Sync for SecurityAttributes {}

impl SecurityAttributes {
    pub fn from_sddl(sddl: &str) -> Result<Self> {
        let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        let w = wide(sddl);
        if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(w.as_ptr(), SDDL_REVISION_1, &mut sd, std::ptr::null_mut()) } == 0 {
            bail!("bad security descriptor: {}", std::io::Error::last_os_error());
        }
        let sa = SECURITY_ATTRIBUTES { nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 };
        Ok(Self { sd, sa })
    }

    pub fn as_ptr(&self) -> *const SECURITY_ATTRIBUTES {
        &self.sa
    }

    fn owner_and_dacl(&self) -> (PSID, *mut ACL) {
        let (mut owner, mut dacl, mut present, mut defaulted) = (std::ptr::null_mut(), std::ptr::null_mut(), 0, 0);
        unsafe {
            GetSecurityDescriptorOwner(self.sd, &mut owner, &mut defaulted);
            GetSecurityDescriptorDacl(self.sd, &mut present, &mut dacl, &mut defaulted);
        }
        (owner, dacl)
    }
}

impl Drop for SecurityAttributes {
    fn drop(&mut self) {
        unsafe { LocalFree(self.sd as _) };
    }
}

fn is_trusted_sid(sid: PSID) -> bool {
    !sid.is_null() && unsafe { IsWellKnownSid(sid, WinLocalSystemSid) != 0 || IsWellKnownSid(sid, WinBuiltinAdministratorsSid) != 0 }
}

fn owner_result(rc: u32, owner: PSID, sd: PSECURITY_DESCRIPTOR) -> Result<bool> {
    let ok = rc == 0 && is_trusted_sid(owner);
    if !sd.is_null() {
        unsafe { LocalFree(sd as _) };
    }
    if rc != 0 {
        bail!("reading the owner failed with {rc}");
    }
    Ok(ok)
}

/// True when SYSTEM or Administrators own the object behind this handle (a pipe, for clients).
pub(crate) fn handle_owned_by_admin(h: HANDLE) -> Result<bool> {
    let (mut owner, mut sd): (PSID, PSECURITY_DESCRIPTOR) = (std::ptr::null_mut(), std::ptr::null_mut());
    let rc = unsafe { GetSecurityInfo(h, SE_KERNEL_OBJECT, OWNER_SECURITY_INFORMATION, &mut owner, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut sd) };
    owner_result(rc, owner, sd)
}

fn path_owned_by_admin(p: &Path) -> Result<bool> {
    let (mut owner, mut sd): (PSID, PSECURITY_DESCRIPTOR) = (std::ptr::null_mut(), std::ptr::null_mut());
    let w = wide(p);
    let rc = unsafe { GetNamedSecurityInfoW(w.as_ptr(), SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION, &mut owner, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut sd) };
    owner_result(rc, owner, sd)
}

/// `%ProgramData%\TunRay`.
pub fn data_dir() -> PathBuf {
    std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\ProgramData")).join("TunRay")
}

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// The data folder, only when it is a real folder owned by SYSTEM or Administrators.
pub fn trusted_data_dir() -> Option<PathBuf> {
    use std::os::windows::fs::MetadataExt;
    let dir = data_dir();
    let meta = std::fs::symlink_metadata(&dir).ok()?;
    (meta.is_dir() && meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 && path_owned_by_admin(&dir).unwrap_or(false)).then_some(dir)
}

/// Makes sure the data folder exists, is a real folder, is owned by SYSTEM or Administrators and
/// carries our protected ACL. Any users can create folders in ProgramData, so a folder someone
/// planted there (or a junction) is moved aside and a fresh one is created with the ACL already set.
pub fn prepare_data_dir() -> Result<PathBuf> {
    use std::os::windows::fs::MetadataExt;
    let dir = data_dir();
    let attrs = SecurityAttributes::from_sddl(DIR_SDDL)?;
    if let Ok(meta) = std::fs::symlink_metadata(&dir) {
        let planted = !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 || !path_owned_by_admin(&dir).unwrap_or(false);
        if planted {
            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            let aside = dir.with_file_name(format!("TunRay.untrusted-{stamp}"));
            std::fs::rename(&dir, &aside).context("moving aside a TunRay data folder this service did not create")?;
            tracing::warn!("moved aside a data folder not owned by SYSTEM or Administrators");
        } else {
            let (owner, dacl) = attrs.owner_and_dacl();
            let w = wide(&dir);
            let rc = unsafe {
                SetNamedSecurityInfoW(
                    w.as_ptr(),
                    SE_FILE_OBJECT,
                    OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                    owner,
                    std::ptr::null_mut(),
                    dacl,
                    std::ptr::null(),
                )
            };
            if rc != 0 {
                bail!("securing {} failed with {rc}", dir.display());
            }
            return Ok(dir);
        }
    }
    let w = wide(&dir);
    if unsafe { CreateDirectoryW(w.as_ptr(), attrs.as_ptr()) } == 0 {
        let e = unsafe { GetLastError() };
        if e == ERROR_ALREADY_EXISTS {
            bail!("{} reappeared while it was being created", dir.display());
        }
        bail!("creating {} failed with {e}", dir.display());
    }
    Ok(dir)
}

/// The installer must put the service under Program Files, where only administrators can write;
/// a SYSTEM service started from a user-writable folder could be swapped out.
pub fn in_program_files(exe: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().trim_start_matches(r"\\?\").to_lowercase().trim_end_matches('\\').to_string();
    let exe = norm(exe);
    ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os).any(|pf| {
        let pf = norm(Path::new(&pf));
        !pf.is_empty() && exe.starts_with(&format!("{pf}\\"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptors_parse() {
        assert!(SecurityAttributes::from_sddl(PIPE_SDDL).is_ok());
        assert!(SecurityAttributes::from_sddl(DIR_SDDL).is_ok());
    }

    #[test]
    fn program_files_check() {
        let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
        assert!(in_program_files(&Path::new(&pf).join(r"TunRay\tunray-svc.exe")));
        assert!(in_program_files(Path::new(&format!(r"\\?\{pf}\TunRay\tunray-svc.exe"))));
        assert!(!in_program_files(Path::new(r"C:\Users\x\AppData\Local\TunRay\tunray-svc.exe")));
        assert!(!in_program_files(Path::new(&format!("{pf} Evil\\tunray-svc.exe"))));
    }
}
