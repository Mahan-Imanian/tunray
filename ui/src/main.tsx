import { StrictMode, lazy, Suspense } from 'react'
import { createRoot } from 'react-dom/client'
import './index.css'
import VpnApp from './app/VpnApp.tsx'

const Directions = lazy(() => import('./directions/Directions.tsx'))
const showDirections = new URLSearchParams(location.search).has('directions')

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    {showDirections ? (
      <Suspense fallback={null}>
        <Directions />
      </Suspense>
    ) : (
      <VpnApp />
    )}
  </StrictMode>,
)
