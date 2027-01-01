// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { listGroups, openGroups, testOf } from '../src/app/groups.ts'
import { addResult, applyBatch, emptyBatch } from '../src/app/results.ts'
import type { ServerView, Snapshot } from '../src/app/types.ts'

const servers = [{ id: 'a', group: 'Work' }, { id: 'b', group: 'Work' }, { id: 'c', group: 'Home' }] as ServerView[]
const run = (work: number) => ({ kind: 'real', done: work, total: 5, started_at: 1, background: false, groups: [{ group: 'Work', kind: 'real', done: work, total: 2 }, { group: 'Home', kind: 'real', done: 0, total: 3 }] }) as NonNullable<Snapshot['testing']>

test('a group made by hand is listed while it is empty', () => {
  assert.deepEqual(listGroups(servers, ['Spare', 'Work']), [['Work', 2], ['Home', 1], ['Spare', 0]])
  assert.deepEqual(openGroups([['Work', 2], ['WARP', 1], ['Shop', 4]], [{ name: 'Shop' }]), ['Work'])
})

test('a group shows its own test only', () => {
  assert.equal(testOf(run(1), 'Work')?.total, 2)
  assert.equal(testOf(run(1), 'Home')?.done, 0)
  assert.equal(testOf(run(1), 'Spare'), null)
  assert.equal(testOf(run(2), 'Work'), null, 'a finished group no longer shows progress')
  assert.equal(testOf(run(1), null)?.total, 5)
})

test('a result moves the progress of its own group', () => {
  const b = emptyBatch()
  addResult(b, 'a', {}, { done: 1, total: 5 })
  const t = applyBatch({ servers, testing: run(0) } as Snapshot, b).testing!
  assert.deepEqual(t.groups!.map((g) => g.done), [1, 0])
  assert.equal(t.done, 1)
})
