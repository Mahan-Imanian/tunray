// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Entry proxy: a server reached through another one, as PattN's "Previous proxy" for a subscription. The PC connects
//! to the entry server only, and the entry carries the connection on to the server. The entry rides along in the
//! server's `extra` under `VIA`, filled in by the engine just before a config is built and never saved.

use crate::model::{Profile, Protocol};

pub const VIA: &str = "via";

/// Whether `entry` can carry other servers' connections. OpenVPN isn't Xray, and a server can't be its own entry.
pub fn can_carry(entry: &Profile, p: &Profile) -> bool {
    entry.id != p.id && !matches!(entry.protocol, Protocol::OpenVpn { .. }) && !matches!(p.protocol, Protocol::OpenVpn { .. })
}

/// `p` with `entry` in front of it. An entry never has an entry of its own.
pub fn attach(p: &Profile, entry: &Profile) -> Profile {
    let mut out = p.clone();
    if !can_carry(entry, p) {
        return out;
    }
    let mut e = entry.clone();
    e.extra.remove(VIA);
    if let Ok(s) = serde_json::to_string(&e) {
        out.extra.insert(VIA.into(), s);
    }
    out
}

/// The entry server in front of `p`, if any.
pub fn entry_of(p: &Profile) -> Option<Profile> {
    let mut e: Profile = serde_json::from_str(p.extra.get(VIA)?).ok()?;
    e.extra.remove(VIA);
    Some(e)
}

/// The server this PC actually connects to: the entry when there is one.
pub fn dialled(p: &Profile) -> Profile {
    entry_of(p).unwrap_or_else(|| p.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(l: &str) -> Profile {
        crate::parse::parse_link(l).unwrap()
    }

    #[test]
    fn the_entry_rides_along_and_never_nests() {
        let p = link("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@a.example:443?type=ws&security=tls&sni=a.example#a");
        let e = link("trojan://pw@198.51.100.9:443?sni=b.example#b");
        let chained = attach(&p, &attach(&e, &link("socks://198.51.100.1:1080#c")));
        let got = entry_of(&chained).unwrap();
        assert_eq!(got.address, "198.51.100.9");
        assert!(!got.extra.contains_key(VIA));
        assert_eq!(dialled(&chained).address, "198.51.100.9");
        assert_eq!(dialled(&p).address, "a.example");
        assert_eq!(chained.compute_id(), p.compute_id());
        assert!(entry_of(&attach(&p, &p)).is_none());
    }
}
