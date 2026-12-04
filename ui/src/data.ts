// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

export type TestResult = 'untested' | 'ok' | 'slow' | 'failed'

export type Server = {
  id: string
  name: string
  group: string
  country: string
  code: string
  city: string
  protocol: string
  transport: string
  security: string
  flow?: string
  sni: string
  fingerprint: string
  port: number
  ping: number | null
  real: number | null
  speed: number | null
  today: number
  result: TestResult
  reason?: string
  loc: [number, number]
}

export const YOU: [number, number] = [30.04, 31.24]

export const GROUPS = ['Main subscription', 'Backup provider', 'Added by hand'] as const

const s = (o: Omit<Server, 'result' | 'speed' | 'today'> & { result?: TestResult; speed?: number | null; today?: number }): Server => ({ result: 'untested', speed: null, today: 0, ...o })

export const SAMPLE_SERVERS: Server[] = [
  s({ id: 'de-fra-01', name: 'de-fra-01', group: 'Main subscription', country: 'Germany', code: 'DE', city: 'Frankfurt', protocol: 'VLESS', transport: 'TCP', security: 'REALITY', flow: 'xtls-rprx-vision', sni: 'www.example.com', fingerprint: 'chrome', port: 443, ping: 64, real: 82, speed: 48.2, today: 1.3, result: 'ok', loc: [50.11, 8.68] }),
  s({ id: 'nl-ams-02', name: 'nl-ams-02', group: 'Main subscription', country: 'Netherlands', code: 'NL', city: 'Amsterdam', protocol: 'VLESS', transport: 'XHTTP', security: 'REALITY', sni: 'cdn.example.net', fingerprint: 'chrome', port: 443, ping: 71, real: 95, speed: 36.5, today: 0.2, result: 'ok', loc: [52.37, 4.9] }),
  s({ id: 'fi-hel-01', name: 'fi-hel-01', group: 'Main subscription', country: 'Finland', code: 'FI', city: 'Helsinki', protocol: 'VLESS', transport: 'TCP', security: 'REALITY', flow: 'xtls-rprx-vision', sni: 'www.example.org', fingerprint: 'firefox', port: 443, ping: 98, real: 140, result: 'ok', loc: [60.17, 24.94] }),
  s({ id: 'tr-ist-03', name: 'tr-ist-03', group: 'Main subscription', country: 'Türkiye', code: 'TR', city: 'Istanbul', protocol: 'Hysteria2', transport: 'QUIC', security: 'TLS', sni: 'hy.example.com', fingerprint: '—', port: 8443, ping: 120, real: 312, result: 'slow', reason: 'Works, but over 300 ms', loc: [41.01, 28.98] }),
  s({ id: 'ae-dxb-01', name: 'ae-dxb-01', group: 'Main subscription', country: 'UAE', code: 'AE', city: 'Dubai', protocol: 'VLESS', transport: 'gRPC', security: 'TLS', sni: 'grpc.example.com', fingerprint: 'chrome', port: 443, ping: 88, real: null, result: 'failed', reason: 'Handshake rejected: the server may have new keys', loc: [25.2, 55.27] }),
  s({ id: 'us-nyc-04', name: 'us-nyc-04', group: 'Main subscription', country: 'United States', code: 'US', city: 'New York', protocol: 'Trojan', transport: 'TCP', security: 'TLS', sni: 'ny.example.com', fingerprint: 'chrome', port: 443, ping: null, real: null, result: 'failed', reason: 'No reply: blocked or offline', loc: [40.71, -74.0] }),
  s({ id: 'de-ber-02', name: 'de-ber-02', group: 'Backup provider', country: 'Germany', code: 'DE', city: 'Berlin', protocol: 'VLESS', transport: 'TCP', security: 'REALITY', flow: 'xtls-rprx-vision', sni: 'www.example.de', fingerprint: 'safari', port: 443, ping: 69, real: 101, result: 'ok', loc: [52.52, 13.4] }),
  s({ id: 'pl-waw-01', name: 'pl-waw-01', group: 'Backup provider', country: 'Poland', code: 'PL', city: 'Warsaw', protocol: 'VLESS', transport: 'XHTTP', security: 'TLS', sni: 'pl.example.net', fingerprint: 'chrome', port: 443, ping: 80, real: 124, result: 'ok', loc: [52.23, 21.01] }),
  s({ id: 'se-sto-01', name: 'se-sto-01', group: 'Backup provider', country: 'Sweden', code: 'SE', city: 'Stockholm', protocol: 'Shadowsocks', transport: 'TCP', security: '2022-blake3', sni: '—', fingerprint: '—', port: 8388, ping: 104, real: null, result: 'untested', loc: [59.33, 18.07] }),
  s({ id: 'gb-lon-01', name: 'gb-lon-01', group: 'Backup provider', country: 'United Kingdom', code: 'GB', city: 'London', protocol: 'VMess', transport: 'WebSocket', security: 'TLS', sni: 'uk.example.com', fingerprint: 'chrome', port: 443, ping: 92, real: null, result: 'untested', loc: [51.51, -0.13] }),
  s({ id: 'home-vps', name: 'home-vps', group: 'Added by hand', country: 'Netherlands', code: 'NL', city: 'Rotterdam', protocol: 'VLESS', transport: 'TCP', security: 'REALITY', flow: 'xtls-rprx-vision', sni: 'www.example.nl', fingerprint: 'chrome', port: 443, ping: 61, real: 88, speed: 52.9, today: 0.6, result: 'ok', loc: [51.92, 4.48] }),
  s({ id: 'office-wg', name: 'office-wg', group: 'Added by hand', country: 'Germany', code: 'DE', city: 'Munich', protocol: 'WireGuard', transport: 'UDP', security: 'Noise', sni: '—', fingerprint: '—', port: 51820, ping: null, real: null, result: 'untested', loc: [48.14, 11.58] }),
]

export function delayTone(d: number | null): 'ok' | 'warn' | 'bad' | 'none' {
  if (d == null) return 'none'
  if (d < 150) return 'ok'
  if (d < 300) return 'warn'
  return 'bad'
}

export function simulateTest(sv: Server): Server {
  if (sv.protocol === 'WireGuard') return { ...sv, ping: 45 + Math.round(Math.random() * 20), real: 70 + Math.round(Math.random() * 20), result: 'ok', reason: undefined }
  if (sv.id === 'us-nyc-04') return { ...sv, ping: null, real: null, result: 'failed', reason: 'No reply: blocked or offline' }
  if (sv.id === 'ae-dxb-01') return { ...sv, real: null, result: 'failed', reason: 'Handshake rejected: the server may have new keys' }
  const ping = (sv.ping ?? 90) + Math.round(Math.random() * 16 - 8)
  const real = Math.round(ping * 1.35 + Math.random() * 20)
  return { ...sv, ping, real, result: real > 300 ? 'slow' : 'ok', reason: real > 300 ? 'Works, but over 300 ms' : undefined }
}
