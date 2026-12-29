// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

// No imports, so the tests in ui/tests run this file in plain Node.

/** The page, group and server tab the window shows, kept across page switches and restarts. */
export type View<P extends string, F extends string> = { page: P; group: string | null; filter: F }

export const VIEW_KEY = 'tunray.view'

/** Reads a saved view, keeping only values that are still valid. */
export function readView<P extends string, F extends string>(raw: string | null, pages: readonly P[], filters: readonly F[], fallback: View<P, F>): View<P, F> {
  let v: unknown
  try {
    v = JSON.parse(raw ?? 'null')
  } catch {
    return fallback
  }
  if (!v || typeof v !== 'object') return fallback
  const o = v as Record<string, unknown>
  return {
    page: pages.find((p) => p === o.page) ?? fallback.page,
    group: typeof o.group === 'string' && o.group ? o.group : null,
    filter: filters.find((f) => f === o.filter) ?? fallback.filter,
  }
}

export function loadView<P extends string, F extends string>(pages: readonly P[], filters: readonly F[], fallback: View<P, F>): View<P, F> {
  try {
    return readView(localStorage.getItem(VIEW_KEY), pages, filters, fallback)
  } catch {
    return fallback
  }
}

export function saveView(v: View<string, string>) {
  try {
    localStorage.setItem(VIEW_KEY, JSON.stringify(v))
  } catch {
    // not saved, the view still holds until the app closes
  }
}

type Speedable = { id: string; result: string; vpn_only?: boolean }

/** Servers whose last delay test answered. An OpenVPN server is measured only while it's the live connection. */
export function workingForSpeed(servers: readonly Speedable[], liveId: string | null): string[] {
  return servers.filter((s) => (s.result === 'ok' || s.result === 'slow' || s.result === 'reachable') && (!s.vpn_only || s.id === liveId)).map((s) => s.id)
}

/** Compares server names with their numbers read as numbers, so "Server 20" comes before "Server 100". */
export function byName(lang: string): (a: string, b: string) => number {
  return new Intl.Collator(lang, { numeric: true, sensitivity: 'base' }).compare
}
