//! User routing: rules that send sites through the proxy, directly, or nowhere, plus the
//! matcher that tells the Activity page which rule a connection hit.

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
    /// or an IP range such as `10.0.0.0/8`.
    #[serde(rename = "match")]
    pub matcher: String,
    pub action: Action,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Set when the rule came from a preset, so the UI can group and explain it.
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
    /// Everything through the proxy; rules are kept but not applied.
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

/// Presets that need no downloaded rule files. Country presets match the country's own domain,
/// which is honest about what they cover: sites under .ir, .cn or .ru, not every local service.
pub const PRESETS: &[Preset] = &[
    Preset {
        id: "iran",
        name: "Iranian sites go direct",
        description: "Sites ending in .ir, and large Iranian sites on other domains such as Digikala and Aparat, skip the proxy, so local banking, shopping and government sites work.",
        matchers: &[
            "domain:ir",
            "domain:digikala.com",
            "domain:dkstatic.com",
            "domain:digistyle.com",
            "domain:aparat.com",
            "domain:filimo.com",
            "domain:telewebion.com",
            "domain:varzesh3.com",
            "domain:torob.com",
            "domain:sheypoor.com",
            "domain:eitaa.com",
            "domain:bale.ai",
            "domain:tasnimnews.com",
            "domain:arvancloud.com",
        ],
        action: Action::Direct,
    },
    Preset { id: "china", name: "Chinese sites go direct", description: "Sites ending in .cn skip the proxy.", matchers: &["domain:cn"], action: Action::Direct },
    Preset { id: "russia", name: "Russian sites go direct", description: "Sites ending in .ru and .рф skip the proxy.", matchers: &["domain:ru", "domain:xn--p1ai"], action: Action::Direct },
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
}

/// Turns what a person types into a matcher: `example.com` becomes `domain:example.com`,
/// `1.2.3.4` becomes `1.2.3.4/32`. Matchers that already have a prefix are checked and kept.
pub fn normalize(input: &str) -> Result<String, RuleError> {
    let raw = input.trim().trim_end_matches('.').to_lowercase();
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

/// True when the matcher covers this host (a domain name or an IP address).
pub fn matches(matcher: &str, host: &str) -> bool {
    let host = host.trim_end_matches('.').to_lowercase();
    if let Ok(ip) = host.trim_matches(['[', ']']).parse::<IpAddr>() {
        return matcher.contains('/') && ip_in(ip, matcher);
    }
    match matcher.split_once(':') {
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
            let Some(on) = self.rules.iter().find(|r| r.preset.as_deref() == Some(p.id)).map(|r| r.enabled) else { continue };
            for m in p.matchers {
                if !self.rules.iter().any(|r| r.preset.as_deref() == Some(p.id) && r.matcher == *m) {
                    self.rules.push(Rule { id: format!("{}-{m}", p.id), matcher: (*m).to_string(), action: p.action, enabled: on, preset: Some(p.id.to_string()) });
                }
            }
        }
    }

    fn active(&self) -> impl Iterator<Item = &Rule> {
        self.rules.iter().filter(move |r| r.enabled && self.mode == Mode::Rules)
    }

    /// The first enabled rule that covers this host, the same order Xray uses.
    pub fn matching(&self, host: &str) -> Option<&Rule> {
        self.active().find(|r| matches(&r.matcher, host))
    }

    /// Xray routing rules for the user's rules, in order. Loopback and private ranges are added
    /// by the config itself, ahead of these.
    pub fn xray_rules(&self) -> Vec<Value> {
        self.active()
            .map(|r| {
                let key = if r.matcher.contains('/') && !r.matcher.contains(':') { "ip" } else { "domain" };
                json!({ "type": "field", key: [r.matcher], "outboundTag": r.action.outbound() })
            })
            .collect()
    }
}
