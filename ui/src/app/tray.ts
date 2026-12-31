// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { setTrayLabels } from './backend'
import { LANGS, getLang, onLangChange, t } from './i18n'

// The tray menu, its tooltip and the shell's notifications. The keys and the English match TEXT
// in ui/src-tauri/src/tray.rs, and a test there checks it.
const TEXT = {
  open: 'Open TunRay',
  connect: 'Connect',
  disconnect: 'Disconnect',
  connect_to: 'Connect to',
  no_servers: 'No working servers yet',
  mode: 'Mode',
  app_ports: 'App ports',
  whole_pc: 'Whole PC',
  vpn_mode: 'VPN mode',
  quit: 'Quit (disconnects)',
  update: 'Restart to update to {version}',
  tip_on: 'TunRay · Connected through {name}',
  tip_blocked: 'TunRay · Blocked until VPN mode reconnects',
  tip_stopped: 'TunRay · Blocked by the kill switch',
  tip_off: 'TunRay · Not protected',
  tip_speed: 'Down {down} · Up {up}',
  the_server: 'the server',
  connected: 'Connected to {name}',
  connected_body: '{mode}{ms}',
  switched: 'Switched to {name}',
  switched_body: 'Still connected · {mode}{ms}',
  disconnected: 'TunRay disconnected',
  disconnected_body: 'Traffic now goes out directly, without the VPN.',
  retrying: 'TunRay is reconnecting',
  retrying_body: "VPN mode stopped, and traffic goes out directly until it's back.",
  blocking: 'TunRay is blocking traffic',
  blocking_body: 'The kill switch blocks traffic until VPN mode runs again or you disconnect.',
  gave_up: 'TunRay stopped trying to reconnect',
  gave_up_body: 'Traffic goes out directly, without the VPN. Connect to try again.',
  gave_up_blocked_body: 'The internet stays blocked until you connect, disconnect or turn off the kill switch.',
  failed: "{name} didn't connect",
  failed_body: 'Open TunRay to see why.',
  mode_failed: "TunRay didn't change the mode",
  update_ready: 'TunRay {version} is ready',
  update_ready_body: 'Restart TunRay from the tray menu to update.',
  update_failed: "TunRay didn't update",
} as const

/** The tray text in the current language, with the blanks like {name} left for the shell to fill. */
export function trayLabels(): Record<string, string> {
  const out: Record<string, string> = Object.fromEntries(Object.entries(TEXT).map(([k, en]) => [k, t(en)]))
  out.dir = LANGS.find((l) => l.id === getLang())?.dir ?? 'ltr'
  return out
}

let started = false

/** Sends the tray text now and again on every language change. */
export function startTrayLabels() {
  if (started) return
  started = true
  setTrayLabels(trayLabels())
  onLangChange(() => setTrayLabels(trayLabels()))
}
