// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Entry proxy: a server reached through another one, as PattN's "Previous proxy" for a subscription. The PC connects
//! to the entry server only, and the entry carries the connection on to the server. The entry rides along in the
//! server's `extra` under `VIA`, filled in by the engine just before a config is built and never saved.

use crate::model::{Profile, Protocol};

pub const VIA: &str = "via";
/// Set instead when the server must be reached through a country none of the user's servers is in.
const NO_ENTRY: &str = "no_entry";

/// Where a saved server keeps the id of an entry server of its own, and whether it always goes through it. This PC's own
/// settings, so never part of a shared link.
const OWN: &str = "entry-id";
const OWN_ALWAYS: &str = "entry-always";
const DEAD_END: &str = "dead-end";

/// The entry server one server was given, as opposed to its whole subscription.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Own {
    pub id: String,
    /// Never connect directly. Otherwise the entry is only for when that doesn't work.
    pub always: bool,
}

pub fn own(p: &Profile) -> Option<Own> {
    let id = p.extra.get(OWN).filter(|id| !id.is_empty())?.clone();
    Some(Own { id, always: p.extra.contains_key(OWN_ALWAYS) })
}

pub fn set_own(p: &mut Profile, own: Option<&Own>) {
    p.extra.remove(OWN);
    p.extra.remove(OWN_ALWAYS);
    if let Some(o) = own {
        p.extra.insert(OWN.into(), o.id.clone());
        if o.always {
            p.extra.insert(OWN_ALWAYS.into(), "1".into());
        }
    }
}

/// Whether an `extra` key is about entry servers, not about the server itself.
pub fn is_ours(key: &str) -> bool {
    matches!(key, VIA | OWN | OWN_ALWAYS)
}

/// Stands in for an entry server that is gone: nothing listens there, so nothing gets through and nothing goes around.
pub fn dead_end() -> Profile {
    let mut p = Profile {
        id: String::new(),
        name: "Removed entry server".into(),
        group: String::new(),
        address: "127.0.0.1".into(),
        port: 1,
        protocol: Protocol::Socks { user: None, pass: None },
        transport: crate::model::Transport::Tcp { header: None, host: None, path: None },
        security: crate::model::Security::None,
        extra: Default::default(),
    };
    p.id = DEAD_END.into();
    p
}

pub fn is_dead_end(entry: &Profile) -> bool {
    entry.id == DEAD_END
}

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

/// `p` marked as unreachable, since there is no server in `country` to reach it through.
pub fn without_entry(p: &Profile, country: &str) -> Profile {
    let mut out = p.clone();
    out.extra.insert(NO_ENTRY.into(), country.into());
    out
}

/// The country `p` has no entry server in, when it needs one.
pub fn missing_entry(p: &Profile) -> Option<&str> {
    p.extra.get(NO_ENTRY).map(String::as_str)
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
    fn an_own_entry_is_kept_but_never_shared() {
        let mut p = link("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@a.example:443?type=ws&security=tls&sni=a.example#a");
        let (id, plain) = (p.compute_id(), crate::share::to_link(&p).unwrap());
        assert_eq!(own(&p), None);
        for always in [true, false] {
            let o = Own { id: "abc".into(), always };
            set_own(&mut p, Some(&o));
            assert_eq!(own(&p), Some(o));
            assert_eq!(p.compute_id(), id);
            assert_eq!(crate::share::to_link(&p).unwrap(), plain);
        }
        set_own(&mut p, None);
        assert_eq!(own(&p), None);
        // A link can't bring one along.
        assert_eq!(own(&link("trojan://pw@a.example:443?entry-id=abc&entry-always=1#a")), None);
        assert!(is_dead_end(&entry_of(&attach(&p, &dead_end())).unwrap()));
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
