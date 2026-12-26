// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

pub mod sites;

use std::borrow::Cow;
use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    #[default]
    Proxy,
    Direct,
    Block,
}

impl Action {
    pub fn outbound(self) -> &'static str {
        match self {
            Action::Proxy => "proxy",
            Action::Direct => "direct",
            Action::Block => "block",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    /// Xray-style matcher: `domain:example.com` (the site and its subdomains), `full:`, `keyword:`,
    /// an IP range such as `10.0.0.0/8`, or `process:Telegram.exe` for everything one app sends.
    #[serde(rename = "match")]
    pub matcher: String,
    pub action: Action,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub preset: Option<String>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Rules first, everything else through the proxy.
    #[default]
    Rules,
    /// Everything through the proxy. Rules are kept but not applied.
    Global,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Routing {
    pub mode: Mode,
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub matchers: &'static [&'static str],
    pub action: Action,
}

/// Presets that need no rule files.
pub const PRESETS: &[Preset] = &[
    Preset {
        id: "iran",
        name: "Iranian sites go direct",
        description: "Sites ending in .ir and .ایران, and Iranian sites on other domains such as Digikala, Aparat and Snapp, skip the proxy, so local banking, shopping and government sites work.",
        matchers: sites::IRAN,
        action: Action::Direct,
    },
    Preset {
        id: "china",
        name: "Chinese sites go direct",
        description: "Sites ending in .cn, and large Chinese services on other domains such as WeChat, Taobao and Bilibili, skip the proxy.",
        matchers: sites::CHINA,
        action: Action::Direct,
    },
    Preset {
        id: "russia",
        name: "Russian sites go direct",
        description: "Sites ending in .ru, .su and .рф, and large Russian services on other domains such as VK, Yandex and Ozon, skip the proxy.",
        matchers: sites::RUSSIA,
        action: Action::Direct,
    },
    Preset {
        id: "ads",
        name: "Block common ad and tracking hosts",
        description: "A short built-in list of the largest ad and tracking networks.",
        matchers: &[
            "domain:doubleclick.net",
            "domain:googlesyndication.com",
            "domain:googleadservices.com",
            "domain:adservice.google.com",
            "domain:scorecardresearch.com",
            "domain:adnxs.com",
            "domain:taboola.com",
            "domain:outbrain.com",
            "domain:criteo.com",
            "domain:criteo.net",
        ],
        action: Action::Block,
    },
];

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum RuleError {
    #[error("Enter a site such as example.com, or an IP range such as 10.0.0.0/8")]
    Empty,
    #[error("“{0}” isn't a site name or IP range this app understands")]
    Invalid(String),
    #[error("“{0}” isn't an app name TunRay can use. Pick the app's .exe file, for example Telegram.exe")]
    InvalidApp(String),
}

/// An app's file name (`Telegram.exe`) or full path. Xray compares names exactly, so the case is kept as given.
fn app_matcher(value: &str) -> Result<String, RuleError> {
    let v = value.trim().trim_matches('"');
    let ok = !v.is_empty() && v.len() <= 260 && !v.chars().any(|c| c.is_control() || matches!(c, '*' | '?' | '"' | '<' | '>' | '|'));
    if ok { Ok(format!("process:{v}")) } else { Err(RuleError::InvalidApp(value.trim().to_string())) }
}

pub fn is_app(matcher: &str) -> bool {
    matcher.starts_with("process:")
}

/// Turns what a person types into a matcher: `example.com` becomes `domain:example.com`,
/// `1.2.3.4` becomes `1.2.3.4/32`. Matchers that already have a prefix are checked and kept.
pub fn normalize(input: &str) -> Result<String, RuleError> {
    let trimmed = input.trim();
    if let Some(app) = trimmed.strip_prefix("process:") {
        return app_matcher(app);
    }
    if trimmed.trim_matches('"').to_ascii_lowercase().ends_with(".exe") {
        return app_matcher(trimmed);
    }
    let raw = trimmed.trim_end_matches('.').to_lowercase();
    if raw.is_empty() {
        return Err(RuleError::Empty);
    }
    let bad = || RuleError::Invalid(input.trim().to_string());
    if let Some((kind, value)) = raw.split_once(':')
        && ["domain", "full", "keyword"].contains(&kind)
    {
        return if valid_host(value) || (kind == "keyword" && !value.is_empty() && !value.contains(char::is_whitespace)) { Ok(format!("{kind}:{value}")) } else { Err(bad()) };
    }
    let stripped = raw.strip_prefix("https://").or_else(|| raw.strip_prefix("http://")).unwrap_or(&raw);
    if let Some((ip, prefix)) = stripped.split_once('/')
        && let Ok(ip) = ip.parse::<IpAddr>()
    {
        let max = if ip.is_ipv4() { 32 } else { 128 };
        let p: u8 = prefix.parse().map_err(|_| bad())?;
        return if p <= max { Ok(format!("{ip}/{p}")) } else { Err(bad()) };
    }
    if let Ok(ip) = stripped.parse::<IpAddr>() {
        return Ok(format!("{ip}/{}", if ip.is_ipv4() { 32 } else { 128 }));
    }
    let host = stripped.split(['/', '?', '#']).next().unwrap_or_default();
    let host = host.rsplit_once(':').filter(|(_, port)| port.chars().all(|c| c.is_ascii_digit())).map(|(h, _)| h).unwrap_or(host);
    let host = host.strip_prefix("*.").unwrap_or(host);
    if valid_host(host) { Ok(format!("domain:{host}")) } else { Err(bad()) }
}

/// The form a site name has in a connection: `ایران.ایران` travels as `xn--mgba3a4f16a.xn--mgba3a4f16a`.
fn wire_host(h: &str) -> Cow<'_, str> {
    if h.is_ascii() {
        return Cow::Borrowed(h);
    }
    match url::Host::parse(h) {
        Ok(url::Host::Domain(d)) => Cow::Owned(d),
        _ => Cow::Borrowed(h),
    }
}

