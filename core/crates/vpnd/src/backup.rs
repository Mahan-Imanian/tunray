// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

//! One file with the user's servers, subscriptions, rules and settings, to restore on another PC or after a reset.
//!
//! A backup holds server passwords and keys in plain text, as share links do. It never holds OpenVPN passwords,
//! which are protected for one Windows account and can't be read on another, or the local-port password.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::{Map, Value};
use vpn_core::Profile;
use vpn_core::model::Protocol;
use vpn_core::routing::{Mode, Routing, Rule};
use vpn_ipc::{RestoreMode, RestoreReport};

use crate::daemon::Settings;
use crate::subs::{self, Subscription};

pub const FORMAT: &str = "tunray-backup";
pub const VERSION: u32 = 1;
pub const MAX_BYTES: usize = 20 * 1024 * 1024;
/// Settings that belong to this PC and its session. Rules travel on their own.
const OWNED: &[&str] = &["system_proxy", "vpn_mode", "last_server", "routing"];

#[derive(Debug, Serialize)]
pub struct Backup {
    pub format: &'static str,
    pub version: u32,
    /// Milliseconds since 1970, UTC.
    pub created: u64,
    pub app_version: &'static str,
    pub profiles: Vec<Profile>,
    pub subs: Vec<Subscription>,
    pub settings: Value,
    pub rules: Routing,
}

pub fn build(profiles: &[Profile], subs: &[Subscription], settings: &Settings, created: u64) -> Backup {
    let mut s = serde_json::to_value(settings).unwrap_or_default();
    if let Some(o) = s.as_object_mut() {
        for k in OWNED {
            o.remove(*k);
        }
    }
    Backup {
        format: FORMAT,
        version: VERSION,
        created,
        app_version: env!("CARGO_PKG_VERSION"),
        profiles: profiles.iter().cloned().map(strip_sign_in).collect(),
        subs: subs.iter().cloned().map(|s| Subscription { error: None, ..s }).collect(),
        settings: s,
        rules: settings.routing.clone(),
    }
}

fn strip_sign_in(mut p: Profile) -> Profile {
    if let Protocol::OpenVpn { auth, .. } = &mut p.protocol {
        *auth = None;
    }
    p
}

/// A backup file after its format is checked. Entries this version can't read are counted, not fatal.
#[derive(Debug, Default, Clone)]
pub struct Parsed {
    pub profiles: Vec<Profile>,
    pub subs: Vec<Subscription>,
    pub settings: Option<Map<String, Value>>,
    pub mode: Option<Mode>,
    pub rules: Vec<Rule>,
    pub skipped: usize,
}

const NOT_A_BACKUP: &str = "This file isn't a TunRay backup";

pub fn read(bytes: &[u8]) -> Result<Parsed, String> {
    if bytes.len() > MAX_BYTES {
        return Err("This file is too large to be a TunRay backup".into());
    }
    // Some editors save UTF-8 with a mark in front.
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let v: Value = serde_json::from_slice(bytes).map_err(|_| NOT_A_BACKUP.to_string())?;
    if v.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(NOT_A_BACKUP.into());
    }
    match v.get("version").and_then(Value::as_u64) {
        Some(n) if n > VERSION as u64 => return Err("This backup was saved by a newer TunRay. Update TunRay, then restore it".into()),
        Some(n) if n >= 1 => {}
        _ => return Err(NOT_A_BACKUP.into()),
    }
    let mut out = Parsed::default();
    let items = |key: &str| v.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
    for item in items("profiles") {
        match serde_json::from_value::<Profile>(item) {
            Ok(p) => out.profiles.push(p),
            Err(_) => out.skipped += 1,
        }
    }
    for item in items("subs") {
        match serde_json::from_value::<Subscription>(item) {
            Ok(s) => out.subs.push(s),
            Err(_) => out.skipped += 1,
        }
    }
    if let Some(r) = v.get("rules") {
        out.mode = r.get("mode").cloned().and_then(|m| serde_json::from_value(m).ok());
        for item in r.get("rules").and_then(Value::as_array).cloned().unwrap_or_default() {
            match serde_json::from_value::<Rule>(item) {
                Ok(rule) => out.rules.push(rule),
                Err(_) => out.skipped += 1,
            }
        }
    }
    out.settings = v.get("settings").and_then(Value::as_object).cloned().map(|mut m| {
        m.retain(|k, _| !OWNED.contains(&k.as_str()));
        m
    });
    Ok(out)
}

