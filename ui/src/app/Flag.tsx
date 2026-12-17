// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useState, type ReactNode } from 'react'
import { countryName } from './i18n'

// Square drawings made for small tiles, so nothing is cropped or stretched. Each is its own file, loaded when shown.
const FLAGS = import.meta.glob<string>('/node_modules/flag-icons/flags/1x1/??.svg', { eager: true, query: '?no-inline', import: 'default' })

const flagOf = (code: string | null | undefined) => (code ? FLAGS[`/node_modules/flag-icons/flags/1x1/${code.toLowerCase()}.svg`] : undefined)

/** A tile with the country's flag, or `children` until it has loaded and when there is none. */
export function FlagTile({ country, children }: { country: string | null | undefined; children: ReactNode }) {
  const src = flagOf(country)
  const [loaded, setLoaded] = useState<string | null>(null)
  const shown = !!src && loaded === src
  return (
    <span className={`flag sigtile${shown ? ' has-flag' : ''}`} title={shown ? (countryName(country) ?? undefined) : undefined} aria-hidden>
      {children}
      {src && <img key={src} src={src} alt="" draggable={false} decoding="async" onLoad={() => setLoaded(src)} />}
    </span>
  )
}
