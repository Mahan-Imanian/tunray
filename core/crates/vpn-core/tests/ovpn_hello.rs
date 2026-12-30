// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The ping against a real OpenVPN server: the pinned openvpn.exe runs as a point-to-point TLS server on loopback, with
//! no adapter (`dev null`), so no admin rights are needed. Skipped when the cores haven't been fetched.

use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::time::Duration;

use vpn_core::parse::ovpn::parse_ovpn;
use vpn_core::tester::{Outcome, reach_openvpn};

fn openvpn() -> Option<PathBuf> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cores").join(vpn_core::openvpn::dir_name()).join("openvpn.exe");
    if p.exists() {
        Some(p)
    } else {
        eprintln!("skipping: no pinned OpenVPN");
        None
    }
}

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ovpn")
}

fn genkey(bin: &Path, dir: &Path, args: &[&str]) {
    let ok = std::process::Command::new(bin).args(args).current_dir(dir).output().unwrap().status.success();
    assert!(ok, "openvpn {args:?} failed");
}

struct Server(std::process::Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn free_port(udp: bool) -> u16 {
    if udp { std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port() } else { std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port() }
}

async fn serve(bin: &Path, dir: &Path, proto: &str, port: u16, extra: &str) -> Server {
    let f = fixtures();
    let conf = format!(
        "tls-server\ndev null\ndh none\nverb 1\nproto {proto}\nlocal 127.0.0.1\nlport {port}\nca \"{ca}\"\ncert \"{cert}\"\nkey \"{key}\"\n{extra}",
        ca = f.join("ca.crt").fwd(),
        cert = f.join("srv.crt").fwd(),
        key = f.join("srv.key").fwd(),
    );
    let path = dir.join(format!("server-{port}.conf"));
    std::fs::write(&path, conf).unwrap();
    let mut child = std::process::Command::new(bin).arg("--config").arg(&path).current_dir(dir).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().unwrap();
    // It says when its socket is open. A thread keeps reading, so a full pipe never holds it up.
    let out = child.stdout.take().unwrap();
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let mut tx = Some(tx);
        for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
            if line.contains("(bound)") || line.contains("Listening for incoming TCP connection") {
                tx.take().map(|t| t.send(()));
            }
        }
    });
    let server = Server(child);
    tokio::time::timeout(Duration::from_secs(20), rx).await.expect("the test server opens its socket").expect("the test server keeps running");
    server
}

fn client(proto: &str, port: u16, extra: &str) -> vpn_core::model::Profile {
    parse_ovpn(&format!("client\nproto {proto}\nremote 127.0.0.1 {port}\n{extra}"), None).unwrap().profile
}

fn inline(tag: &str, path: &Path) -> String {
    format!("<{tag}>\n{}</{tag}>\n", std::fs::read_to_string(path).unwrap())
}

async fn reached(p: &vpn_core::model::Profile) -> bool {
    let o = reach_openvpn(p, Duration::from_secs(4)).await;
    eprintln!("{o:?}");
    matches!(o, Outcome::Reachable { .. })
}

#[tokio::test]
async fn signed_and_encrypted_hellos_get_an_answer() {
    let Some(bin) = openvpn() else { return };
    let dir = tempdir();
    genkey(&bin, &dir, &["--genkey", "secret", "ta.key"]);
    genkey(&bin, &dir, &["--genkey", "tls-crypt-v2-server", "v2s.key"]);
    genkey(&bin, &dir, &["--genkey", "tls-crypt-v2-client", "v2c.key", "--tls-crypt-v2", "v2s.key"]);
    let ta = dir.join("ta.key");
    let ta_s = ta.fwd();

    for proto in ["udp", "tcp"] {
        let server_proto = if proto == "tcp" { "tcp-server" } else { "udp" };
        // tls-auth with key directions and SHA256.
        let port = free_port(proto == "udp");
        let _s = serve(&bin, &dir, server_proto, port, &format!("tls-auth \"{ta_s}\" 0\nauth SHA256\n")).await;
        assert!(reached(&client(proto, port, &format!("key-direction 1\nauth SHA256\n{}", inline("tls-auth", &ta)))).await, "{proto} tls-auth");
        // A wrong direction is signed with the wrong key, so the server stays quiet.
        if proto == "udp" {
            assert!(!reached(&client(proto, port, &format!("key-direction 0\nauth SHA256\n{}", inline("tls-auth", &ta)))).await);
        }
        drop(_s);

        // tls-auth without a direction, SHA1 by default.
        let port = free_port(proto == "udp");
        let _s = serve(&bin, &dir, server_proto, port, &format!("tls-auth \"{ta_s}\"\n")).await;
        assert!(reached(&client(proto, port, &inline("tls-auth", &ta))).await, "{proto} tls-auth bidirectional");
        drop(_s);

        let port = free_port(proto == "udp");
        let _s = serve(&bin, &dir, server_proto, port, &format!("tls-crypt \"{ta_s}\"\n")).await;
        assert!(reached(&client(proto, port, &inline("tls-crypt", &ta))).await, "{proto} tls-crypt");
        drop(_s);

        let port = free_port(proto == "udp");
        let v2s = dir.join("v2s.key").fwd();
        let _s = serve(&bin, &dir, server_proto, port, &format!("tls-crypt-v2 \"{v2s}\"\n")).await;
        assert!(reached(&client(proto, port, &inline("tls-crypt-v2", &dir.join("v2c.key")))).await, "{proto} tls-crypt-v2");
        drop(_s);

        let port = free_port(proto == "udp");
        let _s = serve(&bin, &dir, server_proto, port, "").await;
        assert!(reached(&client(proto, port, "")).await, "{proto} plain");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn tempdir() -> PathBuf {
    let d = std::env::temp_dir().join(format!("tunray-ovpn-{}", rand_suffix()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn rand_suffix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64 ^ std::process::id() as u64
}

trait Fwd {
    fn fwd(&self) -> String;
}

impl Fwd for Path {
    /// OpenVPN reads backslashes in quoted paths as escapes.
    fn fwd(&self) -> String {
        self.display().to_string().replace(std::path::MAIN_SEPARATOR, "/")
    }
}
