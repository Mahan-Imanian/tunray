// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import type { Snapshot } from './types'

type Testing = NonNullable<Snapshot['testing']>
export type TestProgress = { kind: Testing['kind']; done: number; total: number; background: boolean }

/** WARP servers are set up in their own group, so nothing else is added to it. */
const WARP = 'WARP'
/** Where the engine shows servers that were added without a group. */
export const IMPORTED = 'Imported'

/** Every group with its number of servers, also the empty ones the user made. */
export function listGroups(servers: { group: string }[], made: string[] = []): [string, number][] {
  const m = new Map<string, number>()
  for (const s of servers) m.set(s.group, (m.get(s.group) ?? 0) + 1)
  for (const g of made) if (!m.has(g)) m.set(g, 0)
  return [...m.entries()]
}

/** Groups servers can be put in by hand. A subscription's next update would drop them. */
export const openGroups = (groups: [string, number][], subs: { name: string }[]) => groups.map(([g]) => g).filter((g) => g !== WARP && !subs.some((s) => s.name === g))

/** The test shown while looking at a group, or under All the whole run. Another group's test isn't mentioned. */
export function testOf(testing: Testing | null, group: string | null): TestProgress | null {
  if (!testing) return null
  const background = !!testing.background
  if (group == null || !testing.groups) return { kind: testing.kind, done: testing.done, total: testing.total, background }
  const g = testing.groups.find((x) => x.group === group && x.done < x.total)
  return g ? { kind: g.kind, done: g.done, total: g.total, background } : null
}
