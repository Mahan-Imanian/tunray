// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use vpn_core::model::{Protocol, Transport};
use vpn_core::parse::import_text;
use vpn_core::parse::ovpn::{OvpnError, OvpnFile, looks_like_ovpn, parse_ovpn, parse_ovpn_with, verify_clean};

const CLIENT: &str = "client
dev tun
proto tcp
remote vpn.example.net 443
cipher AES-128-CBC
auth SHA1
resolv-retry infinite
nobind
persist-key
persist-tun
verb 3
<ca>
-----BEGIN CERTIFICATE-----
MIIBszCCAVmgAwIBAgIUSynthetic
-----END CERTIFICATE-----
</ca>
<cert>
-----BEGIN CERTIFICATE-----
MIIBszCCAVmgAwIBAgIUSyntheticCert
-----END CERTIFICATE-----
</cert>
<key>
-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49Synthetic
-----END PRIVATE KEY-----
</key>
";

fn config_of(text: &str) -> String {
    match parse_ovpn(text, Some("Test")).unwrap().profile.protocol {
        Protocol::OpenVpn { config, .. } => config,
        p => panic!("not OpenVPN: {p:?}"),
    }
}

#[test]
fn a_client_config_becomes_one_openvpn_server() {
    let o = parse_ovpn(CLIENT, Some("Tokyo")).unwrap();
    assert_eq!(o.profile.name, "Tokyo");
    assert_eq!(o.profile.address, "vpn.example.net");
    assert_eq!(o.profile.port, 443);
    assert!(matches!(o.profile.transport, Transport::Tcp { .. }));
    assert_eq!(o.profile.protocol.name(), "OpenVPN");
    let cfg = config_of(CLIENT);
    for kept in ["remote vpn.example.net 443", "cipher AES-128-CBC", "<ca>", "</key>", "MIGHAgEAMBMGByqGSM49Synthetic"] {
        assert!(cfg.contains(kept), "missing {kept} in {cfg}");
    }
    // TunRay sets these itself.
    assert!(!cfg.contains("dev tun") && !cfg.contains("verb 3"), "{cfg}");
    assert!(o.dropped.iter().any(|d| d.starts_with("dev:")) && o.dropped.iter().any(|d| d.starts_with("verb:")));
}

#[test]
fn commands_files_and_control_are_stripped() {
    let evil = format!(
        "{CLIENT}script-security 2\nup \"C:\\\\Windows\\\\System32\\\\cmd.exe /c calc\"\ndown evil.bat\nroute-up x.bat\nplugin evil.dll\nmanagement 0.0.0.0 7505\nlog C:\\\\Windows\\\\x.log\nlog-append y.log\nstatus s.txt\nwritepid p.txt\ncd C:\\\\\nconfig other.ovpn\ntls-verify v.bat\nauth-user-pass-verify a.bat via-env\nsetenv PATH x\nwindows-driver tap-windows6\ndev-node Ethernet\nsomething-new 1\n<script>\nrm -rf\n</script>\n"
    );
    let o = parse_ovpn(&evil, None).unwrap();
    let Protocol::OpenVpn { config, .. } = &o.profile.protocol else { panic!() };
    for gone in [
        "script-security",
        "up ",
        "down ",
        "route-up",
        "plugin",
        "management",
        "log ",
        "log-append",
        "status",
        "writepid",
        "cd ",
        "config ",
        "tls-verify",
        "auth-user-pass-verify",
        "setenv",
        "windows-driver",
        "dev-node",
        "something-new",
        "<script>",
        "calc",
        "rm -rf",
    ] {
        assert!(!config.lines().any(|l| l.starts_with(gone.trim_end()) && (gone.ends_with(' ') == l.starts_with(gone) || !gone.ends_with(' '))), "{gone} survived:\n{config}");
    }
    for d in ["script-security", "up", "down", "plugin", "management", "log", "status", "tls-verify", "setenv"] {
        assert!(o.dropped.iter().any(|x| x == &format!("{d}: runs commands or writes files")), "{d} not reported: {:?}", o.dropped);
    }
    assert!(o.dropped.iter().any(|x| x.starts_with("something-new:")));
    assert!(o.dropped.iter().any(|x| x.starts_with("<script>:")));
}

