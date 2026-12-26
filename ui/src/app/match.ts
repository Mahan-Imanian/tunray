// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

/** A site name as connections carry it: `пример.рф` travels as `xn--e1afmkfd.xn--p1ai`. */
function wireHost(h: string) {
  // eslint-disable-next-line no-control-regex
  if (/^[\x00-\x7f]*$/.test(h)) return h
  try {
    return new URL(`http://${h}`).hostname
  } catch {
    return h
  }
}

/** An IP address as a number, with its length in bits. */
export function ipNumber(ip: string): { n: bigint; bits: number } | null {
  const v4 = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(ip)
  if (v4) return v4.slice(1).every((o) => Number(o) < 256) ? { n: v4.slice(1).reduce((a, o) => a * 256n + BigInt(o), 0n), bits: 32 } : null
  try {
    // The URL parser writes any valid form the same way, without a dotted IPv4 part.
    const [head, tail] = new URL(`http://[${ip.replace(/^\[|\]$/g, '')}]`).hostname.slice(1, -1).split('::')
    const words = (s?: string) => (s ? s.split(':') : [])
    const all = tail === undefined ? words(head) : [...words(head), ...Array(8 - words(head).length - words(tail).length).fill('0'), ...words(tail)]
    return { n: all.reduce((a, w) => a * 65536n + BigInt(`0x${w}`), 0n), bits: 128 }
  } catch {
    return null
  }
}

/** How many rules are on, with a preset counted as one, as the engine counts them. */
export const activeRules = (rules: { enabled: boolean; preset?: string | null }[]) => new Set(rules.flatMap((r, i) => (r.enabled ? [r.preset ?? i] : []))).size

/** Mirrors the engine's matcher (vpn-core routing.rs) so the Rules page can answer "which rule handles this site?". */
export function matches(matcher: string, host: string): boolean {
  const h = wireHost(host.trim().toLowerCase().replace(/\.$/, ''))
  const isV4 = /^\d{1,3}(\.\d{1,3}){3}$/.test(h)
  if (isV4 || h.includes(':')) {
    const [net, prefix] = matcher.split('/')
    const a = ipNumber(h)
    const b = prefix && ipNumber(net)
    if (!a || !b || a.bits !== b.bits) return false
    const shift = BigInt(a.bits - Number(prefix))
    return a.n >> shift === b.n >> shift
  }
  const [kind, typed] = matcher.split(/:(.*)/s)
  const value = kind === 'keyword' ? typed : wireHost(typed ?? '')
  if (kind === 'domain') return h === value || h.endsWith('.' + value)
  if (kind === 'full') return h === value
  if (kind === 'keyword') return h.includes(value)
  return false
}

/** The host in an address as people paste it: with a scheme, a port, a path or brackets. */
export function hostOf(text: string): string {
  const s = text.trim()
  if (!s) return ''
  if (s.includes(':') && ipNumber(s)?.bits === 128) return s.replace(/^\[|\]$/g, '').toLowerCase()
  try {
    const h = new URL(/^[a-z][a-z0-9+.-]*:\/\//i.test(s) ? s.replace(/^[^:]+/, 'http') : `http://${s}`).hostname
    // The parser completes a half-typed address: 10 would turn into 0.0.0.10.
    if (h && (!/^\d+(\.\d+){3}$/.test(h) || s.includes(h))) return h.replace(/^\[|\]$/g, '')
  } catch {
    /* read below */
  }
  return s.replace(/^[a-z]+:\/\//i, '').split(/[/?#]/)[0].toLowerCase()
}

/** Whether the engine sends this address direct before it looks at any rule. Private IPv6 ranges are left out only in VPN mode. */
export function alwaysDirect(host: string, vpn: boolean): boolean {
  if (/^(10\.|192\.168\.|127\.|169\.254\.)/.test(host) || /^172\.(1[6-9]|2\d|3[01])\./.test(host) || host === 'localhost') return true
  if (!host.includes(':')) return false
  return matches('::1/128', host) || (vpn && ['fc00::/7', 'fe80::/10', 'ff00::/8'].some((net) => matches(net, host)))
}
