// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Which servers TunRay may move to on its own, by group and by the country sites see. A server the user picks is never
//! held to these rules. A name isn't proof of a country, so the country is read through a server before a move to it.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use vpn_core::model::Profile;
use vpn_core::{country, warp};
use vpn_ipc::ConnPhase;

use super::{Daemon, Failover, Inner, LastResult};

pub const FILE: &str = "countries.json";
/// The user's own country is read again after this long, and after a try that failed.
const HOME_AGAIN: Duration = Duration::from_secs(6 * 3600);
const HOME_RETRY: Duration = Duration::from_secs(300);
/// A server that turned out to be in the wrong country is left at most this often.
const LEAVE_AGAIN: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SwitchRules {
    /// "any", "own" (the group of the server the user picked) or "only" (`group_list`).
    pub groups: String,
    pub group_list: Vec<String>,
    /// "any", "same" (the country of the server the user picked) or "only" (`country_list`).
    pub countries: String,
    pub country_list: Vec<String>,
    /// Countries never moved to, whatever the rest says.
    pub avoid: Vec<String>,
    /// Never a server that shows sites the user's own country, as WARP does.
    pub avoid_home: bool,
    /// The user's country when they set it by hand. None: TunRay reads it.
    pub home: Option<String>,
}

impl Default for SwitchRules {
    fn default() -> Self {
        Self { groups: "any".into(), group_list: Vec::new(), countries: "any".into(), country_list: Vec::new(), avoid: Vec::new(), avoid_home: true, home: None }
    }
}

impl SwitchRules {
    pub fn check(&mut self) {
        if !["any", "own", "only"].contains(&self.groups.as_str()) {
            self.groups = "any".into();
        }
        if !["any", "same", "only"].contains(&self.countries.as_str()) {
            self.countries = "any".into();
        }
        for list in [&mut self.country_list, &mut self.avoid] {
            *list = list.iter().filter_map(|c| country::normal(c)).collect();
            list.sort();
            list.dedup();
        }
        self.group_list.sort();
        self.group_list.dedup();
        self.home = self.home.as_deref().and_then(country::normal);
    }

    /// Whether tests should read which country sites see through each server.
    pub fn wants_countries(&self, home: Option<&str>) -> bool {
        self.countries != "any" || !self.avoid.is_empty() || (self.avoid_home && home.is_some())
    }

    pub fn rename_group(&mut self, old: &str, new: &str) {
        self.group_list.iter_mut().filter(|g| *g == old).for_each(|g| *g = new.to_string());
    }
}

/// Countries learned from servers' own connections, by server id, and the user's own.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Countries {
    #[serde(serialize_with = "plain", deserialize_with = "shared")]
    servers: Arc<HashMap<String, String>>,
    home: Option<String>,
    /// The country of this PC's time zone, for networks that block the address `home` is read from.
    #[serde(skip)]
    zone: Option<String>,
    #[serde(skip)]
    unsaved: bool,
}

impl Countries {
    pub fn with_zone(mut self) -> Self {
        self.zone = if cfg!(test) { None } else { time_zone().as_deref().and_then(zone_country).map(String::from) };
        self
    }

    pub(super) fn read(&self, id: &str) -> Option<String> {
        self.servers.get(id).cloned()
    }

    pub(super) fn forget(&mut self, ids: &[&str]) {
        if ids.iter().any(|id| self.servers.contains_key(*id)) {
            Arc::make_mut(&mut self.servers).retain(|id, _| !ids.contains(&id.as_str()));
            self.unsaved = true;
        }
    }

    fn home(&self) -> Option<String> {
        self.home.clone().or_else(|| self.zone.clone())
    }
}

#[cfg(windows)]
fn time_zone() -> Option<String> {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE).open_subkey(r"SYSTEM\CurrentControlSet\Control\TimeZoneInformation").ok()?;
    key.get_value("TimeZoneKeyName").ok()
}

/// The IANA name, which /etc/localtime links to.
#[cfg(not(windows))]
fn time_zone() -> Option<String> {
    let link = std::fs::read_link("/etc/localtime").ok()?;
    Some(link.to_str()?.split_once("zoneinfo/")?.1.to_string())
}

