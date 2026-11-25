mod link;

use std::time::Duration;

pub use link::{LinkError, decode_b64, parse_link};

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
}

pub(crate) fn scheme_of(line: &str) -> String {
    line.split("://").next().filter(|s| s.len() < 16).unwrap_or("?").to_ascii_lowercase()
}

pub fn import_text(input: &str) -> ImportReport {
    let text = input.trim();
    if let Some(r) = crate::apps::detect_text(text) {
        return r;
    }
    let body = if text.contains("://") {
        text.to_string()
    } else {
        decode_b64(text).and_then(|b| String::from_utf8(b).ok()).unwrap_or_else(|| text.to_string())
    };
    let mut report = ImportReport::default();
    let mut seen = std::collections::HashSet::new();
    for (i, line) in body.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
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

pub async fn fetch_subscription(url: &str, proxy: Option<&str>) -> anyhow::Result<String> {
    let mut b = reqwest::Client::builder().timeout(Duration::from_secs(20)).user_agent(concat!("vpn-app/", env!("CARGO_PKG_VERSION"), " (v2rayN-compatible)"));
    if let Some(p) = proxy {
        b = b.proxy(reqwest::Proxy::all(p)?);
    }
    let resp = b.build()?.get(url).send().await?.error_for_status()?;
    Ok(resp.text().await?)
}
