// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { toast } from 'sonner'
import { isTauri } from './backend'
import { t } from './i18n'
import { SYSTEM } from './system'
import type { Request } from './types'

/** `restarted` means the engine started again on the way, which ended the connection it had. */
type Ready = false | 'ready' | 'restarted'

let running: Promise<Ready> | null = null

/**
 * VPN mode's service, ready to use. Windows and Linux install it with the app. A Mac app is only dragged into place, so
 * there the first use, and the first one after an update, asks for an administrator's password. False if that failed.
 */
export function vpnServiceReady(): Promise<Ready> {
  if (!isTauri || SYSTEM !== 'macos') return Promise.resolve('ready')
  running ??= setUp().finally(() => (running = null))
  return running
}

/** Turns VPN mode on, and connects `live` again if setting the service up ended its connection. */
export async function turnOnVpn(call: (req: Request) => Promise<unknown>, live: string | null | undefined) {
  const ready = await vpnServiceReady()
  if (!ready) return
  await call({ type: 'set_vpn_mode', enabled: true })
  if (ready === 'restarted' && live) await call({ type: 'connect', id: live })
}

async function setUp(): Promise<Ready> {
  const { invoke } = await import('@tauri-apps/api/core')
  if (!(await invoke<boolean>('service_needs_setup').catch(() => false))) return 'ready'
  try {
    await invoke('set_up_service')
  } catch (e) {
    if (e === 'cancelled') toast.warning(t("VPN mode wasn't set up"), { description: t('It needs your password once. App ports and Whole PC work without it.') })
    else toast.error(t("VPN mode couldn't be set up"), { description: String(e) })
    return false
  }
  // The engine starts again from the service's own copy.
  for (let i = 0; i < 100; i++) {
    await new Promise((r) => setTimeout(r, 100))
    if (i > 4 && (await invoke<{ connected: boolean }>('link_status').catch(() => null))?.connected) return 'restarted'
  }
  return 'restarted'
}
