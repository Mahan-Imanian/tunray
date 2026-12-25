// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! TunRay's adapter devices as Windows' device manager keeps them, apart from the adapters Windows lists.

/// The device Xray's adapter always is. Xray gives its Wintun adapter the GUID made of the MD5 of its name ("TunRay"),
/// so every adapter it makes is this same device, and a new one can't be made while the last is still going away.
pub const XRAY_DEVICE: &str = r"SWD\WINTUN\{63961341-C4E6-DA28-DFCF-834403CDD1E4}";

/// Where a device stands with Windows.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(not(windows), allow(dead_code))]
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

/// Whether a device is present and waits for Windows to restart.
#[cfg(windows)]
pub fn waits_for_restart(instance: &str) -> bool {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
    let id: Vec<u16> = instance.encode_utf16().chain([0]).collect();
    let mut inst = 0u32;
    // SAFETY: as in `state`.
    unsafe {
        if CM_Locate_DevNodeW(&mut inst, id.as_ptr(), CM_LOCATE_DEVNODE_PHANTOM) != CR_SUCCESS {
            return false;
        }
        let (mut status, mut problem) = (0u32, 0u32);
        CM_Get_DevNode_Status(&mut status, &mut problem, inst, 0) == CR_SUCCESS && restart_status(status, (status & DN_HAS_PROBLEM != 0).then_some(problem))
    }
}

#[cfg(not(windows))]
pub fn waits_for_restart(_instance: &str) -> bool {
    false
}

/// Windows' problem code for a device that waits for a restart (CM_PROB_NEED_RESTART).
pub const NEEDS_RESTART: u32 = 0x0E;
/// Windows' problem code for a device its driver failed to add (CM_PROB_FAILED_ADD).
#[cfg(any(windows, test))]
pub const FAILED_ADD: u32 = 0x1F;
/// The status bit of a device that needs a restart (DN_NEED_RESTART).
#[cfg(any(windows, test))]
const RESTART_BIT: u32 = 0x100;

/// Whether a present device's status and problem code mean it waits for a restart. A 0x1F device is a failed add even
/// with the restart bit, and a later start can get past it.
#[cfg(any(windows, test))]
fn restart_status(status: u32, problem: Option<u32>) -> bool {
    match problem {
        Some(NEEDS_RESTART) => true,
        Some(FAILED_ADD) => false,
        _ => status & RESTART_BIT != 0,
    }
}

/// A TunRay device a sweep couldn't get rid of.
#[derive(Debug, Clone, PartialEq)]
pub struct Stuck {
    /// Its device instance ID.
    pub id: String,
    pub problem: Option<u32>,
    /// Windows holds it until it restarts.
    pub needs_restart: bool,
}

/// What a pass over TunRay's adapter devices found.
#[derive(Debug, Default, PartialEq)]
pub struct Devices {
    /// Devices removed.
    pub removed: usize,
    /// The problem code of a device that is present but broken, such as 0x1F (CM_PROB_FAILED_ADD).
    pub broken: Option<u32>,
    /// Stale devices a removal left, or that only go once Windows restarts.
    pub stuck: Vec<Stuck>,
}

impl Devices {
    /// Whether Xray's own device can't be made again before Windows restarts.
    pub fn xray_needs_restart(&self) -> bool {
        self.stuck.iter().any(|s| s.needs_restart && s.id.eq_ignore_ascii_case(XRAY_DEVICE))
    }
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
        let text = |buf: &[u16]| String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())]);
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
            if !text(&buf).starts_with(vpn_core::netenv::OWN_ADAPTER) {
                continue;
            }
            let (mut status, mut problem) = (0u32, 0u32);
            let present = CM_Get_DevNode_Status(&mut status, &mut problem, info.DevInst, 0) == CR_SUCCESS;
            let broken = present && status & DN_HAS_PROBLEM != 0;
            if broken {
                found.broken = Some(problem);
            }
            if !remove || (present && !broken) {
                continue;
            }
            let mut id = [0u16; 256];
            let id = if SetupDiGetDeviceInstanceIdW(devs, &info, id.as_mut_ptr(), id.len() as u32, std::ptr::null_mut()) != 0 { text(&id) } else { String::new() };
            let needs_restart = present && restart_status(status, broken.then_some(problem));
            if SetupDiRemoveDevice(devs, &mut info) != 0 && !needs_restart {
                found.removed += 1;
            } else {
                found.stuck.push(Stuck { id, problem: broken.then_some(problem), needs_restart });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_xray_s_own_device_waiting_for_a_restart_counts() {
        let stuck = |id: &str, needs_restart| Devices { stuck: vec![Stuck { id: id.into(), problem: Some(NEEDS_RESTART), needs_restart }], ..Default::default() };
        assert!(stuck(&XRAY_DEVICE.to_ascii_lowercase(), true).xray_needs_restart());
        assert!(!stuck(XRAY_DEVICE, false).xray_needs_restart());
        assert!(!stuck(r"SWD\WINTUN\{00000000-0000-0000-0000-000000000001}", true).xray_needs_restart());
        assert!(!Devices::default().xray_needs_restart());
    }

    #[test]
    fn a_failed_add_with_the_restart_bit_does_not_need_a_restart() {
        assert!(!restart_status(RESTART_BIT, Some(FAILED_ADD)));
        assert!(!restart_status(0, Some(FAILED_ADD)));
        assert!(!restart_status(0, None));
        assert!(restart_status(0, Some(NEEDS_RESTART)));
        assert!(restart_status(RESTART_BIT, None));
        assert!(restart_status(RESTART_BIT, Some(0x0A)));
    }
}
