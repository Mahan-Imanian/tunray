use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 1;

pub fn pipe_name() -> String {
    let user = std::env::var("USERNAME").unwrap_or_else(|_| "user".into()).replace(|c: char| !c.is_ascii_alphanumeric(), "_");
    format!(r"\\.\pipe\tunray.{user}")
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TestKind {
    Ping,
    Real,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "lowercase")]
pub enum ImportSource {
    Text {
        text: String,
    },
    Url {
        url: String,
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
    },
    /// Lists the supported desktop clients installed on this PC; the reply is a list of DetectedApp.
    DetectApps,
    Remove {
        ids: Vec<String>,
    },
    Test {
        ids: Option<Vec<String>>,
        kind: TestKind,
        concurrency: Option<usize>,
    },
    CancelTest,
    /// Removes every server whose last real test failed, except the one in use; the reply is how many.
    RemoveFailed,
    Connect {
        id: String,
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
    ClearActivity,
    GetLogs,
    /// Writes a shareable report (addresses and server details removed) to the Downloads folder.
    SaveDiagnostics,
    ClearLogs,
    /// Downloads subscriptions again (all of them without ids); the reply is a list of SubUpdate.
    UpdateSubs {
        ids: Option<Vec<String>>,
    },
    EditSub {
        id: String,
        name: Option<String>,
        url: Option<String>,
        auto: Option<bool>,
    },
    /// Forgets a subscription; with `servers` its servers go too, otherwise they stay as a plain group.
    RemoveSub {
        id: String,
        servers: bool,
    },
    RenameServer {
        id: String,
        name: String,
    },
    Shutdown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "result", rename_all = "lowercase")]
pub enum LastResult {
    Ok { ms: u32 },
    Failed { reason: String },
    Unsupported { reason: String },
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
    /// The last test only got through another VPN that was on.
    #[serde(default)]
    pub via_vpn: bool,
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
    /// "ready", "missing" (the service isn't installed or running) or "unknown" (not checked yet).
    #[serde(default)]
    pub vpn_service: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestingView {
    pub kind: TestKind,
    pub done: usize,
    pub total: usize,
    pub started_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreView {
    pub version: String,
    pub verified: bool,
    pub error: Option<String>,
}

/// One site the app has sent traffic to during this run, built from Xray's access log.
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
    /// The user rule that matched, if any.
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
    /// What the provider reports in its response headers, when it does.
    #[serde(default)]
    pub info: Option<SubInfo>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SubInfo {
    pub upload: Option<u64>,
    pub download: Option<u64>,
    /// Bytes allowed; missing means unlimited.
    pub total: Option<u64>,
    /// Unix seconds; missing means it doesn't expire.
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportSummary {
    pub added: usize,
    pub duplicates: usize,
    pub skipped: Vec<String>,
    /// Every server this import added or already had, so the app can show and test them.
    #[serde(default)]
    pub ids: Vec<String>,
    /// The group most of them are in.
    #[serde(default)]
    pub group: Option<String>,
    /// Subscriptions brought over from another app.
    #[serde(default)]
    pub subscriptions: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedApp {
    /// The key to send back as `App { app }`.
    pub app: String,
    pub name: String,
    pub path: String,
    /// Profiles an import would add or update.
    pub profiles: usize,
    /// Profiles that would be skipped as unsupported or broken.
    pub skipped: usize,
    /// Set when nothing can be read from this install, with the reason.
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
    },
    TestFinished {
        kind: TestKind,
        ok: usize,
        total: usize,
        cancelled: bool,
        /// Servers removed afterwards because they failed (Settings › Testing).
        #[serde(default)]
        removed: usize,
    },
    Notice {
        level: String,
        title: String,
        detail: Option<String>,
        /// For failures the app explains in the user's language: "connect_failed", "switch_failed",
        /// "vpn_failed" or "server_down", with the server names and where the problem likely is.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        server: Option<String>,
        /// The server the connection stayed on after a failed switch.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kept: Option<String>,
        /// "offline", "filtered" or "server".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        diagnosis: Option<String>,
        /// Days left for "sub_expiring", percent used for "sub_quota".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        amount: Option<u64>,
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
    fn import_sources_old_and_new_forms() {
        let old: Request = serde_json::from_str(r#"{"type":"import","source":{"from":"v2rayn"}}"#).unwrap();
        assert!(matches!(old, Request::Import { source: ImportSource::V2rayn { path: None } }));
        let app: Request = serde_json::from_str(r#"{"type":"import","source":{"from":"app","app":"nekoray","path":"D:\nekoray"}}"#).unwrap();
        assert!(matches!(app, Request::Import { source: ImportSource::App { app, path: Some(_) } } if app == "nekoray"));
        let bare: Request = serde_json::from_str(r#"{"type":"import","source":{"from":"app","app":"clash"}}"#).unwrap();
        assert!(matches!(bare, Request::Import { source: ImportSource::App { path: None, .. } }));
        let detect: Request = serde_json::from_str(r#"{"type":"detect_apps"}"#).unwrap();
        assert!(matches!(detect, Request::DetectApps));
    }
}
