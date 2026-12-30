// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import { adapt, keyName, keys, wording } from '../src/app/system.ts'

test('Windows keeps its own texts', () => {
  assert.equal(wording('Start with Windows', 'windows'), 'Start with Windows')
  assert.equal(adapt("Windows didn't bring up the adapter. Press Ctrl V on this PC.", 'en', 'windows'), "Windows didn't bring up the adapter. Press Ctrl V on this PC.")
})

test('the other systems are never called Windows', () => {
  assert.equal(adapt(wording('Start with Windows', 'linux'), 'en', 'linux'), 'Start when you sign in')
  assert.equal(adapt("Windows couldn't look up the address.", 'en', 'linux'), "The system couldn't look up the address.")
  assert.equal(adapt("OpenVPN connected, but Windows doesn't send traffic.", 'en', 'linux'), "OpenVPN connected, but the system doesn't send traffic.")
  assert.equal(adapt('Windows не смогла найти адрес сервера.', 'ru', 'linux'), 'Система не смогла найти адрес сервера.')
  assert.equal(adapt('ویندوز نشانی سرور را پیدا نکرد.', 'fa', 'macos'), 'سیستم نشانی سرور را پیدا نکرد.')
})

test('a Mac is a Mac, with its own keys', () => {
  assert.equal(adapt('Or press Ctrl V, on this PC or on PCs nearby.', 'en', 'macos'), 'Or press ⌘V, on this Mac or on PCs nearby.')
  assert.equal(adapt('برای چسباندن Ctrl V را بزنید.', 'fa', 'macos'), 'برای چسباندن \u2066⌘V\u2069 را بزنید.')
  assert.equal(keys('Ctrl K', 'macos'), '⌘K')
  assert.equal(keys('Ctrl K', 'linux'), 'Ctrl K')
  assert.deepEqual(['Ctrl', 'Alt', 'Win', 'V'].map((k) => keyName(k, 'macos')), ['⌃', '⌥', '⌘', 'V'])
  assert.equal(keyName('Win', 'linux'), 'Super')
})

test('every text for Linux and macOS is translated', () => {
  const source = readFileSync(new URL('../src/app/system.ts', import.meta.url), 'utf8')
  const shown = [...source.matchAll(/:\s+(?:'((?:[^'\\]|\\.)*)'|"([^"]*)"),\n/g)].map((m) => m[1] ?? m[2]).filter((s) => /^[A-Z].* /.test(s))
  assert.ok(shown.length > 15)
  const dir = new URL('../src/app/locales/', import.meta.url)
  for (const file of readdirSync(dir)) {
    const text = readFileSync(new URL(file, dir), 'utf8')
    for (const s of shown) assert.ok(text.includes(`"${s}":`), `${file}: ${s}`)
  }
})
