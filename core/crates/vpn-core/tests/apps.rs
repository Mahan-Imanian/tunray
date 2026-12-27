// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::path::PathBuf;

use vpn_core::model::{Protocol, Security, Transport};
use vpn_core::parse::import_text;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("vpn-apps-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

const UUID: &str = "6a1c3e2f-0b7d-4c55-9e21-3f8a7d4b2c10";
const PBK: &str = "Zq8vX3nT5mB1cR7wK2yL9pD4sF6hJ0aG8eU3iO5tY1Q";

#[test]
fn nekoray_json_profiles_keep_groups_and_reality() {
    let root = temp("neko");
    let cfg = root.join("config");
    std::fs::create_dir_all(cfg.join("profiles")).unwrap();
    std::fs::create_dir_all(cfg.join("groups")).unwrap();
    std::fs::write(cfg.join(r"groups\0.json"), r#"{"id":0,"name":"Default"}"#).unwrap();
    std::fs::write(cfg.join(r"groups\1.json"), r#"{"id":1,"name":"Provider A","url":"https://sub.example.com/x"}"#).unwrap();
    std::fs::write(cfg.join(r"groups\nekobox.json"), r#"{"language":0}"#).unwrap();
    let reality = format!(
        r#"{{"type":"vless","gid":1,"id":0,"bean":{{"_v":0,"addr":"203.0.113.20","port":443,"name":"neko-reality","pass":"{UUID}","flow":"xtls-rprx-vision",
           "stream":{{"net":"tcp","sec":"tls","sni":"www.example.com","utls":"chrome","pbk":"{PBK}","sid":"a1b2","insecure":false}}}}}}"#
    );
    std::fs::write(cfg.join(r"profiles\0.json"), reality).unwrap();
    let ws = format!(
        r#"{{"type":"vmess","gid":0,"id":1,"bean":{{"addr":"203.0.113.21","port":8443,"name":"neko-ws","id":"{UUID}","aid":0,"sec":"auto",
           "stream":{{"net":"ws","sec":"tls","sni":"ws.example.com","host":"ws.example.com","path":"/ray","alpn":"h2,http/1.1"}}}}}}"#
    );
    std::fs::write(cfg.join(r"profiles\1.json"), ws).unwrap();
    std::fs::write(cfg.join(r"profiles\2.json"), r#"{"type":"shadowsocks","gid":9,"id":2,"bean":{"addr":"203.0.113.22","port":8388,"name":"neko-ss","method":"aes-128-gcm","pass":"pw"}}"#).unwrap();
    std::fs::write(
        cfg.join(r"profiles\3.json"),
        r#"{"type":"hysteria2","gid":1,"id":3,"bean":{"addr":"203.0.113.23","port":443,"name":"neko-hy2","password":"pw","sni":"hy.example.com","obfsPassword":"ob"}}"#,
    )
    .unwrap();
    std::fs::write(cfg.join(r"profiles\4.json"), r#"{"type":"socks","gid":0,"id":4,"bean":{"addr":"203.0.113.24","port":1080}}"#).unwrap();

    let r = vpn_core::apps::import("nekoray", Some(&root)).unwrap();
    assert_eq!(r.profiles.len(), 4);
    assert_eq!(r.skipped.len(), 1, "socks is reported, not fatal");
    let p = r.profiles.iter().find(|p| p.name == "neko-reality").unwrap();
    assert_eq!(p.group, "Provider A");
    assert!(matches!(&p.protocol, Protocol::Vless { id, flow, .. } if id == UUID && flow.as_deref() == Some("xtls-rprx-vision")));
    assert!(matches!(&p.security, Security::Reality { public_key, short_id, sni, .. } if public_key == PBK && short_id == "a1b2" && sni == "www.example.com"));
    let w = r.profiles.iter().find(|p| p.name == "neko-ws").unwrap();
    assert_eq!(w.group, "Default");
    assert!(matches!(&w.transport, Transport::Ws { path, host } if path == "/ray" && host.as_deref() == Some("ws.example.com")));
    assert!(matches!(&w.security, Security::Tls { alpn, .. } if alpn.len() == 2));
    let s = r.profiles.iter().find(|p| p.name == "neko-ss").unwrap();
    assert_eq!(s.group, "From NekoRay", "unknown group ids fall back to the app name");
    let h = r.profiles.iter().find(|p| p.name == "neko-hy2").unwrap();
    assert!(matches!(&h.protocol, Protocol::Hysteria2 { obfs_password, .. } if obfs_password.as_deref() == Some("ob")));

    assert_eq!(vpn_core::apps::import("nekoray", Some(&cfg.join("profiles"))).unwrap().profiles.len(), 4);
    assert_eq!(vpn_core::apps::import("nekoray", Some(&cfg)).unwrap().profiles.len(), 4);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn nekobox_binary_records_are_skipped_with_a_reason() {
    let root = temp("nekobin");
    std::fs::create_dir_all(root.join(r"config\profiles")).unwrap();
    std::fs::write(root.join(r"config\profiles\0.json"), b"NekoBox\x00\x01\x02").unwrap();
    let r = vpn_core::apps::import("nekoray", Some(&root)).unwrap();
    assert!(r.profiles.is_empty());
    assert!(r.skipped[0].reason.contains("binary"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn throne_database_outbounds_are_imported() {
    let root = temp("throne");
    std::fs::create_dir_all(root.join("config")).unwrap();
    let db = root.join(r"config\throne.db");
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute_batch(
        "create table groups (id integer primary key, name text not null default ''); insert into groups values (1, 'Throne group');
         create table profiles (id integer primary key, type text, name text, gid integer, outbound_json text);",
    )
    .unwrap();
    let ob = r#"{"type":"trojan","tag":"t","server":"203.0.113.30","server_port":443,"password":"pw","tls":{"enabled":true,"server_name":"t.example.com"},"transport":{"type":"grpc","service_name":"svc"}}"#;
    conn.execute("insert into profiles values (1, 'trojan', 'throne-trojan', 1, ?1)", [ob]).unwrap();
    conn.execute("insert into profiles values (2, 'tuic', 'throne-tuic', 1, ?1)", [r#"{"type":"tuic","server":"203.0.113.31","server_port":443}"#]).unwrap();
    drop(conn);
    let r = vpn_core::apps::import("nekoray", Some(&root)).unwrap();
    assert_eq!(r.profiles.len(), 1);
    assert_eq!(r.skipped.len(), 1);
    let p = &r.profiles[0];
    assert_eq!(p.name, "throne-trojan");
    assert_eq!(p.group, "Throne group");
    assert!(matches!(&p.transport, Transport::Grpc { service_name, .. } if service_name == "svc"));
    let _ = std::fs::remove_dir_all(root);
}

fn clash_yaml() -> String {
    format!(
        r#"mixed-port: 7890
proxies:
  - name: clash-reality
    type: vless
    server: 203.0.113.40
    port: 443
    uuid: {UUID}
    flow: xtls-rprx-vision
    tls: true
    servername: www.example.com
    client-fingerprint: chrome
    reality-opts:
      public-key: {PBK}
      short-id: "0a1b"
  - name: clash-xhttp
    type: vless
    server: 203.0.113.41
    port: 443
    uuid: {UUID}
    tls: true
    servername: x.example.com
    network: xhttp
    xhttp-opts:
      path: /up
      host: x.example.com
      mode: packet-up
  - {{name: clash-vmess-grpc, type: vmess, server: 203.0.113.42, port: 443, uuid: {UUID}, alterId: 0, cipher: auto, tls: true, network: grpc, grpc-opts: {{grpc-service-name: gsvc}}}}
  - {{name: clash-trojan-ws, type: trojan, server: 203.0.113.43, port: 443, password: pw, sni: t.example.com, network: ws, ws-opts: {{path: /tw, headers: {{Host: t.example.com}}}}}}
  - {{name: clash-ss, type: ss, server: 203.0.113.44, port: 8388, cipher: chacha20-ietf-poly1305, password: pw}}
  - {{name: clash-hy2, type: hysteria2, server: 203.0.113.45, port: 443, password: pw, sni: hy.example.com, skip-cert-verify: true}}
  - {{name: clash-tuic, type: tuic, server: 203.0.113.46, port: 443}}
proxy-groups:
  - {{name: auto, type: url-test, proxies: [clash-ss]}}
"#
    )
}

fn check_clash(r: &vpn_core::parse::ImportReport) {
    assert_eq!(r.profiles.len(), 6, "{:?}", r.skipped);
    assert_eq!(r.skipped.len(), 1);
    let p = r.profiles.iter().find(|p| p.name == "clash-reality").unwrap();
    assert!(matches!(&p.security, Security::Reality { public_key, short_id, .. } if public_key == PBK && short_id == "0a1b"));
    let x = r.profiles.iter().find(|p| p.name == "clash-xhttp").unwrap();
    assert!(matches!(&x.transport, Transport::Xhttp { path, mode, host, .. } if path == "/up" && mode.as_deref() == Some("packet-up") && host.as_deref() == Some("x.example.com")));
    let g = r.profiles.iter().find(|p| p.name == "clash-vmess-grpc").unwrap();
    assert!(matches!(&g.transport, Transport::Grpc { service_name, .. } if service_name == "gsvc"));
    let t = r.profiles.iter().find(|p| p.name == "clash-trojan-ws").unwrap();
    assert!(matches!(&t.transport, Transport::Ws { path, host } if path == "/tw" && host.as_deref() == Some("t.example.com")));
    assert!(matches!(&t.security, Security::Tls { sni, .. } if sni.as_deref() == Some("t.example.com")));
    let h = r.profiles.iter().find(|p| p.name == "clash-hy2").unwrap();
    assert!(matches!(&h.security, Security::Tls { allow_insecure: true, .. }));
}

#[test]
fn pasted_clash_yaml_is_detected() {
    let r = import_text(&clash_yaml());
    check_clash(&r);
    assert!(r.profiles.iter().all(|p| p.group == "From Clash"));
}

fn singbox_json() -> String {
    format!(
        r#"{{"log":{{}},"outbounds":[
  {{"type":"selector","tag":"proxy","outbounds":["sb-reality"]}},
  {{"type":"vless","tag":"sb-reality","server":"203.0.113.50","server_port":443,"uuid":"{UUID}","flow":"xtls-rprx-vision",
    "tls":{{"enabled":true,"server_name":"www.example.com","utls":{{"enabled":true,"fingerprint":"firefox"}},"reality":{{"enabled":true,"public_key":"{PBK}","short_id":"c3d4"}}}}}},
  {{"type":"vmess","tag":"sb-vmess-ws","server":"203.0.113.51","server_port":80,"uuid":"{UUID}","security":"auto","alter_id":0,
    "transport":{{"type":"ws","path":"/v","headers":{{"Host":"v.example.com"}}}}}},
  {{"type":"trojan","tag":"sb-trojan-hu","server":"203.0.113.52","server_port":443,"password":"pw","tls":{{"enabled":true,"server_name":"t.example.com","alpn":["h2"]}},
    "transport":{{"type":"httpupgrade","path":"/hu","host":"t.example.com"}}}},
  {{"type":"shadowsocks","tag":"sb-ss","server":"203.0.113.53","server_port":8388,"method":"2022-blake3-aes-128-gcm","password":"cGFzc3dvcmQxMjM0NTY3OA=="}},
  {{"type":"hysteria2","tag":"sb-hy2","server":"203.0.113.54","server_port":443,"password":"pw","obfs":{{"type":"salamander","password":"ob"}},"tls":{{"enabled":true,"server_name":"hy.example.com","insecure":true}}}},
  {{"type":"wireguard","tag":"sb-wg","server":"203.0.113.55","server_port":51820}},
  {{"type":"direct","tag":"direct"}}
]}}"#
    )
}

fn check_singbox(r: &vpn_core::parse::ImportReport) {
    assert_eq!(r.profiles.len(), 5, "{:?}", r.skipped);
    assert_eq!(r.skipped.len(), 1, "selector and direct are not counted, wireguard is skipped");
    let p = r.profiles.iter().find(|p| p.name == "sb-reality").unwrap();
    assert!(matches!(&p.security, Security::Reality { public_key, fingerprint, short_id, .. } if public_key == PBK && fingerprint == "firefox" && short_id == "c3d4"));
    let v = r.profiles.iter().find(|p| p.name == "sb-vmess-ws").unwrap();
    assert!(matches!(&v.transport, Transport::Ws { path, host } if path == "/v" && host.as_deref() == Some("v.example.com")));
    assert!(matches!(v.security, Security::None));
    let t = r.profiles.iter().find(|p| p.name == "sb-trojan-hu").unwrap();
    assert!(matches!(&t.transport, Transport::HttpUpgrade { path, .. } if path == "/hu"));
    let s = r.profiles.iter().find(|p| p.name == "sb-ss").unwrap();
    assert!(matches!(&s.protocol, Protocol::Shadowsocks { method, password } if method == "2022-blake3-aes-128-gcm" && password == "cGFzc3dvcmQxMjM0NTY3OA=="));
    let h = r.profiles.iter().find(|p| p.name == "sb-hy2").unwrap();
    assert!(matches!(&h.protocol, Protocol::Hysteria2 { obfs, obfs_password, .. } if obfs.as_deref() == Some("salamander") && obfs_password.as_deref() == Some("ob")));
}

#[test]
fn pasted_singbox_json_is_detected() {
    check_singbox(&import_text(&singbox_json()));
}

#[test]
fn plain_link_lists_are_not_mistaken_for_configs() {
    let r = import_text(&format!("vless://{UUID}@203.0.113.70:443?security=tls#plain\n"));
    assert_eq!(r.profiles.len(), 1);
    assert_eq!(r.profiles[0].group, "");
}

#[test]
fn unknown_app_is_an_error() {
    assert!(vpn_core::apps::import("nope", None).is_err());
}

/// Counts what each locally installed app would import. Prints counts and skip reasons only.
#[test]
#[ignore]
fn real_installs_counts() {
    for d in vpn_core::apps::detect() {
        println!("{} [{}] at {}: {} importable, {} skipped, note: {}", d.name, d.app, d.path.display(), d.profiles, d.skipped, d.note.as_deref().unwrap_or("-"));
        let r = vpn_core::apps::import(d.app, Some(&d.path));
        if let Ok(r) = r {
            let mut reasons: Vec<String> = r.skipped.iter().map(|s| format!("{}: {}", s.scheme, s.reason)).collect();
            reasons.sort();
            reasons.dedup();
            let mut kinds: Vec<String> = r.profiles.iter().map(|p| p.summary()).collect();
            kinds.sort();
            println!("    duplicates {}, kinds {:?}, skip reasons {:?}", r.duplicates, kinds, reasons);
        }
    }
}

fn xray_config() -> String {
    format!(
        r#"{{
  "remarks": "Provider Frankfurt",
  "log": {{"loglevel": "warning"}},
  "inbounds": [{{"port": 10808, "protocol": "socks", "settings": {{"udp": true}}}}],
  "outbounds": [
    {{"tag": "proxy", "protocol": "vless",
      "settings": {{"vnext": [{{"address": "203.0.113.80", "port": 443, "users": [{{"id": "{UUID}", "flow": "xtls-rprx-vision", "encryption": "none"}}]}}]}},
      "streamSettings": {{"network": "tcp", "security": "reality",
        "realitySettings": {{"serverName": "www.example.com", "fingerprint": "chrome", "publicKey": "{PBK}", "shortId": "6ba85179e30d4fc2", "spiderX": "/"}},
        "sockopt": {{"dialerProxy": "fragment"}}}}}},
    {{"tag": "fragment", "protocol": "freedom", "settings": {{"fragment": {{"packets": "tlshello", "length": "100-200", "interval": "10-20"}}}}}},
    {{"tag": "direct", "protocol": "freedom"}},
    {{"tag": "block", "protocol": "blackhole"}}
  ],
  "routing": {{"rules": []}}
}}"#
    )
}

#[test]
fn pasted_xray_config_gives_its_server_and_notes_the_fragment() {
    let r = import_text(&xray_config());
    assert_eq!(r.profiles.len(), 1, "{:?}", r.skipped);
    assert!(r.skipped.is_empty(), "freedom and blackhole aren't servers");
    let p = &r.profiles[0];
    assert_eq!(p.name, "Provider Frankfurt");
    assert_eq!(p.group, "From Xray");
    assert!(matches!(&p.protocol, Protocol::Vless { id, flow, encryption } if id == UUID && flow.as_deref() == Some("xtls-rprx-vision") && encryption == "none"));
    assert!(
        matches!(&p.security, Security::Reality { public_key, short_id, sni, spider_x, .. } if public_key == PBK && short_id == "6ba85179e30d4fc2" && sni == "www.example.com" && spider_x.as_deref() == Some("/"))
    );
    assert_eq!(r.notes.len(), 1, "{:?}", r.notes);
    assert!(r.notes[0].contains("TLS fragment") && r.notes[0].contains("Split the TLS hello"), "{}", r.notes[0]);
}

#[test]
fn an_xray_config_keeps_its_own_splits_and_cipher_suites() {
    let cfg = r#"{"remarks":"FF","outbounds":[{"protocol":"trojan","tag":"proxy","settings":{"servers":[{"address":"203.0.113.90","port":443,"password":"pw"}]},
        "streamSettings":{"network":"ws","wsSettings":{"path":"/"},"security":"tls","tlsSettings":{"serverName":"cdn.example.com","fingerprint":"unsafe","cipherSuites":"TLS_AES_128_GCM_SHA256:TLS_AES_256_GCM_SHA384"},
        "finalmask":{"tcp":[{"type":"fragment","settings":{"packets":"tlshello","lengths":["0","104","1"],"delays":["0"]}}]}}}]}"#;
    let r = import_text(cfg);
    assert_eq!(r.profiles.len(), 1, "{:?}", r.skipped);
    assert!(r.notes.is_empty(), "{:?}", r.notes);
    let p = &r.profiles[0];
    assert!(matches!(&p.security, Security::Tls { fingerprint: Some(f), .. } if f == "unsafe"));
    assert_eq!(p.extra.get("cs").map(String::as_str), Some("TLS_AES_128_GCM_SHA256:TLS_AES_256_GCM_SHA384"));
    let masks = vpn_core::antifilter::link_masks(p).unwrap();
    assert_eq!(masks[0]["settings"]["lengths"], serde_json::json!(["0", "104", "1"]));
}

