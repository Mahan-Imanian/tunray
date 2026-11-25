import { useEffect, useState } from 'react'
import { toast } from 'sonner'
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
      if (done) toast.success(done)
      return true
    } catch {
      return false
    } finally {
      setSaving(false)
    }
  }
  return { settings, save, saving }
}
