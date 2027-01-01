// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
// In-browser stand-in for vpnd so the UI can be developed without the desktop shell.
import { countryOf } from './country'
import { DEFAULT_RULES } from './pages/Switching'
import { canShare } from './share'
import { NEEDS_DEVICE_ID } from './subsActions'
import { activeRules } from './match'
import type { ActivityEntry, Backend, EngineEvent, ExportedLinks, FailureCause, HealthPoint, ImportSummary, LastResult, LinkStatus, LogLine, Request, RestoreReport, RunningApp, Rule, ServerView, Settings, Snapshot, SpeedResult, SubUpdate, SubView, WarpScan } from './types'
import { scanRunning } from './warpScan'

const seed: [string, string, string, string, string, number][] = [
  ['Frankfurt REALITY', 'Main subscription', 'VLESS', 'TCP', 'REALITY', 443],
  ['Amsterdam XHTTP', 'Main subscription', 'VLESS', 'XHTTP', 'REALITY', 443],
  ['Helsinki CDN', 'Main subscription', 'VLESS', 'WebSocket', 'TLS', 443],
  ['Stockholm gRPC', 'Main subscription', 'VLESS', 'gRPC', 'TLS', 443],
  ['Paris Trojan', 'Backup provider', 'Trojan', 'TCP', 'TLS', 443],
  ['London SS', 'Backup provider', 'Shadowsocks', 'TCP', 'none', 8388],
  ['Warsaw VMess', 'Backup provider', 'VMess', 'WebSocket', 'TLS', 443],
  ['Tokyo Hysteria', 'Backup provider', 'Hysteria2', 'UDP', 'TLS', 443],
  ['Istanbul XHTTP', 'Added by hand', 'VLESS', 'XHTTP', 'REALITY', 8443],
  ['Dubai CDN', 'Added by hand', 'VLESS', 'WebSocket', 'TLS', 2083],
  ['Tokyo OpenVPN', 'Added by hand', 'OpenVPN', 'TCP', 'TLS', 443],
  ['Tehran hopping', 'Added by hand', 'Hysteria2', 'UDP', 'TLS', 443],
  ['Home server', 'Added by hand', 'Trojan', 'TCP', 'TLS', 8443],
  ['Office SOCKS', 'Added by hand', 'SOCKS', 'TCP', 'none', 1080],
  ['Hotel HTTP proxy', 'From Xray', 'HTTP', 'TCP', 'TLS', 443],
]

