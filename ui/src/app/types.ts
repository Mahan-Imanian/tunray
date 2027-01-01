// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
/** `reachable`: the server answered at its address (OpenVPN servers); nothing went through a tunnel. */
export type LastResult = { result: 'ok'; ms: number } | { result: 'reachable'; ms: number } | { result: 'failed'; reason: string } | { result: 'unsupported'; reason: string }
export type TestKind = 'ping' | 'real' | 'speed'
/** A download speed test. `ms` is timed from the first byte. */
export type SpeedResult = { result: 'ok'; bytes_per_sec: number; bytes: number; ms: number } | { result: 'failed'; reason: string } | { result: 'unsupported'; reason: string }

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
  /** The last test only got through another VPN that was on. */
  via_vpn?: boolean
  /** OpenVPN servers run in VPN mode only. */
  vpn_only?: boolean
  /** An OpenVPN server that asks for a username and password, and whether they are saved. */
  needs_auth?: boolean
  has_auth?: boolean
  /** The last download speed test, and when it ran. */
  speed?: SpeedResult | null
  speed_at?: number | null
  /** A Hysteria2 server that hops between the ports of a port list. */
  hops_ports?: boolean
  /** How it gets past the filter on this network, found after it failed without it: the TLS split, F&F or a decoy. */
  split?: 'split' | 'ff' | 'decoy' | null
  /** A TLS server whose link turns certificate checks off (insecure=1), so its certificate can be trusted instead. */
  can_pin?: boolean
  pinned?: boolean
  cdn?: boolean
  /** A Cloudflare WARP MASQUE server: HTTP/2 over TCP or HTTP/3 over QUIC, the TLS name the network sees, WARP's
   * IPv6 address instead of its IPv4 one, and a STUN request ahead of HTTP/3. */
  warp?: { http2: boolean; sni: string; ipv6?: boolean; opener?: boolean; stun?: boolean; decoy?: boolean; wireguard?: boolean; second?: boolean; port?: number; address?: string; through?: string } | null
  /** The country sites see through it, once read. */
  country?: string
  /** The server that carries its connection, always or only when it doesn't connect directly. `gone`: no longer in the list. */
  entry?: { id: string; always: boolean; gone?: boolean } | null
  /** It goes through that entry on this network. */
  through_entry?: boolean
  /** How reliably it worked on this network, from 0 to 1. */
  steady?: number
  /** The switching rules leave it out, so only the user connects to it. */
  by_hand?: boolean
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
  auth?: string | null
  vpn_mode?: boolean
  /** 'lost': the link to the service dropped while VPN mode was on, and the engine is checking that it still runs. */
  vpn_service?: 'ready' | 'missing' | 'lost' | 'unknown' | ''
  /** The kill switch blocks traffic outside VPN mode's tunnel, and no session carries it. */
  blocked?: boolean
  /** VPN mode couldn't start again and is off, and TunRay keeps trying. Apps go online without it meanwhile. */
  retrying?: boolean
  /** TunRay stopped trying to bring the connection back. With blocked, the kill switch still blocks traffic. */
  gave_up?: boolean
  /** The server a direct test may reach outside VPN mode, and when it ends in Unix ms. */
  direct_test?: { id: string; until: number }
  /** Bytes since connecting, as last counted. */
  traffic?: { up_total: number; down_total: number } | null
  /** The address and country sites see through the live server, once read. */
  exit?: { ip: string; country: string | null } | null
  /** The step an OpenVPN start in VPN mode has reached, while connecting. */
  stage?: StartStage | null
}

/** A step of a connect: for OpenVPN, trying address `n` of `of`, signing in, or trying again after a refusal. For the
 *  others, trying ways past a filter. */
export type StartStage = { step: 'address' | 'refused'; n: number; of: number } | { step: 'signing_in' } | { step: 'past_filter' }

/** Live speeds in bytes a second and the bytes since connecting, once a second while the window watches. */
export type Traffic = { up_per_sec: number; down_per_sec: number; up_total: number; down_total: number }

export type Mode = 'ports' | 'system' | 'vpn'

