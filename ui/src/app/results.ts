// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import type { ServerView, Snapshot } from './types'

function same(a: unknown, b: unknown): boolean {
  if (Object.is(a, b)) return true
  if (typeof a !== 'object' || typeof b !== 'object' || !a || !b || Array.isArray(a) !== Array.isArray(b)) return false
  const keys = Object.keys(a)
  return keys.length === Object.keys(b).length && keys.every((k) => Object.hasOwn(b, k) && same((a as Record<string, unknown>)[k], (b as Record<string, unknown>)[k]))
}

/** The new list with the old object for every server that didn't change, or the old list when none did. */
export function keepSame(old: ServerView[], next: ServerView[]): ServerView[] {
  const byId = new Map(old.map((s) => [s.id, s]))
  const out = next.map((s) => {
    const was = byId.get(s.id)
    return was && same(was, s) ? was : s
  })
  return out.length === old.length && out.every((s, i) => s === old[i]) ? old : out
}

/** Test results that arrived since the window was last drawn: what changed for each server, how far the run is, and
 * the servers it counted. */
export type Batch = { changes: Map<string, Partial<ServerView>>; progress: { done: number; total: number } | null; counted: string[] }

export const emptyBatch = (): Batch => ({ changes: new Map(), progress: null, counted: [] })

export function addResult(b: Batch, id: string, change: Partial<ServerView>, progress: Batch['progress']) {
  b.changes.set(id, { ...b.changes.get(id), ...change })
  if (progress) {
    b.progress = progress
    b.counted.push(id)
  }
}

export function applyBatch(s: Snapshot, b: Batch): Snapshot {
  const servers = b.changes.size ? s.servers.map((x) => (b.changes.has(x.id) ? { ...x, ...b.changes.get(x.id) } : x)) : s.servers
  if (!s.testing || !b.progress) return { ...s, servers }
  const groupOf = new Map(s.servers.map((x) => [x.id, x.group]))
  const more = new Map<string | undefined, number>()
  for (const id of b.counted) more.set(groupOf.get(id), (more.get(groupOf.get(id)) ?? 0) + 1)
  // A group's delay test and its waiting speed test are two entries. Results belong to the one that runs.
  const groups = s.testing.groups?.map((g) => (g.kind === s.testing!.kind && more.has(g.group) ? { ...g, done: Math.min(g.total, g.done + more.get(g.group)!) } : g))
  return { ...s, servers, testing: { ...s.testing, ...b.progress, groups } }
}