/// A matcher as Xray needs it. The rule itself keeps the spelling the person typed.
fn wire_matcher(m: &str) -> Cow<'_, str> {
    match m.split_once(':') {
        Some((kind @ ("domain" | "full"), h)) if !h.is_ascii() => Cow::Owned(format!("{kind}:{}", wire_host(h))),
        _ => Cow::Borrowed(m),
    }
}

fn valid_host(h: &str) -> bool {
    !h.is_empty() && h.len() <= 253 && h.split('.').all(|l| !l.is_empty() && l.len() <= 63 && l.chars().all(|c| c.is_alphanumeric() || c == '-') && !l.starts_with('-'))
}

fn ip_in(ip: IpAddr, cidr: &str) -> bool {
    let Some((net, prefix)) = cidr.split_once('/') else { return false };
    let (Ok(net), Ok(prefix)) = (net.parse::<IpAddr>(), prefix.parse::<u32>()) else { return false };
    match (ip, net) {
        (IpAddr::V4(a), IpAddr::V4(b)) if prefix <= 32 => {
            let mask = if prefix == 0 { 0 } else { u32::MAX << (32 - prefix) };
            u32::from(a) & mask == u32::from(b) & mask
        }
        (IpAddr::V6(a), IpAddr::V6(b)) if prefix <= 128 => {
            let mask = if prefix == 0 { 0 } else { u128::MAX << (128 - prefix) };
            u128::from(a) & mask == u128::from(b) & mask
        }
        _ => false,
    }
}

pub fn matches(matcher: &str, host: &str) -> bool {
    // App rules depend on who sent the traffic, not where it goes.
    if is_app(matcher) {
        return false;
    }
    let host = host.trim_end_matches('.').to_lowercase();
    let host = wire_host(&host);
    if let Ok(ip) = host.trim_matches(['[', ']']).parse::<IpAddr>() {
        return matcher.contains('/') && ip_in(ip, matcher);
    }
    match wire_matcher(matcher).split_once(':') {
        Some(("domain", d)) => host == d || host.ends_with(&format!(".{d}")),
        Some(("full", d)) => host == d,
        Some(("keyword", k)) => host.contains(k),
        _ => false,
    }
}

impl Routing {
    /// Brings rules from a preset up to date when the preset gained sites in a newer version.
    pub fn refresh_presets(&mut self) {
        for p in PRESETS {
            let ours = |r: &Rule| r.preset.as_deref() == Some(p.id);
            let Some(last) = self.rules.iter().rposition(ours) else { continue };
            let on = self.rules[last].enabled;
            let have: std::collections::HashSet<&str> = self.rules.iter().filter(|r| ours(r)).map(|r| r.matcher.as_str()).collect();
            let new: Vec<Rule> = p
                .matchers
                .iter()
                .filter(|m| !have.contains(**m))
                .map(|m| Rule { id: format!("{}-{m}", p.id), matcher: (*m).to_string(), action: p.action, enabled: on, preset: Some(p.id.to_string()) })
                .collect();
            // Next to the preset's other rules, so rules after it keep their place.
            self.rules.splice(last + 1..last + 1, new);
        }
    }

    fn active(&self) -> impl Iterator<Item = &Rule> {
        self.rules.iter().filter(move |r| r.enabled && self.mode == Mode::Rules)
    }

    /// The first enabled rule that covers this host, in the order Xray uses.
    pub fn matching(&self, host: &str) -> Option<&Rule> {
        self.active().find(|r| matches(&r.matcher, host))
    }

    /// How many rules are on, with a preset counted as one.
    pub fn count(&self) -> usize {
        let on = || self.rules.iter().filter(|r| r.enabled);
        on().filter(|r| r.preset.is_none()).count() + on().filter_map(|r| r.preset.as_deref()).collect::<std::collections::HashSet<_>>().len()
    }

    /// Xray routing rules for the user's rules, in order. A preset's neighbouring sites share one rule. Loopback and private ranges are added
    /// by the config itself, ahead of these.
    pub fn xray_rules(&self) -> Vec<Value> {
        let mut out: Vec<Value> = Vec::new();
        let mut last: Option<(&str, &str, Action)> = None;
        for r in self.active() {
            let (key, value) = match r.matcher.strip_prefix("process:") {
                Some(app) => ("process", Cow::Borrowed(app)),
                None if r.matcher.split_once('/').is_some_and(|(ip, _)| ip.parse::<IpAddr>().is_ok()) => ("ip", Cow::Borrowed(r.matcher.as_str())),
                None => ("domain", wire_matcher(&r.matcher)),
            };
            let run = r.preset.as_deref().map(|p| (p, key, r.action));
            if run.is_some()
                && run == last
                && let Some(list) = out.last_mut().and_then(|v| v[key].as_array_mut())
            {
                list.push(json!(value));
                continue;
            }
            last = run;
            out.push(json!({ "type": "field", key: [value], "outboundTag": r.action.outbound() }));
        }
        out
    }
}
