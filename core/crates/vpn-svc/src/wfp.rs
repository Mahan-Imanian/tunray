// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Writes the kill switch's filters with the Windows Filtering Platform. The session is dynamic: Windows deletes every
//! filter it added when the handle closes or this process ends, however it ends, so the block can't outlive the
//! service. Test builds don't compile this file.

use std::ffi::c_void;
use std::path::Path;

use anyhow::{Result, bail};
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform::*;
use windows_sys::Win32::System::Rpc::RPC_C_AUTHN_WINNT;
use windows_sys::core::GUID;

use crate::killswitch::{Cond, Family, FilterSpec, Firewall, Layer};

/// TunRay's own sublayer, so its block and permits are judged together.
const SUBLAYER: GUID = GUID::from_u128(0x5f0c_3b8e_6a41_4d2b_9e7c_2a1d_8b4f_6c13);
const FWP_E_ALREADY_EXISTS: u32 = 0x8032_0009;
const FWP_E_FILTER_NOT_FOUND: u32 = 0x8032_0003;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn check(code: u32, what: &str) -> Result<()> {
    if code != 0 {
        bail!("{what} failed (0x{code:08X})");
    }
    Ok(())
}

/// An app id from FwpmGetAppIdFromFileName0, freed with the WFP allocator.
struct AppId(*mut FWP_BYTE_BLOB);

impl AppId {
    fn of(path: &Path) -> Option<Self> {
        let w = wide(&path.to_string_lossy());
        let mut blob: *mut FWP_BYTE_BLOB = std::ptr::null_mut();
        // SAFETY: `w` is a NUL-terminated string that outlives the call, and `blob` receives memory WFP allocated.
        let r = unsafe { FwpmGetAppIdFromFileName0(w.as_ptr(), &mut blob) };
        (r == 0 && !blob.is_null()).then_some(Self(blob))
    }
}

impl Drop for AppId {
    fn drop(&mut self) {
        // SAFETY: the pointer came from FwpmGetAppIdFromFileName0 and is freed once.
        unsafe { FwpmFreeMemory0(&mut self.0 as *mut *mut FWP_BYTE_BLOB as *mut *mut c_void) };
    }
}

#[derive(Default)]
pub struct Wfp {
    engine: Option<HANDLE>,
    ids: Vec<u64>,
}

// SAFETY: the engine handle is only used behind the controller's mutex, one call at a time, and WFP handles aren't
// tied to the thread that opened them.
unsafe impl Send for Wfp {}

impl Wfp {
    fn open(&mut self) -> Result<HANDLE> {
        if let Some(h) = self.engine {
            return Ok(h);
        }
        let name = wide("TunRay kill switch");
        let display = FWPM_DISPLAY_DATA0 { name: name.as_ptr() as *mut u16, description: std::ptr::null_mut() };
        let session = FWPM_SESSION0 { flags: FWPM_SESSION_FLAG_DYNAMIC, displayData: display, ..Default::default() };
        let mut h: HANDLE = std::ptr::null_mut();
        // SAFETY: every pointer passed lives until the call returns. The session struct is copied by WFP.
        check(unsafe { FwpmEngineOpen0(std::ptr::null(), RPC_C_AUTHN_WINNT, std::ptr::null(), &session, &mut h) }, "Opening the Windows Filtering Platform")?;
        let sub = FWPM_SUBLAYER0 { subLayerKey: SUBLAYER, displayData: display, weight: u16::MAX, ..Default::default() };
        // SAFETY: `h` is the open engine, `sub` and `name` outlive the call.
        let r = unsafe { FwpmSubLayerAdd0(h, &sub, std::ptr::null_mut()) };
        if r != 0 && r != FWP_E_ALREADY_EXISTS {
            // SAFETY: closing the handle opened above, once.
            unsafe { FwpmEngineClose0(h) };
            check(r, "Adding TunRay's filter sublayer")?;
        }
        self.engine = Some(h);
        Ok(h)
    }
}

fn layer_key(layer: Layer, family: Family) -> GUID {
    match (layer, family) {
        (Layer::Connect, Family::V4) => FWPM_LAYER_ALE_AUTH_CONNECT_V4,
        (Layer::Connect, Family::V6) => FWPM_LAYER_ALE_AUTH_CONNECT_V6,
        (Layer::Accept, Family::V4) => FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4,
        (Layer::Accept, Family::V6) => FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6,
    }
}

/// The data conditions point to. Boxes keep each value at one address while the filter is added, even when a Vec
/// grows and moves its items.
#[allow(clippy::vec_box)]
#[derive(Default)]
struct Held {
    u64s: Vec<Box<u64>>,
    v4: Vec<Box<FWP_V4_ADDR_AND_MASK>>,
    v6: Vec<Box<FWP_V6_ADDR_AND_MASK>>,
    apps: Vec<AppId>,
}

