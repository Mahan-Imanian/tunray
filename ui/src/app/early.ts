// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { lazy, type ComponentType } from 'react'

type Module<P> = { default: ComponentType<P> }

/** A lazy page that opens in the same frame once `load` has finished. With a plain promise React shows the empty
 *  fallback first, even for code that is already here, and keeps it up for about 300 ms. */
export function early<P>(get: () => Promise<Module<P>>) {
  let ready: Module<P> | null = null
  const load = () => get().then((m) => (ready = m))
  const page = lazy(() => (ready ? ({ then: (done: (m: Module<P>) => void) => done(ready!) } as Promise<Module<P>>) : load()))
  return Object.assign(page, { load })
}
