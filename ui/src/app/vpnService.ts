// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { toast } from 'sonner'
import { isTauri } from './backend'
import { t } from './i18n'
import { SYSTEM } from './system'

let running: Promise<boolean> | null = null

/**
 * VPN mode's service, ready to use. Windows and Linux install it with the app. A Mac app is only dragged into place, so
 * there the first use, and the first one after an update, asks for an administrator's password. False if that failed.
 */
export function vpnServiceReady(): Promise<boolean> {
  if (!isTauri || SYSTEM !== 'macos') return Promise.resolve(true)
  running ??= setUp().finally(() => (running = null))
  return running
}

async function setUp() {
  const { invoke } = await import('@tauri-apps/api/core')
  if (!(await invoke<boolean>('service_needs_setup').catch(() => false))) return true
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
    if (i > 4 && (await invoke<{ connected: boolean }>('link_status').catch(() => null))?.connected) return true
  }
  return true
}
