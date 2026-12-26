// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use vpn_core::routing::{Action, Mode, PRESETS, Routing, Rule, RuleError, matches, normalize};

fn rule(m: &str, action: Action) -> Rule {
    Rule { id: m.into(), matcher: m.into(), action, enabled: true, preset: None }
}

#[test]
fn what_people_type_becomes_a_matcher() {
    assert_eq!(normalize("Example.com").unwrap(), "domain:example.com");
    assert_eq!(normalize("https://www.bbc.co.uk/news?x=1").unwrap(), "domain:www.bbc.co.uk");
    assert_eq!(normalize("*.digikala.com").unwrap(), "domain:digikala.com");
    assert_eq!(normalize("192.168.1.10").unwrap(), "192.168.1.10/32");
    assert_eq!(normalize("10.0.0.0/8").unwrap(), "10.0.0.0/8");
    assert_eq!(normalize("full:api.example.com").unwrap(), "full:api.example.com");
    assert_eq!(normalize("   "), Err(RuleError::Empty));
    assert!(normalize("not a site").is_err());
    assert!(normalize("10.0.0.0/40").is_err());
}

#[test]
fn matching_follows_xray_semantics() {
    assert!(matches("domain:ir", "www.shaparak.ir"));
    assert!(matches("domain:example.com", "example.com"));
    assert!(!matches("domain:example.com", "notexample.com"));
    assert!(matches("full:a.example.com", "a.example.com") && !matches("full:a.example.com", "b.a.example.com"));
    assert!(matches("keyword:tube", "www.youtube.com"));
    assert!(matches("10.0.0.0/8", "10.20.30.40") && !matches("10.0.0.0/8", "11.0.0.1"));
    assert!(!matches("domain:ir", "10.0.0.1"));
}

#[test]
fn first_enabled_rule_wins_and_global_mode_ignores_rules() {
    let mut r = Routing { mode: Mode::Rules, rules: vec![rule("domain:ads.example.com", Action::Block), rule("domain:example.com", Action::Direct)] };
    assert_eq!(r.matching("ads.example.com").unwrap().action, Action::Block);
    assert_eq!(r.matching("www.example.com").unwrap().action, Action::Direct);
    assert_eq!(r.xray_rules().len(), 2);
    assert_eq!(r.xray_rules()[1]["domain"][0], "domain:example.com");
    r.rules[0].enabled = false;
    assert_eq!(r.matching("ads.example.com").unwrap().action, Action::Direct);
    r.mode = Mode::Global;
    assert!(r.matching("www.example.com").is_none());
    assert!(r.xray_rules().is_empty());
}

