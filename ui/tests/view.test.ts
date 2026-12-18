// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readView } from '../src/app/view.ts'

const PAGES = ['overview', 'servers', 'settings'] as const
const FILTERS = ['all', 'working', 'failed'] as const
const FALLBACK = { page: 'servers' as const, group: null, filter: 'all' as const }

test('a saved view comes back as it was', () => {
  const raw = JSON.stringify({ page: 'settings', group: 'Provider 1', filter: 'working' })
  assert.deepEqual(readView(raw, PAGES, FILTERS, FALLBACK), { page: 'settings', group: 'Provider 1', filter: 'working' })
})

test('nothing saved, or a broken save, gives the default view', () => {
  assert.deepEqual(readView(null, PAGES, FILTERS, FALLBACK), FALLBACK)
  assert.deepEqual(readView('{not json', PAGES, FILTERS, FALLBACK), FALLBACK)
  assert.deepEqual(readView('"servers"', PAGES, FILTERS, FALLBACK), FALLBACK)
})

test('values that are no longer valid fall back one by one', () => {
  const raw = JSON.stringify({ page: 'gone', group: 7, filter: 'working' })
  assert.deepEqual(readView(raw, PAGES, FILTERS, FALLBACK), { page: 'servers', group: null, filter: 'working' })
  assert.equal(readView(JSON.stringify({ group: '' }), PAGES, FILTERS, FALLBACK).group, null)
})
