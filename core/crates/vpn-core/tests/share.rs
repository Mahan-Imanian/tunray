// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use vpn_core::model::{Profile, Protocol, Security, Transport};
use vpn_core::parse::{import_text, parse_link};
use vpn_core::share::{ShareError, to_link, to_links};

const UUID: &str = "1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10";
const PBK: &str = "q3Jt0JcVbH5mSx2b8tQe3n1ZgKp7rLw9yUa6dFh4XcM";

/// What a server is, with the parts a link can't carry in a fixed form made comparable: group isn't in links, and
/// JSON objects in extra fields may come back with their keys in another order.
fn normal(p: &Profile) -> serde_json::Value {
    let mut v = serde_json::to_value(p).unwrap();
    v.as_object_mut().unwrap().remove("group");
    if let Some(extra) = v.get_mut("extra").and_then(|e| e.as_object_mut()) {
        for val in extra.values_mut() {
            if let Some(s) = val.as_str()
                && let Ok(j) = serde_json::from_str::<serde_json::Value>(s)
                && (j.is_object() || j.is_array())
            {
                *val = j;
            }
        }
    }
    v
}

fn round_trip(p: &Profile) {
    let link = to_link(p).unwrap_or_else(|e| panic!("{} gave {e}", p.name));
    let back = parse_link(&link).unwrap_or_else(|e| panic!("{} gave a link that doesn't parse ({e}): {link}", p.name));
    assert_eq!(normal(&back), normal(p), "{link}");
    assert_eq!(back.id, p.id, "{link}");
    // Writing it again gives the same link, so sharing a shared server doesn't drift.
    assert_eq!(to_link(&back).unwrap(), link);
}

fn vmess(json: &str) -> String {
    format!("vmess://{}", STANDARD.encode(json))
}