/// Only time zones that belong to a single country, by their Windows and IANA names.
fn zone_country(zone: &str) -> Option<&'static str> {
    Some(match zone.trim_end_matches('\0') {
        "Iran Standard Time" | "Asia/Tehran" | "Iran" => "IR",
        "Russian Standard Time"
        | "Kaliningrad Standard Time"
        | "Ekaterinburg Standard Time"
        | "Omsk Standard Time"
        | "N. Central Asia Standard Time"
        | "Europe/Moscow"
        | "Europe/Kaliningrad"
        | "Europe/Samara"
        | "Europe/Volgograd"
        | "Asia/Yekaterinburg"
        | "Asia/Omsk"
        | "Asia/Novosibirsk"
        | "Asia/Krasnoyarsk"
        | "Asia/Irkutsk"
        | "Asia/Vladivostok" => "RU",
        "Belarus Standard Time" | "Europe/Minsk" => "BY",
        "Turkey Standard Time" | "Europe/Istanbul" => "TR",
        "Pakistan Standard Time" | "Asia/Karachi" => "PK",
        "Myanmar Standard Time" | "Asia/Yangon" => "MM",
        "Syria Standard Time" | "Asia/Damascus" => "SY",
        "Egypt Standard Time" | "Africa/Cairo" => "EG",
        "Venezuela Standard Time" | "America/Caracas" => "VE",
        _ => return None,
    })
}

fn plain<S: serde::Serializer>(m: &Arc<HashMap<String, String>>, s: S) -> Result<S::Ok, S::Error> {
    (**m).serialize(s)
}

fn shared<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Arc<HashMap<String, String>>, D::Error> {
    HashMap::deserialize(d).map(Arc::new)
}

/// A server TunRay moved to on its own, and the one the user had picked before it, if any.
#[derive(Debug, Clone)]
pub struct Auto {
    at: String,
    chosen: Option<Profile>,
}

/// The rules, ready to be asked about servers.
#[derive(Debug, Clone)]
pub struct Judge {
    rules: SwitchRules,
    /// The user's own country, when known.
    home: Option<String>,
    known: Arc<HashMap<String, String>>,
    /// The group and country "own" and "same" mean. None when nothing was connected.
    from: Option<(String, Option<String>)>,
    /// The user picked a server in their own country, so staying there is what they want.
    home_is_fine: bool,
    /// The country WARP comes out in when it isn't the user's own.
    warp: Option<String>,
}

fn is_warp(p: &Profile) -> bool {
    warp::Options::of(p).is_some()
}

/// The group as the window shows it.
fn group_of(p: &Profile) -> &str {
    if p.group.is_empty() { "Imported" } else { &p.group }
}

impl Judge {
    #[cfg(test)]
    fn new(rules: SwitchRules, c: &Countries, chosen: Option<&Profile>, from: Option<&Profile>) -> Self {
        Self::with_warp(rules, c, chosen, from, None)
    }

    fn with_warp(rules: SwitchRules, c: &Countries, chosen: Option<&Profile>, from: Option<&Profile>, warp: Option<String>) -> Self {
        let home = rules.home.clone().or_else(|| c.home());
        let mut j = Self { rules, home, known: c.servers.clone(), from: None, home_is_fine: false, warp };
        j.from = from.map(|p| (group_of(p).to_string(), j.country(p)));
        j.home_is_fine = chosen.is_some_and(|p| j.stays_home(p) || (j.home.is_some() && j.country(p) == j.home));
        j
    }

    /// WARP that comes out in the user's own country.
    fn stays_home(&self, p: &Profile) -> bool {
        self.warp.is_none() && is_warp(p)
    }

    /// The country read through a server, for the window.
    pub fn read(&self, p: &Profile) -> Option<String> {
        self.known.get(&p.id).cloned()
    }

