// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

mod link;
pub mod ovpn;

use std::time::Duration;

pub(crate) use link::parse_http_proxy;
pub use link::{LinkError, clean_name, decode_b64, parse_link};

use crate::model::Profile;

#[derive(Debug, Clone, PartialEq)]
pub struct Skipped {
    pub line: usize,
    pub scheme: String,
    pub reason: String,
}

#[derive(Debug, Default)]
pub struct ImportReport {
    pub profiles: Vec<Profile>,
    pub skipped: Vec<Skipped>,
    pub duplicates: usize,
    /// Subscription addresses another app keeps, as (name, url), so they keep updating here.
    pub subscriptions: Vec<(String, String)>,
    /// Things left out that aren't whole servers, such as OpenVPN options dropped for safety.
    pub notes: Vec<String>,
}

pub(crate) fn scheme_of(line: &str) -> String {
    line.split("://").next().filter(|s| s.len() < 16).unwrap_or("?").to_ascii_lowercase()
}

/// The subscription inside an "open in app" link from a provider's page, as (name, address):
/// `hiddify://import/<address>#Name`, `clash://install-config?url=<address>&name=Name` and the like.
pub fn import_link(line: &str) -> Option<(String, String)> {
    let (scheme, rest) = line.trim().split_once("://")?;
    if scheme.is_empty() || !scheme.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b)) || scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let (rest, fragment) = rest.split_once('#').map_or((rest, None), |(r, f)| (r, Some(f)));
    let text = |s: &str| percent_encoding::percent_decode_str(s).decode_utf8_lossy().into_owned();
    let (address, name) = if let Some(address) = rest.strip_prefix("import/") {
        (if address.contains("://") { address.to_string() } else { text(address) }, None)
    } else {
        let (action, query) = rest.split_once('?')?;
        if !["install-config", "install-sub", "import-remote-profile"].contains(&action.trim_end_matches('/')) {
            return None;
        }
        let get = |k: &str| url::form_urlencoded::parse(query.as_bytes()).find(|(q, _)| q == k).map(|(_, v)| v.into_owned());
        (get("url")?, get("name"))
    };
    let url = url::Url::parse(address.trim()).ok().filter(|u| matches!(u.scheme(), "http" | "https") && u.has_host())?;
    let name = clean_name(&fragment.map(text).or(name).unwrap_or_default());
    let name = if name.is_empty() { url.host_str()?.to_string() } else { name };
    Some((name, address.trim().to_string()))
}

pub fn import_text(input: &str) -> ImportReport {
    let text = input.trim();
    if let Some(r) = crate::apps::detect_text(text) {
        return r;
    }
    if ovpn::looks_like_ovpn(text) {
        return import_ovpn(text, None);
    }
    let body = if text.contains("://") { text.to_string() } else { decode_b64(text).and_then(|b| String::from_utf8(b).ok()).unwrap_or_else(|| text.to_string()) };
    let mut report = ImportReport::default();
    let mut seen = std::collections::HashSet::new();
    for (i, line) in body.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        if let Some(sub) = import_link(line) {
            if report.subscriptions.contains(&sub) {
                report.duplicates += 1;
            } else {
                report.subscriptions.push(sub);
            }
            continue;
        }
        match parse_link(line) {
            Ok(p) => {
                if seen.insert(p.id.clone()) {
                    report.profiles.push(p);
                } else {
                    report.duplicates += 1;
                }
            }
            Err(e) => report.skipped.push(Skipped { line: i + 1, scheme: scheme_of(line), reason: e.to_string() }),
        }
    }
    report
}

/// One OpenVPN config as an import report, so it goes through the same path as links.
pub fn import_ovpn(text: &str, name: Option<&str>) -> ImportReport {
    import_ovpn_with(text, name, &[])
}