fn corpus() -> Vec<String> {
    let extra = percent_encoding::utf8_percent_encode(r#"{"xPaddingBytes":"100-1000","noGRPCHeader":false}"#, percent_encoding::NON_ALPHANUMERIC).to_string();
    let ss_ui = URL_SAFE_NO_PAD.encode("2022-blake3-aes-128-gcm:cGFzc3dvcmQ=");
    let legacy = STANDARD.encode("aes-256-gcm:pw@203.0.113.15:8388");
    vec![
        // From tests/parser.rs.
        format!("vless://{UUID}@203.0.113.10:443?type=tcp&security=reality&pbk={PBK}&sid=ab12&sni=www.example.com&fp=chrome&flow=xtls-rprx-vision&encryption=none#de-fra-01"),
        format!("vless://{UUID}@203.0.113.11:443?type=xhttp&path=%2Fapi&host=cdn.example.net&mode=packet-up&security=reality&pbk={PBK}&sid=&sni=cdn.example.net&extra={extra}#nl-ams-02"),
        vmess(&format!(
            r#"{{"v":"2","ps":"uk","add":"203.0.113.12","port":"443","id":"{UUID}","aid":"0","scy":"auto","net":"ws","host":"uk.example.com","path":"/ws","tls":"tls","sni":"uk.example.com"}}"#
        )),
        "trojan://secret@203.0.113.13:443?sni=ny.example.com#ny".into(),
        format!("ss://{ss_ui}@203.0.113.14:8388#se"),
        format!("ss://{legacy}#old"),
        "hy2://pass@203.0.113.16:8443?sni=hy.example.com&obfs=salamander&obfs-password=x#tr".into(),
        "wireguard://cHJpdmF0ZWtleQ%3D%3D@203.0.113.17:51820?publickey=cHVibGlja2V5&address=10.0.0.2%2F32,fd00::2%2F128&reserved=1,2,3&mtu=1280#office".into(),
        "hy2://pass@203.0.113.16:443,20000-30000?sni=hy.example.com&hop-interval=20s#hop".into(),
        "hysteria2://pass@hy.example.com:20000-30000/?sni=hy.example.com#range".into(),
        "hy2://pass@[2001:db8::1]:443,5000-6000?sni=hy.example.com#v6".into(),
        "hy2://pass@203.0.113.16:443?sni=hy.example.com&mport=443,20000-30000&mportHopInt=10-40#field".into(),
        format!("vless://{UUID}@203.0.113.10:443?security=reality&pbk={PBK}&sni=a.example&brandNewServerField=42&another=yes#x"),
        "trojan://pw@203.0.113.40:443?security=tls&sni=a.example.com#%F0%9F%87%AE%F0%9F%87%B7%20Tehran%20%D8%B3%D8%B1%D9%88%D8%B1".into(),
        "hy2://abcdefghijklmno/pqrstuvw@203.0.113.60:20000/?sni=hy.example.com&obfs=salamander&obfs-password=x#hop".into(),
        format!("vless://{UUID}@例子.测试:443?security=tls&sni=example.com&type=tcp#idn"),
        format!("vless://{UUID}@[2001:db8::1]:443?security=tls&sni=example.com&type=tcp#v6"),
        // Every transport and security form, and awkward characters in secrets and names.
        format!("vless://{UUID}@203.0.113.80:443?type=grpc&serviceName=svc&mode=multi&authority=a.example&security=tls&sni=g.example&alpn=h2,http%2F1.1&fp=firefox#grpc multi"),
        format!("vless://{UUID}@203.0.113.81:443?type=httpupgrade&path=%2Fhu%3Fed%3D2048&host=h.example&security=tls&allowInsecure=1&pcs={}#hu", "ab".repeat(32)),
        format!("vless://{UUID}@203.0.113.82:443?type=kcp&seed=s33d&headerType=wechat-video#kcp"),
        format!("vless://{UUID}@203.0.113.83:80?type=tcp&headerType=http&host=a.example,b.example&path=%2F#http header"),
        format!("vless://{UUID}@203.0.113.84:443?type=xhttp&path=%2F&security=reality&pbk={PBK}&sni=r.example&fp=safari&sid=00ff&spx=%2Fspider&pqv=bW9jaw#pq"),
        "trojan://p%40ss%3Aw%2Frd%2B%3D@203.0.113.85:443?security=none&type=ws&path=%2Ft#plain trojan".into(),
        "trojan://pw@203.0.113.86:443?type=grpc&serviceName=t&security=reality&pbk=key&sni=r.example#trojan reality".into(),
        "ss://YWVzLTEyOC1nY206cHc@203.0.113.87:8388/?plugin=obfs-local%3Bobfs%3Dhttp#with plugin".into(),
        "hy2://user:pass@203.0.113.88:443?insecure=1&sni=h.example&pinSHA256=abcd#user pass".into(),
        "wg://a2V5@203.0.113.89:51820?publickey=cHVi#no extras".into(),
        // VMess in the shapes v2rayN writes.
        vmess(&format!(
            r#"{{"v":"2","ps":"vm grpc","add":"203.0.113.90","port":443,"id":"{UUID}","aid":0,"scy":"aes-128-gcm","net":"grpc","type":"multi","path":"gsvc","tls":"tls","sni":"g.example","alpn":"h2","fp":"chrome"}}"#
        )),
        vmess(&format!(r#"{{"v":"2","ps":"vm kcp","add":"203.0.113.91","port":"8443","id":"{UUID}","aid":"4","scy":"auto","net":"kcp","type":"srtp","path":"seed1","tls":""}}"#)),
        vmess(&format!(r#"{{"v":"2","ps":"vm kcp bare","add":"203.0.113.95","port":"8443","id":"{UUID}","aid":"0","net":"kcp","tls":""}}"#)),
        vmess(&format!(
            r#"{{"v":"2","ps":"vm xhttp","add":"203.0.113.92","port":"443","id":"{UUID}","aid":"0","net":"xhttp","type":"stream-up","host":"x.example","path":"/x","tls":"tls","extra":{{"xmux":{{"maxConcurrency":"16-32"}}}}}}"#
        )),
        vmess(&format!(
            r#"{{"v":"2","ps":"vm tcp","add":"203.0.113.93","port":"80","id":"{UUID}","aid":"0","net":"tcp","type":"http","host":"h.example","path":"/p","tls":"","pcs":"cd","custom":7}}"#
        )),
        vmess(&format!(r#"{{"v":"2","ps":"vm hu","add":"203.0.113.94","port":"443","id":"{UUID}","aid":"0","net":"httpupgrade","host":"u.example","path":"/u","tls":"tls","allowInsecure":true}}"#)),
    ]
}

#[test]
fn every_parser_fixture_survives_a_round_trip() {
    let links = corpus();
    for l in &links {
        let p = parse_link(l).unwrap_or_else(|e| panic!("fixture doesn't parse ({e}): {l}"));
        round_trip(&p);
    }
}

#[test]
fn servers_from_other_apps_survive_a_round_trip() {
    let clash = format!(
        r#"proxies:
  - {{name: clash-reality, type: vless, server: 203.0.113.40, port: 443, uuid: {UUID}, flow: xtls-rprx-vision, tls: true, servername: www.example.com, client-fingerprint: chrome, reality-opts: {{public-key: {PBK}, short-id: "0a1b"}}}}
  - {{name: clash-xhttp, type: vless, server: 203.0.113.41, port: 443, uuid: {UUID}, tls: true, servername: x.example.com, network: xhttp, xhttp-opts: {{path: /up, host: x.example.com, mode: packet-up}}}}
  - {{name: clash-vmess-grpc, type: vmess, server: 203.0.113.42, port: 443, uuid: {UUID}, alterId: 0, cipher: auto, tls: true, network: grpc, grpc-opts: {{grpc-service-name: gsvc}}}}
  - {{name: clash-trojan-ws, type: trojan, server: 203.0.113.43, port: 443, password: pw, sni: t.example.com, network: ws, ws-opts: {{path: /tw, headers: {{Host: t.example.com}}}}}}
  - {{name: clash-ss, type: ss, server: 203.0.113.44, port: 8388, cipher: chacha20-ietf-poly1305, password: pw}}
  - {{name: clash-hy2, type: hysteria2, server: 203.0.113.45, port: 443, password: pw, sni: hy.example.com, skip-cert-verify: true}}
"#
    );
    let singbox = format!(
        r#"{{"outbounds":[
  {{"type":"vless","tag":"sb-reality","server":"203.0.113.50","server_port":443,"uuid":"{UUID}","flow":"xtls-rprx-vision","tls":{{"enabled":true,"server_name":"www.example.com","utls":{{"enabled":true,"fingerprint":"firefox"}},"reality":{{"enabled":true,"public_key":"{PBK}","short_id":"c3d4"}}}}}},
  {{"type":"vmess","tag":"sb-vmess-ws","server":"203.0.113.51","server_port":80,"uuid":"{UUID}","security":"auto","alter_id":0,"transport":{{"type":"ws","path":"/v","headers":{{"Host":"v.example.com"}}}}}},
  {{"type":"trojan","tag":"sb-trojan-hu","server":"203.0.113.52","server_port":443,"password":"pw","tls":{{"enabled":true,"server_name":"t.example.com","alpn":["h2"]}},"transport":{{"type":"httpupgrade","path":"/hu","host":"t.example.com"}}}},
  {{"type":"shadowsocks","tag":"sb-ss","server":"203.0.113.53","server_port":8388,"method":"2022-blake3-aes-128-gcm","password":"cGFzc3dvcmQxMjM0NTY3OA=="}},
  {{"type":"hysteria2","tag":"sb-hy2","server":"203.0.113.54","server_port":443,"password":"pw","obfs":{{"type":"salamander","password":"ob"}},"tls":{{"enabled":true,"server_name":"hy.example.com","insecure":true}}}}
]}}"#
    );
    let mut n = 0;
    for text in [clash, singbox] {
        let r = import_text(&text);
        assert!(r.profiles.len() >= 5, "{:?}", r.skipped);
        for p in &r.profiles {
            round_trip(p);
            n += 1;
        }
    }
    assert_eq!(n, 11);
}

#[test]
fn links_carry_the_name_and_escape_secrets() {
    let p = parse_link("trojan://p%40ss%3Aw%2Frd@203.0.113.85:443?security=tls&sni=t.example#Paris%20%231").unwrap();
    let link = to_link(&p).unwrap();
    assert!(link.starts_with("trojan://p%40ss%3Aw%2Frd@203.0.113.85:443?"), "{link}");
    assert!(link.ends_with("#Paris%20%231"), "{link}");
    let mut renamed = p.clone();
    renamed.name = "Renamed here".into();
    assert!(to_link(&renamed).unwrap().ends_with("#Renamed%20here"));
}

#[test]
fn vmess_links_are_v2rayn_json() {
    let p = parse_link(&vmess(&format!(r#"{{"v":"2","ps":"vm","add":"203.0.113.12","port":"443","id":"{UUID}","aid":"0","scy":"auto","net":"ws","host":"h","path":"/ws","tls":"tls"}}"#))).unwrap();
    let link = to_link(&p).unwrap();
    let body = STANDARD.decode(link.trim_start_matches("vmess://")).unwrap();
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!((v["v"].as_str(), v["ps"].as_str(), v["port"].as_str(), v["net"].as_str(), v["tls"].as_str()), (Some("2"), Some("vm"), Some("443"), Some("ws"), Some("tls")));
}

#[test]
fn a_saved_pin_goes_into_the_link() {
    let mut p = parse_link(&format!("vless://{UUID}@203.0.113.81:443?type=tcp&security=tls&allowInsecure=1#pinned")).unwrap();
    p.extra.insert("pcs".into(), "ab".repeat(32));
    let back = parse_link(&to_link(&p).unwrap()).unwrap();
    assert_eq!(back.extra.get("pcs"), Some(&"ab".repeat(32)));
}

#[test]
fn openvpn_and_impossible_shapes_are_refused() {
    let o = vpn_core::parse::ovpn::parse_ovpn("client\nremote vpn.example.net 1194\n", Some("office")).unwrap().profile;
    assert_eq!(to_link(&o), Err(ShareError::Unsupported("OpenVPN")));
    let mut v = parse_link(&format!("vless://{UUID}@203.0.113.10:443?type=tcp#x")).unwrap();
    v.transport = Transport::Udp;
    assert!(to_link(&v).is_err());
    let mut m = parse_link(&vmess(&format!(r#"{{"v":"2","ps":"vm","add":"203.0.113.12","port":"443","id":"{UUID}","net":"tcp"}}"#))).unwrap();
    m.security = Security::Reality { sni: "a".into(), fingerprint: "chrome".into(), public_key: "k".into(), short_id: String::new(), spider_x: None, mldsa65_verify: None };
    assert!(to_link(&m).is_err());
    let good = parse_link("trojan://pw@203.0.113.13:443#t").unwrap();
    let (links, skipped) = to_links([&good, &o, &good]);
    assert_eq!(links.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["t", "t"]);
    assert_eq!(skipped, vec!["office".to_string()]);
    assert!(matches!(good.protocol, Protocol::Trojan { .. }));
}

#[test]
fn old_vmess_extras_saved_as_json_text_come_back_as_text() {
    // Before, text fields from vmess links were saved with their JSON quotes.
    let mut p = parse_link(&vmess(&format!(r#"{{"v":"2","ps":"vm","add":"203.0.113.12","port":"443","id":"{UUID}","net":"tcp"}}"#))).unwrap();
    p.extra.insert("pcs".into(), "\"cd\"".into());
    let back = parse_link(&to_link(&p).unwrap()).unwrap();
    assert_eq!(back.extra.get("pcs").map(String::as_str), Some("cd"));
}

#[test]
fn socks_servers_share_as_v2rayn_links() {
    for l in [
        "socks://YWxpY2U6cHc@203.0.113.30:1080#v2rayN",
        "socks5://bob:s%3Acret@proxy.example.com:1081#plain",
        "socks://203.0.113.31:1080#open",
        "socks://u:p@203.0.113.31:443?security=tls&sni=s.example&custom=1#tls",
        "socks5://a%3Ab:c@203.0.113.32:1080#colon",
        "socks5://a%3Ab@203.0.113.32:1080#colon-no-pass",
    ] {
        round_trip(&parse_link(l).unwrap());
    }
    let p = parse_link("socks5://bob:s%3Acret@proxy.example.com:1081#plain").unwrap();
    let link = to_link(&p).unwrap();
    assert_eq!(link, format!("socks://{}@proxy.example.com:1081#plain", URL_SAFE_NO_PAD.encode("bob:s:cret")));
    let colon = to_link(&parse_link("socks5://a%3Ab:c@203.0.113.32:1080#colon").unwrap()).unwrap();
    assert_eq!(colon, "socks://a%3Ab:c@203.0.113.32:1080#colon");
}

#[test]
fn xray_json_servers_survive_a_round_trip_and_http_proxies_have_no_link() {
    let text = format!(
        r#"[
  {{"remarks":"x-vless","outbounds":[{{"protocol":"vless","tag":"proxy","settings":{{"vnext":[{{"address":"203.0.113.100","port":443,"users":[{{"id":"{UUID}","flow":"xtls-rprx-vision","encryption":"none"}}]}}]}},
    "streamSettings":{{"network":"raw","security":"reality","realitySettings":{{"serverName":"www.example.com","fingerprint":"chrome","publicKey":"{PBK}","shortId":"ab"}}}}}}]}},
  {{"remarks":"x-vmess","outbounds":[{{"protocol":"vmess","settings":{{"vnext":[{{"address":"203.0.113.101","port":443,"users":[{{"id":"{UUID}","alterId":0,"security":"auto"}}]}}]}},
    "streamSettings":{{"network":"grpc","grpcSettings":{{"serviceName":"g","multiMode":true}},"security":"tls","tlsSettings":{{"serverName":"g.example"}}}}}}]}},
  {{"remarks":"x-socks","outbounds":[{{"protocol":"socks","settings":{{"servers":[{{"address":"203.0.113.102","port":1080,"users":[{{"user":"u","pass":"p"}}]}}]}}}}]}},
  {{"remarks":"x-http","outbounds":[{{"protocol":"http","settings":{{"servers":[{{"address":"203.0.113.103","port":8080}}]}}}}]}}
]"#
    );
    let r = import_text(&text);
    assert_eq!(r.profiles.len(), 4, "{:?}", r.skipped);
    for p in &r.profiles {
        if matches!(p.protocol, Protocol::Http { .. }) {
            assert_eq!(to_link(p), Err(ShareError::Unsupported("HTTP proxy")));
        } else {
            round_trip(p);
        }
    }
}
