// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { linkCountries, readWorld, SIZE, viewOf, wrapped } from '../src/app/world.ts'

const world = readWorld(readFileSync(new URL('../../android/app/src/main/assets/world.bin', import.meta.url)))
const land = (code: string) => world.countries.find((c) => c.code === code)!

test('the map file reads to its end', () => {
  assert.ok(world.countries.length > 200)
  for (const c of world.countries) assert.ok(c.rings.length && c.rings.flat().every(Number.isFinite), c.code)
  for (const code of ['IR', 'DE', 'US', 'RU', 'CN']) assert.ok(land(code), code)
})

test('the view holds the user and every server', () => {
  const [w, h] = [480, 700]
  const spots = ['DE', 'FI', 'US'].map(land)
  const v = viewOf(land('IR'), spots, w, h)
  for (const p of [land('IR'), ...spots]) {
    assert.ok(Math.abs(wrapped(p.x - v.x) * v.k) < w / 2)
    assert.ok(Math.abs((p.y - v.y) * v.k) < h / 2)
  }
  assert.ok(viewOf(undefined, [], w, h).k * SIZE >= w)
})

test('pasted links tell their countries', () => {
  const vmess = 'vmess://' + Buffer.from(JSON.stringify({ ps: '🇳🇱 Amsterdam' })).toString('base64')
  assert.deepEqual(linkCountries(`vless://a@b:443#DE%201\nvless://a@b:443#Germany\n${vmess}\nss://x@y:1#%zz\nhttps://example.com/sub`), [['DE', 2], ['NL', 1]])
  assert.deepEqual(linkCountries('vless://a@b:443#New%20Jersey'), [])
})