#[test]
fn file_references_must_be_inline() {
    let t = "client\nremote a.example 1194\nca ca.crt\n";
    assert_eq!(parse_ovpn(t, None).unwrap_err(), OvpnError::FileReference("ca".into()));
    let t = "client\nremote a.example 1194\nhttp-proxy proxy.example 8080 creds.txt\n";
    assert_eq!(parse_ovpn(t, None).unwrap_err(), OvpnError::FileReference("http-proxy".into()));
    let t = "client\nremote a.example 1194\ntls-auth [inline] 1\n<tls-auth>\nkey\n</tls-auth>\n";
    assert!(config_of(t).contains("tls-auth [inline] 1"));
}

#[test]
fn server_tap_and_static_key_configs_are_refused() {
    assert_eq!(parse_ovpn("server 10.8.0.0 255.255.255.0\nremote a 1\n", None).unwrap_err(), OvpnError::ServerConfig);
    assert_eq!(parse_ovpn("client\ndev tap\nremote a.example 1194\n", None).unwrap_err(), OvpnError::Tap);
    assert_eq!(parse_ovpn("remote a.example 1194\nsecret [inline]\n", None).unwrap_err(), OvpnError::StaticKey);
    assert_eq!(parse_ovpn("client\ndev tun\n", None).unwrap_err(), OvpnError::NoRemote);
    assert_eq!(parse_ovpn("client\nremote a.example 1194\n<ca>\nx\n", None).unwrap_err(), OvpnError::Unclosed("ca".into()));
    assert!(matches!(parse_ovpn("client\nremote a.example 99999\n", None).unwrap_err(), OvpnError::BadValue(_)));
    assert!(matches!(parse_ovpn("client\nremote a.exa$(cmd) 1194\n", None).unwrap_err(), OvpnError::BadValue(_)));
}

#[test]
fn auth_user_pass_is_noted_and_inline_details_are_taken_out() {
    let o = parse_ovpn("client\nremote a.example 1194 udp\nauth-user-pass\n", None).unwrap();
    let Protocol::OpenVpn { config, auth, needs_auth } = &o.profile.protocol else { panic!() };
    assert!(*needs_auth && auth.is_none() && !config.contains("auth-user-pass"));
    assert!(matches!(o.profile.transport, Transport::Udp));

    let o = parse_ovpn("client\nremote a.example 1194\nauth-user-pass\n<auth-user-pass>\nalice\ns3cret\n</auth-user-pass>\n", None).unwrap();
    let Protocol::OpenVpn { config, auth, needs_auth } = &o.profile.protocol else { panic!() };
    assert!(*needs_auth);
    assert_eq!(auth.as_ref().map(|a| (a.username.as_str(), a.password.as_str())), Some(("alice", "s3cret")));
    assert!(!config.contains("s3cret") && !config.contains("alice"));
}

#[test]
fn connection_blocks_are_sanitised_too() {
    let t = "client\n<connection>\nremote one.example 1194 udp\nup evil.bat\n</connection>\n<connection>\nremote two.example 443 tcp\n</connection>\n";
    let o = parse_ovpn(t, None).unwrap();
    assert_eq!(o.profile.address, "one.example");
    let Protocol::OpenVpn { config, .. } = &o.profile.protocol else { panic!() };
    assert!(config.contains("remote two.example 443 tcp") && !config.contains("evil"));
    assert!(o.dropped.contains(&"up: runs commands or writes files".to_string()));
}

#[test]
fn the_service_check_accepts_clean_configs_only() {
    let clean = config_of(CLIENT);
    assert!(verify_clean(&clean).is_ok());
    assert!(verify_clean(&format!("{clean}up evil.bat\n")).is_err());
    assert!(verify_clean(&format!("{clean}ca other.crt\n")).is_err());
}

#[test]
fn pasted_configs_are_told_apart_from_links() {
    assert!(looks_like_ovpn(CLIENT));
    assert!(!looks_like_ovpn("vless://id@host:443?remote=1#x"));
    let r = import_text(CLIENT);
    assert_eq!(r.profiles.len(), 1);
    assert!(r.notes.iter().any(|n| n.starts_with("dev:")));
    let bad = import_text("client\nremote a.example 1194\nca ca.crt\n");
    assert!(bad.profiles.is_empty() && bad.skipped[0].reason.contains("inline"));
}

#[test]
fn ids_ignore_saved_sign_in_details() {
    let mut a = parse_ovpn("client\nremote a.example 1194\nauth-user-pass\n", None).unwrap().profile;
    let before = a.compute_id();
    if let Protocol::OpenVpn { auth, .. } = &mut a.protocol {
        *auth = Some(vpn_core::model::OvpnAuth { username: "u".into(), password: "p".into() });
    }
    assert_eq!(a.compute_id(), before);
}

