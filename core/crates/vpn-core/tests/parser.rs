// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use base64::Engine;
use vpn_core::model::{Protocol, Security, Transport};
use vpn_core::parse::{import_text, parse_link};

const UUID: &str = "1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10";
const PBK: &str = "q3Jt0JcVbH5mSx2b8tQe3n1ZgKp7rLw9yUa6dFh4XcM";

#[test]
fn vless_reality_vision() {
    let link = format!("vless://{UUID}@203.0.113.10:443?type=tcp&security=reality&pbk={PBK}&sid=ab12&sni=www.example.com&fp=chrome&flow=xtls-rprx-vision&encryption=none#de-fra-01");
    let p = parse_link(&link).unwrap();
    assert_eq!(p.name, "de-fra-01");
    assert_eq!(p.port, 443);
    assert!(matches!(p.protocol, Protocol::Vless { ref flow, .. } if flow.as_deref() == Some("xtls-rprx-vision")));
    assert!(matches!(p.security, Security::Reality { ref public_key, ref short_id, .. } if public_key == PBK && short_id == "ab12"));
}

#[test]
fn vless_xhttp_with_extra_json() {
    let extra = percent_encoding::utf8_percent_encode(r#"{"xPaddingBytes":"100-1000"}"#, percent_encoding::NON_ALPHANUMERIC).to_string();
    let link = format!("vless://{UUID}@203.0.113.11:443?type=xhttp&path=%2Fapi&host=cdn.example.net&mode=packet-up&security=reality&pbk={PBK}&sid=&sni=cdn.example.net&extra={extra}#nl-ams-02");
    let p = parse_link(&link).unwrap();
    match p.transport {
        Transport::Xhttp { path, mode, extra, .. } => {
            assert_eq!(path, "/api");
            assert_eq!(mode.as_deref(), Some("packet-up"));
            assert_eq!(extra.unwrap()["xPaddingBytes"], "100-1000");
        }
        t => panic!("wrong transport {t:?}"),
    }
}

#[test]
fn vmess_base64_json() {
    let json =
        format!(r#"{{"v":"2","ps":"uk","add":"203.0.113.12","port":"443","id":"{UUID}","aid":"0","scy":"auto","net":"ws","host":"uk.example.com","path":"/ws","tls":"tls","sni":"uk.example.com"}}"#);
    let link = format!("vmess://{}", base64::engine::general_purpose::STANDARD.encode(json));
    let p = parse_link(&link).unwrap();
    assert_eq!(p.name, "uk");
    assert!(matches!(p.transport, Transport::Ws { ref path, .. } if path == "/ws"));
    assert!(matches!(p.security, Security::Tls { .. }));
}

#[test]
fn trojan_defaults_to_tls() {
    let p = parse_link("trojan://secret@203.0.113.13:443?sni=ny.example.com#ny").unwrap();
    assert!(matches!(p.security, Security::Tls { ref sni, .. } if sni.as_deref() == Some("ny.example.com")));
}

#[test]
fn shadowsocks_sip002_and_legacy() {
    let ui = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode("2022-blake3-aes-128-gcm:cGFzc3dvcmQ=");
    let p = parse_link(&format!("ss://{ui}@203.0.113.14:8388#se")).unwrap();
    assert!(matches!(p.protocol, Protocol::Shadowsocks { ref method, .. } if method == "2022-blake3-aes-128-gcm"));
    let legacy = base64::engine::general_purpose::STANDARD.encode("aes-256-gcm:pw@203.0.113.15:8388");
    let q = parse_link(&format!("ss://{legacy}#old")).unwrap();
    assert_eq!(q.port, 8388);
}

#[test]
fn hysteria2_and_wireguard_parse() {
    let h = parse_link("hy2://pass@203.0.113.16:8443?sni=hy.example.com&obfs=salamander&obfs-password=x#tr").unwrap();
    assert_eq!(h.protocol.name(), "Hysteria2");
    let w = parse_link("wireguard://cHJpdmF0ZWtleQ%3D%3D@203.0.113.17:51820?publickey=cHVibGlja2V5&address=10.0.0.2%2F32&reserved=1,2,3&mtu=1280#office").unwrap();
    assert!(matches!(w.protocol, Protocol::Wireguard { ref reserved, mtu: Some(1280), .. } if reserved.as_deref() == Some(&[1u8, 2, 3][..])));
}

#[test]
fn hysteria2_port_lists_become_port_hopping() {
    let single = parse_link("hy2://pass@203.0.113.16:8443?sni=hy.example.com#one").unwrap();
    assert_eq!(single.port, 8443);
    assert!(!single.extra.contains_key("mport"));
    let list = parse_link("hy2://pass@203.0.113.16:443,20000-30000?sni=hy.example.com&hop-interval=20s#hop").unwrap();
    assert_eq!(list.port, 443);
    assert_eq!(list.address, "203.0.113.16");
    assert_eq!(list.extra.get("mport").map(String::as_str), Some("443,20000-30000"));
    assert_eq!(list.extra.get("hop-interval").map(String::as_str), Some("20"));
    let range = parse_link("hysteria2://pass@hy.example.com:20000-30000/?sni=hy.example.com#range").unwrap();
    assert_eq!((range.port, range.extra.get("mport").map(String::as_str)), (20000, Some("20000-30000")));
    let v6 = parse_link("hy2://pass@[2001:db8::1]:443,5000-6000?sni=hy.example.com#v6").unwrap();
    assert_eq!((v6.address.as_str(), v6.port, v6.extra.get("mport").map(String::as_str)), ("2001:db8::1", 443, Some("443,5000-6000")));
    let field = parse_link("hy2://pass@203.0.113.16:443?sni=hy.example.com&mport=443,20000-30000&mportHopInt=10-40#field").unwrap();
    assert_eq!(field.extra.get("mport").map(String::as_str), Some("443,20000-30000"));
    assert_eq!(field.extra.get("hop-interval").map(String::as_str), Some("10-40"));
    assert!(!field.extra.contains_key("mportHopInt"));
    // Same server, address and first port, but a different list: not a duplicate.
    let other = parse_link("hy2://pass@203.0.113.16:443,40000-50000?sni=hy.example.com#hop").unwrap();
    assert_ne!(list.id, other.id);
    assert_ne!(list.id, parse_link("hy2://pass@203.0.113.16:443?sni=hy.example.com#hop").unwrap().id);
    // The form before port lists keeps its id.
    let mut plain = single.clone();
    plain.extra.clear();
    assert_eq!(plain.compute_id(), single.id);
    // Only Hysteria2 hops, so an mport field on another protocol leaves its id alone.
    let t = parse_link("trojan://pw@203.0.113.16:443?sni=hy.example.com&mport=20000-30000#t").unwrap();
    let mut bare = t.clone();
    bare.extra.clear();
    assert_eq!(bare.compute_id(), t.id);
    for junk in [
        "hy2://pass@203.0.113.16:443,abc?sni=x#j",
        "hy2://pass@203.0.113.16:443,?sni=x#j",
        "hy2://pass@203.0.113.16:0-10?sni=x#j",
        "hy2://pass@203.0.113.16:443-70000?sni=x#j",
        "hy2://pass@203.0.113.16:443?mport=1;2#j",
    ] {
        assert!(matches!(parse_link(junk), Err(vpn_core::parse::LinkError::Malformed(_))), "{junk}");
    }
}

#[test]
fn register_10_unknown_fields_never_reject_a_link() {
    let link = format!("vless://{UUID}@203.0.113.10:443?security=reality&pbk={PBK}&sni=a.example&brandNewServerField=42&another=yes#x");
    let p = parse_link(&link).unwrap();
    assert_eq!(p.extra.get("brandNewServerField").map(String::as_str), Some("42"));
    assert_eq!(p.extra.get("another").map(String::as_str), Some("yes"));
}

#[test]
fn register_10_bad_lines_are_reported_not_fatal() {
    let good = format!("vless://{UUID}@203.0.113.10:443?security=reality&pbk={PBK}&sni=a.example#ok");
    let text = format!("{good}\nvless://@nohost\nhttps://example.com/not-a-server\nvless://{UUID}@203.0.113.10:443?security=reality&sni=a.example#missing-key\n{good}\n");
    let r = import_text(&base64::engine::general_purpose::STANDARD.encode(text));
    assert_eq!(r.profiles.len(), 1);
    assert_eq!(r.duplicates, 1);
    assert_eq!(r.skipped.len(), 3);
    assert!(r.skipped.iter().any(|s| s.reason.contains("public key")));
}

#[test]
fn ids_are_stable_and_unique() {
    let a = parse_link(&format!("vless://{UUID}@203.0.113.10:443?security=reality&pbk={PBK}&sni=a.example#one")).unwrap();
    let b = parse_link(&format!("vless://{UUID}@203.0.113.10:443?security=reality&pbk={PBK}&sni=a.example#renamed")).unwrap();
    let c = parse_link(&format!("vless://{UUID}@203.0.113.11:443?security=reality&pbk={PBK}&sni=a.example#one")).unwrap();
    assert_eq!(a.id, b.id);
    assert_ne!(a.id, c.id);
}

#[test]
fn subscription_headers_are_read() {
    use vpn_core::parse::SubMeta;
    let h = |k: &str| match k {
        "subscription-userinfo" => Some("upload=1073741824; download=2147483648; total=10737418240; expire=1798761600".to_string()),
        "profile-title" => Some("base64:TXkgUHJvdmlkZXI=".to_string()),
        "profile-update-interval" => Some("12".to_string()),
        "support-url" => Some("https://t.me/example".to_string()),
        "profile-web-page-url" => Some("javascript:alert(1)".to_string()),
        _ => None,
    };
    let m = SubMeta::from_headers(h);
    assert_eq!((m.upload, m.download, m.total, m.expire), (Some(1 << 30), Some(2 << 30), Some(10 << 30), Some(1798761600)));
    assert_eq!(m.title.as_deref(), Some("My Provider"));
    assert_eq!(m.update_hours, Some(12));
    assert_eq!(m.support_url.as_deref(), Some("https://t.me/example"));
    assert_eq!(m.web_page_url, None, "only web links are kept");
    let unlimited = SubMeta::from_headers(|k| (k == "subscription-userinfo").then(|| "upload=0; download=5; total=0; expire=0".to_string()));
    assert_eq!((unlimited.total, unlimited.expire), (None, None));
    assert_eq!(SubMeta::from_headers(|_| None), SubMeta::default());
}

#[test]
fn names_lose_hidden_direction_controls_but_keep_flags_and_emoji() {
    let p = vpn_core::parse::parse_link("trojan://pw@203.0.113.40:443?security=tls&sni=a.example.com#%E2%80%AE%F0%9F%87%AE%F0%9F%87%B7%20Tehran%20%20%E2%80%8B%D8%B3%D8%B1%D9%88%D8%B1").unwrap();
    assert_eq!(p.name, "\u{1F1EE}\u{1F1F7} Tehran \u{0633}\u{0631}\u{0648}\u{0631}");
    let family = vpn_core::parse::parse_link("trojan://pw@203.0.113.41:443?security=tls&sni=a.example.com#%F0%9F%91%A8%E2%80%8D%F0%9F%91%A9").unwrap();
    assert_eq!(family.name, "\u{1F468}\u{200D}\u{1F469}", "the zero-width joiner in emoji stays");
}

#[test]
fn a_raw_slash_in_the_password_does_not_lose_the_host() {
    let p = vpn_core::parse::parse_link("hy2://abcdefghijklmno/pqrstuvw@203.0.113.60:20000/?sni=hy.example.com&obfs=salamander&obfs-password=x#hop").unwrap();
    assert_eq!((p.address.as_str(), p.port), ("203.0.113.60", 20000));
    match p.protocol {
        vpn_core::model::Protocol::Hysteria2 { password, .. } => assert_eq!(password, "abcdefghijklmno/pqrstuvw"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn bare_scheme_words_are_rejected_not_panics() {
    for s in ["ss", "SS", "vmess", "VMESS", "vless", "trojan", "hy2", "wg"] {
        assert!(parse_link(s).is_err(), "{s}");
    }
    let report = import_text("ss\nvmess\n");
    assert!(report.profiles.is_empty());
}

#[test]
fn non_ascii_hosts_become_punycode() {
    let p = parse_link(&format!("vless://{UUID}@例子.测试:443?security=tls&sni=example.com&type=tcp#idn")).unwrap();
    assert_eq!(p.address, "xn--fsqu00a.xn--0zwm56d");
    let v6 = parse_link(&format!("vless://{UUID}@[2001:db8::1]:443?security=tls&sni=example.com&type=tcp#v6")).unwrap();
    assert_eq!(v6.address, "2001:db8::1");
}

#[test]
fn vmess_reads_v2rayn_modes_seeds_and_text_fields() {
    let link = |json: String| format!("vmess://{}", base64::engine::general_purpose::STANDARD.encode(json));
    let g = parse_link(&link(format!(r#"{{"v":"2","ps":"g","add":"203.0.113.12","port":"443","id":"{UUID}","net":"grpc","type":"multi","path":"svc","authority":"a.example","tls":"tls"}}"#))).unwrap();
    assert!(matches!(g.transport, Transport::Grpc { ref service_name, multi: true, ref authority } if service_name == "svc" && authority.as_deref() == Some("a.example")));
    let k = parse_link(&link(format!(r#"{{"v":"2","ps":"k","add":"203.0.113.12","port":"443","id":"{UUID}","net":"kcp","type":"srtp","path":"s33d"}}"#))).unwrap();
    assert!(matches!(k.transport, Transport::Kcp { ref seed, ref header } if seed.as_deref() == Some("s33d") && header.as_deref() == Some("srtp")));
    let x = parse_link(&link(format!(r#"{{"v":"2","ps":"x","add":"203.0.113.12","port":"443","id":"{UUID}","net":"xhttp","type":"packet-up","path":"/x","extra":{{"a":1}}}}"#))).unwrap();
    assert!(matches!(x.transport, Transport::Xhttp { ref mode, ref extra, .. } if mode.as_deref() == Some("packet-up") && extra.as_ref().is_some_and(|e| e["a"] == 1)));
    assert!(!x.extra.contains_key("extra"));
    let t = parse_link(&link(format!(r#"{{"v":"2","ps":"t","add":"203.0.113.12","port":"443","id":"{UUID}","net":"tcp","tls":"tls","allowInsecure":true,"pcs":"cd","n":7}}"#))).unwrap();
    assert!(matches!(t.security, Security::Tls { allow_insecure: true, .. }));
    assert_eq!(t.extra.get("pcs").map(String::as_str), Some("cd"), "a text field keeps no JSON quotes");
    assert_eq!(t.extra.get("n").map(String::as_str), Some("7"));
}

#[test]
fn socks_links_in_v2rayn_and_userinfo_forms() {
    let b64 = base64::engine::general_purpose::STANDARD.encode("alice:p@ss/w+rd=");
    let p = parse_link(&format!("socks://{b64}@203.0.113.30:1080#v2rayN%20socks")).unwrap();
    assert_eq!(p.name, "v2rayN socks");
    assert_eq!((p.address.as_str(), p.port), ("203.0.113.30", 1080));
    assert_eq!(p.protocol, Protocol::Socks { user: Some("alice".into()), pass: Some("p@ss/w+rd=".into()) });
    assert!(matches!(p.transport, Transport::Tcp { header: None, host: None, path: None }));
    assert_eq!(p.security, Security::None);

    let q = parse_link("socks5://bob:s%3Acret@proxy.example.com:1081#plain").unwrap();
    assert_eq!(q.protocol, Protocol::Socks { user: Some("bob".into()), pass: Some("s:cret".into()) });
    assert_eq!(q.address, "proxy.example.com");

    let open = parse_link("socks://[2001:db8::5]:1080").unwrap();
    assert_eq!(open.protocol, Protocol::Socks { user: None, pass: None });
    assert_eq!(open.address, "2001:db8::5");
    assert_eq!(open.name, "2001:db8::5");

    let tls = parse_link("socks://u:p@203.0.113.31:443?security=tls&sni=s.example#tls").unwrap();
    assert!(matches!(&tls.security, Security::Tls { sni, .. } if sni.as_deref() == Some("s.example")));

    assert!(parse_link("socks://u:p@203.0.113.31:443?type=ws").is_err());
    assert!(parse_link("socks://u:p@203.0.113.31:443?security=reality&pbk=k").is_err());
    assert!(parse_link("socks://u:p@203.0.113.31").is_err(), "a SOCKS link needs a port");
    assert_ne!(p.id, q.id);
}

#[test]
fn a_pasted_http_address_stays_a_subscription_not_a_proxy() {
    // http:// lines aren't servers. The app sends a lone http(s) address as a subscription before it gets here.
    let r = import_text("http://user:pass@203.0.113.32:8080#proxy");
    assert!(r.profiles.is_empty());
    assert_eq!(r.skipped.len(), 1);
    assert!(parse_link("http://user:pass@203.0.113.32:8080").is_err());
}

#[test]
fn hysteria2_links_default_to_port_443_and_carry_their_pin() {
    let pin = "AB:".repeat(31) + "AB";
    let p = parse_link(&format!("hysteria2://pw@example.com/?insecure=1&obfs=gecko&obfs-password=mask1234&pinSHA256={pin}#h")).unwrap();
    assert_eq!((p.address.as_str(), p.port), ("example.com", 443));
    assert_eq!(p.extra.get("pcs").map(String::as_str), Some("ab".repeat(32).as_str()));
    assert!(p.extra.contains_key("pinSHA256"), "the link keeps the field it came with");
    assert!(!vpn_core::certpin::insecure_unpinned(&p));
    let again = parse_link(&vpn_core::share::to_link(&p).unwrap()).unwrap();
    assert_eq!((again.id, again.extra, again.protocol), (p.id, p.extra, p.protocol));
    let bad = parse_link("hy2://pw@example.com?pinSHA256=deadbeef#h").unwrap();
    assert!(!bad.extra.contains_key("pcs"), "Xray refuses a config with a pin of another length");
}

#[test]
fn open_in_app_links_give_the_subscription_inside() {
    use vpn_core::parse::{device_id, import_link, import_text};
    let sub = "https://panel.example/sub/abc";
    for (link, name) in [
        ("hiddify://import/https://panel.example/sub/abc#My%20Name", "My Name"),
        ("hiddify://import/https%3A%2F%2Fpanel.example%2Fsub%2Fabc", "panel.example"),
        ("clash://install-config?url=https%3A%2F%2Fpanel.example%2Fsub%2Fabc&name=Work", "Work"),
        ("v2rayng://install-sub/?url=https://panel.example/sub/abc#Home", "Home"),
        ("sing-box://import-remote-profile?url=https%3A%2F%2Fpanel.example%2Fsub%2Fabc#Box", "Box"),
    ] {
        assert_eq!(import_link(link), Some((name.to_string(), sub.to_string())), "{link}");
    }
    for no in ["https://panel.example/import/x", "hiddify://import/file:///c:/x", "clash://install-config?url=javascript:1", "vless://import@192.0.2.1:443", "clash://quit"] {
        assert_eq!(import_link(no), None, "{no}");
    }
    let r = import_text("clash://install-config?url=https%3A%2F%2Fpanel.example%2Fsub%2Fabc&name=Work\nss://YWVzLTI1Ni1nY206cGFzcw@192.0.2.1:8388#One");
    assert_eq!((r.subscriptions.len(), r.profiles.len(), r.skipped.len()), (1, 1, 0));

    let id = device_id("secret", sub).unwrap();
    assert_eq!(device_id("secret", "https://panel.example/other"), Some(id.clone()));
    assert_ne!(device_id("secret", "https://other.example/sub/abc"), Some(id.clone()));
    assert_ne!(device_id("another", sub), Some(id));
}
