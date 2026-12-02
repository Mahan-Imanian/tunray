//! Synthetic NPV Tunnel samples only.
use base64::Engine;
use vpn_core::parse::npvt::{LOCKED, import_npvt};

const VLESS: &str = "vless://11111111-2222-3333-4444-555555555555@example.com:443?type=ws&security=tls&path=%2F#Synthetic";
const TROJAN: &str = "trojan://pass@example.org:443?security=tls#Synthetic2";

#[test]
fn readable_json_with_links_is_imported() {
    let json = format!(r#"{{"version":1,"configs":[{{"name":"a","url":"{VLESS}"}},{{"name":"b","link":"{TROJAN}"}}],"locked":false}}"#);
    let r = import_npvt(json.as_bytes());
    assert_eq!(r.profiles.len(), 2, "{:?}", r.skipped);
}

#[test]
fn base64_inside_json_and_whole_file_base64_are_read() {
    let b64 = base64::engine::general_purpose::STANDARD.encode(VLESS);
    let r = import_npvt(format!(r#"{{"data":"{b64}"}}"#).as_bytes());
    assert_eq!(r.profiles.len(), 1);
    let whole = base64::engine::general_purpose::STANDARD.encode(format!("{VLESS}\n{TROJAN}\n"));
    assert_eq!(import_npvt(whole.as_bytes()).profiles.len(), 2);
}

#[test]
fn ssh_entries_are_listed_as_skipped() {
    let json = format!(r#"{{"servers":[{{"url":"{VLESS}"}}],"sshHost":"ssh.example","sshPort":22}}"#);
    let r = import_npvt(json.as_bytes());
    assert_eq!(r.profiles.len(), 1);
    assert!(r.notes.iter().any(|n| n.starts_with("SSH:")), "{:?}", r.notes);
}

#[test]
fn locked_or_unknown_files_get_the_paste_a_link_message() {
    let encrypted: Vec<u8> = (0..400u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
    let r = import_npvt(&encrypted);
    assert!(r.profiles.is_empty());
    assert_eq!(r.skipped[0].reason, LOCKED);
    let opaque = import_npvt(b"NPVT1:AAECAwQFBgcICQoLDA0ODw==");
    assert_eq!(opaque.skipped[0].reason, LOCKED);
}

#[test]
fn readable_but_empty_files_say_so() {
    let r = import_npvt(br#"{"sshHost":"ssh.example","sshPort":22}"#);
    assert!(r.profiles.is_empty());
    assert!(r.skipped[0].reason.contains("no server TunRay can connect"));
    assert!(r.notes.iter().any(|n| n.starts_with("SSH:")));
}