mod reachability {
    use std::time::Duration;
    use vpn_core::parse::ovpn::parse_ovpn;
    use vpn_core::tester::{Outcome, reach_openvpn};

    fn server(proto: &str, port: u16, extra: &str) -> vpn_core::model::Profile {
        parse_ovpn(&format!("client\nproto {proto}\nremote 127.0.0.1 {port}\n{extra}"), None).unwrap().profile
    }

    #[tokio::test]
    async fn tcp_servers_are_pinged_with_an_openvpn_hello() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            if let Ok((mut s, _)) = l.accept().await {
                let mut buf = [0u8; 16];
                s.read_exact(&mut buf).await.unwrap();
                // A 14-byte client reset, framed with its length, as OpenVPN sends it over TCP.
                assert_eq!((u16::from_be_bytes([buf[0], buf[1]]), buf[2] >> 3), (14, 7));
                let _ = s.write_all(&[0, 3, 8 << 3, 1, 2]).await;
            }
        });
        assert!(matches!(reach_openvpn(&server("tcp", port, ""), Duration::from_secs(2)).await, Outcome::Reachable { .. }));
    }

    #[tokio::test]
    async fn a_handshake_alone_is_not_a_ping() {
        // A local proxy or another VPN can accept the connection without any server behind it.
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            let mut keep = Vec::new();
            while let Ok((s, _)) = l.accept().await {
                keep.push(s);
            }
        });
        assert!(matches!(reach_openvpn(&server("tcp", port, ""), Duration::from_secs(1)).await, Outcome::Failed { .. }));
        // With tls-auth the server ignores a bare hello, so the handshake time is all there is.
        let signed = server("tcp", port, "tls-auth [inline] 1\n<tls-auth>\nsynthetic\n</tls-auth>\n");
        assert!(matches!(reach_openvpn(&signed, Duration::from_secs(1)).await, Outcome::Reachable { .. }));
    }

    #[tokio::test]
    async fn udp_servers_answer_the_reset_packet() {
        let s = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let port = s.local_addr().unwrap().port();
        tokio::spawn(async move {
            let mut buf = [0u8; 64];
            if let Ok((n, from)) = s.recv_from(&mut buf).await {
                // A real server answers a client reset (opcode 7) with a server reset (opcode 8).
                assert_eq!((n, buf[0] >> 3), (14, 7));
                let _ = s.send_to(&[8 << 3, 1, 2, 3], from).await;
            }
        });
        assert!(matches!(reach_openvpn(&server("udp", port, ""), Duration::from_secs(2)).await, Outcome::Reachable { .. }));
    }

    #[tokio::test]
    async fn udp_with_tls_auth_is_not_guessed_at() {
        let p = server("udp", 1194, "tls-auth [inline] 1\n<tls-auth>\nsynthetic\n</tls-auth>\n");
        assert!(matches!(reach_openvpn(&p, Duration::from_secs(1)).await, Outcome::Unsupported { .. }));
    }

    #[tokio::test]
    async fn a_closed_port_fails() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        drop(l);
        assert!(matches!(reach_openvpn(&server("tcp", port, ""), Duration::from_secs(2)).await, Outcome::Failed { .. }));
    }
}

#[test]
fn a_certificate_without_its_key_is_left_out() {
    // A shape seen in shared configs: a CA, a lone <cert> and inline sign-in details.
    let t = "client\nremote a.example 8443 tcp-client\nclient-cert-not-required\n<ca>\nsynthetic-ca\n</ca>\n<cert>\nsynthetic-cert\n</cert>\n<auth-user-pass>\nu\np\n</auth-user-pass>\n";
    let o = parse_ovpn(t, None).unwrap();
    let Protocol::OpenVpn { config, auth, .. } = &o.profile.protocol else { panic!() };
    assert!(!config.contains("<cert>") && !config.contains("synthetic-cert"), "{config}");
    assert!(config.contains("<ca>") && auth.is_some());
    assert!(o.dropped.contains(&"<cert>: has no matching <key>, so it isn't used".to_string()), "{:?}", o.dropped);
    assert!(o.dropped.contains(&"client-cert-not-required: a server option; clients don't use it".to_string()));
    assert!(verify_clean(config).is_ok());
    // A full pair stays.
    let pair = "client\nremote a.example 1194\n<cert>\nc\n</cert>\n<key>\nk\n</key>\n";
    assert!(config_of(pair).contains("<cert>") && config_of(pair).contains("<key>"));
}

