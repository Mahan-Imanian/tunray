// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
import assert from 'node:assert/strict'
import test from 'node:test'
import { type Asked, askedAfter, waitsForDelay, waitsForSpeed } from '../src/app/asked.ts'

const asked: Asked = { real: new Map([['a', 100], ['b', 200]]), speed: new Map([['a', 300]]) }

test('a server waits until a result newer than its own request arrives', () => {
  assert.equal(waitsForDelay(asked, { id: 'a' }), true)
  assert.equal(waitsForDelay(asked, { id: 'a', tested_at: 150 }), false)
  assert.equal(waitsForDelay(asked, { id: 'b', tested_at: 150 }), true)
  assert.equal(waitsForDelay(asked, { id: 'c' }), false)
  assert.equal(waitsForSpeed(asked, { id: 'a', speed_at: 299 }), true)
  assert.equal(waitsForSpeed(asked, { id: 'b' }), false)
})

test('stopping drops only what was asked for before', () => {
  assert.deepEqual([...askedAfter(asked.real, 150).keys()], ['b'])
})
