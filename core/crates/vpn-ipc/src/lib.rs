// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use serde::{Deserialize, Serialize};

#[cfg(windows)]
pub mod win;

pub const PROTOCOL_VERSION: u32 = 1;

#[cfg(windows)]
pub fn pipe_name() -> String {
    let user = std::env::var("USERNAME").unwrap_or_else(|_| "user".into()).replace(|c: char| !c.is_ascii_alphanumeric(), "_");
    format!(r"\\.\pipe\tunray.{user}")
}

/// The engine's socket, in a folder only this user can open.
#[cfg(unix)]
pub fn pipe_name() -> String {
    let dir = |v: &str| std::env::var(v).ok().filter(|d| d.starts_with('/'));
    if cfg!(target_os = "macos") {
        return format!("{}/Library/Application Support/app.tunray.desktop/run/engine.sock", dir("HOME").unwrap_or_default());
    }
    match dir("XDG_RUNTIME_DIR") {
        Some(d) => format!("{d}/tunray/engine.sock"),
        None => format!("/tmp/tunray-{}/engine.sock", user_id()),
    }
}

#[cfg(unix)]
pub fn user_id() -> u32 {
    // SAFETY: getuid only returns a number and can't fail.
    unsafe { libc::getuid() }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TestKind {
    Ping,
    Real,
    /// Download speed. Results come as `Event::SpeedResult`, and the run ends with `TestFinished`.
    Speed,
}

/// A file picked together with a .ovpn file, by its name without a folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiblingFile {
    pub name: String,
    pub base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "lowercase")]