#[test]
fn old_configs_are_brought_up_to_openvpn_2_6() {
    let c = config_of("client\nremote a.example 1194\ncipher AES-256-CBC\nns-cert-type server\n");
    assert!(c.contains("data-ciphers AES-256-GCM:AES-128-GCM:CHACHA20-POLY1305:AES-256-CBC"), "{c}");
    assert!(c.contains("data-ciphers-fallback AES-256-CBC") && c.contains("remote-cert-tls server") && !c.contains("ns-cert-type"), "{c}");
    let listed = config_of("client\nremote a.example 1194\ncipher AES-128-CBC\ndata-ciphers AES-128-CBC\n");
    assert_eq!(listed.matches("data-ciphers ").count(), 1, "{listed}");
    assert!(listed.contains("data-ciphers-fallback AES-128-CBC"));
    // The rewritten config is what the service accepts.
    assert!(verify_clean(&c).is_ok());
    assert!(!c.contains("providers"), "{c}");
    // No cipher line: servers older than 2.4 use BF-CBC, which needs OpenSSL's legacy provider.
    let bare = config_of(
        "client
remote a.example 1194
",
    );
    assert!(bare.contains("data-ciphers-fallback BF-CBC") && bare.contains("providers legacy default"), "{bare}");
    assert!(verify_clean(&bare).is_ok());
    let bf = config_of(
        "client
remote a.example 1194
cipher BF-CBC
",
    );
    assert_eq!(bf.matches("providers legacy default").count(), 1, "{bf}");
    let odd = parse_ovpn(
        "client
remote a.example 1194
providers evil
",
        None,
    )
    .unwrap();
    assert!(odd.dropped.iter().any(|d| d.starts_with("providers:")));
}

#[test]
fn protocols_other_apps_write_are_spelled_for_openvpn() {
    let text = "client\nproto UDP\nremote-random\nremote 97-1-hr.example.net 8443 udp-client\nremote b.example.net 443 tcp-server\n";
    let o = parse_ovpn(text, None).unwrap();
    assert!(matches!(o.profile.transport, Transport::Udp));
    assert_eq!(o.profile.port, 8443);
    let Protocol::OpenVpn { config, .. } = &o.profile.protocol else { panic!() };
    assert!(config.contains("remote 97-1-hr.example.net 8443 udp\n"), "{config}");
    assert!(config.contains("remote b.example.net 443 tcp\n") && config.contains("proto udp\n"), "{config}");
    assert!(!config.contains("-client") && !config.contains("-server"), "{config}");
    verify_clean(config).unwrap();
    assert_eq!(parse_ovpn("client\nremote a.example.net 1194 quic\n", None).unwrap_err(), OvpnError::BadValue("remote".into()));
}

const CA: &str = "-----BEGIN CERTIFICATE-----\r\nMIIBszCCAVmgAwIBAgIUSyntheticCa\r\n-----END CERTIFICATE-----\r\n";
const CERT: &str = "-----BEGIN CERTIFICATE-----\nMIIBszCCAVmgAwIBAgIUSyntheticCert\n-----END CERTIFICATE-----\n";
const KEY: &str = "\u{feff}-----BEGIN PRIVATE KEY-----\nMIGHAgEAMBMGByqGSM49Synthetic\n-----END PRIVATE KEY-----\n";
const TA: &str = "#\n# 2048 bit OpenVPN static key\n#\n-----BEGIN OpenVPN Static key V1-----\n0123456789abcdef\n-----END OpenVPN Static key V1-----\n";

fn picked(files: &[(&str, &str)]) -> Vec<OvpnFile> {
    files.iter().map(|(n, b)| OvpnFile { name: n.to_string(), bytes: b.as_bytes().to_vec() }).collect()
}

fn ovpn_config(p: &vpn_core::Profile) -> String {
    match &p.protocol {
        Protocol::OpenVpn { config, .. } => config.clone(),
        p => panic!("not OpenVPN: {p:?}"),
    }
}

