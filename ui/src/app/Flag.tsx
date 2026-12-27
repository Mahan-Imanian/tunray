// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useState, type ReactNode } from 'react'
import iran from '../assets/flag-ir.svg?no-inline'
import { countryName } from './i18n'

// Square drawings made for small tiles, so nothing is cropped or stretched. Each is its own file, loaded when shown.
const FLAGS = import.meta.glob<string>('/node_modules/flag-icons/flags/1x1/??.svg', { eager: true, query: '?no-inline', import: 'default' })

// Iran's is the plain three stripes, as in the flag font.
const flagOf = (code: string | null | undefined) => (code === 'IR' ? iran : code ? FLAGS[`/node_modules/flag-icons/flags/1x1/${code.toLowerCase()}.svg`] : undefined)

/** A small flag beside a country's name. */
export function FlagIcon({ country }: { country: string | null | undefined }) {
  const src = flagOf(country)
  return <span className="sw-flag">{src && <img src={src} alt="" draggable={false} decoding="async" loading="lazy" />}</span>
}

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