/// What a restore starts from and gives back.
#[derive(Clone)]
pub struct State {
    pub profiles: Vec<Profile>,
    pub subs: Vec<Subscription>,
    pub settings: Settings,
}

impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "State {{ {} servers, {} subscriptions, {} rules }}", self.profiles.len(), self.subs.len(), self.settings.routing.rules.len())
    }
}

/// Builds the whole new state in memory, so nothing is saved until every part of the backup has been checked.
/// Merge adds servers by id, subscriptions by address and rules by what they match, and keeps the current
/// settings unless `take_settings`. Replace swaps servers, subscriptions and rules for the backup's.
pub fn restore(cur: &State, b: Parsed, mode: RestoreMode, take_settings: bool, mut new_id: impl FnMut() -> String) -> Result<(State, RestoreReport), String> {
    let replace = mode == RestoreMode::Replace;
    let mut report = RestoreReport { skipped: b.skipped, ..Default::default() };

    let mut settings = cur.settings.clone();
    if take_settings && let Some(map) = &b.settings {
        let mut v = serde_json::to_value(&cur.settings).unwrap_or_default();
        if let Some(o) = v.as_object_mut() {
            for (k, val) in map {
                o.insert(k.clone(), val.clone());
            }
        }
        let mut next: Settings = serde_json::from_value(v).map_err(|_| "The settings in this backup can't be read".to_string())?;
        crate::daemon::check_settings(&mut next).map_err(|e| format!("The settings in this backup can't be used: {e}"))?;
        settings = next;
        report.settings = true;
    }

    let mut rules: Vec<Rule> = if replace { Vec::new() } else { settings.routing.rules.clone() };
    for mut r in b.rules {
        let Ok(m) = vpn_core::routing::normalize(&r.matcher) else {
            report.skipped += 1;
            continue;
        };
        r.matcher = m;
        if rules.iter().any(|x| x.matcher == r.matcher) {
            report.duplicates += 1;
            continue;
        }
        if r.id.is_empty() || rules.iter().any(|x| x.id == r.id) {
            r.id = format!("r{}", new_id());
        }
        rules.push(r);
        report.rules_added += 1;
    }
    settings.routing.rules = rules;
    if (replace || take_settings)
        && let Some(m) = b.mode
    {
        settings.routing.mode = m;
    }
    settings.routing.refresh_presets();

    // A subscription's servers are its group, so a subscription renamed here takes its servers along.
    let mut groups: HashMap<String, String> = HashMap::new();
    let mut subs_out: Vec<Subscription> = if replace { Vec::new() } else { cur.subs.clone() };
    for mut s in b.subs {
        s.url = s.url.trim().to_string();
        if !(s.url.starts_with("https://") || s.url.starts_with("http://")) {
            report.skipped += 1;
            continue;
        }
        if let Some(have) = subs_out.iter().find(|x| x.url == s.url) {
            groups.insert(s.name.clone(), have.name.clone());
            report.duplicates += 1;
            continue;
        }
        let old_name = s.name.clone();
        let mut name = s.name.trim().to_string();
        if name.is_empty() || name.chars().count() > 80 {
            name = subs::name_for(&s.url, &subs_out);
        }
        // A subscription update replaces every server in its group, so it must not share a name with a group of
        // servers added by hand either.
        let taken = |n: &str| subs_out.iter().any(|x| x.name == n) || (!replace && cur.profiles.iter().any(|p| p.group == n));
        let base = name.clone();
        let mut n = 2;
        while taken(&name) {
            name = format!("{base} {n}");
            n += 1;
        }
        groups.insert(old_name, name.clone());
        s.name = name;
        if let Some(ua) = s.user_agent.take() {
            match subs::check_user_agent(&ua) {
                Ok(v) => s.user_agent = v,
                Err(_) => report.notes.push(format!("{}: its User-Agent couldn't be used, so TunRay's own is sent.", s.name)),
            }
        }
        if let Some(f) = s.filter.take() {
            match subs::NameFilter::parse(&f) {
                Ok(_) => s.filter = Some(f.trim().to_string()).filter(|f| !f.is_empty()),
                Err(_) => report.notes.push(format!("{}: its name filter couldn't be read, so all its servers are kept.", s.name)),
            }
        }
        if s.id.is_empty() || subs_out.iter().any(|x| x.id == s.id) {
            s.id = format!("s{}", new_id());
        }
        s.error = None;
        subs_out.push(s);
        report.subs_added += 1;
    }

    // Servers added by hand in the backup, in a group named like one of this PC's subscriptions, would be dropped at
    // that subscription's next update. They go to a group of their own.
    if !replace {
        let sub_names: Vec<String> = cur.subs.iter().map(|s| s.name.clone()).collect();
        for p in &b.profiles {
            if groups.contains_key(&p.group) || !sub_names.contains(&p.group) {
                continue;
            }
            let base = p.group.clone();
            let mut n = 2;
            let mut name = format!("{base} {n}");
            while subs_out.iter().any(|x| x.name == name) || cur.profiles.iter().any(|x| x.group == name) || groups.values().any(|g| *g == name) {
                n += 1;
                name = format!("{base} {n}");
            }
            groups.insert(base, name);
        }
    }

    let mut profiles: Vec<Profile> = if replace { Vec::new() } else { cur.profiles.clone() };
    for mut p in b.profiles {
        let clean = vpn_core::parse::clean_name(&p.name);
        if !clean.is_empty() {
            p.name = clean;
        }
        if let Some(g) = groups.get(&p.group) {
            p.group = g.clone();
        }
        if let Protocol::OpenVpn { config, auth, needs_auth } = &mut p.protocol {
            // Checked again like a fresh import, since a backup file can be edited by hand.
            let Ok(fresh) = vpn_core::parse::ovpn::parse_ovpn(config, None) else {
                report.skipped += 1;
                continue;
            };
            // A saved config has `auth-user-pass` taken out and kept as needs_auth, so a fresh parse can't see it.
            if let Protocol::OpenVpn { config: clean, needs_auth: asks, .. } = fresh.profile.protocol {
                *config = clean;
                *needs_auth |= asks;
            }
            *auth = None;
        }
        if p.id.is_empty() {
            p.id = p.compute_id();
        }
        if profiles.iter().any(|x| x.id == p.id) {
            report.duplicates += 1;
            continue;
        }
        if matches!(p.protocol, Protocol::OpenVpn { needs_auth: true, .. }) {
            report.need_sign_in += 1;
        }
        profiles.push(p);
        report.servers_added += 1;
    }

    // A file from a newer version can list servers this one can't read, and an empty one has none. Replacing with
    // nothing would empty the list.
    if replace && report.servers_added == 0 && report.subs_added == 0 {
        return Err("TunRay couldn't read any servers in this backup, so nothing was replaced".into());
    }
    Ok((State { profiles, subs: subs_out, settings }, report))
}

