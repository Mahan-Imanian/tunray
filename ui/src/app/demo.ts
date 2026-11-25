// In-browser stand-in for vpnd so the UI can be developed without the desktop shell.
import type { Backend, EngineEvent, ImportSummary, LastResult, LinkStatus, Request, ServerView, Snapshot } from './types'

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
]

const PROTO: Record<string, string> = { vless: 'VLESS', vmess: 'VMess', trojan: 'Trojan', ss: 'Shadowsocks', hy2: 'Hysteria2', hysteria2: 'Hysteria2' }
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms))
type Req<K extends Request['type']> = Extract<Request, { type: K }>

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
  }))
  if (want > seed.length) servers.forEach((s, i) => (s.name = `${s.name} ${i + 1}`))
  const conn: Snapshot['conn'] = { phase: 'off', live_id: null, target_id: null, verified_ms: null, since: null, socks: null, http: null, system_proxy: false }
  let testing: Snapshot['testing'] = null
  let cancel = false
  const evs = new Set<(e: EngineEvent) => void>()
  const emit = (e: EngineEvent) => evs.forEach((f) => f(e))
  const snap = (): Snapshot => ({
    servers: structuredClone(servers),
    conn: { ...conn },
    testing: testing && { ...testing },
    core: { version: '26.11.9', verified: true, error: null },
  })
  const pushState = () => emit({ type: 'state', snapshot: snap() })
  const outcome = (s: ServerView): LastResult => {
    if (s.protocol === 'Hysteria2') return { result: 'unsupported', reason: "Hysteria2 isn't supported by this engine build yet" }
    const h = [...s.id].reduce((a, c) => a + c.charCodeAt(0), 0)
    if (Math.random() < 0.12) return { result: 'failed', reason: 'Timed out after 6 s' }
    return { result: 'ok', ms: 90 + ((h * 37 + Math.floor(Math.random() * 60)) % 400) }
  }

  async function test(r: Req<'test'>) {
    if (testing) throw new Error('A test is already running')
    const list = servers.filter((s) => !r.ids || r.ids.includes(s.id))
    const t = { kind: r.kind, done: 0, total: list.length, started_at: Date.now() }
    testing = t
    cancel = false
    pushState()
    void (async () => {
      let ok = 0
      await Promise.all(
        list.map(async (s, i) => {
          await sleep(200 + i * 110 + Math.random() * 300)
          if (cancel) return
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
      testing = null
      emit({ type: 'test_finished', kind: r.kind, ok, total: t.total, cancelled: cancel })
      pushState()
    })()
    return null
  }

  async function connect(r: Req<'connect'>) {
    const s = servers.find((x) => x.id === r.id)
    if (!s) throw new Error('That server is gone')
    const prev = conn.phase === 'on' ? servers.find((x) => x.id === conn.live_id) : undefined
    conn.phase = 'connecting'
    conn.target_id = s.id
    pushState()
    await sleep(900)
    const res = outcome(s)
    conn.target_id = null
    if (res.result !== 'ok') {
      if (prev) {
        conn.phase = 'on'
        emit({ type: 'notice', level: 'error', title: `Couldn't reach ${s.name}`, detail: `Still connected through ${prev.name}` })
      } else {
        Object.assign(conn, { phase: 'off', live_id: null, since: null, verified_ms: null })
        emit({ type: 'notice', level: 'error', title: `Couldn't connect to ${s.name}`, detail: res.reason })
      }
    } else {
      s.real = res
      Object.assign(conn, { phase: 'on', live_id: s.id, since: Date.now(), verified_ms: res.ms, socks: 'socks5://127.0.0.1:10808', http: 'http://127.0.0.1:10809' })
    }
    pushState()
    return null
  }

  async function importServers(r: Req<'import'>): Promise<ImportSummary> {
    if (r.source.from === 'v2rayn') throw new Error('Importing from v2rayN works in the desktop app')
    if (r.source.from === 'url') throw new Error('Subscriptions are fetched by the engine in the desktop app')
    let added = 0
    const skipped: string[] = []
    for (const l of r.source.text.split(/\s+/).filter(Boolean)) {
      const m = /^(vless|vmess|trojan|ss|hy2|hysteria2):\/\/[^#]*#?(.*)$/i.exec(l)
      if (!m) {
        skipped.push(`"${l.slice(0, 24)}" isn't a link the app understands`)
        continue
      }
      const proto = PROTO[m[1].toLowerCase()]
      servers.push({ id: nextId(), name: decodeURIComponent(m[2] || `${proto} server`), group: 'Added by hand', protocol: proto, transport: 'TCP', security: 'TLS', port: 443, ping: null, real: null, tested_at: null })
      added++
    }
    pushState()
    return { added, duplicates: 0, skipped }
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
        cancel = true
        return null
      case 'connect':
        return connect(req)
      case 'disconnect':
        Object.assign(conn, { phase: 'off', live_id: null, target_id: null, since: null, verified_ms: null, socks: null, http: null })
        pushState()
        return null
      case 'set_system_proxy':
        conn.system_proxy = req.enabled
        pushState()
        return null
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