#[test]
fn xray_json_subscriptions_are_arrays_of_configs() {
    let socks = r#"{"remarks":"Socks","outbounds":[{"protocol":"socks","tag":"proxy","settings":{"servers":[{"address":"203.0.113.81","port":1080,"users":[{"user":"u","pass":"p"}]}]}},{"protocol":"freedom","tag":"direct"}]}"#;
    let http = r#"{"remarks":"Http TLS","outbounds":[{"protocol":"http","tag":"proxy","settings":{"servers":[{"address":"proxy.example.com","port":443,"users":[{"user":"h","pass":"q"}]}]},
        "streamSettings":{"network":"raw","security":"tls","tlsSettings":{"serverName":"proxy.example.com","allowInsecure":false}}}]}"#;
    let ws = format!(
        r#"{{"remarks":"WS","outbounds":[{{"protocol":"vmess","tag":"proxy","settings":{{"vnext":[{{"address":"203.0.113.82","port":443,"users":[{{"id":"{UUID}","alterId":0,"security":"auto"}}]}}]}},
        "streamSettings":{{"network":"ws","wsSettings":{{"path":"/ray","headers":{{"Host":"cdn.example.com"}}}},"security":"tls","tlsSettings":{{"serverName":"cdn.example.com","alpn":["h2","http/1.1"],"fingerprint":"firefox"}}}}}}]}}"#
    );
    // Xray's newer flat form, and a chain through another server.
    let flat = r#"{"remarks":"Flat","outbounds":[{"protocol":"trojan","tag":"a","settings":{"address":"203.0.113.83","port":443,"password":"pw"},"streamSettings":{"network":"xhttp","xhttpSettings":{"path":"/x","mode":"packet-up","extra":{"xPaddingBytes":"100-1000"}},"security":"tls","sockopt":{"dialerProxy":"b"}}},
        {"protocol":"shadowsocks","tag":"b","settings":{"servers":[{"address":"203.0.113.84","port":8388,"method":"aes-128-gcm","password":"pw"}]}}]}"#;
    let text = format!("[{socks},{http},{ws},{flat}]");
    let r = import_text(&text);
    assert_eq!(r.profiles.len(), 5, "{:?}", r.skipped);
    let get = |n: &str| r.profiles.iter().find(|p| p.name == n).unwrap_or_else(|| panic!("{n} missing: {:?}", r.profiles.iter().map(|p| &p.name).collect::<Vec<_>>()));
    assert_eq!(get("Socks").protocol, Protocol::Socks { user: Some("u".into()), pass: Some("p".into()) });
    let h = get("Http TLS");
    assert_eq!(h.protocol, Protocol::Http { user: Some("h".into()), pass: Some("q".into()) });
    assert!(matches!(&h.security, Security::Tls { sni, .. } if sni.as_deref() == Some("proxy.example.com")));
    let w = get("WS");
    assert!(matches!(&w.transport, Transport::Ws { path, host } if path == "/ray" && host.as_deref() == Some("cdn.example.com")));
    assert!(matches!(&w.security, Security::Tls { alpn, fingerprint, .. } if alpn.len() == 2 && fingerprint.as_deref() == Some("firefox")));
    let a = get("Flat a");
    assert!(matches!(&a.protocol, Protocol::Trojan { password } if password == "pw"));
    assert!(matches!(&a.transport, Transport::Xhttp { path, mode, extra: Some(e), .. } if path == "/x" && mode.as_deref() == Some("packet-up") && e["xPaddingBytes"] == "100-1000"));
    assert!(matches!(&get("Flat b").protocol, Protocol::Shadowsocks { method, .. } if method == "aes-128-gcm"));
    assert_eq!(r.notes.len(), 1);
    assert!(r.notes[0].contains("chain of “Flat a” through “b”"), "{}", r.notes[0]);
}

