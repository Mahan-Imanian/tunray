// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { countryFrom, countryNamed, countryTerms, startsWord } from '../src/app/country.ts'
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

test('names people use tell the country', () => {
  const names: Record<string, string | null> = {
    'Turkey 1': 'TR', Türkiye: 'TR', 'Hong Kong 2': 'HK', Macau: 'MO', Macao: 'MO', UAE: 'AE', Emirates: 'AE', England: 'GB', 'Northern Ireland': 'GB', Ireland: 'IE',
    America: 'US', Korea: 'KR', 'South Korea': 'KR', 'North Korea': 'KP', Holland: 'NL', 'Czech Republic': 'CZ', Myanmar: 'MM', Bosnia: 'BA', 'Ivory Coast': 'CI',
    Macedonia: 'MK', Palestine: 'PS', Congo: 'CD', 'Republic of the Congo': 'CG', 'Guinea-Bissau': 'GW', Guinea: 'GN', 'Papua New Guinea': 'PG', Nigeria: 'NG', germany: 'DE',
    'New Zealand': 'NZ', 'New Jersey': null, 'South America': null, 'New South Wales': null, 'American Samoa': 'AS', Amsterdam: null,
  }
  for (const [name, code] of Object.entries(names)) assert.equal(countryNamed(name), code, name)
  assert.ok(startsWord(countryTerms('TR').toLowerCase(), 'turkey'))
})

test('a spelled name beats a stray code', () => {
  const names: Record<string, string | null> = {
    'Germany | TG @chan': 'DE', 'TG: @vpn - Netherlands': 'NL', 'Germany - NO LIMIT': 'DE', 'Trojan TR Germany': 'DE', 'EU Germany': 'DE', 'EU 1': null, 'DE 1': 'DE',
    '🇫🇮 via Germany': 'FI', 'China Mobile - Japan': 'JP', 'Atlanta, Georgia': null, 'Georgia 1': 'GE', 'Jersey City': null, 'New-Jersey': null, Jersey: 'JE',
    'Hong-Kong 1': 'HK', Hong_Kong: 'HK', 'United-States': 'US', 'New-Zealand': 'NZ', 'Trinidad and Tobago': 'TT', 'Guinea-Bissau': 'GW',
  }
  for (const [name, code] of Object.entries(names)) assert.equal(countryFrom(name), code, name)
})
