// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { test } from 'node:test'
import assert from 'node:assert/strict'
import { importLink } from '../src/app/importLink.ts'
import { countryOf, countryTerms, startsWord } from '../src/app/country.ts'
import { activeRules, alwaysDirect, hostOf, matches } from '../src/app/match.ts'

test('open-in-app links give the subscription inside', () => {
  const url = 'https://sub.example.com/a?k=1'
  assert.deepEqual(importLink(`hiddify://import/${url}#My%20plan`), { url, name: 'My plan' })
  assert.deepEqual(importLink(`clash://install-config?url=${encodeURIComponent(url)}&name=Work`), { url, name: 'Work' })
  assert.deepEqual(importLink(`sing-box://import-remote-profile?url=${encodeURIComponent(url)}#Home`), { url, name: 'Home' })
  assert.equal(importLink('v2rayng://install-config?url=file%3A%2F%2F%2Fetc'), null)
  assert.equal(importLink('hiddify://import/%zz'), null)
  assert.equal(importLink('vless://id@host:443#a'), null)
  assert.equal(importLink(url), null)
})

test('the site check reads the same rules as the engine', () => {
  assert.ok(matches('domain:пример.рф', 'www.пример.рф'))
  assert.ok(matches('domain:xn--mgba3a4f16a', 'سایت.ایران'))
  assert.ok(matches('10.0.0.0/8', '10.2.3.4'))
  assert.ok(!matches('10.0.0.0/8', '11.2.3.4'))
  assert.ok(matches('0.0.0.0/0', '9.9.9.9'))
  assert.ok(matches('2001:db8::/32', '2001:db8:1::5'))
  assert.ok(!matches('2001:db8::/32', '2001:db9::5'))
  assert.ok(!matches('2001:db8::/32', '10.2.3.4'))
})

test('a preset counts as one rule', () => {
  assert.equal(activeRules([{ enabled: true, preset: 'ir' }, { enabled: true, preset: 'ir' }, { enabled: true }, { enabled: false }]), 2)
})

test('the site check reads addresses as people paste them', () => {
  for (const s of ['shaparak.ir', 'shaparak.ir:443', 'https://shaparak.ir:443/x', 'HTTPS://Shaparak.ir', 'user@shaparak.ir']) assert.equal(hostOf(s), 'shaparak.ir')
  assert.equal(hostOf('[::1]:80'), '::1')
  assert.equal(hostOf('fd00::1'), 'fd00::1')
  assert.equal(hostOf('10.1.2.3:8080'), '10.1.2.3')
  assert.equal(hostOf('10'), '10')
  assert.ok(alwaysDirect('::1', false) && alwaysDirect('192.168.1.1', false))
  assert.ok(alwaysDirect('fd00::1', true) && !alwaysDirect('fd00::1', false) && !alwaysDirect('2001:db8::1', true))
})

test('a server name gives its country', () => {
  const cases: [string, string | null][] = [['🇺🇸 Dallas', 'US'], ['USA 5', 'US'], ['UK 2', 'GB'], ['GB London', 'GB'], ['50 GB plan', null], ['NO LIMIT 1', null], ['NO-1', 'NO'], ['FASTEST IN TOWN', null], ['IN 3', 'IN'], ['DE Frankfurt', 'DE'], ['ID-1', null], ['SS 443', null], ['CF-1', null], ['LA 2', null]]
  for (const [name, code] of cases) assert.equal(countryOf(name), code, name)
  assert.ok(startsWord(countryTerms('US').toLowerCase(), 'usa') && startsWord(countryTerms('GB').toLowerCase(), 'united k'))
  assert.ok(!startsWord(countryTerms('RU').toLowerCase(), 'us') && !startsWord(countryTerms('RO').toLowerCase(), 'oman'))
})