#[test]
fn separate_files_are_put_inline() {
    let t = "client\ndev tun\nremote vpn.example.net 1194\nca ca.crt\ncert \"client one.crt\"\nkey client.key\ntls-auth ta.key 1\n";
    let files = picked(&[("CA.CRT", CA), ("client one.crt", CERT), ("client.key", KEY), ("ta.key", TA), ("unused.txt", "hello")]);
    let o = parse_ovpn_with(t, Some("Office"), &files).unwrap();
    let c = ovpn_config(&o.profile);
    assert!(c.contains("<ca>\n-----BEGIN CERTIFICATE-----\nMIIBszCCAVmgAwIBAgIUSyntheticCa\n-----END CERTIFICATE-----\n</ca>"), "{c}");
    assert!(c.contains("<cert>\n-----BEGIN CERTIFICATE-----"));
    assert!(c.contains("<key>\n-----BEGIN PRIVATE KEY-----"), "the BOM is dropped: {c}");
    assert!(c.contains("<tls-auth>\n#\n# 2048 bit OpenVPN static key\n#\n-----BEGIN OpenVPN Static key V1-----"));
    assert!(c.contains("</tls-auth>\nkey-direction 1\n"));
    assert!(!c.contains("ca.crt") && !c.contains("ta.key"), "no file names are left: {c}");
    assert_eq!(o.dropped, vec!["dev: set by TunRay".to_string()]);
    // The service gets the same config and must find it clean.
    verify_clean(&c).unwrap();
    // And it parses again without the files.
    assert_eq!(ovpn_config(&parse_ovpn(&c, Some("Office")).unwrap().profile), c);
}

#[test]
fn tls_crypt_and_files_inside_connection_blocks_are_put_inline() {
    let t = "client\n<connection>\nremote a.example 443 tcp\n</connection>\ntls-crypt tc.key\nca ca.pem\n";
    let files = picked(&[("tc.key", TA), ("ca.pem", CA)]);
    let c = ovpn_config(&parse_ovpn_with(t, None, &files).unwrap().profile);
    assert!(c.contains("<tls-crypt>\n#"));
    assert!(!c.contains("key-direction"));
    verify_clean(&c).unwrap();
}

#[test]
fn pkcs12_bundles_go_inline_as_base64() {
    let t = "client\nremote a.example 1194\npkcs12 me.p12\n";
    let raw: Vec<u8> = (0u8..=255).collect();
    let files = vec![OvpnFile { name: "me.p12".into(), bytes: raw }];
    let c = ovpn_config(&parse_ovpn_with(t, None, &files).unwrap().profile);
    let body: String = c.split("<pkcs12>\n").nth(1).unwrap().split("\n</pkcs12>").next().unwrap().replace('\n', "");
    use base64::Engine;
    assert_eq!(base64::engine::general_purpose::STANDARD.decode(body).unwrap(), (0u8..=255).collect::<Vec<_>>());
    verify_clean(&c).unwrap();
}

#[test]
fn a_missing_file_asks_to_pick_it_too() {
    let t = "client\nremote a.example 1194\nca ca.crt\nkey client.key\n";
    let e = parse_ovpn_with(t, None, &picked(&[("ca.crt", CA)])).unwrap_err();
    assert_eq!(e, OvpnError::FileReference("key".into()));
    assert!(e.to_string().contains("Pick that file together with the .ovpn file"));
}

#[test]
fn only_bare_file_names_are_read() {
    let files = picked(&[("ca.crt", CA)]);
    for path in ["../ca.crt", "keys/ca.crt", "C:\\vpn\\ca.crt", "\\\\host\\share\\ca.crt", "/etc/ca.crt", ".."] {
        let t = format!("client\nremote a.example 1194\nca \"{path}\"\n");
        assert_eq!(parse_ovpn_with(&t, None, &files).unwrap_err(), OvpnError::FileOutside("ca".into(), path.into()), "{path}");
    }
    // A picked file whose own name has a folder in it never matches.
    let odd = picked(&[("../ca.crt", CA)]);
    assert_eq!(parse_ovpn_with("client\nremote a.example 1194\nca ca.crt\n", None, &odd).unwrap_err(), OvpnError::FileReference("ca".into()));
}