    /// The country read through a server before, or else the one its name gives. WARP keeps the user's own.
    fn country(&self, p: &Profile) -> Option<String> {
        if is_warp(p) {
            if self.warp.is_some() {
                return self.warp.clone();
            }
            return self.known.get(&p.id).cloned().or_else(|| self.home.clone());
        }
        self.known.get(&p.id).cloned().or_else(|| country::named(&p.name))
    }

    fn guards_home(&self) -> bool {
        self.rules.avoid_home && !self.home_is_fine
    }

    fn group_ok(&self, p: &Profile) -> bool {
        match self.rules.groups.as_str() {
            "own" => self.from.as_ref().is_none_or(|(g, _)| g == group_of(p)),
            "only" => self.rules.group_list.iter().any(|g| g == group_of(p)),
            _ => true,
        }
    }

    /// The rules only a known country can satisfy.
    fn needs_country(&self) -> bool {
        (self.rules.countries == "same" && self.from.is_some()) || self.rules.countries == "only" || !self.rules.avoid.is_empty()
    }

    fn country_ok(&self, code: &str) -> bool {
        let home = self.guards_home() && self.home.as_deref() == Some(code);
        let listed = match self.rules.countries.as_str() {
            "same" => self.from.as_ref().is_none_or(|(_, c)| c.as_deref() == Some(code)),
            "only" => self.rules.country_list.iter().any(|c| c == code),
            _ => true,
        };
        listed && !home && !self.rules.avoid.iter().any(|c| c == code)
    }

    /// Whether a server is worth testing: nothing known about it breaks a rule.
    pub fn may_try(&self, p: &Profile) -> bool {
        self.group_ok(p) && !(self.stays_home(p) && self.guards_home()) && self.country(p).is_none_or(|c| self.country_ok(&c))
    }

    /// Whether to move to a server, with the country its test just read. One that couldn't be read passes only when no
    /// rule depends on it.
    pub fn passes(&self, p: &Profile, read: Option<&str>) -> bool {
        if !self.group_ok(p) || (self.stays_home(p) && self.guards_home()) {
            return false;
        }
        // Tested over another connection, WARP shows that connection's country.
        let code = if is_warp(p) { self.country(p) } else { read.map(String::from).or_else(|| self.known.get(&p.id).cloned()) };
        match code {
            Some(c) => self.country_ok(&c),
            None => !self.needs_country() && !(self.guards_home() && self.home.is_some()),
        }
    }

    /// Whether to offer a server as TunRay's own pick. Its name counts, and with only the user's own country ruled out,
    /// a server nothing is known about does too: its country is read right after the connect.
    pub fn likely(&self, p: &Profile) -> bool {
        self.may_try(p) && (!self.needs_country() || self.country(p).is_some())
    }

    /// Whether to move to a server that can't be tested first, as while the kill switch blocks traffic.
    pub fn untested(&self, p: &Profile) -> bool {
        self.likely(p) && (self.country(p).is_some() || !self.guards_home() || self.home.is_none())
    }
}

impl Daemon {
    fn countries(&self) -> std::sync::MutexGuard<'_, Countries> {
        self.countries.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn auto(&self) -> std::sync::MutexGuard<'_, Option<Auto>> {
        self.auto.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The server the user picked, behind the moves TunRay made since.
    fn chosen_behind(&self, p: &Profile) -> Option<Profile> {
        match self.auto().as_ref().filter(|a| a.at == p.id) {
            Some(a) => a.chosen.clone(),
            None => Some(p.clone()),
        }
    }

    /// The rules for a move away from `from`, or for a first pick without it.
    pub(super) fn judge(&self, inner: &Inner, from: Option<&Profile>) -> Judge {
        let chosen = from.and_then(|p| self.chosen_behind(p));
        let mut j = Judge::with_warp(inner.settings.switching.clone(), &self.countries(), chosen.as_ref(), chosen.as_ref().or(from), inner.warp_country().map(String::from));
        // A list with nothing but servers in the user's own country leaves no other choice.
        j.home_is_fine |= inner.profiles.iter().all(|p| j.stays_home(p) || (j.home.is_some() && j.country(p) == j.home));
        j
    }

