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
    /// Sent instead of TunRay's own when downloading. None keeps the default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    /// Which servers of a download to keep, by name. See `NameFilter`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    /// The id of a server every server of this subscription is reached through, as PattN's "Previous proxy". Not one
    /// of this subscription's own servers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry: Option<String>,
    /// Send the provider an id for this PC. Off unless the user turned it on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub device_id: bool,
    /// Servers the user moved to a clean Cloudflare address, by the id the provider's link gives, so an update keeps
    /// the move.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub clean: std::collections::BTreeMap<String, CleanIp>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CleanIp {
    pub ip: std::net::Ipv4Addr,
    /// The server's id at that address.
    pub id: String,
}

/// Puts the servers the user moved back at their clean addresses, and forgets moves of servers the provider dropped
/// or changed so they no longer go through a CDN.
pub fn apply_clean(fresh: &mut [Profile], clean: &mut std::collections::BTreeMap<String, CleanIp>) {
    let mut seen = std::collections::HashSet::new();
    for p in fresh.iter_mut() {
        let Some(c) = clean.get_mut(&p.id) else { continue };
        let Some(domain) = vpn_core::cfscan::fronted(p) else { continue };
        seen.insert(p.id.clone());
        let mut q = vpn_core::cfscan::at(p, c.ip, &domain);
        q.id = q.compute_id();
        c.id = q.id.clone();
        *p = q;
    }
    clean.retain(|k, _| seen.contains(k));
}

impl Subscription {
    pub fn new(id: String, name: String, url: String) -> Self {
        Self { id, name, url, updated_at: None, error: None, auto: true, meta: SubMeta::default(), user_agent: None, filter: None, entry: None, device_id: false, clean: Default::default() }
    }
}

pub const MAX_USER_AGENT: usize = 200;
pub const MAX_FILTER: usize = 500;

/// Some providers hand out a different list, or none, depending on the User-Agent. Empty means the default.
pub fn check_user_agent(raw: &str) -> Result<Option<String>, &'static str> {
    let ua = raw.trim();
    if ua.is_empty() {
        return Ok(None);
    }
    if ua.len() > MAX_USER_AGENT || !ua.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
        return Err("A User-Agent can have up to 200 plain characters: English letters, digits, spaces and punctuation");
    }
    Ok(Some(ua.to_string()))
}

/// A regular expression on server names, case ignored. A leading `!` keeps the servers that don't match instead.
pub struct NameFilter {
    re: regex::Regex,
    exclude: bool,
}

impl NameFilter {
    /// Empty means no filter. The size limits keep a pattern from taking much memory, and the regex crate never
    /// backtracks, so no pattern can make an update hang.
    pub fn parse(raw: &str) -> Result<Option<Self>, &'static str> {
        let f = raw.trim();
        if f.is_empty() {
            return Ok(None);
        }
        if f.chars().count() > MAX_FILTER {
            return Err("A name filter can be up to 500 characters");
        }
        let (exclude, pattern) = match f.strip_prefix('!') {
            Some(rest) => (true, rest.trim_start()),
            None => (false, f),
        };
        if pattern.is_empty() {
            return Err("Put a pattern after the !");
        }
        let re = regex::RegexBuilder::new(pattern).case_insensitive(true).size_limit(1 << 20).dfa_size_limit(1 << 20).build().map_err(|_| "That name filter isn't a pattern TunRay can read")?;
        Ok(Some(Self { re, exclude }))
    }

    pub fn keeps(&self, name: &str) -> bool {
        self.re.is_match(name) != self.exclude
    }
}

/// The servers a filter keeps, and how many it left out.
pub fn apply_filter(profiles: Vec<Profile>, filter: Option<&NameFilter>) -> (Vec<Profile>, usize) {
    let Some(f) = filter else { return (profiles, 0) };
    let before = profiles.len();
    let kept: Vec<Profile> = profiles.into_iter().filter(|p| f.keeps(&p.name)).collect();
    let left = before - kept.len();
    (kept, left)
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
    vpn_core::apps::free_name(&base, |n| taken.iter().any(|s| s.name == n))
}