#[test]
fn xray_hysteria_wireguard_and_kcp_outbounds_are_read() {
    let text = format!(
        r#"{{"outbounds":[
  {{"tag":"hy","protocol":"hysteria","settings":{{"version":2,"address":"203.0.113.85","port":443}},
    "streamSettings":{{"network":"hysteria","hysteriaSettings":{{"version":2,"auth":"secret"}},"security":"tls","tlsSettings":{{"serverName":"hy.example.com"}},
      "finalmask":{{"udp":[{{"type":"udphop","settings":{{"mode":"intervalLocal,intervalRemote","interval":"20-40","remotePorts":"443,20000-30000"}}}},{{"type":"salamander","settings":{{"password":"ob"}}}}]}}}}}},
  {{"tag":"wg","protocol":"wireguard","settings":{{"secretKey":"cHJpdmF0ZQ==","address":["10.0.0.2/32"],"peers":[{{"publicKey":"cHVibGlj","endpoint":"[2001:db8::9]:51820"}}],"reserved":[1,2,3],"mtu":1280}}}},
  {{"tag":"kcp","protocol":"vless","settings":{{"vnext":[{{"address":"203.0.113.86","port":8443,"users":[{{"id":"{UUID}"}}]}}]}},"streamSettings":{{"network":"kcp","kcpSettings":{{"seed":"s33d","header":{{"type":"wechat-video"}}}}}}}},
  {{"tag":"kcp-masks","protocol":"vless","settings":{{"vnext":[{{"address":"203.0.113.88","port":8443,"users":[{{"id":"{UUID}"}}]}}]}},"streamSettings":{{"network":"kcp",
      "finalmask":{{"udp":[{{"type":"mkcp-legacy","settings":{{"value":"s33d"}}}},{{"type":"mkcp-legacy","settings":{{"header":"wechat"}}}}]}}}}}},
  {{"tag":"gecko","protocol":"hysteria","settings":{{"version":2,"address":"203.0.113.89","port":443}},"streamSettings":{{"network":"hysteria","hysteriaSettings":{{"version":2,"auth":"secret"}},
      "finalmask":{{"udp":[{{"type":"salamander","settings":{{"password":"ob","packetSize":"600-900"}}}}]}}}}}},
  {{"tag":"tor","protocol":"tuic","settings":{{}}}}
]}}"#
    );
    let r = import_text(&text);
    assert_eq!(r.profiles.len(), 5, "{:?}", r.skipped);
    assert_eq!(r.skipped.len(), 1);
    assert!(r.skipped[0].reason.contains("tuic"), "{:?}", r.skipped);
    let hy = r.profiles.iter().find(|p| p.name == "hy").unwrap();
    assert!(matches!(&hy.protocol, Protocol::Hysteria2 { password, obfs, obfs_password } if password == "secret" && obfs.as_deref() == Some("salamander") && obfs_password.as_deref() == Some("ob")));
    assert_eq!(hy.extra.get("mport").map(String::as_str), Some("443,20000-30000"));
    assert_eq!(hy.extra.get("hop-interval").map(String::as_str), Some("20-40"));
    let wg = r.profiles.iter().find(|p| p.name == "wg").unwrap();
    assert_eq!((wg.address.as_str(), wg.port), ("2001:db8::9", 51820));
    assert!(
        matches!(&wg.protocol, Protocol::Wireguard { secret_key, peer_public_key, address, reserved, mtu } if secret_key == "cHJpdmF0ZQ==" && peer_public_key == "cHVibGlj" && address == &["10.0.0.2/32"] && reserved.as_deref() == Some(&[1, 2, 3][..]) && *mtu == Some(1280))
    );
    for name in ["kcp", "kcp-masks"] {
        let k = r.profiles.iter().find(|p| p.name == name).unwrap();
        assert!(matches!(&k.transport, Transport::Kcp { seed, header } if seed.as_deref() == Some("s33d") && header.as_deref() == Some("wechat-video")), "{name}");
    }
    let g = r.profiles.iter().find(|p| p.name == "gecko").unwrap();
    assert!(matches!(&g.protocol, Protocol::Hysteria2 { obfs, .. } if obfs.as_deref() == Some("gecko")));
    assert_eq!(vpn_core::antifilter::gecko_sizes(g), (600, 900));
}

