export type LastResult = { result: 'ok'; ms: number } | { result: 'failed'; reason: string } | { result: 'unsupported'; reason: string }
export type TestKind = 'ping' | 'real'

export type ServerView = {
  id: string
  name: string
  group: string
  protocol: string
  transport: string
  security: string
  port: number
  ping: LastResult | null
  real: LastResult | null
  tested_at: number | null
}

export type ConnView = {
  phase: 'off' | 'connecting' | 'on'
  live_id: string | null
  target_id: string | null
  verified_ms: number | null
  since: number | null
  socks: string | null
  http: string | null
  system_proxy: boolean
}

export type Snapshot = {
  servers: ServerView[]
  conn: ConnView
  testing: { kind: TestKind; done: number; total: number; started_at: number } | null
  core: { version: string; verified: boolean; error: string | null }
  conflicts?: Conflict[]
}

export type Conflict = { kind: 'vpn_adapter' | 'proxy_app' | 'system_proxy'; name: string; detail: string; blocks_tun: boolean }

export type ImportSource = { from: 'text'; text: string } | { from: 'url'; url: string } | { from: 'v2rayn'; path: string | null }
export type ImportSummary = { added: number; duplicates: number; skipped: string[] }

export type EngineEvent =
  | { type: 'state'; snapshot: Snapshot }
  | { type: 'test_result'; id: string; kind: TestKind; result: LastResult; done: number; total: number }
  | { type: 'test_finished'; kind: TestKind; ok: number; total: number; cancelled: boolean }
  | { type: 'notice'; level: string; title: string; detail: string | null }
  | { type: 'log'; line: string }

export type Request =
  | { type: 'hello'; version: number }
  | { type: 'get_state' }
  | { type: 'import'; source: ImportSource }
  | { type: 'remove'; ids: string[] }
  | { type: 'test'; ids: string[] | null; kind: TestKind; concurrency: number | null }
  | { type: 'cancel_test' }
  | { type: 'connect'; id: string }
  | { type: 'disconnect' }
  | { type: 'set_system_proxy'; enabled: boolean }

export type LinkStatus = { connected: boolean; error?: string; reconnected?: boolean }

export interface Backend {
  readonly kind: 'tauri' | 'demo'
  rpc<T = unknown>(req: Request): Promise<T>
  onEvent(cb: (e: EngineEvent) => void): () => void
  onStatus(cb: (s: LinkStatus) => void): () => void
}