    /// The address a test reads countries from, when a rule needs them. A phone always does, for the flags in its list.
    pub(super) fn country_url(&self, inner: &Inner) -> Option<String> {
        let url = if cfg!(test) { "http://trace.test/cdn-cgi/trace" } else { warp::TRACE_URL };
        (cfg!(target_os = "android") || inner.settings.switching.wants_countries(self.home_country(inner).as_deref())).then(|| url.into())
    }

    /// TunRay moved the connection on its own, or picked its first server when `from` is None.
    pub(super) fn note_auto(&self, from: Option<&Profile>, to: &str) {
        let chosen = from.and_then(|p| self.chosen_behind(p));
        // Back on the server the user picked.
        let back = chosen.as_ref().is_some_and(|c| c.id == to);
        *self.auto() = (!back).then(|| Auto { at: to.to_string(), chosen });
    }

    pub(super) fn forget_auto(&self) {
        *self.auto() = None;
    }

    pub(super) fn home_country(&self, inner: &Inner) -> Option<String> {
        inner.settings.switching.home.clone().or_else(|| self.countries().home())
    }

    pub(super) fn learn_country(&self, id: &str, code: &str) {
        let mut c = self.countries();
        if country::valid(code) && c.servers.get(id).is_none_or(|k| k != code) {
            Arc::make_mut(&mut c.servers).insert(id.to_string(), code.to_string());
            c.unsaved = true;
        }
    }

    /// Keeps the country a test read, and returns it. WARP's depends on the connection it was tested over, so it says
    /// nothing where another VPN may carry the test. On a phone the tests always go around the VPN.
    pub(super) async fn learn_tested(&self, r: &vpn_core::tester::TestResult) -> Option<String> {
        let code = r.country.as_ref().filter(|c| country::valid(c))?;
        if !cfg!(target_os = "android") && self.inner.lock().await.profiles.iter().any(|p| p.id == r.id && is_warp(p)) {
            return None;
        }
        self.learn_country(&r.id, code);
        Some(code.clone())
    }

    fn learn_home(&self, code: &str) -> bool {
        let mut c = self.countries();
        if !country::valid(code) || c.home.as_deref() == Some(code) {
            return false;
        }
        c.home = Some(code.to_string());
        c.unsaved = true;
        true
    }

    /// Called once a second. Reads the user's own country over the direct connection when a rule needs it, and saves
    /// what was learned.
    pub(super) async fn watch_countries(self: &Arc<Self>) {
        {
            let inner = self.inner.lock().await;
            let mut c = self.countries();
            if std::mem::take(&mut c.unsaved) {
                if c.servers.keys().any(|id| !inner.profiles.iter().any(|p| &p.id == id)) {
                    Arc::make_mut(&mut c.servers).retain(|id, _| inner.profiles.iter().any(|p| &p.id == id));
                }
                if let Ok(bytes) = serde_json::to_vec(&*c)
                    && let Err(e) = self.store.save(FILE, &bytes)
                {
                    tracing::warn!("{FILE} not saved: {e:?}");
                }
            }
        }
        if self.home_due.lock().map_or(true, |d| d.is_some_and(|t| Instant::now() < t)) || !self.reads_directly().await {
            return;
        }
        if let Ok(mut d) = self.home_due.lock() {
            *d = Some(Instant::now() + HOME_RETRY);
        }
        let me = self.clone();
        tokio::spawn(async move {
            let asked = me.conn_gen.load(SeqCst);
            let read = warp::trace(None).await;
            // A connect meanwhile may have carried the request through a server.
            if me.conn_gen.load(SeqCst) != asked || !me.reads_directly().await {
                return;
            }
            let Some(code) = read.ok().filter(|(_, warp)| !warp).and_then(|(e, _)| e.country) else { return };
            if let Ok(mut d) = me.home_due.lock() {
                *d = Some(Instant::now() + HOME_AGAIN);
            }
            if me.learn_home(&code) {
                me.broadcast_state().await;
            }
        });
    }

    /// The PC joined another network, so its country is read again.
    pub(super) fn reread_home(&self) {
        if let Ok(mut d) = self.home_due.lock() {
            *d = None;
        }
    }

