use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 1;

pub fn pipe_name() -> String {
    let user = std::env::var("USERNAME").unwrap_or_else(|_| "user".into()).replace(|c: char| !c.is_ascii_alphanumeric(), "_");
    format!(r"\\.\pipe\vpn-app.{user}")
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
    Text { text: String },
    Url { url: String },
    V2rayn { path: Option<String> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    Hello { version: u32 },
    GetState,
    Import { source: ImportSource },
    Remove { ids: Vec<String> },
    Test { ids: Option<Vec<String>>, kind: TestKind, concurrency: Option<usize> },
    CancelTest,
    Connect { id: String },
    Disconnect,
    SetSystemProxy { enabled: bool },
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

#[derive(Debug, Clone, Serialize, Deserialize)]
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportSummary {
    pub added: usize,
    pub duplicates: usize,
    pub skipped: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    State { snapshot: Snapshot },
    TestResult { id: String, kind: TestKind, result: LastResult, done: usize, total: usize },
    TestFinished { kind: TestKind, ok: usize, total: usize, cancelled: bool },
    Notice { level: String, title: String, detail: Option<String> },
    Log { line: String },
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
