//! The pinned OpenVPN build and what TunRay adds to a sanitised config before the service runs it.
//! OpenVPN is GPLv2 (with the OpenSSL exception), shipped as a separate program; see THIRD-PARTY-NOTICES.md.

/// From OpenVPN-2.6.23-I002-amd64.msi (SHA-256 31809e97debe44c12be06ed892c2a43e55b67b31cb852827b7ec8f2d6c0b8dc6,
/// signed by OpenVPN Inc.). scripts/fetch-cores.ps1 extracts these and checks the same hashes.
pub const VERSION: &str = "2.6.23";
pub const FILES: &[(&str, &str)] = &[
    ("openvpn.exe", "100c2da3996ddb0da232487cb0bbade3f8289d812370b8efddac7a29f2b45401"),
    ("libcrypto-3-x64.dll", "6d2c2d210a43290020f1ce009bb7982ffff1f2c1ebbfa010d900ae1f460f1295"),
    ("libssl-3-x64.dll", "cb7857512908a494be0d95f627cb4fff6318794ecc659408fafa5922197ebd9d"),
    ("libpkcs11-helper-1.dll", "0f10125b0528792db0876071cf6fd482789c23dc73b14d17a2e198501a194627"),
    ("legacy.dll", "4dfdfd156f6de10e81fb74ccaaec959e857666e816627ee37edb21d39bed4e49"),
    ("vcruntime140.dll", "c51c64dfb7c445ecf0001f69c27e13299ddcfba0780efa72b866a7487b7491c7"),
];

/// The folder name under `cores/`.
pub fn dir_name() -> String {
    format!("openvpn-{VERSION}")
}

/// TunRay's own lines, after the sanitised config: its Wintun adapter, the management socket used only to stop
/// OpenVPN cleanly, the sign-in file, and every route through the tunnel.
pub fn runtime_config(clean: &str, adapter: &str, mgmt_port: u16, mgmt_file: &str, auth_file: Option<&str>, dns: &[String], block_outside_dns: bool) -> String {
    let mut c = clean.trim_end().to_string();
    c.push_str("\n\n# Added by TunRay\n");
    c.push_str("dev tun\nwindows-driver wintun\n");
    c.push_str(&format!("dev-node \"{adapter}\"\n"));
    // The address through IP Helper rather than netsh: OpenVPN's netsh calls (address, DNS, WINS) stalled for about
    // 2.8 s before the tunnel was ready. Lookups don't rely on the adapter's DNS list; a lookup rule sends them to the
    // tunnel's resolver.
    c.push_str("ip-win32 ipapi\n");
    c.push_str("verb 3\n");
    c.push_str(&format!("management 127.0.0.1 {mgmt_port} \"{mgmt_file}\"\n"));
    if let Some(f) = auth_file {
        c.push_str(&format!("auth-user-pass \"{f}\"\nauth-retry none\n"));
    }
    if !clean.lines().any(|l| l.trim_start().starts_with("redirect-gateway")) {
        c.push_str("redirect-gateway def1\n");
    }
    // The tunnel gets a resolver of its own even when the server pushes none.
    for d in dns {
        c.push_str(&format!("dhcp-option DNS {d}\n"));
    }
    // DNS outside the tunnel is blocked.
    if block_outside_dns {
        c.push_str("block-outside-dns\n");
    }
    c
}

#[derive(Debug, Clone, PartialEq)]
pub enum LineState {
    Ready,
    AuthFailed,
    /// A fatal error, with OpenVPN's own words.
    Fatal(String),
    /// The address OpenVPN connected to, for the host route cleanup after a crash.
    Remote(String),
}

/// Reads one line of OpenVPN's output (`verb 3`, with or without its timestamp).
pub fn classify(line: &str) -> Option<LineState> {
    let l = line.trim();
    if l.contains("Initialization Sequence Completed") && !l.contains("With Errors") {
        return Some(LineState::Ready);
    }
    if l.contains("AUTH_FAILED") {
        return Some(LineState::AuthFailed);
    }
    for marker in ["Options error:", "Exiting due to fatal error", "Cannot load", "Error opening configuration file", "Failed to open"] {
        if let Some(i) = l.find(marker) {
            return Some(LineState::Fatal(l[i..].to_string()));
        }
    }
    if let Some(i) = l.find("[AF_INET]") {
        let rest = &l[i + "[AF_INET]".len()..];
        let ip: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        if ip.parse::<std::net::Ipv4Addr>().is_ok() && (l.contains("link remote") || l.contains("connection established")) {
            return Some(LineState::Remote(ip));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_openvpns_progress() {
        assert_eq!(classify("2026-12-02 17:26:23 Initialization Sequence Completed"), Some(LineState::Ready));
        assert_eq!(classify("Initialization Sequence Completed With Errors"), None);
        assert_eq!(classify("2026-12-02 AUTH: Received control message: AUTH_FAILED"), Some(LineState::AuthFailed));
        assert_eq!(classify("2026-12-02 17:26:16 TCP connection established with [AF_INET]219.100.37.207:443"), Some(LineState::Remote("219.100.37.207".into())));
        assert!(matches!(classify("Options error: Unrecognized option or missing parameter(s)"), Some(LineState::Fatal(_))));
        assert_eq!(classify("2026-12-02 17:26:23 Data Channel: cipher 'AES-128-CBC'"), None);
    }

    #[test]
    fn runtime_lines_come_after_the_config() {
        let c = runtime_config("client\nremote a 1\n", "TunRay", 7505, "C:\\p\\m.txt", Some("C:\\p\\a.txt"), &["1.1.1.1".into()], true);
        assert!(c.starts_with("client\nremote a 1"));
        for l in
            ["windows-driver wintun", "dev-node \"TunRay\"", "management 127.0.0.1 7505", "auth-user-pass \"C:\\p\\a.txt\"", "redirect-gateway def1", "dhcp-option DNS 1.1.1.1", "block-outside-dns"]
        {
            assert!(c.contains(l), "{l}");
        }
        assert!(!runtime_config("redirect-gateway def1 bypass-dhcp\n", "TunRay", 1, "m", None, &[], false).contains("auth-user-pass"));
    }
}