/// `20261207-1530`, in UTC, for the file name.
pub fn stamp(ms: u64) -> String {
    let secs = ms / 1000;
    let (days, rest) = (secs / 86_400, secs % 86_400);
    // Days to a civil date, after Howard Hinnant's days_from_civil inverse.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}{m:02}{d:02}-{:02}{:02}", rest / 3600, rest % 3600 / 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vpn_core::routing::Action;

    fn server(link: &str, group: &str) -> Profile {
        let mut p = vpn_core::parse::parse_link(link).unwrap();
        p.group = group.into();
        p
    }

    fn openvpn() -> Profile {
        let mut p = vpn_core::parse::ovpn::parse_ovpn("client\nremote vpn.example.net 1194\nauth-user-pass\n", Some("Office")).unwrap().profile;
        if let Protocol::OpenVpn { auth, .. } = &mut p.protocol {
            *auth = Some(vpn_core::model::OvpnAuth { username: "me".into(), password: "dpapi:secret".into() });
        }
        p.group = "Work".into();
        p
    }

    fn rule(m: &str, action: Action) -> Rule {
        Rule { id: format!("r-{m}"), matcher: m.into(), action, enabled: true, preset: None }
    }

    fn state() -> State {
        let mut sub = Subscription::new("s1".into(), "Provider".into(), "https://example.com/sub".into());
        sub.user_agent = Some("clash.meta".into());
        sub.filter = Some("!info".into());
        let mut settings = Settings { socks_port: 20808, mux: true, ..Settings::default() };
        settings.routing.rules = vec![rule("domain:example.ir", Action::Direct), rule("process:Telegram.exe", Action::Proxy)];
        settings.routing.mode = Mode::Global;
        settings.last_server = Some("x".into());
        State { profiles: vec![server("trojan://pw@203.0.113.1:443?sni=a.example#A", "Provider"), server("trojan://pw@203.0.113.2:443?sni=b.example#B", "Mine"), openvpn()], subs: vec![sub], settings }
    }

    fn empty() -> State {
        State { profiles: Vec::new(), subs: Vec::new(), settings: Settings::default() }
    }

    fn file(s: &State) -> Vec<u8> {
        serde_json::to_vec_pretty(&build(&s.profiles, &s.subs, &s.settings, 1_765_000_000_000)).unwrap()
    }

    fn ids() -> impl FnMut() -> String {
        let mut n = 0;
        move || {
            n += 1;
            format!("new{n}")
        }
    }

    #[test]
    fn a_round_trip_into_an_empty_state_gives_the_same_lists() {
        let cur = state();
        let (out, report) = restore(&empty(), read(&file(&cur)).unwrap(), RestoreMode::Replace, true, ids()).unwrap();
        let strip = |v: &[Profile]| v.iter().cloned().map(strip_sign_in).collect::<Vec<_>>();
        assert_eq!(out.profiles, strip(&cur.profiles));
        assert_eq!(out.subs, cur.subs);
        assert_eq!(out.settings.routing, cur.settings.routing);
        assert_eq!((out.settings.socks_port, out.settings.mux), (20808, true));
        assert_eq!(out.settings.last_server, None, "the last server belongs to this PC");
        assert_eq!((report.servers_added, report.subs_added, report.rules_added, report.duplicates, report.skipped, report.need_sign_in), (3, 1, 2, 0, 0, 1));
        assert!(report.settings);
    }

    #[test]
    fn a_byte_order_mark_does_not_matter() {
        let mut bytes = b"\xef\xbb\xbf".to_vec();
        bytes.extend(file(&state()));
        assert_eq!(read(&bytes).unwrap().profiles.len(), state().profiles.len());
    }

    #[test]
    fn openvpn_passwords_never_go_into_a_backup() {
        let cur = state();
        let text = String::from_utf8(file(&cur)).unwrap();
        assert!(!text.contains("dpapi:secret") && !text.contains("\"username\""), "{text}");
        assert!(text.contains("\"needs_auth\": true"));
        assert!(!text.contains("last_server") && !text.contains("vpn_mode") && !text.contains("system_proxy"));
        // A file edited to hold one doesn't bring it back either.
        let mut v: Value = serde_json::from_str(&text).unwrap();
        let ovpn = v["profiles"].as_array_mut().unwrap().iter_mut().find(|p| p["protocol"]["kind"] == "openvpn").unwrap();
        ovpn["protocol"]["auth"] = serde_json::json!({ "username": "me", "password": "plain" });
        let (out, _) = restore(&empty(), read(&serde_json::to_vec(&v).unwrap()).unwrap(), RestoreMode::Replace, false, ids()).unwrap();
        assert!(out.profiles.iter().all(|p| !matches!(&p.protocol, Protocol::OpenVpn { auth: Some(_), .. })));
    }

    #[test]
    fn merge_adds_only_what_is_missing() {
        let cur = state();
        let (same, report) = restore(&cur, read(&file(&cur)).unwrap(), RestoreMode::Merge, false, ids()).unwrap();
        assert_eq!(same.profiles, cur.profiles, "nothing new, and the saved OpenVPN password stays");
        assert_eq!(same.subs, cur.subs);
        assert_eq!(same.settings.routing, cur.settings.routing);
        assert_eq!((report.servers_added, report.subs_added, report.rules_added, report.duplicates), (0, 0, 0, 6));

        let mut other = state();
        other.profiles.push(server("trojan://pw@203.0.113.3:443?sni=c.example#C", "Mine"));
        other.settings.routing.rules.push(rule("domain:new.example", Action::Block));
        other.subs.push(Subscription::new("s1".into(), "Provider".into(), "https://example.net/other".into()));
        other.profiles.push(server("trojan://pw@203.0.113.4:443?sni=d.example#D", "Provider"));
        let (out, report) = restore(&cur, read(&file(&other)).unwrap(), RestoreMode::Merge, false, ids()).unwrap();
        assert_eq!((report.servers_added, report.subs_added, report.rules_added), (2, 1, 1));
        assert_eq!(out.profiles.len(), 5);
        // Same name and id as a subscription already here: it gets a new id and name, and takes its servers along.
        let added = out.subs.iter().find(|s| s.url == "https://example.net/other").unwrap();
        assert_eq!((added.id.as_str(), added.name.as_str()), ("snew1", "Provider 2"));
        assert_eq!(out.profiles.iter().find(|p| p.name == "D").unwrap().group, "Provider 2");
        assert_eq!(out.settings.routing.mode, Mode::Global, "merge keeps the current mode");
        assert_eq!(out.settings.socks_port, 20808);
    }

    #[test]
    fn settings_come_only_when_asked() {
        let mut other = empty();
        other.settings.socks_port = 30000;
        other.settings.mux = false;
        let cur = state();
        let (kept, report) = restore(&cur, read(&file(&other)).unwrap(), RestoreMode::Merge, false, ids()).unwrap();
        assert!(!report.settings);
        assert_eq!((kept.settings.socks_port, kept.settings.mux), (20808, true));
        let (taken, report) = restore(&cur, read(&file(&other)).unwrap(), RestoreMode::Merge, true, ids()).unwrap();
        assert!(report.settings);
        assert_eq!((taken.settings.socks_port, taken.settings.mux), (30000, false));
        assert_eq!(taken.settings.last_server.as_deref(), Some("x"), "the last server stays this PC's");
        // Settings a newer check would refuse are refused before anything changes.
        let mut v: Value = serde_json::from_slice(&file(&other)).unwrap();
        v["settings"]["http_port"] = serde_json::json!(30000);
        let e = restore(&cur, read(&serde_json::to_vec(&v).unwrap()).unwrap(), RestoreMode::Merge, true, ids()).unwrap_err();
        assert!(e.starts_with("The settings in this backup can't be used"), "{e}");
    }

    #[test]
    fn junk_newer_and_oversized_files_are_refused() {
        assert_eq!(read(b"not json").unwrap_err(), NOT_A_BACKUP);
        assert_eq!(read(br#"{"format":"something-else","version":1}"#).unwrap_err(), NOT_A_BACKUP);
        assert_eq!(read(br#"{"format":"tunray-backup"}"#).unwrap_err(), NOT_A_BACKUP);
        assert!(read(br#"{"format":"tunray-backup","version":2}"#).unwrap_err().contains("newer TunRay"));
        let big = vec![b' '; MAX_BYTES + 1];
        assert!(read(&big).unwrap_err().contains("too large"));
    }

    #[test]
    fn unreadable_entries_are_counted_and_an_unreadable_replace_is_refused() {
        let v = serde_json::json!({
            "format": FORMAT, "version": 1,
            "profiles": [{ "id": "a", "protocol": { "type": "from-a-newer-version" } }],
            "subs": [{ "id": "s", "name": "x", "url": "ftp://example.com" }],
            "rules": { "mode": "rules", "rules": [{ "id": "r", "match": "not a site!", "action": "direct" }] },
        });
        let parsed = read(&serde_json::to_vec(&v).unwrap()).unwrap();
        assert_eq!(parsed.skipped, 1);
        let e = restore(&state(), parsed, RestoreMode::Replace, false, ids()).unwrap_err();
        assert!(e.contains("nothing was replaced"), "{e}");
        let (out, report) = restore(&state(), read(&serde_json::to_vec(&v).unwrap()).unwrap(), RestoreMode::Merge, false, ids()).unwrap();
        assert_eq!(report.skipped, 3);
        assert_eq!(out.profiles.len(), 3);
    }

    #[test]
    fn an_empty_backup_never_empties_the_list() {
        let e = restore(&state(), read(&file(&empty())).unwrap(), RestoreMode::Replace, false, ids()).unwrap_err();
        assert!(e.contains("nothing was replaced"), "{e}");
        let (out, _) = restore(&state(), read(&file(&empty())).unwrap(), RestoreMode::Merge, false, ids()).unwrap();
        assert_eq!(out.profiles.len(), 3);
    }

    #[test]
    fn a_merge_keeps_hand_added_groups_and_subscriptions_apart() {
        // Here "Mine" is a group of servers added by hand, and "Provider" a subscription.
        let cur = state();
        let mut other = empty();
        other.subs.push(Subscription::new("s7".into(), "Mine".into(), "https://example.org/mine".into()));
        other.profiles.push(server("trojan://pw@203.0.113.7:443?sni=g.example#FromSub", "Mine"));
        other.profiles.push(server("trojan://pw@203.0.113.8:443?sni=h.example#ByHand", "Provider"));
        let (out, _) = restore(&cur, read(&file(&other)).unwrap(), RestoreMode::Merge, false, ids()).unwrap();
        let sub = out.subs.iter().find(|s| s.url == "https://example.org/mine").unwrap();
        assert_eq!(sub.name, "Mine 2", "an update of it would otherwise drop the servers in Mine");
        assert_eq!(out.profiles.iter().find(|p| p.name == "FromSub").unwrap().group, "Mine 2");
        assert_eq!(out.profiles.iter().find(|p| p.name == "B").unwrap().group, "Mine");
        assert_eq!(out.profiles.iter().find(|p| p.name == "ByHand").unwrap().group, "Provider 2", "the Provider update would drop it");
        assert_eq!(out.profiles.iter().find(|p| p.name == "A").unwrap().group, "Provider");
    }

    #[test]
    fn bad_subscription_options_are_dropped_with_a_note() {
        let mut s = Subscription::new("s9".into(), "Odd".into(), "https://example.org/sub".into());
        s.user_agent = Some("bad\nagent".into());
        s.filter = Some("(open".into());
        let other = State { subs: vec![s], ..empty() };
        let (out, report) = restore(&empty(), read(&file(&other)).unwrap(), RestoreMode::Replace, false, ids()).unwrap();
        assert!(out.subs[0].user_agent.is_none() && out.subs[0].filter.is_none());
        assert_eq!(report.notes.len(), 2);
    }

    #[test]
    fn file_names_use_the_utc_date() {
        assert_eq!(stamp(0), "19700101-0000");
        assert_eq!(stamp(1_765_116_000_000), "20251207-1400");
        assert_eq!(stamp(951_782_400_000 + 23 * 3_600_000 + 59 * 60_000), "20000229-2359");
    }
}