/// One OpenVPN config with the certificate and key files picked together with it.
pub fn import_ovpn_with(text: &str, name: Option<&str>, files: &[ovpn::OvpnFile]) -> ImportReport {
    let mut report = ImportReport::default();
    match ovpn::parse_ovpn_with(text, name, files) {
        Ok(o) => {
            report.notes = o.dropped;
            report.profiles.push(o.profile);
        }
        Err(e) => report.skipped.push(Skipped { line: 1, scheme: "openvpn".into(), reason: e.to_string() }),
    }
    report
}

pub async fn fetch_subscription(url: &str, proxy: Option<&str>) -> anyhow::Result<String> {
    Ok(fetch_subscription_meta(url, proxy, None, None).await?.0)
}

/// What subscriptions are downloaded as, unless the user set another User-Agent for one.
pub const SUB_USER_AGENT: &str = concat!("TunRay/", env!("CARGO_PKG_VERSION"), " (v2rayN-compatible)");

/// Provider headers as 3x-ui, Marzban, Remnawave and most panels send them. Every field is optional.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SubMeta {
    pub upload: Option<u64>,
    pub download: Option<u64>,
    /// Total traffic allowed, in bytes. 0 or missing means unlimited.
    pub total: Option<u64>,
    /// Unix seconds. 0 or missing means it doesn't expire.
    pub expire: Option<u64>,
    pub title: Option<String>,
    pub update_hours: Option<u32>,
    pub support_url: Option<String>,
    pub web_page_url: Option<String>,
}

impl SubMeta {
    pub fn from_headers(get: impl Fn(&str) -> Option<String>) -> Self {
        let mut m = SubMeta::default();
        if let Some(info) = get("subscription-userinfo") {
            for part in info.split(';') {
                let Some((k, v)) = part.split_once('=') else { continue };
                let v = v.trim().parse::<f64>().ok().filter(|v| *v >= 0.0).map(|v| v as u64);
                match k.trim().to_ascii_lowercase().as_str() {
                    "upload" => m.upload = v,
                    "download" => m.download = v,
                    "total" => m.total = v.filter(|v| *v > 0),
                    "expire" => m.expire = v.filter(|v| *v > 0),
                    _ => {}
                }
            }
        }
        m.title = get("profile-title").map(|t| decode_title(&t)).filter(|t| !t.is_empty() && t.chars().count() <= 80);
        m.update_hours = get("profile-update-interval").and_then(|v| v.trim().parse::<u32>().ok()).filter(|h| (1..=24 * 30).contains(h));
        let link = |k: &str| get(k).map(|v| v.trim().to_string()).filter(|v| (v.starts_with("https://") || v.starts_with("http://") || v.starts_with("tg://")) && v.len() <= 2048);
        m.support_url = link("support-url");
        m.web_page_url = link("profile-web-page-url");
        m
    }
}

/// Panels send the title as plain text or as base64 with a "base64:" prefix.
fn decode_title(raw: &str) -> String {
    let raw = raw.trim();
    let text = match raw.strip_prefix("base64:") {
        Some(b) => base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b.trim()).ok().and_then(|v| String::from_utf8(v).ok()).unwrap_or_default(),
        None => raw.to_string(),
    };
    text.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_string()
}

/// The provider was reached and answered with an error. Its address is left out, since it works like a password.
#[derive(Debug, Clone, PartialEq)]
pub struct SubRefused {
    pub status: u16,
    pub said: Option<String>,
    /// Set when the refusal is about the provider's device limit.
    pub device: Option<DeviceLimit>,
}

/// Why a provider that counts devices gave no servers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceLimit {
    /// It got no device id.
    NeedsId,
    /// The subscription is already used on as many devices as it allows.
    Full,
}

