// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useSyncExternalStore } from 'react'
import fa from './locales/fa'
import ru from './locales/ru'
import zh from './locales/zh'
import { adapt, wording } from './system'

export type Lang = 'en' | 'fa' | 'zh' | 'ru'

export const LANGS: { id: Lang; name: string; dir: 'ltr' | 'rtl' }[] = [
  { id: 'en', name: 'English', dir: 'ltr' },
  { id: 'fa', name: 'فارسی', dir: 'rtl' },
  { id: 'zh', name: '中文', dir: 'ltr' },
  { id: 'ru', name: 'Русский', dir: 'ltr' },
]

// English text is the key; a missing translation falls back to English.
const DICTS: Record<Exclude<Lang, 'en'>, Record<string, string>> = { fa, zh, ru }
const KEY = 'tunray.lang'

function initial(): Lang {
  try {
    const saved = localStorage.getItem(KEY) as Lang | null
    if (saved && LANGS.some((l) => l.id === saved)) return saved
  } catch {
    // storage can be unavailable, fall back to the system language
  }
  const sys = (navigator.language || 'en').slice(0, 2)
  return (['fa', 'zh', 'ru'] as const).find((l) => l === sys) ?? 'en'
}

let lang: Lang = initial()
const listeners = new Set<() => void>()

function apply() {
  const dir = LANGS.find((l) => l.id === lang)?.dir ?? 'ltr'
  document.documentElement.lang = lang
  document.documentElement.dir = dir
  // Vazirmatn is the standard Persian UI face. Load it only when Persian is on.
  if (lang === 'fa') void import('@fontsource-variable/vazirmatn')
}
apply()

export function setLang(next: Lang) {
  lang = next
  try {
    localStorage.setItem(KEY, next)
  } catch {
    // not saved, the choice still applies until the app closes
  }
  apply()
  listeners.forEach((f) => f())
}

export function getLang() {
  return lang
}

/** Runs after every language change. Returns a function that stops it. */
export function onLangChange(f: () => void) {
  listeners.add(f)
  return () => {
    listeners.delete(f)
  }
}

/** A key may end in @context (like "Working@status") when one English word needs two translations. */
export function t(source: string, vars?: Record<string, string | number>) {
  const text = wording(source)
  const out = adapt((lang === 'en' ? text : (DICTS[lang][text] ?? text)).replace(/@\w+$/, ''), lang)
  const filled = vars ? out.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m)) : out
  // English needs the singular after a 1 that came in through a variable.
  if (lang === 'en' && vars) return filled.replace(/(^|[^\d.,])1 (server|subscription|link|site|rule|line|error)s\b/g, '$11 $2')
  return lang === 'fa' ? filled.replace(/([\d.,–-]+) ms/g, (_, n) => ms(n)) : filled
}

/** True when engine text is a fixed sentence the dictionaries know. */
export function isKnown(text: string) {
  return Object.hasOwn(fa, text)
}

/** Engine text: translated only when it is an exact known sentence, otherwise shown as it came. */
export function known(text: string) {
  return lang === 'en' ? text : (DICTS[lang][text] ?? text)
}

/** A speed test's failure reason in the current language. The HTTP code varies, so that one is matched by shape. */
export function speedReason(text: string) {
  const http = /^The download address returned HTTP (\d+)$/.exec(text)
  return http ? t('The download address returned HTTP {code}', { code: http[1] }) : known(text)
}

/** A delay like 752 ms, kept left-to-right inside Persian text. */
export function ms(n: string | number) {
  return lang === 'fa' ? `⁦${n} ms⁩` : `${n} ms`
}

/** A download speed like 12.3 MB/s, from bytes a second, kept left-to-right inside Persian text. */
export function mbps(bytesPerSec: number) {
  const text = `${(bytesPerSec / 1e6).toFixed(1)} MB/s`
  return lang === 'fa' ? `⁦${text}⁩` : text
}

/** A live speed like 830 KB/s or 2.4 MB/s, from bytes a second, in steps of 1000 as the tray shows it. */
export function rate(bytesPerSec: number) {
  const b = Math.max(0, bytesPerSec)
  // Each step ends where rounding would show 1000 of it.
  const text = b < 999.5 ? `${Math.round(b)} B/s` : b < 999.5e3 ? `${Math.round(b / 1e3)} KB/s` : `${(b / 1e6).toFixed(1)} MB/s`
  return lang === 'fa' ? `⁦${text}⁩` : text
}

/** An amount of data like 512 KB, 3.4 MB or 1.25 GB, in steps of 1000. */
export function size(bytes: number) {
  const b = Math.max(0, bytes)
  const text = b < 999.5 ? `${Math.round(b)} B` : b < 999.5e3 ? `${Math.round(b / 1e3)} KB` : b < 999.95e6 ? `${(b / 1e6).toFixed(1)} MB` : `${(b / 1e9).toFixed(2)} GB`
  return lang === 'fa' ? `⁦${text}⁩` : text
}

export function useLang() {
  return useSyncExternalStore(
    (f) => {
      listeners.add(f)
      return () => listeners.delete(f)
    },
    () => lang,
  )
}

/** A country's name in the app's language, from its two letters. */
export function countryName(code: string | null | undefined) {
  if (!code) return null
  try {
    return new Intl.DisplayNames([getLang()], { type: 'region' }).of(code) ?? code
  } catch {
    return code
  }
}
