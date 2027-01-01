// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { canHaveEntry, entriesFor } from '../src/app/entry.ts'

const s = (id: string, group: string, protocol = 'VLESS', entry?: string) => ({ id, group, protocol, entry: entry ? { id: entry, always: false } : null })
const servers = [s('mine', 'Work', 'VLESS', 'warp'), s('other', 'Work'), s('ovpn', 'Work', 'OpenVPN'), s('shop', 'Shop'), s('chained', 'Chain'), s('warp', 'WARP')]
const subs = [{ name: 'Shop', entry: null }, { name: 'Chain', entry: 'other' }]

test('only servers outside a subscription that carry nothing can have an entry', () => {
  assert.deepEqual(servers.filter((x) => canHaveEntry(x, servers, subs)).map((x) => x.id), ['mine'])
  assert.ok(canHaveEntry(servers[1], servers, []))
})

test('an entry is never one of the servers, OpenVPN or chained itself, and WARP comes first', () => {
  assert.deepEqual(entriesFor(['other'], servers, subs).map((x) => x.id), ['warp', 'shop'])
  assert.deepEqual(entriesFor(['shop', 'warp'], servers, subs).map((x) => x.id), ['other'])
})
