// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import type { ServerView, SubView } from './types'

type Server = Pick<ServerView, 'id' | 'group' | 'protocol' | 'entry'>
type Sub = Pick<SubView, 'name' | 'entry'>

/** Whether a server can get an entry server of its own. The engine has the same rules and checks them again. */
export function canHaveEntry(s: Server, servers: Server[], subs: Sub[]) {
  return s.protocol !== 'OpenVPN' && !subs.some((x) => x.name === s.group || x.entry === s.id) && !servers.some((x) => x.entry?.id === s.id)
}

/** Servers that can carry these: not one of them, not OpenVPN and without an entry of their own. WARP comes first. */
export function entriesFor<T extends Server>(ids: string[], servers: T[], subs: Sub[]): T[] {
  const chained = new Set(subs.filter((s) => s.entry).map((s) => s.name))
  const warp = (s: Server) => (s.group === 'WARP' ? 0 : 1)
  return servers.filter((s) => !ids.includes(s.id) && s.protocol !== 'OpenVPN' && !s.entry && !chained.has(s.group)).sort((a, b) => warp(a) - warp(b))
}