/** Why a failure happened, from the engine's `cause_of`. */
export type FailureCause =
  | 'port_taken'
  | 'firewall_blocked'
  | 'other_vpn'
  | 'adapter_down'
  | 'adapter_restart'
  | 'adapter_traffic'
  | 'routes_elsewhere'
  | 'tunnel_dns'
  | 'server_dns'
  | 'lookup_failed'
  | 'service_missing'
  | 'service_stopped'
  | 'core_missing'
  | 'core_failed'
  | 'core_crashed'
  | 'quick_check_failed'
  | 'server_silent'
  | 'ovpn_auth_refused'
  | 'ovpn_refused_why'
  | 'ovpn_needs_code'
  | 'ovpn_turned_away'
  | 'ovpn_needs_auth'
  | 'ovpn_password'
  | 'ovpn_config'
  | 'ovpn_stopped'
  | 'ovpn_routes_missing'
  | 'ovpn_no_traffic'
  | 'cancelled'
  | 'kill_switch_other_vpn'
  | 'kill_switch_failed'
  | 'kill_switch_old_service'
  | 'fragment_old_service'
  | 'finalmask_old_service'
  | 'proxy_old_service'
  | 'masque_old_service'
  | 'no_ipv6'
  | 'warp_no_server'
  | 'entry_gone'
  | 'insecure_link'

/** How far the test of one group is. */
export type GroupTest = { group: string; kind: TestKind; done: number; total: number }

export type Snapshot = {
  servers: ServerView[]
  conn: ConnView
  /** `background`: the engine started this run on its own schedule (Retest in the background). */
  testing: { kind: TestKind; done: number; total: number; started_at: number; background?: boolean; groups?: GroupTest[] } | null
  /** Groups made by hand, also the empty ones. */
  groups?: string[]
  core: { version: string; verified: boolean; error: string | null }
  conflicts?: Conflict[]
  health?: HealthPoint[]
  routing_mode?: 'rules' | 'global' | ''
  rule_count?: number
  subs?: SubView[]
  warp_scan?: WarpScan | null
  /** The WARP scout on the network this PC is on. Missing while that network isn't known. */
  scout?: ScoutView | null
  /** The user's own country, set by hand or read by the engine. */
  home_country?: string
  /** The country WARP comes out in when the user picked another than their own. */
  warp_country?: string
  /** The server TunRay would connect to itself, from what worked on this network and others. */
  best?: string
  /** UDP doesn't get through on this network. `only_udp`: and every server needs it. */
  no_udp?: boolean
  only_udp?: boolean
}

/** `checked_at`: when WARP was last checked or looked for on this network. `lane`: the way in that works here, none when nothing has. */
export type ScoutView = { checked_at: number | null; lane: WarpLaneId | null; address: string; port: number }

export type WarpLaneId = 'wireguard' | 'http2' | 'http3'
/** The automatic WARP setup. `tries`: every address tried on a lane, in order, and whether it answered. `found`: the
 * servers it saved, best first, and whether one took the repaired server's place. `error`: 'nothing', 'keys', or the engine's own words. */
export type WarpScan = {
  stage: 'keys' | 'search' | 'confirm' | 'upload' | 'done' | 'failed' | 'cancelled'
  repair: string | null
  lanes: { lane: WarpLaneId; tries: boolean[]; best_ms: number | null }[]
  found: { id: string; lane: WarpLaneId; ms: number; upload: number | null; repaired?: boolean }[]
  error: string | null
  started_at: number
  /** The engine started it on its own, to keep WARP working on this network. */
  background?: boolean
}

export type SubInfo = { upload: number | null; download: number | null; total: number | null; expire: number | null; title: string | null; update_hours: number | null; support_url: string | null; web_page_url: string | null }
/** `user_agent` replaces TunRay's own when downloading. `filter` keeps only servers whose name matches, or with a leading ! only the others.
 * `entry`: the id of a server outside the subscription that its servers are reached through. */
export type SubView = { id: string; name: string; url: string; updated_at: number | null; error: string | null; auto: boolean; count: number; updating: boolean; info?: SubInfo | null; user_agent?: string | null; filter?: string | null; entry?: string | null; device_id?: boolean }
/** `filtered`: servers in the download that the name filter left out. */
export type SubUpdate = { id: string; name: string; added: number; removed: number; total: number; error: string | null; filtered?: number }
/** How a service did through a server: `refused` answered but refuses the server's country. */
export type ServiceCheck = { service: string; reach: 'opens'; ms: number } | { service: string; reach: 'refused' | 'fails'; ms?: undefined }

export type RestoreMode = 'merge' | 'replace'
/** What a restore did. `notes` are plain engine sentences, such as a file that couldn't be saved. */
export type RestoreReport = { servers_added: number; subs_added: number; rules_added: number; duplicates: number; skipped: number; need_sign_in: number; settings: boolean; notes: string[]; kept?: string }

export type HealthPoint = { at: number; ms: number | null }
export type ActivityEntry = { host: string; port: number; network: string; inbound: string; outbound: string; count: number; first: number; last: number; rule: string | null }
export type LogLine = { at: number; level: 'error' | 'warning' | 'info' | 'debug'; source: 'xray' | 'app'; line: string }
export type RuleAction = 'proxy' | 'direct' | 'block'
export type Rule = { id: string; match: string; action: RuleAction; enabled: boolean; preset?: string | null }
export type Preset = { id: string; name: string; description: string; matchers: string[]; action: RuleAction }
/** Which servers TunRay may move to on its own. `own` and `same` mean those of the server the user connected to. */
export type SwitchRules = {
  groups: 'any' | 'own' | 'only'
  group_list: string[]
  countries: 'any' | 'same' | 'only'
  country_list: string[]
  avoid: string[]
  avoid_home: boolean
  /** The user's country when set by hand. */
  home: string | null
}