#[test]
fn oversized_or_wrong_files_are_refused() {
    let t = "client\nremote a.example 1194\nca ca.crt\n";
    let big = format!("-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n", "A".repeat(70 * 1024));
    assert_eq!(parse_ovpn_with(t, None, &picked(&[("ca.crt", &big)])).unwrap_err(), OvpnError::FileTooLarge("ca.crt".into()));
    assert_eq!(parse_ovpn_with(t, None, &picked(&[("ca.crt", "just text")])).unwrap_err(), OvpnError::NotKeyFile("ca.crt".into()));
    let bin = vec![OvpnFile { name: "ca.crt".into(), bytes: vec![0xff, 0xfe, 0x00, 0x41] }];
    assert_eq!(parse_ovpn_with(t, None, &bin).unwrap_err(), OvpnError::NotKeyFile("ca.crt".into()));
    // A file can't close the block and slip options in.
    let sneaky = format!("{CA}</ca>\nup evil.bat\n<ca>\n");
    assert_eq!(parse_ovpn_with(t, None, &picked(&[("ca.crt", &sneaky)])).unwrap_err(), OvpnError::NotKeyFile("ca.crt".into()));
    let ctrl = format!("{CA}\u{7}\n");
    assert_eq!(parse_ovpn_with(t, None, &picked(&[("ca.crt", &ctrl)])).unwrap_err(), OvpnError::NotKeyFile("ca.crt".into()));
}

#[test]
fn file_arguments_that_name_more_files_are_refused() {
    let files = picked(&[("ta.key", TA), ("crl.pem", CA)]);
    assert_eq!(parse_ovpn_with("client\nremote a.example 1194\ntls-auth ta.key 2\n", None, &files).unwrap_err(), OvpnError::BadValue("tls-auth".into()));
    assert_eq!(parse_ovpn_with("client\nremote a.example 1194\ncrl-verify crl.pem dir\n", None, &files).unwrap_err(), OvpnError::BadValue("crl-verify".into()));
}

#[test]
fn inlined_files_keep_the_config_under_the_service_limit() {
    let line = "A".repeat(64);
    let pem = format!("-----BEGIN CERTIFICATE-----\n{}-----END CERTIFICATE-----\n", format!("{line}\n").repeat(400));
    let t = "client\nremote a.example 1194\nca ca.crt\ncert c.crt\nkey c.key\n";
    let files = picked(&[("ca.crt", &pem), ("c.crt", &pem), ("c.key", &pem)]);
    assert_eq!(parse_ovpn_with(t, None, &files).unwrap_err(), OvpnError::TooLarge);
}

#[test]
fn tap_configs_are_still_refused_with_files() {
    let t = "client\ndev tap\nremote a.example 1194\nca ca.crt\n";
    assert_eq!(parse_ovpn_with(t, None, &picked(&[("ca.crt", CA)])).unwrap_err(), OvpnError::Tap);
}

#[test]
fn comments_after_options_are_left_out() {
    let c = config_of("client\nremote a.example 1194 # Frankfurt\nproto udp ; the fast one\ncipher AES-256-CBC # old\nverify-x509-name \"#1 server\" name\n");
    for l in ["remote a.example 1194\n", "proto udp\n", "cipher AES-256-CBC\n", "verify-x509-name \"#1 server\" name\n"] {
        assert!(c.contains(l), "{l} in {c}");
    }
    verify_clean(&c).unwrap();
}

#[test]
fn values_for_the_server_and_optional_settings_are_kept() {
    let t = "client\nremote a.example 1194\nsetenv UV_ID abc-1\nsetenv opt tls-version-min 1.2 or-highest\nsetenv opt block-outside-dns\nsetenv opt up evil.bat\nsetenv opt ca missing.crt\nsetenv PATH x\nsetenv \"UV_A B\" x\n";
    let o = parse_ovpn(t, None).unwrap();
    let Protocol::OpenVpn { config, .. } = &o.profile.protocol else { panic!() };
    for l in ["setenv UV_ID abc-1\n", "\ntls-version-min 1.2 or-highest\n", "\nblock-outside-dns\n"] {
        assert!(config.contains(l), "{l} in {config}");
    }
    assert!(!config.contains("evil") && !config.contains("missing") && !config.contains("PATH") && !config.contains("UV_A"), "{config}");
    verify_clean(config).unwrap();
}

#[test]
fn a_sign_in_file_picked_with_the_config_is_used() {
    let t = "client\nremote a.example 1194\nauth-user-pass pass.txt\n";
    let auth = |files: &[OvpnFile]| match parse_ovpn_with(t, None, files).unwrap().profile.protocol {
        Protocol::OpenVpn { auth, needs_auth, .. } => (needs_auth, auth.map(|a| (a.username, a.password))),
        _ => panic!(),
    };
    assert_eq!(auth(&picked(&[("Pass.txt", "alice\r\ns3cret\r\n")])), (true, Some(("alice".into(), "s3cret".into()))));
    assert_eq!(auth(&picked(&[("pass.txt", "alice\n")])), (true, None));
    assert_eq!(auth(&[]), (true, None));
}
