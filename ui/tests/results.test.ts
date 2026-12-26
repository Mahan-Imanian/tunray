// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { test } from 'node:test'
import assert from 'node:assert/strict'
import { addResult, applyBatch, emptyBatch, keepSame } from '../src/app/results.ts'
import type { ServerView, Snapshot } from '../src/app/types.ts'

const server = (id: string, ms: number | null = null) => ({ id, name: id, real: ms == null ? null : { result: 'ok', ms }, tested_at: null }) as unknown as ServerView

test('a state that changes nothing keeps the list as it is', () => {
  const old = [server('a', 5), server('b')]
  assert.equal(keepSame(old, structuredClone(old)), old)
})

test('only the servers that changed are new objects', () => {
  const old = [server('a', 5), server('b', 7)]
  const next = keepSame(old, [server('a', 5), server('b', 8), server('c')])
  assert.equal(next[0], old[0])
  assert.notEqual(next[1], old[1])
  assert.equal(next.length, 3)
  assert.notEqual(keepSame(old, [old[1], old[0]]), old, 'a new order is a change')
})

test('results that arrive together are applied together', () => {
  const s = { servers: [server('a'), server('b'), server('c')], testing: { done: 0, total: 3 } } as unknown as Snapshot
  const b = emptyBatch()
  addResult(b, 'a', { real: { result: 'ok', ms: 9 } }, { done: 1, total: 3 })
  addResult(b, 'b', { ping: { result: 'ok', ms: 2 } }, { done: 2, total: 3 })
  addResult(b, 'b', { real: { result: 'ok', ms: 4 } }, null)
  const next = applyBatch(s, b)
  assert.deepEqual(next.servers.map((x) => x.real), [{ result: 'ok', ms: 9 }, { result: 'ok', ms: 4 }, null])
  assert.deepEqual(next.servers[1].ping, { result: 'ok', ms: 2 })
  assert.equal(next.servers[2], s.servers[2])
  assert.equal(next.testing?.done, 2)
})
