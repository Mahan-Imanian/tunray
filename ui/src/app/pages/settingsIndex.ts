// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useSyncExternalStore } from 'react'
import { t } from '../i18n'

export type SettingsPage = 'general' | 'connection' | 'ports' | 'switching' | 'subscriptions' | 'testing' | 'censorship' | 'engine' | 'privacy' | 'keyboard' | 'about'

export const PAGE_NAME: Record<SettingsPage, () => string> = {
  general: () => t('General'),
  connection: () => t('Connection'),
  ports: () => t('Local ports'),
  switching: () => t('Automatic switching'),
  subscriptions: () => t('Subscriptions'),
  testing: () => t('Testing'),
  censorship: () => t('Censorship'),
  engine: () => t('Engine'),
  privacy: () => t('Backup'),
  keyboard: () => t('Keyboard'),
  about: () => t('About'),
}

/** Single settings the command window can open, with English words people may type for them. */
export const settingsList = (): { id: string; page: SettingsPage; name: string; words: string }[] => [
  { id: 'language', page: 'general', name: t('Language'), words: 'language persian farsi russian chinese english' },
  { id: 'theme', page: 'general', name: t('Theme'), words: 'theme appearance dark light' },
  { id: 'motion', page: 'general', name: t('Reduce motion'), words: 'reduce motion animations' },
  { id: 'launch', page: 'general', name: t('When the app opens'), words: 'when the app opens connect on launch start' },
  { id: 'mode', page: 'connection', name: t('Who uses the connection'), words: 'connection mode vpn proxy whole pc app ports' },
  { id: 'openvpnmode', page: 'connection', name: t('Open in VPN mode'), words: 'open start default vpn mode' },
  { id: 'killswitch', page: 'connection', name: t('Block traffic if VPN mode drops'), words: 'kill switch block traffic' },
  { id: 'warp-country', page: 'connection', name: t('WARP country'), words: 'warp cloudflare location exit' },
  { id: 'warp', page: 'connection', name: t('Keep WARP working on every network'), words: 'warp cloudflare' },
  { id: 'socks', page: 'ports', name: t('SOCKS5 port'), words: 'socks5 port proxy' },
  { id: 'http', page: 'ports', name: t('HTTP port'), words: 'http port proxy' },
  { id: 'auth', page: 'ports', name: t('Ask for a password'), words: 'password authentication local' },
  { id: 'lan', page: 'ports', name: t('Share with other devices'), words: 'share lan network devices phone' },
  { id: 'bypass', page: 'ports', name: t('Windows proxy exceptions'), words: 'proxy exceptions bypass' },
  { id: 'recover', page: 'switching', name: t('Recover on its own'), words: 'recover reconnect automatic' },
  { id: 'home', page: 'switching', name: t('Never switch to my own country'), words: 'country home own never switch' },
  { id: 'countries', page: 'switching', name: t('Countries to switch to'), words: 'countries switch allow' },
  { id: 'avoid', page: 'switching', name: t('Countries to never switch to'), words: 'countries avoid block never' },
  { id: 'groups', page: 'switching', name: t('Groups to switch to'), words: 'groups switch' },
  { id: 'sub-hours', page: 'subscriptions', name: t('Update automatically'), words: 'update subscriptions automatically hours' },
  { id: 'at-once', page: 'testing', name: t('Servers at once'), words: 'servers at once concurrency test speed' },
  { id: 'timeout', page: 'testing', name: t('Give up after'), words: 'give up timeout seconds' },
  { id: 'retest', page: 'testing', name: t('Retest in the background'), words: 'retest background schedule' },
  { id: 'probe', page: 'testing', name: t('Test address'), words: 'test address url probe' },
  { id: 'speed-size', page: 'testing', name: t('Speed test size'), words: 'speed test size mb download' },
  { id: 'splits', page: 'censorship', name: t('Find a split that works on its own'), words: 'split decoy automatic censorship filter' },
  { id: 'fragment', page: 'censorship', name: t('Split the TLS hello'), words: 'fragment split tls hello' },
  { id: 'ff', page: 'censorship', name: t('Stronger split for Cloudflare servers'), words: 'f&f ff cloudflare split' },
  { id: 'fingerprint', page: 'censorship', name: t('Default TLS fingerprint'), words: 'fingerprint utls chrome firefox' },
  { id: 'mux', page: 'engine', name: t('Multiplexing'), words: 'mux multiplexing' },
  { id: 'log-level', page: 'engine', name: t('Log detail'), words: 'log level detail debug' },
  { id: 'report', page: 'engine', name: t('Diagnostics report'), words: 'diagnostics report help support' },
  { id: 'backup', page: 'privacy', name: t('Save a backup'), words: 'backup export save' },
  { id: 'restore', page: 'privacy', name: t('Restore from a file'), words: 'restore import backup' },
  { id: 'hotkeys', page: 'keyboard', name: t('Global shortcuts'), words: 'global shortcuts hotkeys keyboard' },
  { id: 'update', page: 'about', name: t('Version and updates'), words: 'version update about' },
  { id: 'sent', page: 'about', name: t('What TunRay sends'), words: 'privacy analytics telemetry data sends' },
  { id: 'donate', page: 'about', name: t('Support TunRay'), words: 'donate donation support buy me a coffee' },
]

/** What Settings was last asked to show. `row` is set when it was one setting. */
export type At = { page: SettingsPage; row: string | null }
let at: At = { page: 'general', row: null }
const listeners = new Set<() => void>()

/** Takes a section or a single setting. */
export function openSettingsAt(target: string) {
  const one = settingsList().find((s) => s.id === target)
  at = one ? { page: one.page, row: one.id } : { page: target in PAGE_NAME ? (target as SettingsPage) : 'general', row: null }
  listeners.forEach((f) => f())
}

export const useSettingsAt = () =>
  useSyncExternalStore(
    (f) => {
      listeners.add(f)
      return () => void listeners.delete(f)
    },
    () => at,
  )
