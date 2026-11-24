import { createDarkTheme, createLightTheme, type BrandVariants, type Theme } from '@fluentui/react-components'

export type Mode = 'light' | 'dark'

export const ACCENTS = [
  { name: 'Aurora', dark: '#3ddbb0', light: '#0d9b78', ink: '#04140f' },
  { name: 'Signal blue', dark: '#5b9dff', light: '#2563eb', ink: '#06122a' },
  { name: 'Iris', dark: '#9b8cff', light: '#6a52e8', ink: '#120b2e' },
  { name: 'Coral', dark: '#ff7a6b', light: '#d9483b', ink: '#2a0905' },
  { name: 'Amber', dark: '#f5b94a', light: '#b7791f', ink: '#2a1a02' },
] as const

export type Accent = (typeof ACCENTS)[number]

const FONT = "'Inter Variable', 'Segoe UI Variable Text', 'Segoe UI', system-ui, sans-serif"

function hexToRgb(hex: string): [number, number, number] {
  const n = parseInt(hex.slice(1), 16)
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255]
}

function mix(a: [number, number, number], b: [number, number, number], t: number) {
  return '#' + a.map((v, i) => Math.round(v + (b[i] - v) * t).toString(16).padStart(2, '0')).join('')
}

function ramp(hex: string): BrandVariants {
  const base = hexToRgb(hex)
  const r: Record<number, string> = {}
  for (let k = 10; k <= 160; k += 10) {
    r[k] = k < 80 ? mix(base, [8, 9, 10], ((80 - k) / 70) * 0.85) : k === 80 ? hex : mix(base, [255, 255, 255], ((k - 80) / 80) * 0.9)
  }
  return r as unknown as BrandVariants
}

export function makeFluentTheme(accent: Accent, mode: Mode): Theme {
  const hex = mode === 'dark' ? accent.dark : accent.light
  const t = mode === 'dark' ? createDarkTheme(ramp(hex)) : createLightTheme(ramp(hex))
  t.fontFamilyBase = FONT
  if (mode === 'dark') {
    t.colorNeutralBackground1 = '#161718'
    t.colorNeutralBackground1Hover = '#1f2022'
    t.colorNeutralBackground1Pressed = '#232426'
    t.colorNeutralStroke1 = '#ffffff1f'
    t.colorNeutralStroke2 = '#ffffff12'
    t.colorNeutralForeground1 = '#f7f8f8'
    t.colorNeutralForeground2 = '#c9ced8'
    t.colorNeutralForeground3 = '#8a8f98'
    t.colorBrandForeground1 = hex
    t.colorCompoundBrandStroke = hex
  }
  t.borderRadiusMedium = '6px'
  t.borderRadiusLarge = '10px'
  t.borderRadiusXLarge = '14px'
  return t
}

export function applyTheme(accent: Accent, mode: Mode) {
  const r = document.documentElement
  r.dataset.theme = mode
  r.classList.toggle('dark', mode === 'dark')
  const hex = mode === 'dark' ? accent.dark : accent.light
  r.style.setProperty('--accent-a', hex)
  r.style.setProperty('--accent-ink', mode === 'dark' ? accent.ink : '#ffffff')
  r.style.setProperty('--accent-soft', `color-mix(in oklab, ${hex} ${mode === 'dark' ? 16 : 12}%, transparent)`)
}