fn condition(c: &Cond, held: &mut Held) -> Option<FWPM_FILTER_CONDITION0> {
    let mut out = FWPM_FILTER_CONDITION0 { matchType: FWP_MATCH_EQUAL, ..Default::default() };
    let v = &mut out.conditionValue;
    match c {
        Cond::Loopback => {
            out.fieldKey = FWPM_CONDITION_FLAGS;
            out.matchType = FWP_MATCH_FLAGS_ALL_SET;
            v.r#type = FWP_UINT32;
            v.Anonymous.uint32 = FWP_CONDITION_FLAG_IS_LOOPBACK;
        }
        Cond::LocalInterface(luid) => {
            out.fieldKey = FWPM_CONDITION_IP_LOCAL_INTERFACE;
            let mut b = Box::new(*luid);
            v.r#type = FWP_UINT64;
            v.Anonymous.uint64 = &mut *b;
            held.u64s.push(b);
        }
        Cond::App(path) => {
            let id = AppId::of(path)?;
            out.fieldKey = FWPM_CONDITION_ALE_APP_ID;
            v.r#type = FWP_BYTE_BLOB_TYPE;
            v.Anonymous.byteBlob = id.0;
            held.apps.push(id);
        }
        Cond::RemoteV4(addr, len) => {
            out.fieldKey = FWPM_CONDITION_IP_REMOTE_ADDRESS;
            let mask = if *len == 0 { 0 } else { u32::MAX << (32 - u32::from((*len).min(32))) };
            let mut b = Box::new(FWP_V4_ADDR_AND_MASK { addr: u32::from(*addr) & mask, mask });
            v.r#type = FWP_V4_ADDR_MASK;
            v.Anonymous.v4AddrMask = &mut *b;
            held.v4.push(b);
        }
        Cond::RemoteV6(addr, len) => {
            out.fieldKey = FWPM_CONDITION_IP_REMOTE_ADDRESS;
            let mut b = Box::new(FWP_V6_ADDR_AND_MASK { addr: addr.octets(), prefixLength: (*len).min(128) });
            v.r#type = FWP_V6_ADDR_MASK;
            v.Anonymous.v6AddrMask = &mut *b;
            held.v6.push(b);
        }
        Cond::Protocol(p) => {
            out.fieldKey = FWPM_CONDITION_IP_PROTOCOL;
            v.r#type = FWP_UINT8;
            v.Anonymous.uint8 = *p;
        }
        Cond::LocalPort(p) | Cond::IcmpType(p) => {
            out.fieldKey = FWPM_CONDITION_IP_LOCAL_PORT;
            v.r#type = FWP_UINT16;
            v.Anonymous.uint16 = *p;
        }
        Cond::RemotePort(p) => {
            out.fieldKey = FWPM_CONDITION_IP_REMOTE_PORT;
            v.r#type = FWP_UINT16;
            v.Anonymous.uint16 = *p;
        }
    }
    Some(out)
}

/// Adds one filter. None when a program in it can't be found: the filter is left out whole, since without that
/// condition it would let everything through.
fn add(engine: HANDLE, f: &FilterSpec) -> Result<Option<u64>> {
    let mut held = Held::default();
    let mut conds = Vec::with_capacity(f.conds.len());
    for c in &f.conds {
        match condition(c, &mut held) {
            Some(x) => conds.push(x),
            None => {
                tracing::warn!("the kill switch left out a permit for a program it couldn't find: {c:?}");
                return Ok(None);
            }
        }
    }
    let name = wide(f.name);
    let filter = FWPM_FILTER0 {
        displayData: FWPM_DISPLAY_DATA0 { name: name.as_ptr() as *mut u16, description: std::ptr::null_mut() },
        layerKey: layer_key(f.layer, f.family),
        subLayerKey: SUBLAYER,
        weight: FWP_VALUE0 { r#type: FWP_UINT8, Anonymous: FWP_VALUE0_0 { uint8: f.weight } },
        numFilterConditions: conds.len() as u32,
        filterCondition: if conds.is_empty() { std::ptr::null_mut() } else { conds.as_mut_ptr() },
        action: FWPM_ACTION0 { r#type: if f.permit { FWP_ACTION_PERMIT } else { FWP_ACTION_BLOCK }, ..Default::default() },
        ..Default::default()
    };
    let mut id = 0u64;
    // SAFETY: the filter, its conditions and everything they point to (`held`, `name`) live until the call returns.
    check(unsafe { FwpmFilterAdd0(engine, &filter, std::ptr::null_mut(), &mut id) }, "Adding a kill switch filter")?;
    drop(held);
    Ok(Some(id))
}

impl Firewall for Wfp {
    fn apply(&mut self, filters: &[FilterSpec]) -> Result<()> {
        let engine = self.open()?;
        // SAFETY: `engine` is the open engine handle.
        check(unsafe { FwpmTransactionBegin0(engine, 0) }, "Starting a filter change")?;
        let changed = (|| {
            for &id in &self.ids {
                // SAFETY: ids this session added. One an administrator already removed is gone anyway, and failing on
                // it would stop every later change, new adapters included.
                let r = unsafe { FwpmFilterDeleteById0(engine, id) };
                if r != FWP_E_FILTER_NOT_FOUND {
                    check(r, "Removing an old kill switch filter")?;
                }
            }
            let mut ids = Vec::with_capacity(filters.len());
            for f in filters {
                ids.extend(add(engine, f)?);
            }
            Ok::<_, anyhow::Error>(ids)
        })();
        match changed {
            Ok(ids) => {
                // SAFETY: commits the transaction begun above. A failed commit is rolled back by Windows.
                check(unsafe { FwpmTransactionCommit0(engine) }, "Saving the kill switch filters")?;
                tracing::info!("the kill switch has {} filters", ids.len());
                self.ids = ids;
                Ok(())
            }
            Err(e) => {
                // SAFETY: aborts the transaction begun above, so the old filters stay as they were.
                unsafe { FwpmTransactionAbort0(engine) };
                Err(e)
            }
        }
    }

    fn clear(&mut self) {
        self.ids.clear();
        if let Some(h) = self.engine.take() {
            // SAFETY: closing the handle this struct opened, once. The session is dynamic, so this removes its filters.
            unsafe { FwpmEngineClose0(h) };
            tracing::info!("the kill switch is off");
        }
    }
}

impl Drop for Wfp {
    fn drop(&mut self) {
        self.clear();
    }
}
