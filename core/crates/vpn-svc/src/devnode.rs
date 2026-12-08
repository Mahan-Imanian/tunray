// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! TunRay's adapter devices as Windows' device manager keeps them, apart from the adapters Windows lists.

/// The device Xray's adapter always is. Xray gives its Wintun adapter the GUID made of the MD5 of its name ("TunRay"),
/// so every adapter it makes is this same device, and a new one can't be made while the last is still going away.
pub const XRAY_DEVICE: &str = r"SWD\WINTUN\{63961341-C4E6-DA28-DFCF-834403CDD1E4}";

/// Where a device stands with Windows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DevState {
    /// Windows has no such device.
    Absent,
    /// Kept but not present, as after its adapter was closed.
    Phantom,
    /// Present, with its problem code if it has one.
    Present(Option<u32>),
}

#[cfg(windows)]
pub fn state(instance: &str) -> DevState {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
    let id: Vec<u16> = instance.encode_utf16().chain([0]).collect();
    let mut inst = 0u32;
    // SAFETY: the ID is a NUL-terminated wide string that outlives both calls, and the out values are plain integers.
    unsafe {
        if CM_Locate_DevNodeW(&mut inst, id.as_ptr(), CM_LOCATE_DEVNODE_PHANTOM) != CR_SUCCESS {
            return DevState::Absent;
        }
        let (mut status, mut problem) = (0u32, 0u32);
        if CM_Get_DevNode_Status(&mut status, &mut problem, inst, 0) != CR_SUCCESS {
            return DevState::Phantom;
        }
        DevState::Present((status & DN_HAS_PROBLEM != 0).then_some(problem))
    }
}

#[cfg(not(windows))]
pub fn state(_instance: &str) -> DevState {
    DevState::Absent
}

/// What a pass over TunRay's adapter devices found.
#[derive(Debug, Default, PartialEq)]
pub struct Devices {
    /// Devices removed.
    pub removed: usize,
    /// The problem code of a device that is present but broken, such as 0x1F (CM_PROB_FAILED_ADD).
    pub broken: Option<u32>,
}

/// Looks at TunRay's adapter devices. One that isn't present any more, or is present with a problem code, is stale,
/// and with `remove` it's removed. A present device without a problem is left alone, so a live adapter is safe.
#[cfg(windows)]
pub fn sweep(remove: bool) -> Devices {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
    let mut found = Devices::default();
    // SAFETY: plain SetupAPI calls on a device list this function owns and destroys before returning. Buffers are sized
    // and passed with their lengths.
    unsafe {
        let devs = SetupDiGetClassDevsW(&GUID_DEVCLASS_NET, std::ptr::null(), std::ptr::null_mut(), 0);
        if devs == 0 || devs == -1 {
            return found;
        }
        let mut i = 0;
        loop {
            let mut info: SP_DEVINFO_DATA = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<SP_DEVINFO_DATA>() as u32;
            if SetupDiEnumDeviceInfo(devs, i, &mut info) == 0 {
                break;
            }
            i += 1;
            let mut buf = [0u16; 256];
            let ok = SetupDiGetDeviceRegistryPropertyW(devs, &info, SPDRP_FRIENDLYNAME, std::ptr::null_mut(), buf.as_mut_ptr().cast(), (buf.len() * 2) as u32, std::ptr::null_mut());
            if ok == 0 {
                continue;
            }
            let name = String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())]);
            if !name.starts_with(vpn_core::netenv::OWN_ADAPTER) {
                continue;
            }
            let (mut status, mut problem) = (0u32, 0u32);
            let present = CM_Get_DevNode_Status(&mut status, &mut problem, info.DevInst, 0) == CR_SUCCESS;
            let broken = present && status & DN_HAS_PROBLEM != 0;
            if broken {
                found.broken = Some(problem);
            }
            if (!present || broken) && remove && SetupDiRemoveDevice(devs, &mut info) != 0 {
                found.removed += 1;
            }
        }
        SetupDiDestroyDeviceInfoList(devs);
    }
    found
}

#[cfg(not(windows))]
pub fn sweep(_remove: bool) -> Devices {
    Devices::default()
}
