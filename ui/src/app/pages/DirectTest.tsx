// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useState } from 'react'
import { Switch } from '@/components/ui/switch'
import { getLang, t } from '../i18n'
import { Picker } from '../Picker'
import type { PageCtx } from './common'

const MINUTES = 10

/** Lets one server past the kill switch for a few minutes, to test it on the user's own line. */
export function DirectTest({ ctx, killOn, switchClass }: { ctx: PageCtx; killOn: boolean; switchClass: string }) {
  const [picked, setPicked] = useState('')
  const [busy, setBusy] = useState(false)
  const conn = ctx.snap?.conn
  const on = conn?.direct_test
  const usable = !ctx.engineDown && killOn && conn?.phase === 'on' && !!conn.vpn_mode
  const servers = (ctx.snap?.servers ?? []).filter((s) => s.id !== conn?.live_id)
  const id = on?.id ?? (servers.some((s) => s.id === picked) ? picked : '')
  const name = servers.find((s) => s.id === id)?.name ?? ''
  const until = on && new Date(on.until).toLocaleTimeString(getLang(), { hour: '2-digit', minute: '2-digit', hourCycle: 'h23', numberingSystem: 'latn' })

  const set = async (v: boolean) => {
    setBusy(true)
    try {
      await ctx.call(v ? { type: 'direct_test', id, minutes: MINUTES } : { type: 'direct_test' })
    } catch {
      // the call already explained it
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="srow nested" id="set-direct-test" aria-disabled={!usable || undefined}>
      <span>
        <b>{t('Test a server outside VPN mode')}</b>
        <small>
          {until
            ? t('Until {time}, any app can reach {name} directly. Everything else stays blocked.', { time: until, name })
            : usable
              ? t('Lets apps reach one server directly on your own internet for {n} minutes. Everything else stays blocked.', { n: MINUTES })
              : t('Connect in VPN mode with the kill switch on to use this.')}
        </small>
      </span>
      <Picker
        className="set-pick"
        aria-label={t('Server to test')}
        value={id}
        disabled={!usable || !!on}
        onChange={setPicked}
        items={[{ value: '', label: t('Pick a server') }, ...servers.map((s) => ({ value: s.id, label: s.name, hint: [s.group, s.protocol].filter(Boolean).join(' · ') }))]}
      />
      <Switch checked={!!on} disabled={!usable || busy || !id} onCheckedChange={(v) => void set(v)} aria-label={t('Test a server outside VPN mode')} className={switchClass} />
    </div>
  )
}
