// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { importLink } from './importLink'
import { t } from './i18n'
import type { ImportSource } from './types'

export function imageOf(items: DataTransferItemList | undefined): Blob | null {
  for (const it of items ?? []) if (it.kind === 'file' && it.type.startsWith('image/')) return it.getAsFile()
  return null
}

export function sourceFor(text: string): ImportSource {
  const s = text.trim()
  const inside = importLink(s)
  if (inside) return { from: 'url', ...inside }
  return /^https?:\/\/\S+$/i.test(s) ? { from: 'url', url: s } : { from: 'text', text: s }
}

const CONFIG_EXT = /\.(ovpn|conf|txt|json)$/i
const OVPN_EXT = /\.(ovpn|conf)$/i
/** What the file picker offers next to configs: certificate and key files an .ovpn file may name. */
export const CONFIG_ACCEPT = '.ovpn,.conf,.txt,.json,.crt,.cer,.pem,.key,.p12,.pfx'
/** The engine reads at most 64 KB of each certificate or key file and takes 32 files at most. */
const SIBLING_MAX = 64 * 1024
const SIBLINGS_MAX = 32

/** Configs, QR images and the other files, which may be the certificate and key files an .ovpn file names. */
export function importable(files: FileList | File[] | undefined): { configs: File[]; images: File[]; siblings: File[] } {
  const list = [...(files ?? [])]
  const configs = list.filter((f) => CONFIG_EXT.test(f.name))
  const images = list.filter((f) => !CONFIG_EXT.test(f.name) && f.type.startsWith('image/'))
  const siblings = list.filter((f) => !CONFIG_EXT.test(f.name) && !f.type.startsWith('image/'))
  return { configs, images, siblings }
}

export async function base64Of(blob: Blob): Promise<string> {
  const bytes = new Uint8Array(await blob.arrayBuffer())
  let bin = ''
  for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000))
  return btoa(bin)
}

/** Files go to the engine as base64, so any text encoding arrives intact. An .ovpn file takes the other picked files
 * its text mentions with it, and the engine puts the ones it names inline. */
export async function fileSource(file: File, siblings: File[] = []): Promise<ImportSource> {
  const base64 = await base64Of(file)
  if (!OVPN_EXT.test(file.name) || !siblings.length) return { from: 'file', name: file.name, base64 }
  // Only files the config mentions go along, so unrelated picks don't use up the engine's 32-file limit.
  const text = (await file.text()).toLowerCase()
  const named = siblings.filter((f) => text.includes(f.name.toLowerCase()))
  if (!named.length) return { from: 'file', name: file.name, base64 }
  // One byte past the limit is enough for the engine to say the file is too large.
  const picked = await Promise.all(named.slice(0, SIBLINGS_MAX).map(async (f) => ({ name: f.name, base64: await base64Of(f.slice(0, SIBLING_MAX + 1)) })))
  return { from: 'file', name: file.name, base64, siblings: picked }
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
  if (/^https?:\/\/\S+$/i.test(s) || importLink(s)) return { ok: true, label: t('A subscription address. It updates by itself from now on.') }
  if (/^\s*proxies\s*:/m.test(s)) return { ok: true, label: t('A Clash config') }
  if (/^[[{]/.test(s) && looksLikeXray(s)) return { ok: true, label: t('An Xray config') }
  if (/"outbounds"\s*:/.test(s)) return { ok: true, label: t('A sing-box config') }
  if (/^\s*remote\s+\S+/m.test(s) && (/^\s*client\s*$/m.test(s) || /<ca>/.test(s)) && !s.includes('://')) return { ok: true, label: t('An OpenVPN config. It runs in VPN mode.'), links: 1 }
  const counts = new Map<string, number>()
  let unknown = ''
  for (const m of s.matchAll(/(^|\s)([a-z][a-z0-9+.-]{1,30}):\/\//gim)) {
    const k = m[2].toLowerCase()
    if (PROTOCOL[k]) counts.set(k, (counts.get(k) ?? 0) + 1)
    else unknown ||= k
  }
  const total = [...counts.values()].reduce((a, b) => a + b, 0)
  if (total) {
    const kinds = [...counts.entries()].map(([k, n]) => `${PROTOCOL[k] ?? k} ${n}`).join(' · ')
    return { ok: true, label: `${total === 1 ? t('1 link') : t('{n} links', { n: total })} · ${kinds}`, links: total }
  }
  if (/^[A-Za-z0-9+/=_\-\s]{40,}$/.test(s)) return { ok: true, label: t('A base64 server list') }
  return { ok: false, label: t("This doesn't look like server links yet.") }
}