#[test]
fn a_single_xray_outbound_is_one_server_and_junk_json_is_not_a_config() {
    let one = r#"{"protocol":"trojan","tag":"lone","settings":{"servers":[{"address":"203.0.113.87","port":443,"password":"pw"}]},"streamSettings":{"security":"tls","tlsSettings":{"serverName":"t.example"}}}"#;
    let r = import_text(one);
    assert_eq!(r.profiles.len(), 1, "{:?}", r.skipped);
    assert_eq!(r.profiles[0].name, "lone");
    for junk in [r#"{"hello": "world"}"#, "[1, 2, 3]", r#"{"outbounds": "nope"}"#, "{not json"] {
        let r = import_text(junk);
        assert!(r.profiles.is_empty(), "{junk}");
        assert!(r.notes.is_empty(), "{junk}");
    }
}

#[test]
fn clash_and_singbox_socks_and_http_proxies() {
    let clash = r#"proxies:
  - {name: c-socks, type: socks5, server: 203.0.113.90, port: 1080, username: u, password: p}
  - {name: c-http, type: http, server: 203.0.113.91, port: 8443, username: h, password: q, tls: true, sni: h.example, skip-cert-verify: true}
  - {name: c-open, type: http, server: 203.0.113.92, port: 3128}
"#;
    let r = import_text(clash);
    assert_eq!(r.profiles.len(), 3, "{:?}", r.skipped);
    assert_eq!(r.profiles[0].protocol, Protocol::Socks { user: Some("u".into()), pass: Some("p".into()) });
    assert_eq!(r.profiles[1].protocol, Protocol::Http { user: Some("h".into()), pass: Some("q".into()) });
    assert!(matches!(&r.profiles[1].security, Security::Tls { sni, allow_insecure: true, .. } if sni.as_deref() == Some("h.example")));
    assert_eq!(r.profiles[2].protocol, Protocol::Http { user: None, pass: None });
    assert_eq!(r.profiles[2].port, 3128);

    let sb = r#"{"outbounds":[
  {"type":"socks","tag":"s-socks","server":"203.0.113.93","server_port":1080,"version":"5","username":"u","password":"p"},
  {"type":"socks","tag":"s-socks4","server":"203.0.113.94","server_port":1080,"version":"4"},
  {"type":"http","tag":"s-http","server":"203.0.113.95","server_port":443,"username":"h","password":"q","tls":{"enabled":true,"server_name":"h.example"}}
]}"#;
    let r = import_text(sb);
    assert_eq!(r.profiles.len(), 2, "{:?}", r.skipped);
    assert_eq!(r.skipped.len(), 1, "SOCKS4 isn't supported");
    assert_eq!(r.profiles[0].protocol, Protocol::Socks { user: Some("u".into()), pass: Some("p".into()) });
    assert!(matches!(&r.profiles[1].security, Security::Tls { sni, .. } if sni.as_deref() == Some("h.example")));
}

#[test]
fn xray_proxies_over_other_transports_are_skipped_and_proxy_tags_dont_name_servers() {
    let ws = r#"{"remarks":"SW","outbounds":[{"protocol":"socks","settings":{"servers":[{"address":"203.0.113.85","port":1080}]},"streamSettings":{"network":"ws","wsSettings":{"path":"/x"}}}]}"#;
    let r = import_text(ws);
    assert!(r.profiles.is_empty(), "a SOCKS proxy over WebSocket must not come in as plain TCP");
    assert_eq!(r.skipped.len(), 1);
    assert!(r.skipped[0].reason.contains("ws"), "{}", r.skipped[0].reason);
    let tagged = r#"{"outbounds":[{"tag":"proxy","protocol":"socks","settings":{"servers":[{"address":"203.0.113.86","port":1080}]}}]}"#;
    let r = import_text(tagged);
    assert_eq!(r.profiles.len(), 1, "{:?}", r.skipped);
    assert_eq!(r.profiles[0].name, "203.0.113.86");
}
