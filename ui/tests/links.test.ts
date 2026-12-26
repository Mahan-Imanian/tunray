// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { test } from 'node:test'
import assert from 'node:assert/strict'
import { importLink } from '../src/app/importLink.ts'
import { activeRules, matches } from '../src/app/match.ts'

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
