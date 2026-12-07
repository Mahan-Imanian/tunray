// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use serde::{Deserialize, Serialize};
use vpn_core::Profile;
use vpn_core::parse::SubMeta;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Subscription {
    pub id: String,
    /// Also the group name of its servers.
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub updated_at: Option<u64>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default = "yes")]
    pub auto: bool,
    #[serde(default)]
    pub meta: SubMeta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    Expiring(u64),
    Quota(u64),
}

pub const WARN_DAYS: u64 = 3;
pub const WARN_PERCENT: u64 = 90;

pub fn limits(meta: &SubMeta, now_secs: u64) -> Vec<Limit> {
    let mut out = Vec::new();
    if let Some(exp) = meta.expire {
        let left = exp.saturating_sub(now_secs);
        if left <= WARN_DAYS * 86_400 {
            out.push(Limit::Expiring(left.div_ceil(86_400)));
        }
    }
    if let Some(total) = meta.total.filter(|t| *t > 0) {
        let used = meta.upload.unwrap_or(0).saturating_add(meta.download.unwrap_or(0));
        let pct = (used as u128 * 100 / total as u128).min(999) as u64;
        if pct >= WARN_PERCENT {
            out.push(Limit::Quota(pct));
        }
    }
    out
}

fn yes() -> bool {
    true
}

/// A group name for a new subscription: the URL's host, made unique among the existing ones.
pub fn name_for(url: &str, taken: &[Subscription]) -> String {
    let base = url::Url::parse(url).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_else(|| "Subscription".into());
    let mut name = base.clone();
    let mut n = 2;
    while taken.iter().any(|s| s.name == name) {
        name = format!("{base} {n}");
        n += 1;
    }
    name
}

pub struct Merge {
    pub added: usize,
    pub removed: usize,
    pub total: usize,
}

/// Replaces a subscription's servers with a fresh download. Servers it still lists keep their id (so
/// test results stay), new ones are added in the subscription's order, and ones it dropped go away,
/// except `keep` (the live server), which stays until the user leaves it.
pub fn merge(profiles: &mut Vec<Profile>, group: &str, fresh: Vec<Profile>, keep: Option<&str>) -> Merge {
    let at = profiles.iter().position(|p| p.group == group).unwrap_or(profiles.len());
    let old: Vec<String> = profiles.iter().filter(|p| p.group == group).map(|p| p.id.clone()).collect();
    let mut seen = std::collections::HashSet::new();
    let mut incoming: Vec<Profile> = Vec::new();
    for mut p in fresh {
        p.group = group.to_string();
        // The same server listed in another group stays where it is.
        if profiles.iter().any(|x| x.id == p.id && x.group != group) || !seen.insert(p.id.clone()) {
            continue;
        }
        // A certificate the user trusted stays while the provider's link still skips the check and pins nothing.
        if vpn_core::certpin::insecure_unpinned(&p)
            && let Some(pin) = profiles.iter().find(|x| x.id == p.id && x.group == group).and_then(|x| x.extra.get("pcs")).filter(|v| !v.trim().is_empty())
        {
            p.extra.insert("pcs".into(), pin.clone());
        }
        incoming.push(p);
    }
    let added = incoming.iter().filter(|p| !old.contains(&p.id)).count();
    let removed = old.iter().filter(|id| !incoming.iter().any(|p| &p.id == *id) && Some(id.as_str()) != keep).count();
    let kept_live: Vec<Profile> = profiles.iter().filter(|p| p.group == group && Some(p.id.as_str()) == keep && !incoming.iter().any(|x| x.id == p.id)).cloned().collect();
    profiles.retain(|p| p.group != group);
    let at = at.min(profiles.len());
    let total = incoming.len() + kept_live.len();
    let tail = profiles.split_off(at);
    profiles.extend(incoming);
    profiles.extend(kept_live);
    profiles.extend(tail);
    Merge { added, removed, total }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str, port: u16, group: &str) -> Profile {
        let mut p = vpn_core::parse::import_text(&format!("trojan://pw@example.com:{port}#{name}")).profiles.remove(0);
        p.group = group.into();
        p
    }

    #[test]
    fn merge_keeps_ids_adds_and_drops() {
        let mut list = vec![p("a", 1, "x"), p("b", 2, "sub"), p("c", 3, "sub"), p("d", 4, "y")];
        let fresh = vec![p("c renamed", 3, ""), p("e", 5, "")];
        let m = merge(&mut list, "sub", fresh, None);
        assert_eq!((m.added, m.removed, m.total), (1, 1, 2));
        let names: Vec<_> = list.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["a", "c renamed", "e", "d"]);
        assert!(list.iter().filter(|p| p.group == "sub").count() == 2);
    }

    #[test]
    fn merge_keeps_the_live_server() {
        let mut list = vec![p("b", 2, "sub"), p("c", 3, "sub")];
        let live = list[0].id.clone();
        let m = merge(&mut list, "sub", vec![p("c", 3, "")], Some(&live));
        assert_eq!((m.added, m.removed, m.total), (0, 0, 2));
        assert!(list.iter().any(|p| p.id == live));
    }

    #[test]
    fn merge_keeps_a_trusted_certificate() {
        let link = |q: &str| {
            let mut p = vpn_core::parse::import_text(&format!("trojan://pw@example.com:443?sni=a.example{q}#t")).profiles.remove(0);
            p.group = "sub".into();
            p
        };
        let mut pinned = link("&allowInsecure=1");
        let id = pinned.id.clone();
        pinned.extra.insert("pcs".into(), "ab".repeat(32));
        let mut list = vec![pinned];
        merge(&mut list, "sub", vec![link("&allowInsecure=1")], None);
        assert_eq!(list[0].id, id);
        assert_eq!(list[0].extra.get("pcs"), Some(&"ab".repeat(32)), "a refresh dropped the trusted certificate");
        // The provider's own pin wins over the one the user trusted.
        let own = "cd".repeat(32);
        merge(&mut list, "sub", vec![link(&format!("&allowInsecure=1&pcs={own}"))], None);
        assert_eq!(list[0].extra.get("pcs"), Some(&own));
    }

    #[test]
    fn limits_warn_near_expiry_and_quota() {
        let day = 86_400;
        let now = 1_000 * day;
        let m = |expire: Option<u64>, used: u64, total: Option<u64>| SubMeta { upload: Some(used / 2), download: Some(used - used / 2), total, expire, ..Default::default() };
        assert_eq!(limits(&m(Some(now + 10 * day), 0, None), now), vec![]);
        assert_eq!(limits(&m(Some(now + 2 * day + 5), 0, None), now), vec![Limit::Expiring(3)]);
        assert_eq!(limits(&m(Some(now - day), 0, None), now), vec![Limit::Expiring(0)]);
        assert_eq!(limits(&m(None, 89, Some(100)), now), vec![]);
        assert_eq!(limits(&m(None, 95, Some(100)), now), vec![Limit::Quota(95)]);
        assert_eq!(limits(&m(None, 50, None), now), vec![], "unlimited never warns");
    }

    #[test]
    fn names_are_unique() {
        let a = Subscription { id: "1".into(), name: "example.com".into(), url: "https://example.com/a".into(), updated_at: None, error: None, auto: true, meta: SubMeta::default() };
        assert_eq!(name_for("https://example.com/b", &[a]), "example.com 2");
        assert_eq!(name_for("not a url", &[]), "Subscription");
    }
}