export type Settings = {
  system_proxy: boolean
  routing: { mode: 'rules' | 'global'; rules: Rule[] }
  test_concurrency: number
  test_timeout_secs: number
  probe_url: string
  auto_switch?: boolean
  switching?: SwitchRules
  socks_port: number
  http_port: number
  local_auth: boolean
  allow_lan: boolean
  mux: boolean
  log_level: 'debug' | 'info' | 'warning' | 'error' | 'none'
  bypass: string
  sub_auto_hours: number
  sub_via_proxy: boolean
  connect_on_launch: 'off' | 'last' | 'fastest'
  vpn_mode?: boolean
  vpn_dns?: string
  remove_failed_after_test?: boolean
  test_after_import?: boolean
  /** VPN mode blocks traffic outside its tunnel, also while it drops, until you disconnect. */
  kill_switch?: boolean
  /** With the kill switch, the local network still works. */
  kill_switch_lan?: boolean
  /** Where speed tests download from. {bytes} becomes the size. */
  speed_url?: string
  speed_mb?: number
  speed_secs?: number
  /** Split the TLS hello of TLS and REALITY servers. The ranges stay while it's off. */
  fragment?: boolean
  fragment_settings?: Fragment
  /** TLS fingerprint for links that name none. Empty keeps Xray's own. */
  default_fingerprint?: string
  /** The F&F preset for TLS servers whose link brings no splits of its own. */
  ff?: boolean
  /** Minutes between real tests of the live server's group while connected: 0 (off), 15, 30 or 60. */
  retest_minutes?: number
  /** After a background retest, move to a server that answered much faster. */
  switch_to_faster?: boolean
  /** Pick VPN mode each time TunRay opens. Off keeps the mode used last. */
  open_in_vpn?: boolean
  /** Look for WARP connections that work on each network on its own, and keep the WARP servers set to them. */
  warp_scout?: boolean
  /** The country WARP comes out in, through a server there. Empty: the user's own. */
  warp_country?: string
  /** Real tests also move a little data each way, and fail servers whose data stalls. */
  check_flow?: boolean
  /** A server that fails a real test is tried again with the TLS split, F&F and a decoy, and what works is kept for it on that network. */
  try_splits?: boolean
  last_server?: string | null
  presets?: Preset[]
}

/** `packets` is "tlshello" or a range like "1-3". Ranges are [from, to]: bytes per piece and ms between pieces. */
export type Fragment = { packets: string; length: [number, number]; delay: [number, number] }

export type Conflict = { kind: 'vpn_adapter' | 'system_proxy'; name: string; detail: string; blocks_tun: boolean }

export type ImportSource = { from: 'text'; text: string } | { from: 'file'; name: string; base64: string; siblings?: { name: string; base64: string }[] } | { from: 'url'; url: string; device_id?: boolean; name?: string } | { from: 'v2rayn'; path: string | null } | { from: 'app'; app: string; path: string | null }
export type DetectedApp = { app: string; name: string; path: string; profiles: number; skipped: number; note?: string | null }
/** Share links in list order, the server name of each, and the names of servers that have no link (OpenVPN). */
export type ExportedLinks = { links: string[]; names: string[]; skipped: string[] }
/** What came of asking WARP for another IP address. */
export type NewIp = { result: 'changed'; ip: string; country: string | null; before: string | null } | { result: 'same'; ip: string } | { result: 'unread' | 'varies' | 'interrupted' }
export type ImportSummary = { added: number; duplicates: number; skipped: string[]; ids?: string[]; group?: string | null; subscriptions?: number; notes?: string[]; waiting?: string | null }

