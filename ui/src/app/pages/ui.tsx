// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import type { ReactNode } from 'react'
import { ROUTE } from './common'

export function RoutePill({ route }: { route: string }) {
  const r = ROUTE[route] ?? { label: route, bg: 'var(--fg-08)', fg: 'var(--t2)' }
  return (
    <span className="pill" style={{ background: r.bg, color: r.fg }}>
      {r.label}
    </span>
  )
}

export function PageHead({ title, sub, children }: { title: string; sub?: ReactNode; children?: ReactNode }) {
  return (
    <header className="bar">
      <div style={{ minWidth: 0 }}>
        <h1>{title}</h1>
        {sub && <div className="sub">{sub}</div>}
      </div>
      <div style={{ flex: 1 }} />
      {children}
    </header>
  )
}

