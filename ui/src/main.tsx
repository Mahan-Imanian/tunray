// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { StrictMode, lazy, Suspense } from 'react'
import { createRoot } from 'react-dom/client'
import './index.css'
import '@fontsource-variable/manrope'
import { MotionConfig } from 'motion/react'
import { useReduceMotion } from './app/motion.ts'
import VpnApp from './app/VpnApp.tsx'
import { mark, restoreView } from './app/backend.ts'
import { startAutofit } from './app/autofit.ts'
import { startTrayLabels } from './app/tray.ts'
import { SYSTEM } from './app/system.ts'

// The design comparison pages are a development aid and stay out of the shipped app.
const Directions = import.meta.env.DEV ? lazy(() => import('./directions/Directions.tsx')) : null
const showDirections = Directions != null && new URLSearchParams(location.search).has('directions')
const Components = import.meta.env.DEV ? lazy(() => import('./directions/Components.tsx')) : null
const showComponents = Components != null && new URLSearchParams(location.search).has('components')

function App() {
  return (
    <MotionConfig reducedMotion={useReduceMotion() ? 'always' : 'never'}>
      <VpnApp />
    </MotionConfig>
  )
}

function start() {
  createRoot(document.getElementById('root')!).render(
    <StrictMode>
      {showComponents && Components ? (
        <Suspense fallback={null}>
          <Components />
        </Suspense>
      ) : showDirections && Directions ? (
        <Suspense fallback={null}>
          <Directions />
        </Suspense>
      ) : (
        <App />
      )}
    </StrictMode>,
  )

  requestAnimationFrame(() => requestAnimationFrame(() => mark('paint')))
}

document.documentElement.dataset.system = SYSTEM
const font = SYSTEM === 'linux' ? import('@fontsource-variable/geist') : null
void Promise.all([restoreView(), font]).then(start, start)
if (!showComponents && !showDirections) startAutofit()
startTrayLabels()
// The app has its own menus. The browser's (Back, Reload, Inspect) only shows in text fields.
document.addEventListener('contextmenu', (e) => {
  if (!(e.target as HTMLElement).closest('input, textarea, [contenteditable=true]')) e.preventDefault()
})
