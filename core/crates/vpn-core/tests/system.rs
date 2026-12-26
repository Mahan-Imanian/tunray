// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
#![cfg(windows)]

use vpn_core::sysproxy::{BYPASS, ProxySettings, RUN_ONCE_NAME, SystemProxy, restore_at_sign_in};

#[test]
fn register_14_system_proxy_is_journaled_and_restored() {
    let key = format!(r"Software\tunray-test\{}", std::process::id());
    let dir = std::env::temp_dir().join(format!("vpn-sysproxy-{}", std::process::id()));
    let journal = dir.join("journal.json");
    let sp = SystemProxy::with_key(&journal, &key);

    let user_setting = ProxySettings { enable: 1, server: Some("10.0.0.5:3128".into()), bypass: Some("intranet.local".into()), auto_config_url: None };
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(&key).unwrap();
    {
        let k = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey_with_flags(&key, winreg::enums::KEY_WRITE).unwrap();
        k.set_value("ProxyEnable", &1u32).unwrap();
        k.set_value("ProxyServer", &"10.0.0.5:3128").unwrap();
        k.set_value("ProxyOverride", &"intranet.local").unwrap();
    }

    sp.enable(24555).unwrap();
    let ours = sp.read().unwrap();
    assert_eq!(ours.server.as_deref(), Some("127.0.0.1:24555"));
    assert_eq!(ours.bypass.as_deref(), Some(BYPASS));
    assert!(journal.exists());

    sp.enable(24556).unwrap();
    let simulated_crash_then_restart = SystemProxy::with_key(&journal, &key);
    assert!(simulated_crash_then_restart.restore().unwrap());
    assert_eq!(simulated_crash_then_restart.read().unwrap(), user_setting, "the user's own proxy was not restored exactly");
    assert!(!journal.exists());
    assert!(!simulated_crash_then_restart.restore().unwrap(), "restore without a journal must be a no-op");

    let _ = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).delete_subkey_all(format!(r"Software\tunray-test\{}", std::process::id()));
    let _ = std::fs::remove_dir_all(dir);
}

/// A shutdown can end TunRay while Whole PC holds the Windows proxy. A RunOnce value then restores it at the next sign-in.
#[test]
fn whole_pc_proxy_is_restored_at_the_next_sign_in() {
    let root = format!(r"Software\tunray-test\runonce-{}", std::process::id());
    let key = format!(r"{root}\proxy");
    let run_once = format!(r"{root}\RunOnce");
    let dir = std::env::temp_dir().join(format!("vpn-runonce-{}", std::process::id()));
    let journal = dir.join("journal.json");
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    hkcu.create_subkey(&key).unwrap().0.set_value("ProxyEnable", &0u32).unwrap();
    let engine = SystemProxy::with_key(&journal, &key).restore_at_sign_in(&run_once, r#""C:\TunRay\tunrayd.exe" --restore-proxy"#.into());

    engine.enable(24557).unwrap();
    assert_eq!(engine.sign_in_command().as_deref(), Some(r#""C:\TunRay\tunrayd.exe" --restore-proxy"#), "enabling the proxy must leave a RunOnce value");

    // A clean restore removes it.
    assert!(engine.restore().unwrap());
    assert_eq!(engine.sign_in_command(), None);

    // The PC shuts down with the proxy on. At sign-in a live engine is left to restore it itself.
    engine.enable(24558).unwrap();
    let at_sign_in = SystemProxy::with_key(&journal, &key).restore_at_sign_in(&run_once, "unused".into());
    assert!(!restore_at_sign_in(&at_sign_in, || true).unwrap());
    assert!(journal.exists(), "a live engine's journal must be left alone");
    assert_eq!(at_sign_in.read().unwrap().enable, 1);

    // Without an engine, the proxy goes back and the value goes.
    assert!(restore_at_sign_in(&at_sign_in, || false).unwrap());
    assert_eq!(at_sign_in.read().unwrap().enable, 0);
    assert!(!journal.exists());
    assert_eq!(at_sign_in.sign_in_command(), None);
    let k = hkcu.open_subkey(&run_once).unwrap();
    assert!(k.get_value::<String, _>(RUN_ONCE_NAME).is_err());

    // A second run finds nothing to do.
    assert!(!restore_at_sign_in(&at_sign_in, || false).unwrap());

    let _ = hkcu.delete_subkey_all(&root);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn v2rayn_import_reads_password_column_and_groups() {
    let dir = std::env::temp_dir().join(format!("vpn-v2n-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("guiNDB.db");
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute_batch(
        "create table SubItem (Id text, Remarks text, Url text, Enabled integer);
         insert into SubItem values ('s1', 'My provider', 'https://a.example/sub', 1);
         insert into SubItem values ('s2', 'My provider', 'https://b.example/sub', 1);
         insert into SubItem values ('s3', 'Off', 'https://c.example/sub', 0);
         create table ProfileItem (IndexId text, ConfigType integer, Subid text, Remarks text, Address text, Port integer, Password text, Id text,
           Network text, StreamSecurity text, Sni text, Fingerprint text, PublicKey text, ShortId text, TransportExtra text, ProtoExtra text, Security text);
         insert into ProfileItem values ('a', 5, 's1', 'reality-xhttp', '203.0.113.10', 443, '1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10', null,
           'xhttp', 'reality', 'cdn.example.net', 'chrome', 'q3Jt0JcVbH5mSx2b8tQe3n1ZgKp7rLw9yUa6dFh4XcM', 'ab12',
           '{\"Host\":\"cdn.example.net\",\"Path\":\"/api\",\"XhttpMode\":\"packet-up\"}', '{\"Flow\":\"\",\"VlessEncryption\":\"none\"}', null);
         insert into ProfileItem values ('b', 6, 's2', 'trojan-ws', '203.0.113.11', 443, 'secret', null,
           'ws', 'tls', 't.example.com', 'chrome', null, null, '{\"Host\":\"t.example.com\",\"Path\":\"/ws\"}', null, null);
         insert into ProfileItem values ('c', 4, null, 'socks', '203.0.113.12', 1080, null, null, 'tcp', null, null, null, null, null, null, null, null);",
    )
    .unwrap();
    drop(conn);
    let r = vpn_core::v2rayn::import(&db).unwrap();
    assert_eq!(r.profiles.len(), 2);
    assert_eq!(r.skipped.len(), 1, "unsupported profile types are reported, not fatal");
    let x = r.profiles.iter().find(|p| p.name == "reality-xhttp").unwrap();
    assert_eq!(x.group, "My provider");
    // v2rayN lets two subscriptions share a name. Each keeps its own servers.
    assert_eq!(r.profiles.iter().find(|p| p.name == "trojan-ws").unwrap().group, "My provider 2");
    assert_eq!(r.subscriptions, [("My provider".to_string(), "https://a.example/sub".to_string()), ("My provider 2".into(), "https://b.example/sub".into())]);
    assert!(matches!(&x.protocol, vpn_core::model::Protocol::Vless { id, .. } if id == "1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10"));
    assert!(matches!(&x.transport, vpn_core::model::Transport::Xhttp { path, mode, .. } if path == "/api" && mode.as_deref() == Some("packet-up")));
    let _ = std::fs::remove_dir_all(dir);
}
