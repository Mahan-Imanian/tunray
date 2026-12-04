// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useRef } from 'react'
import createGlobe from 'cobe'
import { useReducedMotion } from 'motion/react'

type Props = {
  target: [number, number]
  you: [number, number]
  others: [number, number][]
  active: boolean
  dark: boolean
  accent: readonly number[]
}

function toAngles([lat, lon]: [number, number]) {
  return { phi: Math.PI - ((lon * Math.PI) / 180 - Math.PI / 2), theta: (lat * Math.PI) / 180 }
}

export function ConnectionGlobe({ target, you, others, active, dark, accent }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const goal = useRef(toAngles(target))
  const live = useRef({ active, accent, target, you, others })
  const reduce = useReducedMotion()

  useEffect(() => {
    goal.current = toAngles([(target[0] + you[0]) / 2, (target[1] + you[1]) / 2])
  }, [target, you])

  useEffect(() => {
    live.current = { active, accent, target, you, others }
  }, [active, accent, target, you, others])

  useEffect(() => {
    const el = canvas.current!
    let width = el.offsetWidth
    const onResize = () => (width = el.offsetWidth)
    window.addEventListener('resize', onResize)
    let phi = goal.current.phi
    let theta = goal.current.theta * 0.6
    const globe = createGlobe(el, {
      devicePixelRatio: 2,
      width: width * 2,
      height: width * 2,
      phi,
      theta,
      dark: dark ? 1 : 0,
      diffuse: dark ? 1.4 : 1.1,
      mapSamples: 20000,
      mapBrightness: dark ? 5 : 8,
      mapBaseBrightness: dark ? 0 : 0.02,
      baseColor: dark ? [0.16, 0.16, 0.18] : [0.96, 0.96, 0.97],
      markerColor: [accent[0], accent[1], accent[2]],
      glowColor: dark ? [0.1, 0.1, 0.12] : [0.92, 0.92, 0.94],
      markers: [],
      scale: 1.05,
      offset: [0, 0],
      onRender: (state) => {
        const g = goal.current
        const k = reduce ? 1 : 0.06
        phi += (g.phi - phi) * k
        theta += (g.theta * 0.6 - theta) * k
        state.phi = phi
        state.theta = theta
        state.width = width * 2
        state.height = width * 2
        const a = live.current.accent
        state.markerColor = [a[0], a[1], a[2]]
        const l = live.current
        state.markers = [
          { location: l.you, size: 0.05 },
          { location: l.target, size: l.active ? 0.1 : 0.06 },
          ...l.others.map((o) => ({ location: o, size: 0.025 })),
        ]
      },
    })
    requestAnimationFrame(() => (el.style.opacity = '1'))
    return () => {
      globe.destroy()
      window.removeEventListener('resize', onResize)
    }
  }, [dark, reduce])

  return <canvas ref={canvas} className="aspect-square size-full opacity-0 transition-opacity duration-700" aria-hidden />
}