    /// The user's own country is wanted, and a request made now leaves the PC without any VPN.
    async fn reads_directly(&self) -> bool {
        let inner = self.inner.lock().await;
        let s = &inner.settings.switching;
        s.avoid_home && s.home.is_none() && inner.vpn.is_none() && inner.phase != ConnPhase::Connecting && !self.blocked.load(SeqCst) && !inner.conflicts.iter().any(|c| c.kind == "vpn_adapter")
    }

    /// The country sites see through the live server was read. When TunRay picked that server and the country breaks the
    /// rules, it looks for another one.
    pub(super) async fn country_seen(self: &Arc<Self>, id: &str, code: &str) {
        let (wrong, live) = {
            let inner = self.inner.lock().await;
            let Some(live) = inner.session.as_ref().map(|s| s.profile.clone()).or_else(|| inner.vpn.as_ref().map(|v| v.0.clone())).filter(|p| p.id == id) else { return };
            self.learn_country(id, code);
            let picked = self.auto().as_ref().is_some_and(|a| a.at == id);
            (picked && inner.settings.auto_switch && !self.judge(&inner, Some(&live)).passes(&live, Some(code)), live)
        };
        if !wrong || self.left_at.lock().map_or(true, |t| t.is_some_and(|t: Instant| t.elapsed() < LEAVE_AGAIN)) || self.recovering.swap(true, SeqCst) {
            return;
        }
        if let Ok(mut t) = self.left_at.lock() {
            *t = Some(Instant::now());
        }
        let me = self.clone();
        tokio::spawn(async move {
            me.push_log("info", "app", format!("{} shows sites a country the switching rules leave out, so TunRay is looking for another server", live.name));
            let r = me.race("", false, true).await;
            me.recovering.store(false, SeqCst);
            if matches!(r, Failover::Down) {
                me.notice_full(
                    "warning",
                    format!("{} doesn't fit your switching rules", live.name),
                    Some("No other server that fits them answered, so TunRay stays on it.".into()),
                    Some("rules_unmet"),
                    Some(live.name.clone()),
                    None,
                );
            }
        });
    }

    /// Servers a recovery may test, and how many that worked in their last test the rules leave out.
    pub(super) fn allowed(&self, inner: &Inner, judge: &Judge, current: &str) -> (Vec<Profile>, usize) {
        let (yes, no): (Vec<&Profile>, Vec<&Profile>) = inner.profiles.iter().filter(|p| p.id != current).partition(|p| judge.may_try(p));
        let worked = no.iter().filter(|p| matches!(inner.results.get(&p.id).and_then(|r| r.real.as_ref()), Some(LastResult::Ok { .. }))).count();
        let mut yes: Vec<Profile> = yes.into_iter().cloned().collect();
        inner.by_way(&mut yes);
        (yes, worked)
    }