/// Two subscriptions with one name would replace each other's servers at every update, so a later one gets a number.
/// Lists saved before imports kept names apart can hold such pairs. Both download their servers again, the first one first,
/// since the group they shared can hold the servers of either.
pub fn split_same_names(subs: &mut [Subscription]) -> usize {
    let mut renamed = 0;
    for i in 1..subs.len() {
        if let Some(first) = subs[..i].iter().position(|s| s.name == subs[i].name) {
            subs[first].updated_at = None;
            subs[i].name = vpn_core::apps::free_name(&subs[i].name, |n| subs.iter().any(|s| s.name == n));
            subs[i].updated_at = None;
            renamed += 1;
        }
    }
    renamed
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
            p.extra.insert(vpn_core::certpin::USER_PIN.into(), "1".into());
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
    fn a_clean_address_survives_an_update_and_goes_with_its_server() {
        let link = "vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@104.17.1.1:443?type=ws&security=tls&sni=a.example.com&host=a.example.com&path=%2F#w";
        let fresh = || vpn_core::parse::import_text(link).profiles;
        let orig = fresh()[0].id.clone();
        let mut clean = std::collections::BTreeMap::from([
            (orig.clone(), CleanIp { ip: "104.18.2.3".parse().unwrap(), id: String::new() }),
            ("gone".into(), CleanIp { ip: "104.18.2.4".parse().unwrap(), id: "x".into() }),
        ]);
        let mut list = fresh();
        apply_clean(&mut list, &mut clean);
        assert_eq!(list[0].address, "104.18.2.3");
        assert_eq!(clean.keys().collect::<Vec<_>>(), [&orig], "a server the provider dropped is forgotten");
        assert_eq!(clean[&orig].id, list[0].id);
        assert_ne!(list[0].id, orig);
    }

    #[test]
    fn a_repeated_name_gets_a_number() {
        let sub = |id: &str, name: &str| Subscription { updated_at: Some(1), ..Subscription::new(id.into(), name.into(), format!("https://example.com/{id}")) };
        let mut subs = vec![sub("a", "import_sub"), sub("b", "import_sub"), sub("c", "import_sub 2"), sub("d", "Other")];
        assert_eq!(split_same_names(&mut subs), 1);
        assert_eq!(subs.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["import_sub", "import_sub 3", "import_sub 2", "Other"]);
        assert_eq!(subs.iter().map(|s| s.updated_at.is_none()).collect::<Vec<_>>(), [true, true, false, false], "both download again");
        assert_eq!(split_same_names(&mut subs), 0);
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
        let a = Subscription::new("1".into(), "example.com".into(), "https://example.com/a".into());
        assert_eq!(name_for("https://example.com/b", &[a]), "example.com 2");
        assert_eq!(name_for("not a url", &[]), "Subscription");
    }

    fn kept(filter: &str, names: &[&str]) -> Vec<String> {
        let f = NameFilter::parse(filter).unwrap();
        let list = names.iter().enumerate().map(|(i, n)| p(n, 1000 + i as u16, "")).collect();
        let (kept, left) = apply_filter(list, f.as_ref());
        assert_eq!(kept.len() + left, names.len());
        kept.into_iter().map(|p| p.name).collect()
    }

    #[test]
    fn the_name_filter_keeps_and_drops_the_right_servers() {
        let names = ["🇩🇪 Germany 1", "🇺🇸 US fast", "Germany test", "Info: expires soon"];
        assert_eq!(kept("germany|us", &names), ["🇩🇪 Germany 1", "🇺🇸 US fast", "Germany test"]);
        assert_eq!(kept("!test|info", &names), ["🇩🇪 Germany 1", "🇺🇸 US fast"]);
        assert_eq!(kept("! expires", &names), ["🇩🇪 Germany 1", "🇺🇸 US fast", "Germany test"]);
        assert_eq!(kept("", &names).len(), 4, "no filter keeps everything");
        assert_eq!(kept("^🇩🇪", &names), ["🇩🇪 Germany 1"]);
    }

    #[test]
    fn bad_filters_and_user_agents_are_refused() {
        assert!(NameFilter::parse("(unclosed").is_err());
        assert!(NameFilter::parse("!").is_err());
        assert!(NameFilter::parse(&"a".repeat(501)).is_err());
        // Compiles past the size limit: refused instead of using lots of memory.
        assert!(NameFilter::parse(r"\w{1000}\w{1000}").is_err());
        assert_eq!(check_user_agent("  "), Ok(None));
        assert_eq!(check_user_agent(" clash.meta/1.18 "), Ok(Some("clash.meta/1.18".into())));
        assert!(check_user_agent("v2rayN\r\nX-Evil: 1").is_err());
        assert!(check_user_agent("Ünicode").is_err());
        assert!(check_user_agent(&"a".repeat(201)).is_err());
    }

    #[test]
    fn older_files_load_without_the_new_fields_and_save_without_them() {
        let s: Subscription = serde_json::from_str(r#"{"id":"a","name":"Home","url":"https://example.com/sub"}"#).unwrap();
        assert!(s.user_agent.is_none() && s.filter.is_none() && s.auto);
        let v = serde_json::to_value(&s).unwrap();
        assert!(v.get("user_agent").is_none() && v.get("filter").is_none());
    }
}