const PROTO: Record<string, string> = { vless: 'VLESS', vmess: 'VMess', trojan: 'Trojan', ss: 'Shadowsocks', hy2: 'Hysteria2', hysteria2: 'Hysteria2', socks: 'SOCKS', socks5: 'SOCKS' }
// Xray outbound protocols, as the engine names them.
const XRAY: Record<string, string> = { vless: 'VLESS', vmess: 'VMess', trojan: 'Trojan', shadowsocks: 'Shadowsocks', hysteria: 'Hysteria2', wireguard: 'WireGuard', socks: 'SOCKS', http: 'HTTP' }
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms))
// Where each demo server's traffic comes out, by the first word of its name.
const CITY: Record<string, string> = { Frankfurt: 'DE', Amsterdam: 'NL', Helsinki: 'FI', Stockholm: 'SE', Paris: 'FR', London: 'GB', Warsaw: 'PL', Tokyo: 'JP', Istanbul: 'TR', Dubai: 'AE', Tehran: 'IR', WARP: 'DE' }
const SITES = ['www.google.com', 'github.com', 'api.github.com', 'www.youtube.com', 'i.ytimg.com', 'www.wikipedia.org', 'web.whatsapp.com', 'www.digikala.com', 'shaparak.ir', 'www.bbc.com', 'doubleclick.net', 'cdn.jsdelivr.net']
const PRESETS = [
  { id: 'iran', name: 'Iranian sites go direct', description: 'Sites ending in .ir and .ایران, and Iranian sites on other domains such as Digikala, Aparat and Snapp, skip the proxy, so local banking, shopping and government sites work.', matchers: ['domain:ir', 'domain:xn--mgba3a4f16a', 'domain:digikala.com', 'domain:aparat.com', 'domain:snapp.cab'], action: 'direct' as const },
  { id: 'china', name: 'Chinese sites go direct', description: 'Sites ending in .cn, and large Chinese services on other domains such as WeChat, Taobao and Bilibili, skip the proxy.', matchers: ['domain:cn', 'domain:taobao.com', 'domain:bilibili.com'], action: 'direct' as const },
  { id: 'russia', name: 'Russian sites go direct', description: 'Sites ending in .ru, .su and .рф, and large Russian services on other domains such as VK, Yandex and Ozon, skip the proxy.', matchers: ['domain:ru', 'domain:xn--p1ai', 'domain:su', 'domain:vk.com', 'domain:yandex.com'], action: 'direct' as const },
  { id: 'ads', name: 'Block common ad and tracking hosts', description: 'A short built-in list of the largest ad and tracking networks.', matchers: ['domain:doubleclick.net', 'domain:googlesyndication.com'], action: 'block' as const },
]
const normalize = (m: string) => {
  if (m.startsWith('process:')) return m
  if (/\.exe"?$/i.test(m.trim())) return `process:${m.trim().replace(/^"|"$/g, '')}`
  if (/^\d{1,3}(\.\d{1,3}){3}\/\d{1,2}$/.test(m.trim())) return m.trim()
  const t = m.trim().toLowerCase().replace(/^https?:\/\//, '').split(/[/?#]/)[0].replace(/^\*\./, '')
  if (/^(domain|full|keyword):/.test(m)) return m
  if (/^\d{1,3}(\.\d{1,3}){3}(\/\d{1,2})?$/.test(t)) return t.includes('/') ? t : `${t}/32`
  if (/^[a-z0-9-]+(\.[a-z0-9-]+)+$/.test(t)) return `domain:${t}`
  throw new Error(`“${m}” isn't a site name or IP range this app understands`)
}
const hit = (m: string, h: string) => (m.startsWith('domain:') ? h === m.slice(7) || h.endsWith('.' + m.slice(7)) : m.startsWith('full:') ? h === m.slice(5) : m.startsWith('keyword:') ? h.includes(m.slice(8)) : false)
type Req<K extends Request['type']> = Extract<Request, { type: K }>

/** Like the engine's name filter: a pattern, case ignored, and a leading ! keeps the servers that don't match. */
const nameFilter = (f: string) => {
  const exclude = f.startsWith('!')
  const pattern = exclude ? f.slice(1).trim() : f
  if (!pattern) throw new Error('Put a pattern after the !')
  try {
    const re = new RegExp(pattern, 'iu')
    return (name: string) => re.test(name) !== exclude
  } catch {
    throw new Error("That name filter isn't a pattern TunRay can read")
  }
}
// The engine's protocol names by the kind a backup stores.
const KIND: Record<string, string> = { vless: 'VLESS', vmess: 'VMess', trojan: 'Trojan', shadowsocks: 'Shadowsocks', hysteria2: 'Hysteria2', wireguard: 'WireGuard', socks: 'SOCKS', http: 'HTTP', openvpn: 'OpenVPN' }

// ?fail=local or ?fail=server makes every connect fail, to check the failure toasts. ?fail=once fails only the first.
const FAIL = new URLSearchParams(location.search).get('fail')
const LOCAL_FAIL = "Xray did not open port 7754 within 8000 ms.\nXray's last lines:\nFailed to start: main: failed to load config files\n> infra/conf: failed to listen on 127.0.0.1:10880\n> bind: Only one usage of each socket address is normally permitted."
const INSECURE = "This link turns certificate checks off (insecure=1), which Xray no longer allows. Trust the server's certificate from its menu, or ask your provider for a link with pcs."
// Like the engine: a failure on this PC comes with its cause instead of a diagnosis of the network.
const diagnosis = (r: LastResult) =>
  'reason' in r && r.reason === LOCAL_FAIL ? { cause: 'port_taken' as const } : 'reason' in r && r.reason === INSECURE ? { cause: 'insecure_link' as const } : { diagnosis: 'server' as const }
// ?cause=adapter_down (any cause code) makes every connect fail in VPN mode with that cause, to check its toast.
// ?cause=other_vpn names a connected VPN, as the engine does.
const CAUSE = new URLSearchParams(location.search).get('cause') as FailureCause | null
// ?lost=1 shows a VPN-mode connection whose engine is checking a dropped link to the service.
const LOST = new URLSearchParams(location.search).has('lost')
// ?blocked=1 starts in VPN mode with the kill switch on, after VPN mode dropped, so traffic is blocked.
const BLOCKED = new URLSearchParams(location.search).has('blocked')
// ?retrying=1 starts with VPN mode off after an outage, while TunRay keeps trying to turn it back on.
const RETRYING = new URLSearchParams(location.search).has('retrying')
/** ?conflict shows another VPN connected beside TunRay. */
const CONFLICT = new URLSearchParams(location.search).has('conflict')
// ?nohome leaves the user's own country unknown.
const NO_HOME = new URLSearchParams(location.search).has('nohome')
// ?warp=fail ends the automatic WARP setup with nothing found, ?warp=keys without keys.
const WARP = new URLSearchParams(location.search).get('warp')

export function createDemoBackend(): Backend {
  let n = 0
  const nextId = () => `demo${(n++).toString(16).padStart(4, '0')}`
  // ?servers=10000 fills the list for stress tests.
  const want = Number(new URLSearchParams(location.search).get('servers')) || seed.length
  const servers: ServerView[] = Array.from({ length: want }, (_, i) => seed[i % seed.length]).map(([name, group, protocol, transport, security, port]) => ({
    id: nextId(),
    name,
    group,
    protocol,
    transport,
    security,
    port,
    ping: null,
    real: null,
    tested_at: null,
    ...(protocol === 'OpenVPN' ? { vpn_only: true, needs_auth: true, has_auth: false } : {}),
    ...(name === 'Tehran hopping' ? { hops_ports: true } : {}),
    ...(name === 'Home server' ? { can_pin: true } : {}),
    ...(name === 'Helsinki CDN' || name === 'Dubai CDN' ? { cdn: true } : {}),
  }))
  if (want > seed.length) servers.forEach((s, i) => (s.name = `${s.name} ${i + 1}`))
  const conn: Snapshot['conn'] = { phase: 'off', live_id: null, target_id: null, verified_ms: null, since: null, socks: null, http: null, system_proxy: false, ...(BLOCKED ? { vpn_mode: true, vpn_service: 'ready' as const, blocked: true } : RETRYING ? { vpn_mode: true, vpn_service: 'ready' as const, retrying: true } : {}) }
  let testing: Snapshot['testing'] = null
  let running = 0
  let ok = 0
  let settings: Settings = { system_proxy: false, routing: { mode: 'rules', rules: [] }, test_concurrency: 48, test_timeout_secs: 6, probe_url: 'https://www.gstatic.com/generate_204', auto_switch: true, switching: { ...DEFAULT_RULES }, socks_port: 10880, http_port: 10881, local_auth: true, allow_lan: false, mux: false, log_level: 'warning', bypass: 'localhost;127.*;10.*;192.168.*;<local>', sub_auto_hours: 12, sub_via_proxy: true, connect_on_launch: 'off', open_in_vpn: true, kill_switch: BLOCKED, kill_switch_lan: true, speed_url: 'https://speed.cloudflare.com/__down?bytes={bytes}', speed_mb: 10, speed_secs: 10, fragment: false, fragment_settings: { packets: 'tlshello', length: [100, 200], delay: [10, 20] }, default_fingerprint: '', retest_minutes: 15, switch_to_faster: false }
  const groups = [...new Set(servers.map((s) => s.group))]
  const subs: SubView[] = groups.slice(0, 2).map((g, i) => ({ id: 'ds' + i, name: g, url: `https://provider${i + 1}.example/sub`, updated_at: Date.now() - (i + 1) * 3_600_000 * 5, error: null, auto: true, count: 0, updating: false, info: { upload: 2e9, download: i ? 97e9 : 41e9, total: 107374182400, expire: Math.floor(Date.now() / 1000) + (i ? -86400 : 86400 * 24), title: null, update_hours: 12, support_url: "https://provider.example/help", web_page_url: null } }))
  const activity = new Map<string, ActivityEntry>()
  const logs: LogLine[] = []
  const health: HealthPoint[] = []
  const log = (level: LogLine['level'], source: LogLine['source'], line: string) => {
    const entry = { at: Date.now(), level, source, line }
    logs.push(entry)
    if (logs.length > 2000) logs.shift()
    emit({ type: 'log', entry })
  }
  const route = (host: string) => {
    if (settings.routing.mode === 'global') return { outbound: 'proxy', rule: null }
    const r = settings.routing.rules.find((x) => x.enabled && hit(x.match, host))
    return r ? { outbound: r.action, rule: r.match } : { outbound: 'proxy', rule: null }
  }
  setInterval(() => {
    if (conn.phase !== 'on') return
    const host = SITES[Math.floor(Math.random() * SITES.length)]
    const now = Date.now()
    const prev = activity.get(host)
    const r = route(host)
    const e: ActivityEntry = { host, port: 443, network: 'tcp', inbound: 'in-system', outbound: r.outbound, count: (prev?.count ?? 0) + 1, first: prev?.first ?? now, last: now, rule: r.rule }
    activity.set(host, e)
    emit({ type: 'activity', entries: [e] })
    if (Math.random() < 0.15) log('warning', 'xray', `[Warning] app/dns: failed to retrieve response for ${host}: timeout`)
  }, 1200)
  setInterval(() => {
    if (conn.phase !== 'on') return
    const point = { at: Date.now(), ms: Math.random() < 0.05 ? null : 600 + Math.round(Math.random() * 500) }
    health.push(point)
    if (health.length > 60) health.shift()
    emit({ type: 'health', point })
  }, 4000)
  // Live traffic, sent once a second while the page watches, like the engine. Browsing comes in bursts.
  let watching = false
  const totals = { up: 0, down: 0 }
  setInterval(() => {
    if (conn.phase !== 'on') return
    const burst = Math.random() < 0.3
    const down = Math.round((burst ? 1.5e6 + Math.random() * 4e6 : 20e3 + Math.random() * 300e3))
    const up = Math.round(down * (0.04 + Math.random() * 0.08))
    totals.down += down
    totals.up += up
    conn.traffic = { up_total: totals.up, down_total: totals.down }
    if (watching) emit({ type: 'traffic', up_per_sec: up, down_per_sec: down, up_total: totals.up, down_total: totals.down })
  }, 1000)
  // The background retest. Here a minute of the setting passes in a second, so it shows within a short look.
  let lastRetest = 0
  setInterval(() => {
    const every = settings.retest_minutes ?? 0
    if (!every || conn.phase !== 'on' || testing || Date.now() - Math.max(lastRetest, conn.since ?? 0) < every * 1000) return
    lastRetest = Date.now()
    const live = servers.find((s) => s.id === conn.live_id)
    if (live) void test({ type: 'test', ids: servers.filter((s) => s.group === live.group).map((s) => s.id), kind: 'real', concurrency: 4 }, live.id)
  }, 1000)
  let cancel = false
  const evs = new Set<(e: EngineEvent) => void>()
  const emit = (e: EngineEvent) => evs.forEach((f) => f(e))
  // Like the engine: which servers the switching rules leave out, from the country read in a test or the name's.
  const homeCountry = () => settings.switching?.home ?? (NO_HOME ? undefined : 'IR')
  const judged = () => {
    const r = settings.switching ?? DEFAULT_RULES
    const place = (s: ServerView) => (s.warp ? homeCountry() : (s.country ?? countryOf(s.name) ?? undefined))
    const live = servers.find((s) => s.id === conn.live_id)
    for (const s of servers) {
      const c = place(s)
      if (s.real?.result === 'ok' && !s.warp) s.country = CITY[s.name.split(' ')[0]]
      const listed = r.countries === 'any' || (r.countries === 'same' ? !live || c === place(live) : !!c && r.country_list.includes(c))
      const grouped = r.groups === 'any' || (r.groups === 'own' ? !live || s.group === live.group : r.group_list.includes(s.group))
      s.by_hand = !listed || !grouped || (!!c && r.avoid.includes(c)) || (r.avoid_home && (!!s.warp || (!!c && c === homeCountry()))) || undefined
    }
    return servers
  }
  /** Groups made by hand, and the ones whose test was stopped. */
  const made = new Set<string>()
  const stopped = new Set<string>()
  /** Each server still to be tested, by group. */
  const lined = new Map<string, { done: number; total: number }>()
  const snap = (): Snapshot => ({
    home_country: homeCountry(),
    servers: structuredClone(judged()),
    conn: { ...conn },
    testing: testing && { ...testing, groups: [...lined].map(([group, g]) => ({ group, kind: testing!.kind, ...g })) },
    core: { version: '26.12.31', verified: true, error: null },
    health: [...health],
    routing_mode: settings.routing.mode,
    rule_count: activeRules(settings.routing.rules),
    groups: [...made],
    conflicts: CONFLICT ? [{ kind: 'vpn_adapter', name: 'Proton VPN', detail: '', blocks_tun: false }] : [],
    warp_scan: warpScan,
    subs: subs.map((x) => ({ ...x, count: servers.filter((v) => v.group === x.name).length })),
  })
  const pushState = () => emit({ type: 'state', snapshot: snap() })
  // The notice the engine sends when VPN mode drops under the kill switch.
  if (RETRYING) setTimeout(() => emit({ type: 'notice', level: 'error', title: 'VPN mode is off', detail: null, kind: 'vpn_retrying', server: servers[0].name }), 900)
  if (BLOCKED) setTimeout(() => emit({ type: 'notice', level: 'error', title: 'VPN mode dropped, so traffic is blocked', detail: 'VPN mode turned off: Xray stopped 4 times in 60 s', kind: 'kill_switch_blocking', server: servers[0].name, cause: 'core_crashed' }), 1500)
  const outcome = (s: ServerView): LastResult => {
    const h = [...s.id].reduce((a, c) => a + c.charCodeAt(0), 0)
    // Like the engine: a link with insecure=1 and no pinned certificate fails, and says why.
    if (s.can_pin) return { result: 'failed', reason: INSECURE }
    if (FAIL === 'local') return { result: 'failed', reason: LOCAL_FAIL }
    if (FAIL === 'server' || Math.random() < 0.12) return { result: 'failed', reason: 'Timed out after 6 s' }
    return { result: 'ok', ms: 90 + ((h * 37 + Math.floor(Math.random() * 60)) % 400) }
  }

  // Believable speeds: most servers between 1 and 12 MB/s, some throttled below 0.5 MB/s, a few failing.
  const speedOf = (s: ServerView): SpeedResult => {
    if (s.vpn_only && conn.live_id !== s.id) return { result: 'unsupported', reason: 'OpenVPN servers run in VPN mode only, so their speed can be tested only while connected' }
    if (s.real?.result === 'failed' || Math.random() < 0.08) return { result: 'failed', reason: 'No reply in time: blocked, offline or too slow' }
    const throttled = Math.random() < 0.2
    const bytes_per_sec = Math.round((throttled ? 0.1 + Math.random() * 0.4 : 1 + Math.random() * 11) * 1e6)
    const limit = (settings.speed_mb ?? 10) * 1e6
    const secs = Math.min(settings.speed_secs ?? 10, limit / bytes_per_sec)
    return { result: 'ok', bytes_per_sec, bytes: Math.round(bytes_per_sec * secs), ms: Math.round(secs * 1000) }
  }

  /** The automatic WARP setup, at the engine's pace. */
  let warpScan: WarpScan | null = null
  let warpHost = 164
  async function scanWarp(repair: string | null) {
    if (scanRunning(warpScan)) return
    const started_at = Date.now()
    const lanes: WarpScan['lanes'] = (['wireguard', 'http2', 'http3'] as const).map((lane) => ({ lane, tries: [], best_ms: null }))
    const step = (change: Partial<WarpScan>) => {
      if (warpScan && (warpScan.started_at !== started_at || !scanRunning(warpScan))) return false
      warpScan = { ...(warpScan ?? { stage: 'keys', repair, lanes, found: [], error: null, started_at }), ...change }
      emit({ type: 'warp_scan', scan: structuredClone(warpScan) })
      return scanRunning(warpScan)
    }
    warpScan = null
    step({})
    await sleep(900)
    if (WARP === 'keys') return void step({ stage: 'failed', error: 'keys' })
    const misses = WARP === 'fail'
    for (let round = 0; round < (misses ? 6 : 2); round++) {
      const order = [...Array(12).fill(0), ...Array(10).fill(1), ...Array(8).fill(2)].sort(() => Math.random() - 0.5)
      for (const [i, k] of order.entries()) {
        await sleep(i < 8 ? 90 : 60)
        const ok = !misses && k < 2 && Math.random() < (k ? 0.45 : 0.2)
        lanes[k].tries.push(ok)
        if (!step({ stage: 'search', lanes })) return
      }
    }
    if (misses) return void step({ stage: 'failed', error: 'nothing' })
    if (!step({ stage: 'confirm' })) return
    await sleep(1600)
    if (!step({ stage: 'upload' })) return
    await sleep(3000)
    if (!scanRunning(warpScan)) return
    const save = (name: string, wireguard: boolean, ms: number): string => {
      const old = servers.find((s) => s.id === repair && !!s.warp?.wireguard === wireguard) ?? servers.find((s) => s.warp && !!s.warp.wireguard === wireguard && s.group === 'WARP')
      const s = old ?? { ...structuredClone(servers[0]), id: nextId(), name, group: 'WARP', port: 443 }
      Object.assign(s, { protocol: wireguard ? 'WireGuard' : 'MASQUE', transport: wireguard ? 'UDP' : 'TCP', security: wireguard ? 'none' : 'TLS', real: { result: 'ok', ms }, tested_at: Date.now() })
      s.warp = wireguard ? { http2: false, sni: '', opener: true, wireguard: true, port: 2371, address: '188.114.99.100' } : { http2: true, sni: 'chatgpt.com', address: '162.159.198.40' }
      if (!old) servers.push(s)
      return s.id
    }
    const found: WarpScan['found'] = [
      { id: save('WARP HTTP/2', false, 102), lane: 'http2', ms: 102, upload: 1_414_000, repaired: servers.some((s) => s.id === repair && !s.warp?.wireguard) },
      { id: save('WARP WireGuard', true, 79), lane: 'wireguard', ms: 79, upload: 119_000, repaired: servers.some((s) => s.id === repair && !!s.warp?.wireguard) },
    ]
    pushState()
    step({ stage: 'done', found })
  }

  async function speedTest(list: ServerView[]) {
    while (testing) await sleep(100)
    const t = { kind: 'speed' as const, done: 0, total: list.length, started_at: Date.now() }
    testing = t
    cancel = false
    pushState()
    void (async () => {
      let ok = 0
      // One at a time, like the engine, since servers share the line.
      for (const s of list) {
        await sleep(700 + Math.random() * 900)
        if (cancel) break
        const result = speedOf(s)
        s.speed = result
        s.speed_at = Date.now()
        if (result.result === 'ok') ok++
        t.done++
        emit({ type: 'speed_result', id: s.id, result, done: t.done, total: t.total })
      }
      testing = null
      emit({ type: 'test_finished', kind: 'speed', ok, total: t.total, cancelled: cancel })
      pushState()
    })()
    return null
  }

  /** `background` is the live server when the demo's own schedule started the run. */
  async function test(r: Req<'test'>, background?: string) {
    const list = servers.filter((s) => !r.ids || r.ids.includes(s.id))
    if (r.kind === 'speed') {
      void speedTest(list)
      return null
    }
    while (testing && testing.kind !== r.kind) await sleep(100)
    // A second test joins the one that runs, like in the engine.
    const t = testing ?? { kind: r.kind, done: 0, total: 0, started_at: Date.now(), ...(background ? { background: true } : {}) }
    if (!testing) [cancel, running, ok] = [false, 0, 0]
    t.total += list.length
    for (const s of list) {
      stopped.delete(s.group)
      const g = lined.get(s.group) ?? { done: 0, total: 0 }
      g.total++
      lined.set(s.group, g)
    }
    running++
    testing = t
    pushState()
    void (async () => {
      await Promise.all(
        list.map(async (s, i) => {
          await sleep(200 + i * 110 + Math.random() * 300)
          if (cancel) return
          const g = lined.get(s.group)
          if (stopped.has(s.group)) {
            t.total--
            lined.delete(s.group)
            return
          }
          if (g && ++g.done === g.total) lined.delete(s.group)
          const res = outcome(s)
          const kept: LastResult = r.kind === 'ping' && res.result === 'ok' ? { result: 'ok', ms: Math.round(res.ms * 0.6) } : res
          if (r.kind === 'real') s.real = kept
          else s.ping = kept
          s.tested_at = Date.now()
          if (res.result === 'ok') ok++
          t.done++
          emit({ type: 'test_result', id: s.id, kind: r.kind, result: kept, done: t.done, total: t.total })
        }),
      )
      if (--running) return
      lined.clear()
      testing = null
      emit({ type: 'test_finished', kind: r.kind, ok, total: t.total, cancelled: cancel, ...(background ? { background: true } : {}) })
      pushState()
      if (background && !cancel && settings.switch_to_faster) moveIfFaster(background, list)
    })()
    return null
  }

  // Like the engine: the live server at least twice as slow and 150 ms slower than the best one.
  function moveIfFaster(liveId: string, list: ServerView[]) {
    const live = servers.find((s) => s.id === liveId)
    if (!live || conn.live_id !== liveId || live.real?.result !== 'ok') return
    const best = list.filter((s) => s.id !== liveId && !s.by_hand && s.real?.result === 'ok').sort((a, b) => (a.real as { ms: number }).ms - (b.real as { ms: number }).ms)[0]
    const [from, to] = [live.real.ms, best?.real?.result === 'ok' ? best.real.ms : Infinity]
    if (!best || from < to * 2 || from - to < 150) return
    Object.assign(conn, { live_id: best.id, verified_ms: to })
    emit({ type: 'notice', level: 'info', title: `Moved to ${best.name}`, detail: `It answered in ${to} ms, and ${live.name} in ${from} ms.`, kind: 'moved_faster', server: best.name, kept: live.name, amount: to })
    pushState()
  }

  let connGen = 0
  // Like the engine: a server the app chose itself is replaced by the best of the others.
  async function tryNext(failed: ServerView, gen: number) {
    await sleep(1200)
    const next = servers.flatMap((s) => (s !== failed && !s.by_hand && s.real?.result === 'ok' ? [{ s, ms: s.real.ms }] : [])).sort((a, b) => a.ms - b.ms)[0]
    if (!next || gen !== connGen) return
    emit({ type: 'notice', level: 'info', title: `Connecting to ${next.s.name}`, detail: `${failed.name} didn't answer`, kind: 'trying_next', server: next.s.name, kept: failed.name })
    void connect({ type: 'connect', id: next.s.id })
  }
  async function connect(r: Req<'connect'>) {
    const s = servers.find((x) => x.id === r.id)
    if (!s) throw new Error('That server is gone')
    const prev = conn.phase === 'on' ? servers.find((x) => x.id === conn.live_id) : undefined
    conn.phase = 'connecting'
    conn.target_id = s.id
    pushState()
    const gen = ++connGen
    await sleep(900)
    if (gen !== connGen) return null
    const res: LastResult = FAIL === 'once' && gen === 1 ? { result: 'failed', reason: 'Timed out after 6 s' } : outcome(s)
    conn.target_id = null
    if (CAUSE) {
      Object.assign(conn, { phase: 'off', live_id: null, since: null, verified_ms: null })
      const other = CAUSE === 'other_vpn' ? { other_vpn: 'WireGuard', detail: "Xray's VPN adapter did not come up: Windows didn't list it within 8 s" } : {}
      emit({ type: 'notice', level: 'error', title: `Couldn't start VPN mode through ${s.name}`, detail: `Demo engine text for ${CAUSE}`, kind: 'vpn_failed', server: s.name, cause: CAUSE, ...other })
      pushState()
      return null
    }
    if (res.result !== 'ok') {
      if (prev) {
        conn.phase = 'on'
        emit({ type: 'notice', level: 'error', title: `${s.name} didn't answer`, detail: `Still connected through ${prev.name}. ${'reason' in res ? res.reason : ''}`, kind: 'switch_failed', server: s.name, kept: prev.name, ...diagnosis(res) })
        log('error', 'app', `Couldn't reach ${s.name}: still connected through ${prev.name}`)
      } else {
        Object.assign(conn, { phase: 'off', live_id: null, since: null, verified_ms: null })
        const d = diagnosis(res)
        emit({ type: 'notice', level: 'error', title: `Couldn't connect to ${s.name}`, detail: 'reason' in res ? res.reason : null, kind: 'connect_failed', server: s.name, ...d })
        if ('diagnosis' in d) {
          s.real = res
          s.tested_at = Date.now()
          if (r.auto && settings.auto_switch) void tryNext(s, gen)
        }
        log('error', 'app', `Couldn't connect to ${s.name}: ${'reason' in res ? res.reason : ''}`)
      }
    } else {
      s.real = res
      Object.assign(conn, { blocked: false, retrying: false, phase: 'on', exit: null, live_id: s.id, since: Date.now(), verified_ms: res.ms, socks: '127.0.0.1:10880', http: '127.0.0.1:10881', auth: 'demo:demo' })
      setTimeout(() => {
        if (conn.phase !== 'on' || conn.live_id !== s.id) return
        conn.exit = { ip: `192.0.2.${20 + servers.indexOf(s)}`, country: CITY[s.name.split(' ')[0]] ?? null }
        pushState()
      }, 700)
      if (LOST) Object.assign(conn, { vpn_mode: true, vpn_service: 'lost' })
      log('info', 'app', `Connected to ${s.name}: verified in ${res.ms} ms`)
    }
    pushState()
    return null
  }

  async function importServers(r: Req<'import'>): Promise<ImportSummary> {
    if (r.source.from === 'v2rayn' || r.source.from === 'app') throw new Error('Importing from v2rayN works in the desktop app')
    // An address with "hwid" in it acts like a provider with a device limit.
    if (r.source.from === 'url' && r.source.url.includes('hwid') && !r.source.device_id) throw new Error(NEEDS_DEVICE_ID)
    if (r.source.from === 'url') throw new Error('Subscriptions are fetched by the engine in the desktop app')
    if (r.source.from === 'file') throw new Error('Config files are read by the engine in the desktop app')
    if (r.group) made.add(r.group)
    let added = 0
    const skipped: string[] = []
    const text = r.source.text.trim()
    // Xray JSON: one config, an array of them, or one outbound. Each server outbound becomes a server.
    if (/^[[{]/.test(text) && /"protocol"\s*:/.test(text)) {
      let parsed: unknown
      try {
        parsed = JSON.parse(text)
      } catch {
        return { added: 0, duplicates: 0, skipped: ['Line 1: not valid JSON'] }
      }
      type Ob = { protocol?: string; tag?: string; streamSettings?: { security?: string } }
      type Cfg = { remarks?: string; outbounds?: Ob[] }
      const configs: Cfg[] = (Array.isArray(parsed) ? parsed : [parsed]).map((c: Cfg & Ob) => (c.outbounds ? c : { outbounds: [c] }))
      for (const c of configs) {
        const obs = (c.outbounds ?? []).filter((o) => !['freedom', 'blackhole', 'dns', 'loopback'].includes(o.protocol ?? ''))
        for (const o of obs) {
          const proto = XRAY[o.protocol ?? '']
          if (!proto) {
            skipped.push(`Line ${added + skipped.length + 1}: ${o.protocol} outbounds are not supported yet`)
            continue
          }
          const name = (obs.length > 1 && c.remarks ? `${c.remarks} ${o.tag ?? ''}` : c.remarks || o.tag || `${proto} server`).trim()
          const security = o.streamSettings?.security === 'reality' ? 'REALITY' : o.streamSettings?.security === 'tls' ? 'TLS' : 'none'
          servers.push({ id: nextId(), name, group: r.group ?? 'From Xray', protocol: proto, transport: proto === 'Hysteria2' || proto === 'WireGuard' ? 'UDP' : 'TCP', security, port: 443, ping: null, real: null, tested_at: null })
          added++
        }
      }
      pushState()
      return { added, duplicates: 0, skipped }
    }
    for (const l of text.split(/\s+/).filter(Boolean)) {
      const m = /^(vless|vmess|trojan|ss|hy2|hysteria2|socks5?):\/\/[^#]*#?(.*)$/i.exec(l)
      if (!m) {
        skipped.push(`"${l.slice(0, 24)}" isn't a link the app understands`)
        continue
      }
      const proto = PROTO[m[1].toLowerCase()]
      servers.push({ id: nextId(), name: decodeURIComponent(m[2] || `${proto} server`), group: r.group ?? 'Imported', protocol: proto, transport: 'TCP', security: proto === 'SOCKS' ? 'none' : 'TLS', port: proto === 'SOCKS' ? 1080 : 443, ping: null, real: null, tested_at: null })
      added++
    }
    pushState()
    return { added, duplicates: 0, skipped }
  }

  // Share links the way the engine writes them, made up from what the list shows. Only for the preview.
  const SCHEME: Record<string, string> = { VLESS: 'vless', VMess: 'vmess', Trojan: 'trojan', Shadowsocks: 'ss', Hysteria2: 'hysteria2' }
  const NET: Record<string, string> = { TCP: 'tcp', WebSocket: 'ws', gRPC: 'grpc', XHTTP: 'xhttp', UDP: 'udp' }
  const linkOf = (s: ServerView) => {
    const host = `203.0.113.${(parseInt(s.id.slice(-4), 16) % 200) + 10}`
    const name = encodeURIComponent(s.name)
    const sec = s.security === 'REALITY' ? 'reality&sni=www.example.com&fp=chrome&pbk=demo-public-key' : s.security === 'TLS' ? 'tls&sni=cdn.example.com' : 'none'
    switch (s.protocol) {
      case 'VMess':
        return `vmess://${btoa(JSON.stringify({ v: '2', ps: s.name, add: host, port: String(s.port), id: 'b831381d-6324-4d53-ad4f-8cda48b30811', aid: '0', scy: 'auto', net: NET[s.transport] ?? 'tcp', tls: s.security === 'TLS' ? 'tls' : '' }))}`
      case 'Shadowsocks':
        return `ss://${btoa('chacha20-ietf-poly1305:demo-password').replace(/=+$/, '')}@${host}:${s.port}#${name}`
      case 'SOCKS':
        return `socks://${btoa('demo-user:demo-password').replace(/=+$/, '')}@${host}:${s.port}#${name}`
      case 'Hysteria2':
        return `hysteria2://demo-password@${host}:${s.port}?sni=cdn.example.com${s.hops_ports ? '&mport=20000-30000' : ''}#${name}`
      default:
        return `${SCHEME[s.protocol] ?? 'vless'}://${s.protocol === 'Trojan' ? 'demo-password' : 'b831381d-6324-4d53-ad4f-8cda48b30811'}@${host}:${s.port}?type=${NET[s.transport] ?? 'tcp'}&security=${sec}#${name}`
    }
  }

  /** The engine's restore, roughly: the file is checked, then Merge adds what's missing and Replace swaps the lists. */
  async function restoreBackup(req: Req<'restore_backup'>): Promise<RestoreReport> {
    type Profile = { name?: string; group?: string; port?: number; protocol?: { kind?: string; needs_auth?: boolean } }
    let b: { format?: string; version?: number; profiles?: Profile[]; subs?: { id?: string; name?: string; url?: string; user_agent?: string; filter?: string }[]; rules?: { mode?: 'rules' | 'global'; rules?: Rule[] }; settings?: Partial<Settings> }
    try {
      b = JSON.parse(new TextDecoder().decode(Uint8Array.from(atob(req.base64), (c) => c.charCodeAt(0))))
    } catch {
      throw new Error("This file isn't a TunRay backup")
    }
    if (b?.format !== 'tunray-backup' || !b.version) throw new Error("This file isn't a TunRay backup")
    if (b.version > 1) throw new Error('This backup was saved by a newer TunRay. Update TunRay, then restore it')
    if (req.mode === 'replace' && !(b.profiles?.length || b.subs?.length)) throw new Error("TunRay couldn't read any servers in this backup, so nothing was replaced")
    if (req.mode === 'replace' && conn.phase !== 'off') await handle({ type: 'disconnect' })
    await sleep(400)
    const r: RestoreReport = { servers_added: 0, subs_added: 0, rules_added: 0, duplicates: 0, skipped: 0, need_sign_in: 0, settings: false, notes: [] }
    if (req.mode === 'replace') {
      servers.splice(0)
      subs.splice(0)
      settings.routing.rules = []
      if (b.rules?.mode) settings.routing.mode = b.rules.mode
    }
    for (const x of b.subs ?? []) {
      if (!x.url || !/^https?:\/\//.test(x.url)) r.skipped++
      else if (subs.some((v) => v.url === x.url)) r.duplicates++
      else {
        subs.push({ id: nextId(), name: x.name || new URL(x.url).host, url: x.url, updated_at: null, error: null, auto: true, count: 0, updating: false, user_agent: x.user_agent ?? null, filter: x.filter ?? null })
        r.subs_added++
      }
    }
    for (const p of b.profiles ?? []) {
      const protocol = KIND[p.protocol?.kind ?? '']
      if (!protocol || !p.name) r.skipped++
      else if (servers.some((v) => v.name === p.name && v.port === p.port && v.protocol === protocol)) r.duplicates++
      else {
        const ovpn = protocol === 'OpenVPN'
        servers.push({ id: nextId(), name: p.name, group: p.group ?? '', protocol, transport: ovpn ? 'UDP' : 'TCP', security: 'TLS', port: p.port ?? 443, ping: null, real: null, tested_at: null, ...(ovpn ? { vpn_only: true, needs_auth: !!p.protocol?.needs_auth, has_auth: false } : {}) })
        r.servers_added++
        if (ovpn && p.protocol?.needs_auth) r.need_sign_in++
      }
    }
    for (const rule of b.rules?.rules ?? []) {
      if (settings.routing.rules.some((x) => x.match === rule.match)) r.duplicates++
      else {
        settings.routing.rules.push({ ...rule, id: rule.id || `d${Date.now()}` })
        r.rules_added++
      }
    }
    if (req.settings && b.settings) {
      const keep = { system_proxy: settings.system_proxy, vpn_mode: settings.vpn_mode, last_server: settings.last_server, routing: settings.routing }
      settings = { ...settings, ...b.settings, ...keep }
      r.settings = true
    }
    log('info', 'app', `Restored a backup: ${r.servers_added} servers, ${r.subs_added} subscriptions and ${r.rules_added} rules added`)
    pushState()
    return r
  }

  async function handle(req: Request): Promise<unknown> {
    switch (req.type) {
      case 'hello':
      case 'get_state':
        return snap()
      case 'import':
        return importServers(req)
      case 'remove':
        for (const id of req.ids) {
          const i = servers.findIndex((s) => s.id === id)
          if (i >= 0 && conn.live_id !== id) servers.splice(i, 1)
        }
        pushState()
        return null
      case 'test':
        return test(req)
      case 'cancel_test':
        if (req.group) stopped.add(req.group)
        else cancel = true
        pushState()
        return null
      case 'create_group':
        if (servers.some((s) => s.group.toLowerCase() === req.name.toLowerCase()) || made.has(req.name)) throw new Error('There is already a group with that name')
        made.add(req.name)
        pushState()
        return { name: req.name }
      case 'rename_group':
        servers.forEach((s) => s.group === req.name && (s.group = req.to))
        made.delete(req.name)
        made.add(req.to)
        pushState()
        return null
      case 'remove_group':
        made.delete(req.name)
        for (let k = servers.length - 1; k >= 0; k--) if (servers[k].group === req.name) servers.splice(k, 1)
        pushState()
        return null
      case 'move_servers':
        servers.forEach((s) => req.ids.includes(s.id) && (s.group = req.group))
        made.add(req.group)
        pushState()
        return { name: req.group }
      case 'set_entry':
        servers.forEach((s) => {
          if (!req.ids.includes(s.id)) return
          s.entry = req.entry ? { id: req.entry, always: req.always } : null
          s.through_entry = !!req.entry && req.always
        })
        pushState()
        return null
      case 'speed_test_current': {
        const s = servers.find((x) => x.id === conn.live_id)
        if (conn.phase !== 'on' || !s) throw new Error("Connect first to test this connection's speed")
        await sleep(1800)
        const result = speedOf(s)
        s.speed = result
        s.speed_at = Date.now()
        emit({ type: 'speed_result', id: s.id, result, done: 0, total: 0 })
        return result
      }
      case 'connect':
        return connect(req)
      case 'disconnect':
        connGen++
        Object.assign(conn, { phase: 'off', live_id: null, target_id: null, since: null, verified_ms: null, socks: null, http: null, blocked: false, retrying: false, traffic: null, exit: null })
        totals.up = 0
        totals.down = 0
        pushState()
        return null
      case 'set_vpn_mode':
        throw new Error('VPN mode works in the desktop app')
      case 'set_system_proxy':
        conn.system_proxy = req.enabled
        settings.system_proxy = req.enabled
        pushState()
        return null
      case 'direct_test':
        conn.direct_test = req.id ? { id: req.id, until: Date.now() + (req.minutes ?? 10) * 60_000 } : undefined
        pushState()
        return { addresses: [] }
      case 'get_settings':
        return { ...settings, system_proxy: conn.system_proxy, presets: PRESETS }
      case 'set_settings': {
        const rules = req.settings.routing.rules.map((r, i) => ({ ...r, match: normalize(r.match), id: r.id || `d${Date.now()}${i}` }))
        settings = { ...req.settings, system_proxy: conn.system_proxy, routing: { ...req.settings.routing, rules } }
        for (const [h, e] of activity) activity.set(h, { ...e, rule: route(h).rule })
        // Like the engine: turning the kill switch off lifts its block.
        if (!settings.kill_switch) conn.blocked = false
        pushState()
        return { ...settings, presets: PRESETS }
      }
      case 'get_activity':
        return [...activity.values()]
      case 'watch_traffic':
        watching = req.on
        return null
      case 'list_apps':
        return [
          { exe: 'Discord.exe', name: 'Discord', path: 'C:\\Users\\demo\\AppData\\Local\\Discord\\app-1.0.9187\\Discord.exe' },
          { exe: 'firefox.exe', name: 'Firefox', path: 'C:\\Program Files\\Mozilla Firefox\\firefox.exe' },
          { exe: 'chrome.exe', name: 'Google Chrome', path: 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe' },
          { exe: 'steam.exe', name: 'Steam', path: 'C:\\Program Files (x86)\\Steam\\steam.exe' },
          { exe: 'Telegram.exe', name: 'Telegram Desktop', path: 'C:\\Users\\demo\\AppData\\Roaming\\Telegram Desktop\\Telegram.exe' },
          { exe: 'Code.exe', name: 'Visual Studio Code', path: 'C:\\Users\\demo\\AppData\\Local\\Programs\\Microsoft VS Code\\Code.exe' },
          { exe: 'WhatsApp.exe', name: 'WhatsApp', path: 'C:\\Program Files\\WindowsApps\\5319275A.WhatsAppDesktop_2.2450.6.0_x64__cv1g1gvanyjgm\\WhatsApp.exe' },
          { exe: 'explorer.exe', name: 'Windows Explorer', path: 'C:\\Windows\\explorer.exe' },
        ] satisfies RunningApp[]
      case 'clear_activity':
        activity.clear()
        return null
      case 'get_logs':
        return [...logs]
      case 'detect_apps':
        return []
      case 'update_subs': {
        const ids = req.ids ?? subs.map((x) => x.id)
        ids.forEach((id) => { const x = subs.find((v) => v.id === id); if (x) x.updating = true })
        pushState()
        await new Promise((r) => setTimeout(r, 700))
        const out: SubUpdate[] = []
        for (const id of ids) {
          const x = subs.find((v) => v.id === id)
          if (!x) continue
          x.updating = false
          x.updated_at = Date.now()
          // A filter drops the servers it doesn't keep, except the one in use.
          let removed = 0
          if (x.filter) {
            const keeps = nameFilter(x.filter)
            for (let k = servers.length - 1; k >= 0; k--) {
              if (servers[k].group === x.name && !keeps(servers[k].name) && servers[k].id !== conn.live_id) {
                servers.splice(k, 1)
                removed++
              }
            }
          }
          out.push({ id, name: x.name, added: 0, removed, total: servers.filter((v) => v.group === x.name).length, error: null, filtered: removed })
        }
        pushState()
        return out
      }
      case 'edit_sub': {
        const x = subs.find((v) => v.id === req.id)
        if (!x) throw new Error('That subscription no longer exists')
        if (req.name) { servers.forEach((v) => v.group === x.name && (v.group = req.name!)); x.name = req.name }
        if (req.url) x.url = req.url
        if (req.auto != null) x.auto = req.auto
        if (req.user_agent != null) {
          const ua = req.user_agent.trim()
          if (ua.length > 200 || !/^[\x20-\x7e]*$/.test(ua)) throw new Error('A User-Agent can have up to 200 plain characters: English letters, digits, spaces and punctuation')
          x.user_agent = ua || null
        }
        if (req.filter != null) {
          const f = req.filter.trim()
          if (f) nameFilter(f)
          x.filter = f || null
        }
        if (req.entry != null) x.entry = req.entry || null
        if (req.device_id != null) x.device_id = req.device_id
        pushState()
        return null
      }
      case 'remove_sub': {
        const i = subs.findIndex((v) => v.id === req.id)
        if (i < 0) throw new Error('That subscription no longer exists')
        const [x] = subs.splice(i, 1)
        if (req.servers) for (let k = servers.length - 1; k >= 0; k--) if (servers[k].group === x.name && servers[k].id !== conn.live_id) servers.splice(k, 1)
        pushState()
        return null
      }
      case 'set_server_auth': {
        const v = servers.find((x) => x.id === req.id)
        if (!v) throw new Error('That server no longer exists')
        v.has_auth = true
        pushState()
        return null
      }
      case 'scan_clean_ips': {
        const v = servers.find((x) => x.id === req.id)
        if (!v?.cdn) throw new Error('Only TLS servers over WebSocket, gRPC, XHTTP or HTTPUpgrade can move to another Cloudflare address')
        await sleep(2500)
        return [
          { ip: '104.18.41.7', ms: 182 },
          { ip: '172.67.143.20', ms: 207 },
          { ip: '188.114.98.161', ms: 264 },
        ]
      }
      case 'cancel_clean_scan':
        return null
      case 'use_clean_ip': {
        const v = servers.find((x) => x.id === req.id)
        if (!v) throw new Error('That server no longer exists')
        log('info', 'app', `Moved ${v.name} to ${req.ip}`)
        pushState()
        return { id: v.id }
      }
      case 'check_services': {
        const v = servers.find((x) => x.id === req.id)
        if (!v) throw new Error('That server no longer exists')
        await sleep(900)
        const down = v.real?.result === 'failed'
        return [
          { service: 'telegram', reach: down ? 'fails' : 'opens', ms: 410 },
          { service: 'youtube', reach: down ? 'fails' : 'opens', ms: 230 },
          { service: 'instagram', reach: down ? 'fails' : 'opens', ms: 380 },
          { service: 'chatgpt', reach: down ? 'fails' : v.name.includes('Tehran') ? 'refused' : 'opens', ms: 520 },
        ]
      }
      case 'cert_fingerprint': {
        const v = servers.find((x) => x.id === req.id)
        if (!v?.can_pin && !v?.pinned) throw new Error('Only TLS servers whose link turns certificate checks off can be trusted this way')
        await sleep(600)
        return { sha256: [...v.id.repeat(8)].map((c) => c.charCodeAt(0).toString(16).slice(-1)).join('').padEnd(64, 'a').slice(0, 64) }
      }
      case 'pin_certificate': {
        const v = servers.find((x) => x.id === req.id)
        if (!v) throw new Error('That server no longer exists')
        v.can_pin = false
        v.pinned = true
        if (v.real?.result === 'failed') v.real = null
        log('info', 'app', `Trusted the certificate of ${v.name}`)
        pushState()
        return null
      }
      case 'export_links': {
        const picked = servers.filter((x) => req.ids.includes(x.id))
        const ok = picked.filter((x) => canShare(x))
        return { links: ok.map(linkOf), names: ok.map((x) => x.name), skipped: picked.filter((x) => !canShare(x)).map((x) => x.name) } satisfies ExportedLinks
      }
      case 'replace_server': {
        const v = servers.find((x) => x.id === req.id)
        if (!v) throw new Error('That server no longer exists')
        if (!canShare(v)) throw new Error(`${v.protocol} servers have no link to edit`)
        if (req.link.trim().split(/\n/).filter((l) => l.trim()).length > 1) throw new Error('Paste one link only')
        if (conn.live_id === req.id || conn.target_id === req.id) throw new Error('Disconnect from this server before you change its link')
        const m = /^(vless|vmess|trojan|ss|hy2|hysteria2|socks5?):\/\/(?:[^@]*@)?\[?[^\]/?#]*\]?:(\d+)/i.exec(req.link.trim())
        if (!m) throw new Error("That link can't be read. The Logs page says why.")
        if (req.link.trim() === linkOf(v)) return { id: v.id }
        const net = /[?&]type=([^&#]+)/.exec(req.link)?.[1]
        const security = /[?&]security=([^&#]+)/.exec(req.link)?.[1]
        Object.assign(v, {
          id: nextId(),
          protocol: PROTO[m[1].toLowerCase()],
          port: Number(m[2]),
          transport: Object.entries(NET).find(([, k]) => k === net)?.[0] ?? v.transport,
          security: security === 'reality' ? 'REALITY' : security === 'tls' ? 'TLS' : security === 'none' ? 'none' : v.security,
          ping: null,
          real: null,
          tested_at: null,
          speed: null,
          speed_at: null,
        })
        log('info', 'app', `Changed the link of ${v.name}`)
        pushState()
        return { id: v.id }
      }
      case 'rename_server': {
        const v = servers.find((x) => x.id === req.id)
        if (!v) throw new Error('That server no longer exists')
        v.name = req.name.trim()
        pushState()
        return null
      }
      case 'save_diagnostics':
        throw new Error('Diagnostics are saved by the desktop app')
      case 'save_backup': {
        await sleep(300)
        const d = new Date()
        const p = (n: number) => String(n).padStart(2, '0')
        log('info', 'app', 'Saved a backup to the Downloads folder')
        return { path: `C:\\Users\\demo\\Downloads\\tunray-backup-${d.getUTCFullYear()}${p(d.getUTCMonth() + 1)}${p(d.getUTCDate())}-${p(d.getUTCHours())}${p(d.getUTCMinutes())}.json` }
      }
      case 'restore_backup':
        return restoreBackup(req)
      case 'clear_logs':
        logs.length = 0
        return null
      case 'add_warp':
        throw new Error('Works in the desktop app')
      case 'scan_warp':
        if (conn.phase === 'connecting') throw new Error('Wait until the connection is up, then try again')
        if (testing) throw new Error('Wait for the test to finish, then try again')
        void scanWarp(req.id ?? null)
        return null
      case 'new_warp_ip': {
        const s = servers.find((x) => x.id === conn.live_id)
        if (conn.phase !== 'on' || !s?.warp) throw new Error('Connect to a WARP server first')
        if (s.warp.wireguard) return { result: 'varies' }
        const gen = ++connGen
        Object.assign(conn, { phase: 'connecting', target_id: s.id })
        pushState()
        await sleep(2200)
        if (gen !== connGen) return { result: 'interrupted' }
        Object.assign(conn, { phase: 'on', target_id: null })
        pushState()
        const before = `192.0.2.${warpHost}`
        warpHost = 161 + ((warpHost - 160) % 8)
        return { result: 'changed', ip: `192.0.2.${warpHost}`, country: 'DE', before }
      }
      case 'cancel_warp_scan':
        if (warpScan && scanRunning(warpScan)) {
          warpScan = { ...warpScan, stage: 'cancelled' }
          emit({ type: 'warp_scan', scan: warpScan })
        }
        return null
      case 'edit_warp': {
        const v = servers.find((x) => x.id === req.id)
        if (!v?.warp) throw new Error("That isn't a WARP server")
        if (!!v.warp.wireguard !== req.wireguard) throw new Error("That isn't a WARP server")
        v.warp = req.wireguard
          ? { http2: false, sni: '', ipv6: req.ipv6, opener: req.opener, stun: req.opener && req.stun, wireguard: true, port: req.port || 2408, address: req.address }
          : { http2: req.http2, sni: req.sni.trim() || 'consumer-masque.cloudflareclient.com', ipv6: req.ipv6, opener: req.opener && !req.http2, decoy: req.decoy, port: req.port || 443, address: req.address }
        v.transport = req.http2 ? 'TCP' : 'UDP'
        pushState()
        return { id: v.id }
      }
    }
  }

  return {
    kind: 'demo',
    rpc: async <T,>(req: Request) => {
      await sleep(30)
      try {
        return (await handle(req)) as T
      } catch (e) {
        throw e instanceof Error ? e.message : String(e)
      }
    },
    onEvent: (cb) => {
      evs.add(cb)
      return () => {
        evs.delete(cb)
      }
    },
    onStatus: (cb: (s: LinkStatus) => void) => {
      setTimeout(() => cb({ connected: true }), 0)
      return () => {}
    },
  }
}