    /// Whether the rules let a recovery end on WARP, so looking for a way into it is worth it.
    pub(super) fn warp_allowed(&self, inner: &Inner, live: Option<&Profile>) -> bool {
        let judge = self.judge(inner, live);
        live.is_some_and(is_warp) || inner.profiles.iter().filter(|p| is_warp(p)).any(|p| judge.may_try(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(name: &str, group: &str) -> Profile {
        let mut p = vpn_core::parse::parse_link(&format!("socks://127.0.0.1:1080#{name}")).unwrap();
        (p.id, p.group) = (name.into(), group.into());
        p
    }

    fn countries(home: Option<&str>, known: &[(&str, &str)]) -> Countries {
        Countries { servers: Arc::new(known.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()), home: home.map(String::from), ..Default::default() }
    }

    #[test]
    fn the_users_own_country_is_left_out_unless_they_picked_it() {
        let (de, ir) = (server("a", "g"), server("b", "g"));
        let c = countries(Some("IR"), &[("a", "DE"), ("b", "IR")]);
        let j = Judge::new(SwitchRules::default(), &c, Some(&de), Some(&de));
        assert!(!j.may_try(&ir) && !j.passes(&ir, Some("IR")));
        let new = server("c", "h");
        assert!(j.may_try(&new) && j.likely(&new));
        assert!(j.passes(&new, Some("FR")));
        assert!(!j.passes(&new, Some("IR")), "the country read just now decides, whatever the name says");
        assert!(!j.passes(&new, None), "a country that can't be read could be the user's own");
        let j = Judge::new(SwitchRules::default(), &c, Some(&ir), Some(&ir));
        assert!(j.passes(&new, Some("IR")), "the user was in their own country already");
        let j = Judge::new(SwitchRules::default(), &c, None, Some(&ir));
        assert!(!j.passes(&new, Some("IR")), "TunRay had picked that one");
        let j = Judge::new(SwitchRules::default(), &countries(None, &[]), Some(&de), Some(&de));
        assert!(j.passes(&new, None), "without a known own country there's nothing to compare");
        let off = SwitchRules { avoid_home: false, ..Default::default() };
        assert!(Judge::new(off, &c, Some(&de), Some(&de)).passes(&ir, None));
    }

    #[test]
    fn countries_and_groups_narrow_it_down() {
        let (de, same, fr) = (server("a", "g"), server("b", "g"), server("c", "h"));
        let c = countries(Some("IR"), &[("a", "DE")]);
        let with = |r: SwitchRules| Judge::new(r, &c, Some(&de), Some(&de));
        let j = with(SwitchRules { countries: "same".into(), ..Default::default() });
        assert!(j.passes(&same, Some("DE")) && !j.passes(&same, Some("NL")) && !j.passes(&same, None));
        assert!(j.may_try(&same) && !j.likely(&same), "it has to be tested first");
        let j = with(SwitchRules { countries: "only".into(), country_list: vec!["FR".into()], ..Default::default() });
        assert!(j.passes(&fr, Some("FR")) && !j.passes(&same, Some("DE")));
        let j = with(SwitchRules { avoid: vec!["US".into()], avoid_home: false, ..Default::default() });
        assert!(j.passes(&fr, Some("FR")) && !j.passes(&fr, Some("US")) && !j.passes(&fr, None));
        let j = with(SwitchRules::default());
        assert!(!j.untested(&fr) && j.untested(&server("🇫🇷 1", "h")) && !j.untested(&server("🇮🇷 1", "h")), "blind moves need some sign of the country");
        let j = with(SwitchRules { groups: "own".into(), ..Default::default() });
        assert!(j.may_try(&same) && !j.may_try(&fr) && !j.passes(&fr, Some("FR")));
        let j = with(SwitchRules { groups: "only".into(), group_list: vec!["h".into()], ..Default::default() });
        assert!(!j.may_try(&same) && j.may_try(&fr));
    }

    #[test]
    fn warp_counts_as_the_users_own_country() {
        let de = server("a", "g");
        let j = Judge::new(SwitchRules::default(), &countries(None, &[]), Some(&de), Some(&de));
        let keys = warp::Keys { private_key: "a".into(), public_key: "AQID".into(), address: vec!["172.16.0.2/32".into()], reserved: vec![1, 2, 3] };
        let w = warp::profile(&keys, "WARP", &warp::Options { http2: true, ..Default::default() });
        assert!(!j.may_try(&w) && !j.passes(&w, Some("DE")), "a test over another connection shows that one's country");
        let j = Judge::new(SwitchRules::default(), &countries(None, &[]), Some(&w), Some(&w));
        assert!(j.may_try(&w), "the user picked WARP");
    }

    #[test]
    fn settings_from_a_file_are_put_in_order() {
        let mut r = SwitchRules { groups: "x".into(), countries: "y".into(), country_list: vec!["uk".into(), "GB".into(), "??".into()], home: Some("ir".into()), ..Default::default() };
        r.check();
        assert_eq!((r.groups.as_str(), r.countries.as_str(), r.country_list, r.home.as_deref()), ("any", "any", vec!["GB".to_string()], Some("IR")));
        let old: SwitchRules = serde_json::from_str("{}").unwrap();
        assert_eq!(old, SwitchRules::default());
    }
}
