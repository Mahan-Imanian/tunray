// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useSyncExternalStore } from 'react'

// Below 1200px the sidebar becomes a navigation rail, as Material 3 does for medium and expanded windows.
const query = typeof window !== 'undefined' ? window.matchMedia('(max-width: 1199px)') : null

export function useRail() {
  return useSyncExternalStore(
    (f) => {
      query?.addEventListener('change', f)
      return () => query?.removeEventListener('change', f)
    },
    () => query?.matches ?? false,
  )
}
