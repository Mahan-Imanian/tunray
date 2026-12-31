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

/// A well-known anycast address that answers on 443 almost everywhere.
const IP_TARGET: &str = "1.1.1.1:443";

pub async fn run(probe_url: &str) -> Diagnosis {
    let direct = async {
        let Ok(client) = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(4)).build() else { return false };
        client.get(probe_url).send().await.is_ok_and(|r| r.status().is_success() || r.status().is_redirection())
    };
    let ip = async { matches!(tokio::time::timeout(Duration::from_secs(3), tokio::net::TcpStream::connect(IP_TARGET)).await, Ok(Ok(_))) };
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
