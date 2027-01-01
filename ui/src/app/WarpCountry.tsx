// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { countryOf } from './country'
import { countryName, getLang, t } from './i18n'
import type { PageCtx } from './pages/common'
import { useSettings } from './pages/useSettings'
import { Picker } from './Picker'
import { fastestOf, type Row } from './rows'

/** The country WARP comes out in: the user's own, or one they have a server in. */
export function WarpCountryPicker({ ctx }: { ctx: PageCtx }) {
  const { settings, save } = useSettings(ctx)
  const value = settings?.warp_country ?? ctx.snap?.warp_country ?? ''
  const there = new Map<string, Row[]>()
  for (const s of ctx.servers) {
    const code = s.warp || s.vpn_only ? null : (s.country ?? countryOf(s.name))
    if (code && code !== ctx.snap?.home_country) there.set(code, [...(there.get(code) ?? []), s])
  }
  if (value && !there.has(value)) there.set(value, [])
  const name = (code: string) => countryName(code) ?? code
  const items = [...there]
    .sort(([a], [b]) => name(a).localeCompare(name(b), getLang()))
    .map(([code, list]) => {
      const best = fastestOf(list) ?? list[0]
      return { value: code, label: name(code), hint: best ? t('through {name}', { name: best.name }) : t('You have no server there') }
    })
  const home = countryName(ctx.snap?.home_country)
  return (
    <Picker
      aria-label={t('WARP country')}
      value={value}
      disabled={ctx.engineDown || !settings}
      onChange={(warp_country) => settings && void save({ ...settings, warp_country })}
      items={[{ value: '', label: t('Same as mine'), hint: home ?? undefined }, ...items]}
    />
  )
}

/** The same choice in a WARP server's details. It holds for every WARP server. */
export function WarpCountry({ ctx }: { ctx: PageCtx }) {
  return (
    <div>
      <div className="gh">{t('WARP country')}</div>
      <WarpCountryPicker ctx={ctx} />
      <p className="only-note">{t('Sites see this country. For another than yours, WARP goes through your fastest server there.')}</p>
    </div>
  )
}