pub enum ImportSource {
    Text {
        text: String,
    },
    /// A file picked or dropped in the window, as base64: .ovpn, or a text file of links.
    File {
        name: String,
        base64: String,
        /// Other files picked together with a .ovpn file. The certificate and key files it names are put inline.
        #[serde(default)]
        siblings: Vec<SiblingFile>,
    },
    Url {
        url: String,
        /// Send the provider an id for this PC, for subscriptions with a device limit.
        #[serde(default)]
        device_id: bool,
        /// A name for a new subscription, from the link it came in. The provider's own title still wins.
        #[serde(default)]
        name: Option<String>,
    },
    /// Another desktop client: "v2rayn" or "nekoray". Without a path the first install found is used.
    App {
        app: String,
        path: Option<String>,
    },
    /// Older form of `App { app: "v2rayn" }`, still accepted.
    V2rayn {
        path: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    Hello {
        version: u32,
    },
    GetState,
    Import {
        source: ImportSource,
        /// The group made by hand the servers go to. It is made if it isn't there. A subscription keeps its own group.
        #[serde(default)]
        group: Option<String>,
    },
    /// Makes an empty group. Replies with `{ "name": name }`.
    CreateGroup {
        name: String,
    },
    RenameGroup {
        name: String,
        to: String,
    },
    /// Removes a group that isn't a subscription's, with its servers.
    RemoveGroup {
        name: String,
    },
    /// Moves servers to a group that isn't a subscription's, and makes it if it isn't there. Replies with `{ "name": name }`.
    MoveServers {
        ids: Vec<String>,
        group: String,
    },
    /// Lists the supported desktop clients installed on this PC. Replies with a list of DetectedApp.
    DetectApps,
    Remove {
        ids: Vec<String>,
    },
    Test {
        ids: Option<Vec<String>>,
        kind: TestKind,
        concurrency: Option<usize>,
    },
    /// Stops the test of one group, or without one every test.
    CancelTest {
        #[serde(default)]
        group: Option<String>,
    },
    /// Download speed through the live connection. Replies with a SpeedResult.
    SpeedTestCurrent,
    /// Whether anything on the internet answers, asked without a server. Replies with `{"answers": bool}`.
    CheckInternet,
    /// Removes every server whose last real test failed, except the one in use. Replies with the count.
    RemoveFailed,
    Connect {
        id: String,
        /// The app chose this server, not the user, so another may take its place when it doesn't answer.
        #[serde(default)]
        auto: bool,
    },
    Disconnect,
    SetSystemProxy {
        enabled: bool,
    },
    /// VPN mode: every app through a virtual adapter, run by the TunRay service.
    SetVpnMode {
        enabled: bool,
    },
    GetSettings,
    /// The whole settings object, as returned by GetSettings with changes applied.
    SetSettings {
        settings: serde_json::Value,
    },
    GetActivity,
    /// Names of the apps running now, for an app rule.
    ListApps,
    ClearActivity,
    GetLogs,
    /// Writes a shareable report (addresses and server details removed) to the Downloads folder.
    SaveDiagnostics,
    ClearLogs,
    /// Android only: the newest release on the page at `from`, if its app is newer than `current`. Null when it isn't.
    CheckRelease {
        from: String,
        current: String,
    },
    /// Android only: downloads that app and replies with where it is, once its checksum is right.
    DownloadRelease {
        from: String,
        version: String,
        sha256: String,
    },
    /// Downloads subscriptions again, all of them without ids. Replies with a list of SubUpdate.
    UpdateSubs {
        ids: Option<Vec<String>>,
    },
    /// Fields left out stay as they are. An empty `user_agent` or `filter` goes back to none.
    EditSub {
        id: String,
        name: Option<String>,
        url: Option<String>,
        auto: Option<bool>,
        /// Sent instead of TunRay's own User-Agent when the subscription is downloaded. Printable ASCII, up to 200.
        #[serde(default)]
        user_agent: Option<String>,
        /// A pattern for server names: only matching servers are kept, or with a leading `!` only the others.
        #[serde(default)]
        filter: Option<String>,
        /// The id of a server every server of the subscription is reached through. Empty goes back to none.
        #[serde(default)]
        entry: Option<String>,
        /// Whether an id for this PC goes along when the subscription is downloaded.
        #[serde(default)]
        device_id: Option<bool>,
    },
    /// Gives servers that aren't from a subscription an entry server, by its id. An empty `entry` goes back to none.
    /// Without `always` it's used on networks where a server doesn't connect directly.
    SetEntry {
        ids: Vec<String>,
        entry: String,
        #[serde(default)]
        always: bool,
    },
    /// Gets new Cloudflare WARP keys and adds a WARP server with them. Replies with `{ "id": new id }`.
    AddWarp {
        name: String,
        /// HTTP/2 over TCP when true, HTTP/3 over QUIC when false.
        http2: bool,
        /// The TLS name the network sees. Empty means Cloudflare's own.
        #[serde(default)]
        sni: String,
        /// Connect to WARP's IPv6 address.
        #[serde(default)]
        ipv6: bool,
        /// Start an HTTP/3 connection with a STUN request, like a call, or a WireGuard one with random packets.
        #[serde(default)]
        opener: bool,
        /// A WireGuard opener that is a STUN request instead of random packets.
        #[serde(default)]
        stun: bool,
        /// HTTP/2 starts with a decoy hello for an allowed site.
        #[serde(default)]
        decoy: bool,
        #[serde(default)]
        wireguard: bool,
        /// Connect to WireGuard's second IPv4 address.
        #[serde(default)]
        second: bool,
        /// The port, one WARP answers this kind on. 0 for the usual one.
        #[serde(default)]
        port: u16,
        /// An IP address other than the usual ones. Empty for the usual one.
        #[serde(default)]
        address: String,
    },
    /// Changes how a WARP server connects. Replies with `{ "id": new id }`.
    EditWarp {
        id: String,
        http2: bool,
        #[serde(default)]
        sni: String,
        #[serde(default)]
        ipv6: bool,
        #[serde(default)]
        opener: bool,
        /// A WireGuard opener that is a STUN request instead of random packets.
        #[serde(default)]
        stun: bool,
        /// HTTP/2 starts with a decoy hello for an allowed site.
        #[serde(default)]
        decoy: bool,
        #[serde(default)]
        wireguard: bool,
        /// Connect to WireGuard's second IPv4 address.
        #[serde(default)]
        second: bool,
        /// The port, one WARP answers this kind on. 0 for the usual one.
        #[serde(default)]
        port: u16,
        /// An IP address other than the usual ones. Empty for the usual one.
        #[serde(default)]
        address: String,
    },
    /// Looks for WARP connections that work on this internet connection and saves the best ones as servers. Progress
    /// comes as `Event::WarpScan`. `id` is a WARP server to repair: it takes what's found for its kind.
    ScanWarp {
        #[serde(default)]
        id: Option<String>,
    },
    CancelWarpScan,
    /// Reconnects to the live WARP server until sites see another IP address. Replies with `NewIp`.
    NewWarpIp,
    /// Forgets a subscription. With `servers` its servers go too, otherwise they stay as a plain group.
    RemoveSub {
        id: String,
        servers: bool,
    },
    RenameServer {
        id: String,
        name: String,
    },
    /// Share links for these servers, in list order. Replies with an `ExportedLinks`. OpenVPN servers have no link.
    ExportLinks {
        ids: Vec<String>,
    },
    /// Replaces a server's details with those of a share link. Its name and group stay. Replies with `{ "id": new id }`.
    ReplaceServer {
        id: String,
        link: String,
    },
    /// OpenVPN sign-in details. The password is stored protected for this Windows account.
    SetServerAuth {
        id: String,
        username: String,
        password: String,
    },
    /// Reads the certificate a TLS server shows now, for a link with insecure=1. Replies with `{ "sha256": hex }` for
    /// the user to confirm. Connects only to that server.
    CertFingerprint {
        id: String,
    },
    /// Tests a server behind Cloudflare at other Cloudflare addresses. Replies with up to 5 `{ "ip", "ms" }` that
    /// worked, fastest first.
    ScanCleanIps {
        id: String,
    },
    /// Stops a running ScanCleanIps, which then replies with what it found so far.
    CancelCleanScan,
    /// Moves a server behind Cloudflare to one of those addresses, keeping its domain. Replies with `{ "id" }`.
    UseCleanIp {
        id: String,
        ip: String,
    },
    /// Opens Telegram, YouTube, Instagram and ChatGPT through one server. Replies with a list of
    /// `{ "service", "reach": "opens" | "refused" | "fails", "ms"? }`.
    CheckServices {
        id: String,
    },
    /// Trusts that certificate from now on: saved as the server's `pcs`, which Xray checks on every connection.
    PinCertificate {
        id: String,
        sha256: String,
    },
    /// Writes servers, subscriptions, rules and settings to one file in the Downloads folder. Replies with
    /// `{ "path": ... }`. OpenVPN passwords and the local-port password are left out.
    SaveBackup,
    /// Restores a file from SaveBackup, sent as base64. Replies with a `RestoreReport`.
    RestoreBackup {
        base64: String,
        mode: RestoreMode,
        /// Also take the backup's settings. Rules come back either way.
        #[serde(default)]
        settings: bool,
    },
    /// Starts or stops `Event::Traffic` for this connection to the engine. It comes once a second while connected
    /// and any connection watches, and costs nothing while none does.
    WatchTraffic {
        on: bool,
    },
    /// Lets apps reach one saved server outside VPN mode for `minutes`, past the kill switch, to test it on the user's
    /// own line. Without an id it ends. Never saved, and refused for the server in use. Replies with the server's
    /// addresses.
    DirectTest {
        #[serde(default)]
        id: Option<String>,
        #[serde(default)]
        minutes: Option<u32>,
    },
    Shutdown,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RestoreMode {
    /// Adds what isn't there yet and keeps everything else.
    Merge,
    /// Swaps the server list, subscriptions and rules for the backup's.
    Replace,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RestoreReport {
    pub servers_added: usize,
    pub subs_added: usize,
    pub rules_added: usize,
    /// Servers, subscriptions and rules already in the list, so not added again.
    pub duplicates: usize,
    /// Entries in the file this version can't read.
    pub skipped: usize,
    /// OpenVPN servers that need their username and password again, since backups don't hold them.
    pub need_sign_in: usize,
    pub settings: bool,
    /// Plain sentences for anything else, such as a file that couldn't be saved.
    pub notes: Vec<String>,
    /// Where the list from before a Replace was saved, so it can be restored again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "result", rename_all = "lowercase")]
pub enum LastResult {
    Ok {
        ms: u32,
    },
    /// Measured at the server's address only (OpenVPN servers), not through the tunnel.
    Reachable {
        ms: u32,
    },
    Failed {
        reason: String,
    },
    Unsupported {
        reason: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "result", rename_all = "lowercase")]
pub enum SpeedResult {
    /// `bytes` arrived, timed over `ms` from the first byte.
    Ok {
        bytes_per_sec: u64,
        bytes: u64,
        ms: u32,
    },
    Failed {
        reason: String,
    },
    Unsupported {
        reason: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerView {
    pub id: String,
    pub name: String,
    pub group: String,
    pub protocol: String,
    pub transport: String,
    pub security: String,
    pub port: u16,
    pub ping: Option<LastResult>,
    pub real: Option<LastResult>,
    pub tested_at: Option<u64>,
    #[serde(default)]
    pub via_vpn: bool,
    /// OpenVPN servers run in VPN mode only.
    #[serde(default)]
    pub vpn_only: bool,
    /// An OpenVPN server that asks for a username and password, and whether they are saved.
    #[serde(default)]
    pub needs_auth: bool,
    #[serde(default)]
    pub has_auth: bool,
    /// The last download speed test, and when it ran.
    #[serde(default)]
    pub speed: Option<SpeedResult>,
    #[serde(default)]
    pub speed_at: Option<u64>,
    /// "split", "ff" or "decoy": the way past the filter it connects with on this network, found when it failed as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<String>,
    /// A Hysteria2 server that hops between the ports of a port list.
    #[serde(default)]
    pub hops_ports: bool,
    /// A TLS server whose link turns certificate checks off and pins nothing, so its certificate can be trusted.
    #[serde(default)]
    pub can_pin: bool,
    /// Such a server that pins a certificate already, which can be trusted anew after the server changed it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    /// Reached through a CDN by its domain, so it can be moved to a clean Cloudflare address.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cdn: bool,
    /// A Cloudflare WARP server: how it connects.
    #[serde(default)]
    pub warp: Option<WarpView>,
    /// The country sites see through it, once read. Two letters, such as DE.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    /// How reliably it worked on this network, from 0 to 1. Missing before its first test there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steady: Option<f32>,
    /// Its address, for a guess at its country before that. Not for WARP, whose address says nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// The switching rules leave it out, so only the user connects to it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_hand: bool,
    /// The entry server this server was given, apart from its subscription's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry: Option<EntryView>,
    /// It goes through that entry on this network: always, or because it didn't connect directly.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub through_entry: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EntryView {
    pub id: String,
    pub always: bool,
    /// The entry isn't in the list any more. A server that always uses one doesn't connect until it gets another.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WarpView {
    pub http2: bool,
    pub sni: String,
    #[serde(default)]
    pub ipv6: bool,
    #[serde(default)]
    pub opener: bool,
    /// WireGuard's opener is a STUN request instead of random packets.
    #[serde(default)]
    pub stun: bool,
    /// HTTP/2 starts with a decoy hello for an allowed site.
    #[serde(default)]
    pub decoy: bool,
    /// WireGuard instead of MASQUE.
    #[serde(default)]
    pub wireguard: bool,
    /// On WireGuard's second IPv4 address.
    #[serde(default)]
    pub second: bool,
    /// The port it connects to, for MASQUE too.
    #[serde(default)]
    pub port: u16,
    /// Its address, when that isn't one of WARP's usual ones.
    #[serde(default)]
    pub address: String,
    /// The server it is reached through, so it comes out in another country.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub through: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum WarpStage {
    /// Getting keys from Cloudflare.
    Keys,
    /// Trying many addresses, ports and names at once.
    Search,
    /// Connecting afresh a few times with the best ones.
    Confirm,
    /// Sending data through the best one.
    Upload,
    Done,
    Failed,
    Cancelled,
}

/// One way to reach WARP in the automatic setup.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WarpLane {
    /// "wireguard", "http2" or "http3".
    pub lane: String,
    /// Every address tried so far, in order: whether it answered.
    pub tries: Vec<bool>,
    pub best_ms: Option<u32>,
}

/// What came of asking WARP for another IP address.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "result", rename_all = "lowercase")]
pub enum NewIp {
    /// `country` is the two-letter code sites see. `before` is missing when the old address couldn't be read.
    Changed { ip: String, country: Option<String>, before: Option<String> },
    /// Every reconnect gave the old address again.
    Same { ip: String },
    /// Reconnected, but the new address couldn't be read.
    Unread,
    /// WARP over WireGuard changes the address from one connection to the next, so there's nothing to reconnect for.
    Varies,
    /// The connection ended or moved to another server meanwhile. The app has already said why.
    Interrupted,
}

/// A server the automatic setup saved, best first.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WarpFound {
    pub id: String,
    pub lane: String,
    pub ms: u32,
    /// Bytes a second it sent, when that could be measured.
    pub upload: Option<u64>,
    /// It took the place of the server the scan was asked to repair.
    #[serde(default)]
    pub repaired: bool,
}

/// The automatic WARP setup, running or finished.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WarpScanView {
    pub stage: WarpStage,
    /// The server being repaired.
    pub repair: Option<String>,
    pub lanes: Vec<WarpLane>,
    pub found: Vec<WarpFound>,
    /// Why it stopped, for a failed one.
    pub error: Option<String>,
    pub started_at: u64,
    /// The engine started it on its own, to keep WARP working on this network.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub background: bool,
}

/// What the WARP scout knows of the network this PC is on.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScoutView {
    /// When WARP was last checked or looked for here, in Unix ms. None when never.
    pub checked_at: Option<u64>,
    /// The way in that works here: "wireguard", "http2" or "http3". None when nothing has worked.
    pub lane: Option<String>,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ConnPhase {
    Off,
    Connecting,
    On,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnView {
    pub phase: ConnPhase,
    pub live_id: Option<String>,
    pub target_id: Option<String>,
    pub verified_ms: Option<u32>,
    pub since: Option<u64>,
    pub socks: Option<String>,
    pub http: Option<String>,
    pub system_proxy: bool,
    /// user:pass for the local ports, so the app can hand a ready proxy URL to the user.
    #[serde(default)]
    pub auth: Option<String>,
    #[serde(default)]
    pub vpn_mode: bool,
    /// "ready", "missing" (the service isn't installed or running), "lost" (the link to the service dropped while VPN
    /// mode was on, and the engine is checking whether it still runs) or "unknown" (not checked yet).
    #[serde(default)]
    pub vpn_service: String,
    /// The kill switch blocks traffic outside VPN mode's tunnel and no session carries it, so apps can't reach the
    /// internet until VPN mode runs again or the user disconnects.
    #[serde(default)]
    pub blocked: bool,
    /// The connection dropped and is off, so apps go online without it, while TunRay keeps trying until it's back, the
    /// user disconnects or picks a server. In VPN mode it couldn't start again, and in the other modes Xray kept stopping.
    #[serde(default)]
    pub retrying: bool,
    /// TunRay stopped trying to bring the connection back. With `blocked`, the kill switch still blocks traffic.
    #[serde(default)]
    pub gave_up: bool,
    /// Bytes since connecting, as last counted. Missing until the first count, and after a disconnect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub traffic: Option<TrafficTotals>,
    /// What sites see through the live server. Missing until it's read, and when it couldn't be.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit: Option<ExitView>,
    /// The step an OpenVPN start in VPN mode has reached, or that ways past a filter are being tried, while
    /// connecting. Missing otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<StartStage>,
    /// The server a direct test may reach outside VPN mode. Missing while none runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct_test: Option<DirectTestView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectTestView {
    pub id: String,
    /// When it ends, in Unix ms.
    pub until: u64,
}

/// A step of a connect, shown under the server being connected to. The first three belong to an OpenVPN start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum StartStage {
    /// Trying server address `n` of `of`.
    Address { n: u32, of: u32 },
    /// The server answered, and the sign-in runs.
    SigningIn,
    /// The server refused the sign-in, and it's tried again: try `n` of `of`.
    Refused { n: u32, of: u32 },
    /// The server didn't answer as it is, so the ways past a filter are tried on it.
    PastFilter,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExitView {
    pub ip: String,
    /// Two letters, such as DE.
    pub country: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrafficTotals {
    pub up_total: u64,
    pub down_total: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestingView {
    pub kind: TestKind,
    pub done: usize,
    pub total: usize,
    pub started_at: u64,
    /// The engine started this run on its own schedule (Retest in the background), not the user.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub background: bool,
    /// The groups that still have servers to test.
    #[serde(default)]
    pub groups: Vec<GroupTestView>,
}

/// How far the test of one group is. A test that waits for another kind to end has nothing done yet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupTestView {
    pub group: String,
    pub kind: TestKind,
    pub done: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreView {
    pub version: String,
    pub verified: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityEntry {
    pub host: String,
    pub port: u16,
    pub network: String,
    pub inbound: String,
    /// "proxy", "direct", "block" or "dns-out".
    pub outbound: String,
    pub count: u64,
    pub first: u64,
    pub last: u64,
    pub rule: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogLine {
    pub at: u64,
    pub level: String,
    pub source: String,
    pub line: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthPoint {
    pub at: u64,
    pub ms: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConflictView {
    pub kind: String,
    pub name: String,
    pub detail: String,
    pub blocks_tun: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub servers: Vec<ServerView>,
    pub conn: ConnView,
    pub testing: Option<TestingView>,
    pub core: CoreView,
    #[serde(default)]
    pub conflicts: Vec<ConflictView>,
    #[serde(default)]
    pub health: Vec<HealthPoint>,
    #[serde(default)]
    pub routing_mode: String,
    #[serde(default)]
    pub rule_count: usize,
    #[serde(default)]
    pub subs: Vec<SubView>,
    /// Groups made by hand, also the empty ones.
    #[serde(default)]
    pub groups: Vec<String>,
    /// The automatic WARP setup, kept after it ends until the next one.
    #[serde(default)]
    pub warp_scan: Option<WarpScanView>,
    /// The WARP scout on this network. None while the network isn't known.
    #[serde(default)]
    pub scout: Option<ScoutView>,
    /// The country WARP comes out in when the user picked another than their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warp_country: Option<String>,
    /// The server TunRay would connect to itself, from what worked on this network and others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best: Option<String>,
    /// UDP doesn't get through on this network, so servers over TCP go first.
    #[serde(default)]
    pub no_udp: bool,
    /// The same, and no server the user has works without UDP.
    #[serde(default)]
    pub only_udp: bool,
    /// The user's own country, set by hand or read over the direct connection. None while it isn't known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home_country: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubView {
    pub id: String,
    pub name: String,
    pub url: String,
    pub updated_at: Option<u64>,
    pub error: Option<String>,
    pub auto: bool,
    pub count: usize,
    pub updating: bool,
    #[serde(default)]
    pub info: Option<SubInfo>,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub filter: Option<String>,
    /// The id of the server its servers are reached through.
    #[serde(default)]
    pub entry: Option<String>,
    #[serde(default)]
    pub device_id: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SubInfo {
    pub upload: Option<u64>,
    pub download: Option<u64>,
    /// Bytes allowed. Missing means unlimited.
    pub total: Option<u64>,
    /// Unix seconds. Missing means it doesn't expire.
    pub expire: Option<u64>,
    pub title: Option<String>,
    pub update_hours: Option<u32>,
    pub support_url: Option<String>,
    pub web_page_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubUpdate {
    pub id: String,
    pub name: String,
    pub added: usize,
    pub removed: usize,
    pub total: usize,
    pub error: Option<String>,
    /// Servers in the download that the name filter left out.
    #[serde(default)]
    pub filtered: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportSummary {
    pub added: usize,
    pub duplicates: usize,
    pub skipped: Vec<String>,
    #[serde(default)]
    pub ids: Vec<String>,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub subscriptions: usize,
    /// Things left out that aren't whole servers, such as OpenVPN options dropped for safety.
    #[serde(default)]
    pub notes: Vec<String>,
    /// Why a saved subscription has no servers yet, when its provider has none to give right now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExportedLinks {
    pub links: Vec<String>,
    /// The server name of each link, in the same order.
    pub names: Vec<String>,
    /// Names of the servers left out because they have no share link.
    pub skipped: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedApp {
    /// The key to send back as `App { app }`.
    pub app: String,
    pub name: String,
    pub path: String,
    pub profiles: usize,
    pub skipped: usize,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    State {
        snapshot: Box<Snapshot>,
    },
    TestResult {
        id: String,
        kind: TestKind,
        result: LastResult,
        done: usize,
        total: usize,
        /// The country sites see through it, when the test read it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        country: Option<String>,
    },
    /// How fast the running speed test downloads through a server, several times a second. 0 until data arrives.
    SpeedNow {
        id: String,
        bytes_per_sec: u64,
    },
    /// How much of a new version of the Android app is downloaded.
    ReleaseProgress {
        done: u64,
        total: Option<u64>,
    },
    SpeedResult {
        id: String,
        result: SpeedResult,
        done: usize,
        total: usize,
    },
    TestFinished {
        kind: TestKind,
        ok: usize,
        total: usize,
        cancelled: bool,
        #[serde(default)]
        removed: usize,
        /// A run the engine started on its own schedule.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        background: bool,
    },
    /// Progress of the automatic WARP setup.
    WarpScan {
        scan: WarpScanView,
    },
    /// A server got a new id because its settings changed, also when the engine changed them on its own. A server
    /// picked by its old id is the one with the new id now.
    ServerMoved {
        from: String,
        to: String,
    },
    Notice {
        level: String,
        title: String,
        detail: Option<String>,
        /// Codes the app explains in the user's language: "connect_failed", "switch_failed", "vpn_failed", "server_down",
        /// "kill_switch_blocking" (VPN mode dropped and the kill switch blocks traffic), "vpn_retrying" (VPN mode couldn't
        /// start again and is off, and TunRay keeps trying), "engine_retrying" (the same in the other modes, after Xray kept stopping), "gave_up" and "gave_up_blocked" (TunRay stopped trying, and the kill switch lets traffic out or still blocks it), "tests_blocked" (failed tests
        /// weren't saved, because the kill switch blocked or, with diagnosis "offline", the network was gone or, with "decoy", the kill switch kept their decoys in), "rules_unmet" (the server TunRay picked doesn't fit the switching
        /// rules, and no other one answered), "moved_faster" (a background retest moved the connection to
        /// `server`, which answered in `amount` ms, from `kept`), "other_vpn_off" (TunRay disconnected `other_vpn` for a
        /// start the user asked for), "other_vpn_back" (that VPN connected again by itself), "gave_way" (`other_vpn` connected and wants all traffic, so TunRay disconnected), "other_vpn_blocked" (the same, but the kill switch blocks it) or "entry_gone" (`amount`
        /// servers used `server`, which was removed, as their entry).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        server: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kept: Option<String>,
        /// "offline", "filtered" or "server", and "decoy" for "tests_blocked".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        diagnosis: Option<String>,
        /// Days left for "sub_expiring", percent used for "sub_quota", unsaved results for "tests_blocked",
        /// servers the switching rules left out for "server_down".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        amount: Option<u64>,
        /// Why a failure happened, as a code the app explains with a next step: "port_taken", "adapter_down" and so on
        /// (see `cause_of` in vpnd). None when the engine can't tell, and the app falls back to the detail text.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cause: Option<String>,
        /// The other VPN connected on this PC, named with cause "other_vpn" when it is the likely reason.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        other_vpn: Option<String>,
        /// The ways past a filter were tried on this server too, and none got through.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        tried_ways: bool,
    },
    Log {
        entry: LogLine,
    },
    Activity {
        entries: Vec<ActivityEntry>,
    },
    Health {
        point: HealthPoint,
    },
    /// Live speeds in bytes a second, and the bytes since connecting, counted where apps hand traffic to TunRay.
    /// Once a second while connected, only while a connection asked for it with `WatchTraffic`.
    Traffic {
        up_per_sec: u64,
        down_per_sec: u64,
        up_total: u64,
        down_total: u64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ServerMessage {
    Reply { id: u64, ok: bool, data: serde_json::Value },
    Push { event: Box<Event> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientMessage {
    pub id: u64,
    pub req: Request,
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopping_a_test_with_or_without_a_group() {
        let all: Request = serde_json::from_str(r#"{"type":"cancel_test"}"#).unwrap();
        assert!(matches!(all, Request::CancelTest { group: None }));
        let one: Request = serde_json::from_str(r#"{"type":"cancel_test","group":"Work"}"#).unwrap();
        assert!(matches!(one, Request::CancelTest { group: Some(g) } if g == "Work"));
    }

    #[test]
    fn import_sources_old_and_new_forms() {
        let old: Request = serde_json::from_str(r#"{"type":"import","source":{"from":"v2rayn"}}"#).unwrap();
        assert!(matches!(old, Request::Import { source: ImportSource::V2rayn { path: None }, group: None }));
        let app: Request = serde_json::from_str(r#"{"type":"import","source":{"from":"app","app":"nekoray","path":"D:\nekoray"}}"#).unwrap();
        assert!(matches!(app, Request::Import { source: ImportSource::App { app, path: Some(_) }, .. } if app == "nekoray"));
        let bare: Request = serde_json::from_str(r#"{"type":"import","source":{"from":"app","app":"clash"}}"#).unwrap();
        assert!(matches!(bare, Request::Import { source: ImportSource::App { path: None, .. }, .. }));
        let file: Request = serde_json::from_str(r#"{"type":"import","source":{"from":"file","name":"a.ovpn","base64":""}}"#).unwrap();
        assert!(matches!(file, Request::Import { source: ImportSource::File { siblings, .. }, .. } if siblings.is_empty()));
        let with: Request = serde_json::from_str(r#"{"type":"import","source":{"from":"file","name":"a.ovpn","base64":"","siblings":[{"name":"ca.crt","base64":"eA=="}]}}"#).unwrap();
        assert!(matches!(with, Request::Import { source: ImportSource::File { siblings, .. }, .. } if siblings[0].name == "ca.crt"));
        let detect: Request = serde_json::from_str(r#"{"type":"detect_apps"}"#).unwrap();
        assert!(matches!(detect, Request::DetectApps));
        let export: Request = serde_json::from_str(r#"{"type":"export_links","ids":["a","b"]}"#).unwrap();
        assert!(matches!(export, Request::ExportLinks { ids } if ids.len() == 2));
        let replace: Request = serde_json::from_str(r#"{"type":"replace_server","id":"a","link":"trojan://x@h:1"}"#).unwrap();
        assert!(matches!(replace, Request::ReplaceServer { id, .. } if id == "a"));
    }

    #[test]
    fn backup_requests_and_older_sub_edits() {
        let old: Request = serde_json::from_str(r#"{"type":"edit_sub","id":"s","auto":false}"#).unwrap();
        assert!(matches!(old, Request::EditSub { user_agent: None, filter: None, auto: Some(false), .. }));
        let new: Request = serde_json::from_str(r#"{"type":"edit_sub","id":"s","user_agent":"clash","filter":"!test"}"#).unwrap();
        assert!(matches!(new, Request::EditSub { user_agent: Some(u), filter: Some(f), entry: None, .. } if u == "clash" && f == "!test"));
        let entry: Request = serde_json::from_str(r#"{"type":"edit_sub","id":"s","entry":"abc"}"#).unwrap();
        assert!(matches!(entry, Request::EditSub { entry: Some(e), .. } if e == "abc"));
        let warp: Request = serde_json::from_str(r#"{"type":"add_warp","name":"WARP","http2":false,"sni":"chatgpt.com","opener":true}"#).unwrap();
        assert!(matches!(warp, Request::AddWarp { http2: false, sni, ipv6: false, opener: true, .. } if sni == "chatgpt.com"));
        let wg: Request = serde_json::from_str(r#"{"type":"add_warp","name":"","http2":false,"wireguard":true,"port":500}"#).unwrap();
        assert!(matches!(wg, Request::AddWarp { wireguard: true, port: 500, opener: false, .. }));
        let retune: Request = serde_json::from_str(r#"{"type":"edit_warp","id":"w","http2":false}"#).unwrap();
        assert!(matches!(retune, Request::EditWarp { http2: false, sni, .. } if sni.is_empty()));
        let scan: Request = serde_json::from_str(r#"{"type":"scan_warp"}"#).unwrap();
        assert!(matches!(scan, Request::ScanWarp { id: None }));
        assert!(matches!(serde_json::from_str(r#"{"type":"save_backup"}"#).unwrap(), Request::SaveBackup));
        let restore: Request = serde_json::from_str(r#"{"type":"restore_backup","base64":"e30=","mode":"replace"}"#).unwrap();
        assert!(matches!(restore, Request::RestoreBackup { mode: RestoreMode::Replace, settings: false, .. }));
        let up: SubUpdate = serde_json::from_str(r#"{"id":"s","name":"n","added":0,"removed":0,"total":0,"error":null}"#).unwrap();
        assert_eq!(up.filtered, 0);
    }

    #[test]
    fn speed_types_round_trip_and_old_snapshots_have_no_speed() {
        let r = SpeedResult::Ok { bytes_per_sec: 1_250_000, bytes: 10_000_000, ms: 8000 };
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(v, serde_json::json!({ "result": "ok", "bytes_per_sec": 1_250_000, "bytes": 10_000_000, "ms": 8000 }));
        assert_eq!(serde_json::from_value::<SpeedResult>(v).unwrap(), r);
        let ev = serde_json::to_value(Event::SpeedResult { id: "a".into(), result: SpeedResult::Failed { reason: "x".into() }, done: 1, total: 2 }).unwrap();
        assert_eq!(ev["type"], "speed_result");
        assert_eq!(ev["result"]["result"], "failed");
        let req: Request = serde_json::from_str(r#"{"type":"speed_test_current"}"#).unwrap();
        assert!(matches!(req, Request::SpeedTestCurrent));
        let test: Request = serde_json::from_str(r#"{"type":"test","ids":null,"kind":"speed","concurrency":null}"#).unwrap();
        assert!(matches!(test, Request::Test { kind: TestKind::Speed, .. }));
        let old: ServerView =
            serde_json::from_str(r#"{"id":"a","name":"n","group":"g","protocol":"VLESS","transport":"TCP","security":"none","port":443,"ping":null,"real":null,"tested_at":null}"#).unwrap();
        assert!(old.speed.is_none() && old.speed_at.is_none());
    }

    #[test]
    fn traffic_events_and_watch_requests_round_trip() {
        let req: Request = serde_json::from_str(r#"{"type":"watch_traffic","on":true}"#).unwrap();
        assert!(matches!(req, Request::WatchTraffic { on: true }));
        let ev = serde_json::to_value(Event::Traffic { up_per_sec: 1_000, down_per_sec: 2_500_000, up_total: 40_000, down_total: 90_000_000 }).unwrap();
        assert_eq!(ev, serde_json::json!({ "type": "traffic", "up_per_sec": 1_000, "down_per_sec": 2_500_000, "up_total": 40_000, "down_total": 90_000_000 }));
        let fin = serde_json::to_value(Event::TestFinished { kind: TestKind::Real, ok: 1, total: 2, cancelled: false, removed: 0, background: false }).unwrap();
        assert!(fin.get("background").is_none(), "a run the user started reads as before");
        let old: TestingView = serde_json::from_str(r#"{"kind":"real","done":0,"total":3,"started_at":1}"#).unwrap();
        assert!(!old.background);
    }

    #[test]
    fn a_moved_server_names_both_ids() {
        let ev = serde_json::to_value(Event::ServerMoved { from: "a1".into(), to: "b2".into() }).unwrap();
        assert_eq!(ev, serde_json::json!({ "type": "server_moved", "from": "a1", "to": "b2" }));
    }

    #[test]
    fn conn_view_from_an_older_engine_is_not_blocked() {
        let v: ConnView = serde_json::from_str(r#"{"phase":"off","live_id":null,"target_id":null,"verified_ms":null,"since":null,"socks":null,"http":null,"system_proxy":false}"#).unwrap();
        assert!(!v.blocked && !v.retrying && v.traffic.is_none() && v.stage.is_none());
        assert!(serde_json::to_value(&v).unwrap().get("traffic").is_none());
        let counted = ConnView { blocked: true, traffic: Some(TrafficTotals { up_total: 5, down_total: 9 }), stage: Some(StartStage::Refused { n: 2, of: 3 }), ..v };
        let j = serde_json::to_value(counted).unwrap();
        assert_eq!(j["blocked"], serde_json::json!(true));
        assert_eq!(j["traffic"], serde_json::json!({ "up_total": 5, "down_total": 9 }));
        assert_eq!(j["stage"], serde_json::json!({ "step": "refused", "n": 2, "of": 3 }));
    }
}