#[tokio::test]
async fn routed_config_is_valid_xray() {
    use vpn_core::xray::config::{Credentials, LocalInbound, connect_config_routed};
    let cores = vpn_core::xray::core::CoreStore::new(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cores"));
    let (_, bin) = cores.active_binary().unwrap();
    let p = vpn_core::parse::parse_link("trojan://secret@203.0.113.11:443?security=tls&type=ws&path=%2Fws&sni=t.example.com#t").unwrap();
    let routing = Routing { mode: Mode::Rules, rules: vec![rule("domain:ir", Action::Direct), rule("10.0.0.0/8", Action::Direct), rule("keyword:tracker", Action::Block)] };
    let cfg = connect_config_routed(&p, &LocalInbound { socks_port: 20920, http_port: 20921, creds: Credentials::random(), system_port: None, allow_lan: false, auth: true }, &routing).unwrap();
    assert_eq!(cfg["routing"]["rules"].as_array().unwrap().len(), 4);
    vpn_core::xray::core::config_check(&bin, &cfg).await.expect("Xray rejected the routed config");
}

#[test]
fn a_preset_turned_on_in_an_older_version_gains_its_new_sites() {
    let mut r = Routing { mode: Mode::Rules, rules: vec![Rule { id: "a".into(), matcher: "domain:ir".into(), action: Action::Direct, enabled: true, preset: Some("iran".into()) }] };
    r.refresh_presets();
    assert!(r.rules.iter().any(|x| x.matcher == "domain:digikala.com" && x.enabled && x.preset.as_deref() == Some("iran")));
    let n = r.rules.len();
    r.refresh_presets();
    assert_eq!(r.rules.len(), n, "running it again adds nothing");
    let mut off = Routing::default();
    off.refresh_presets();
    assert!(off.rules.is_empty(), "a preset that was never turned on stays off");
}

#[test]
fn apps_become_process_rules_with_their_case_kept() {
    assert_eq!(normalize("Telegram.exe").unwrap(), "process:Telegram.exe");
    assert_eq!(normalize("  \"C:\\Program Files\\Mozilla Firefox\\firefox.exe\" ").unwrap(), "process:C:\\Program Files\\Mozilla Firefox\\firefox.exe");
    assert_eq!(normalize("process:Discord").unwrap(), "process:Discord");
    assert!(matches!(normalize("process:"), Err(RuleError::InvalidApp(_))));
    assert!(normalize("bad|name.exe").is_err());
    let r = Routing { mode: Mode::Rules, rules: vec![rule("process:Telegram.exe", Action::Direct)] };
    assert_eq!(r.xray_rules()[0]["process"][0], "Telegram.exe");
    assert!(r.matching("telegram.org").is_none());
}

#[tokio::test]
async fn app_rules_are_valid_xray_and_steer_one_app() {
    use vpn_core::xray::config::{Credentials, LocalInbound, connect_config_routed};
    let cores = vpn_core::xray::core::CoreStore::new(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cores"));
    let Ok((_, bin)) = cores.active_binary() else { return };
    let p = vpn_core::parse::parse_link("trojan://secret@203.0.113.11:443?security=tls&type=ws&path=%2Fws&sni=t.example.com#t").unwrap();
    let routing = Routing { mode: Mode::Rules, rules: vec![rule("process:Telegram.exe", Action::Direct), rule("process:C:\\Apps\\game.exe", Action::Block)] };
    let cfg = connect_config_routed(&p, &LocalInbound { socks_port: 20930, http_port: 20931, creds: Credentials::random(), system_port: None, allow_lan: false, auth: true }, &routing).unwrap();
    vpn_core::xray::core::config_check(&bin, &cfg).await.expect("Xray rejected the app rules");
}

#[test]
fn a_preset_is_one_rule_for_xray_and_one_in_the_count() {
    let mut r = Routing { mode: Mode::Rules, rules: vec![rule("domain:mine.example", Action::Proxy)] };
    let of = |id: &str| PRESETS.iter().find(|p| p.id == id).unwrap();
    for id in ["iran", "ads"] {
        let p = of(id);
        r.rules.extend(p.matchers.iter().map(|m| Rule { id: String::new(), matcher: (*m).into(), action: p.action, enabled: true, preset: Some(id.into()) }));
    }
    let x = r.xray_rules();
    assert_eq!((x.len(), r.count()), (3, 3));
    assert_eq!(x[1]["domain"].as_array().unwrap().len(), of("iran").matchers.len());
    assert_eq!((x[1]["outboundTag"].as_str(), x[2]["outboundTag"].as_str()), (Some("direct"), Some("block")));
}

#[test]
fn every_preset_site_is_a_valid_matcher() {
    for p in PRESETS {
        let mut seen = std::collections::HashSet::new();
        for m in p.matchers {
            assert_eq!(normalize(m).as_deref(), Ok(*m), "{}", p.id);
            assert!(seen.insert(m), "{m} is twice in {}", p.id);
        }
    }
}

#[test]
fn new_preset_sites_never_outrank_the_users_rules() {
    let old = Rule { id: "a".into(), matcher: "domain:cn".into(), action: Action::Direct, enabled: true, preset: Some("china".into()) };
    let mut r = Routing { mode: Mode::Rules, rules: vec![old, rule("domain:alibaba.com", Action::Proxy)] };
    r.refresh_presets();
    assert_eq!(r.matching("www.alibaba.com").unwrap().action, Action::Proxy);
    assert_eq!(r.matching("www.bilibili.com").unwrap().action, Action::Direct);
    assert_eq!(r.xray_rules().len(), 3);
}

#[test]
fn site_names_in_other_scripts_match_what_the_connection_carries() {
    let m = normalize("пример.рф").unwrap();
    assert_eq!(m, "domain:пример.рф");
    assert!(matches(&m, "www.xn--e1afmkfd.xn--p1ai") && matches(&m, "пример.рф"));
    let r = Routing { mode: Mode::Rules, rules: vec![rule(&m, Action::Direct)] };
    assert_eq!(r.xray_rules()[0]["domain"][0], "domain:xn--e1afmkfd.xn--p1ai");
    assert!(matches("domain:xn--mgba3a4f16a", "سایت.ایران"));
}
