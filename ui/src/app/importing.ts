// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { t } from './i18n'
import type { ImportSource } from './types'

export function imageOf(items: DataTransferItemList | undefined): Blob | null {
  for (const it of items ?? []) if (it.kind === 'file' && it.type.startsWith('image/')) return it.getAsFile()
  return null
}

export function sourceFor(text: string): ImportSource {
  const s = text.trim()
  return /^https?:\/\/\S+$/i.test(s) ? { from: 'url', url: s } : { from: 'text', text: s }
}

const CONFIG_EXT = /\.(ovpn|conf|txt|json)$/i

export function importable(files: FileList | File[] | undefined): { configs: File[]; images: File[] } {
  const list = [...(files ?? [])]
  const configs = list.filter((f) => CONFIG_EXT.test(f.name))
  const images = list.filter((f) => !CONFIG_EXT.test(f.name) && f.type.startsWith('image/'))
  return { configs, images }
}

/** Files go to the engine as base64, so any text encoding arrives intact. */
export async function fileSource(file: File): Promise<ImportSource> {
  const bytes = new Uint8Array(await file.arrayBuffer())
  let bin = ''
  for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000))
  return { from: 'file', name: file.name, base64: btoa(bin) }
}

const PROTOCOL: Record<string, string> = { vless: 'VLESS', vmess: 'VMess', trojan: 'Trojan', ss: 'Shadowsocks', hy2: 'Hysteria2', hysteria2: 'Hysteria2', wireguard: 'WireGuard', wg: 'WireGuard', socks: 'SOCKS', socks5: 'SOCKS' }

type Json = Record<string, unknown>
const isObj = (v: unknown): v is Json => typeof v === 'object' && v !== null && !Array.isArray(v)
const isXrayConfig = (v: unknown) => isObj(v) && Array.isArray(v.outbounds) && v.outbounds.some((o) => isObj(o) && typeof o.protocol === 'string')

/** The engine's own test: Xray outbounds name their kind in "protocol", sing-box ones in "type". A sing-box route
 * rule can also say "protocol", so the text alone isn't enough. */
function looksLikeXray(s: string): boolean {
  let v: unknown
  try {
    v = JSON.parse(s)
  } catch {
    return false
  }
  if (Array.isArray(v)) return v.some(isXrayConfig)
  return isXrayConfig(v) || (isObj(v) && typeof v.protocol === 'string' && isObj(v.settings))
}

/** What pasted text looks like, for the line under the box. `links` counts servers when it can tell. */
export function describe(text: string): { ok: boolean; label: string; links?: number } | null {
  const s = text.trim()
  if (!s) return null
  if (/^https?:\/\/\S+$/i.test(s)) return { ok: true, label: t('A subscription address. It updates by itself from now on.') }
  if (/^\s*proxies\s*:/m.test(s)) return { ok: true, label: t('A Clash config') }
  if (/^[[{]/.test(s) && looksLikeXray(s)) return { ok: true, label: t('An Xray config') }
  if (/"outbounds"\s*:/.test(s)) return { ok: true, label: t('A sing-box config') }
  if (/^\s*remote\s+\S+/m.test(s) && (/^\s*client\s*$/m.test(s) || /<ca>/.test(s)) && !s.includes('://')) return { ok: true, label: t('An OpenVPN config. It runs in VPN mode.'), links: 1 }
  const counts = new Map<string, number>()
  for (const m of s.matchAll(/(^|\s)([a-z][a-z0-9+]{1,15}):\/\//gim)) {
    const k = m[2].toLowerCase()
    counts.set(k, (counts.get(k) ?? 0) + 1)
  }
  const total = [...counts.values()].reduce((a, b) => a + b, 0)
  if (total) {
    const kinds = [...counts.entries()].map(([k, n]) => `${PROTOCOL[k] ?? k} ${n}`).join(' · ')
    return { ok: true, label: `${total === 1 ? t('1 link') : t('{n} links', { n: total })} · ${kinds}`, links: total }
  }
  if (/^[A-Za-z0-9+/=_\-\s]{40,}$/.test(s)) return { ok: true, label: t('A base64 server list') }
  return { ok: false, label: t("This doesn't look like server links yet.") }
}
