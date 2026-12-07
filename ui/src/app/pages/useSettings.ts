// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useState } from 'react'
import type { Settings } from '../types'
import type { PageCtx } from './common'

export function useSettings(ctx: PageCtx) {
  const [settings, setSettings] = useState<Settings | null>(null)
  const [saving, setSaving] = useState(false)
  const { engineDown, call } = ctx
  useEffect(() => {
    if (engineDown) return
    call<Settings>({ type: 'get_settings' }, { quiet: true }).then(setSettings).catch(() => {})
  }, [engineDown, call])
  const save = async (next: Settings, done?: string) => {
    setSaving(true)
    try {
      const { presets: _presets, ...body } = next
      const stored = await ctx.call<Settings>({ type: 'set_settings', settings: body as Settings })
      setSettings(stored)
      // The control itself shows the new value, so a toast would only repeat it.
      void done
      return true
    } catch {
      return false
    } finally {
      setSaving(false)
    }
  }
  /** Fetches the settings again, after something other than this page changed them (a restored backup). */
  const reload = () => call<Settings>({ type: 'get_settings' }, { quiet: true }).then(setSettings).catch(() => {})
  return { settings, save, saving, reload }
}