impl DeviceLimit {
    pub fn says(self) -> &'static str {
        match self {
            DeviceLimit::NeedsId => "This provider limits the number of devices and needs a device id from TunRay",
            DeviceLimit::Full => "This subscription is already used on as many devices as the provider allows. Ask the provider to remove an old device",
        }
    }

    /// Remnawave says it in reply headers, with any status. PasarGuard says it only in the text of a 403.
    fn read(get: impl Fn(&str) -> Option<String>, status: u16, said: Option<&str>) -> Option<Self> {
        let on = |k: &str| get(k).is_some_and(|v| v.trim().eq_ignore_ascii_case("true"));
        let text = |t: &str| status == 403 && said.is_some_and(|s| s.to_ascii_lowercase().contains(t));
        if on("x-hwid-max-devices-reached") || text("device limit reached") {
            Some(DeviceLimit::Full)
        } else if on("x-hwid-not-supported") || text("hwid header required") {
            Some(DeviceLimit::NeedsId)
        } else {
            None
        }
    }
}

/// The id a provider with a device limit counts this PC by: the same at every download, and different for every
/// provider, so two of them can't tell it's the same PC.
pub fn device_id(secret: &str, url: &str) -> Option<String> {
    use sha2::{Digest, Sha256};
    let url = url::Url::parse(url).ok()?;
    let hash = Sha256::digest(format!("{secret}|{}", url.host_str()?));
    Some(hash[..16].iter().map(|b| format!("{b:02x}")).collect())
}

impl std::fmt::Display for SubRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(d) = self.device {
            return f.write_str(d.says());
        }
        write!(f, "The provider answered with an error (HTTP {})", self.status)?;
        self.said.as_ref().map_or(Ok(()), |s| write!(f, ": {s}"))
    }
}

impl std::error::Error for SubRefused {}

impl SubRefused {
    /// The provider has a fault or nothing to give at the moment, as opposed to a link it doesn't know.
    pub fn may_pass(&self) -> bool {
        self.status >= 500 || self.status == 429
    }
}

/// What a list without servers says about itself in its comments, such as "this mirror is temporarily unavailable".
pub fn empty_list_says(text: &str) -> Option<String> {
    text.lines().find_map(|l| said_by_provider(l.trim().strip_prefix('#')?.trim_start_matches('#').as_bytes()))
}

/// The provider's reason when it sent one short line of plain text, not a web page or JSON.
fn said_by_provider(body: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(body).ok()?.trim();
    // FastAPI panels such as PasarGuard put the reason in {"detail": "..."}.
    let detail = serde_json::from_str::<serde_json::Value>(text).ok().and_then(|v| v["detail"].as_str().map(String::from));
    let text = detail.as_deref().unwrap_or(text);
    let plain = !text.is_empty() && text.chars().count() <= 200 && !text.starts_with(['<', '{', '[']) && !text.chars().any(char::is_control);
    plain.then(|| text.to_string())
}

pub async fn fetch_subscription_meta(url: &str, proxy: Option<&str>, user_agent: Option<&str>, device_id: Option<&str>) -> anyhow::Result<(String, SubMeta)> {
    let mut b = reqwest::Client::builder().timeout(Duration::from_secs(20)).user_agent(user_agent.unwrap_or(SUB_USER_AGENT)).dns_resolver(std::sync::Arc::new(crate::doh::WithBackup));
    if let Some(p) = proxy {
        b = b.proxy(reqwest::Proxy::all(p)?);
    }
    let mut get = b.build()?.get(url);
    if let Some(id) = device_id {
        get = get.header("x-hwid", id);
    }
    let mut resp = get.send().await?;
    let headers = resp.headers().clone();
    let header = |k: &str| headers.get(k).and_then(|v| v.to_str().ok()).map(String::from);
    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let mut body = Vec::new();
        while body.len() < 1024
            && let Ok(Some(part)) = resp.chunk().await
        {
            body.extend_from_slice(&part);
        }
        let said = said_by_provider(&body);
        return Err(SubRefused { status, device: DeviceLimit::read(header, status, said.as_deref()), said }.into());
    }
    // Such a reply can carry made-up servers whose names spell out the message, so it isn't a server list.
    if let Some(d) = DeviceLimit::read(header, resp.status().as_u16(), None) {
        return Err(SubRefused { status: resp.status().as_u16(), said: None, device: Some(d) }.into());
    }
    let meta = SubMeta::from_headers(header);
    Ok((resp.text().await?, meta))
}