export type EngineEvent =
  | { type: 'state'; snapshot: Snapshot }
  | { type: 'test_result'; id: string; kind: TestKind; result: LastResult; done: number; total: number }
  | { type: 'warp_scan'; scan: WarpScan }
  | { type: 'server_moved'; from: string; to: string }
  | { type: 'speed_result'; id: string; result: SpeedResult; done: number; total: number }
  | { type: 'test_finished'; kind: TestKind; ok: number; total: number; cancelled: boolean; removed?: number; background?: boolean }
  | { type: 'notice'; level: string; title: string; detail: string | null; kind?: 'connect_failed' | 'switch_failed' | 'vpn_failed' | 'vpn_blocked' | 'server_down' | 'rules_unmet' | 'sub_expiring' | 'sub_quota' | 'kill_switch_blocking' | 'vpn_retrying' | 'engine_retrying' | 'gave_up' | 'gave_up_blocked' | 'tests_blocked' | 'moved_faster' | 'trying_next' | 'on_dns' | 'other_vpn_off' | 'other_vpn_back' | 'gave_way' | 'other_vpn_blocked' | 'entry_gone'; server?: string; kept?: string; diagnosis?: 'offline' | 'filtered' | 'server' | 'name_blocked' | 'decoy'; tried_ways?: boolean; amount?: number; cause?: FailureCause; other_vpn?: string }
  | { type: 'log'; entry: LogLine }
  | { type: 'activity'; entries: ActivityEntry[] }
  | { type: 'health'; point: HealthPoint }
  | ({ type: 'traffic' } & Traffic)

export type Request =
  | { type: 'hello'; version: number }
  | { type: 'get_state' }
  /** `group`: the group made by hand the servers go to. A subscription keeps its own. */
  | { type: 'import'; source: ImportSource; group?: string | null }
  | { type: 'create_group'; name: string }
  | { type: 'rename_group'; name: string; to: string }
  | { type: 'remove_group'; name: string }
  | { type: 'move_servers'; ids: string[]; group: string }
  /** An empty `entry` takes the entry server away. */
  | { type: 'set_entry'; ids: string[]; entry: string; always: boolean }
  | { type: 'remove'; ids: string[] }
  | { type: 'test'; ids: string[] | null; kind: TestKind; concurrency: number | null }
  /** Without a group it stops every test. */
  | { type: 'cancel_test'; group?: string | null }
  /** Without an id it ends the direct test. */
  | { type: 'direct_test'; id?: string; minutes?: number }
  | { type: 'speed_test_current' }
  | { type: 'remove_failed' }
  /** `auto`: the app chose the server, so the engine may take another when it doesn't answer. */
  | { type: 'connect'; id: string; auto?: boolean }
  | { type: 'disconnect' }
  | { type: 'set_system_proxy'; enabled: boolean }
  | { type: 'set_vpn_mode'; enabled: boolean }
  | { type: 'get_settings' }
  | { type: 'set_settings'; settings: Settings }
  | { type: 'get_activity' }
  | { type: 'list_apps' }
  | { type: 'clear_activity' }
  | { type: 'get_logs' }
  | { type: 'clear_logs' }
  | { type: 'save_diagnostics' }
  | { type: 'save_backup' }
  | { type: 'restore_backup'; base64: string; mode: RestoreMode; settings: boolean }
  | { type: 'detect_apps' }
  | { type: 'update_subs'; ids: string[] | null }
  | { type: 'edit_sub'; id: string; name?: string | null; url?: string | null; auto?: boolean | null; user_agent?: string | null; filter?: string | null; entry?: string | null; device_id?: boolean | null }
  | { type: 'remove_sub'; id: string; servers: boolean }
  | { type: 'add_warp'; name: string; http2: boolean; sni: string; ipv6: boolean; opener: boolean; stun: boolean; decoy: boolean; wireguard: boolean; port: number; address: string }
  | { type: 'edit_warp'; id: string; http2: boolean; sni: string; ipv6: boolean; opener: boolean; stun: boolean; decoy: boolean; wireguard: boolean; port: number; address: string }
  /** `id`: a WARP server to repair. */
  | { type: 'scan_warp'; id?: string }
  | { type: 'cancel_warp_scan' }
  | { type: 'new_warp_ip' }
  | { type: 'rename_server'; id: string; name: string }
  | { type: 'export_links'; ids: string[] }
  | { type: 'replace_server'; id: string; link: string }
  | { type: 'set_server_auth'; id: string; username: string; password: string }
  | { type: 'cert_fingerprint'; id: string }
  | { type: 'check_services'; id: string }
  | { type: 'scan_clean_ips'; id: string }
  | { type: 'use_clean_ip'; id: string; ip: string }
  | { type: 'cancel_clean_scan' }
  | { type: 'pin_certificate'; id: string; sha256: string }
  | { type: 'watch_traffic'; on: boolean }

/** A running app from `list_apps`. `exe` is what an app rule matches on, the rest is for showing it. */
export type RunningApp = { exe: string; name: string; path: string; icon?: string }

export type LinkStatus = { connected: boolean; error?: string; reconnected?: boolean }

export interface Backend {
  readonly kind: 'tauri' | 'demo'
  rpc<T = unknown>(req: Request): Promise<T>
  onEvent(cb: (e: EngineEvent) => void): () => void
  onStatus(cb: (s: LinkStatus) => void): () => void
}
