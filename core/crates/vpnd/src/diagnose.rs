// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! When a connection fails, tells the user whether it's their internet, their network's filtering or the
//! server: one direct request to the test address and one TCP connect to a well-known IP, both outside the proxy.

use std::time::Duration;

/// Where the problem most likely is. Sent to the app as a short code it translates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Diagnosis {
    /// Neither the test address nor a plain IP answers: no internet at all.
    Offline,
    /// A plain IP answers but the test address doesn't: the network lets only some sites through.
    Filtered,
    /// The internet works directly, so the server itself is blocked or offline.
    Server,
    /// The internet works, and something else answered the server's TLS hello. Most likely the network blocks its name.
    NameBlocked,
}

impl Diagnosis {
    /// With what the server's own test heard in place of its TLS hello. Without internet that can't be the reason.
    pub fn with_heard(self, heard: bool) -> Self {
        if heard && self != Diagnosis::Offline { Diagnosis::NameBlocked } else { self }
    }

    pub fn code(self) -> &'static str {
        match self {
            Diagnosis::Offline => "offline",
            Diagnosis::Filtered => "filtered",
            Diagnosis::Server => "server",
            Diagnosis::NameBlocked => "name_blocked",
        }
    }
}

pub fn classify(test_address_ok: bool, ip_ok: bool) -> Diagnosis {
    match (test_address_ok, ip_ok) {
        (true, _) => Diagnosis::Server,
        (false, true) => Diagnosis::Filtered,
        (false, false) => Diagnosis::Offline,
    }
}

/// Well-known addresses of several providers that answer on 443 almost everywhere, over both kinds of address.
const IP_TARGETS: [&str; 6] = ["1.1.1.1:443", "8.8.8.8:443", "9.9.9.9:443", "[2606:4700:4700::1111]:443", "[2001:4860:4860::8888]:443", "[2620:fe::fe]:443"];

/// Whether anything on the internet answers. A login page or a filter can take a connection itself, so only a TLS
/// answer with a valid certificate counts.
pub async fn answers(probe_url: &str) -> bool {
    let Ok(client) = reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(3)).build() else { return false };
    let urls = IP_TARGETS.iter().map(|t| format!("https://{t}/")).chain(probe_url.starts_with("https://").then(|| probe_url.to_string()));
    futures::future::select_ok(urls.map(|u| Box::pin(client.head(u).send()))).await.is_ok()
}

pub async fn run(probe_url: &str) -> Diagnosis {
    let direct = async {
        let Ok(client) = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(4)).build() else { return false };
        client.get(probe_url).send().await.is_ok_and(|r| r.status().is_success() || r.status().is_redirection())
    };
    let connects = futures::future::select_ok(IP_TARGETS.map(|t| Box::pin(tokio::net::TcpStream::connect(t))));
    let ip = async { matches!(tokio::time::timeout(Duration::from_secs(3), connects).await, Ok(Ok(_))) };
    let (a, b) = tokio::join!(direct, ip);
    classify(a, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_the_three_cases() {
        assert_eq!(classify(true, true), Diagnosis::Server);
        assert_eq!(classify(true, false), Diagnosis::Server);
        assert_eq!(classify(false, true), Diagnosis::Filtered);
        assert_eq!(classify(false, false), Diagnosis::Offline);
        assert_eq!(Diagnosis::Filtered.code(), "filtered");
    }
}
