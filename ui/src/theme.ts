import { createDarkTheme, createLightTheme, type BrandVariants, type Theme } from '@fluentui/react-components'

export type Mode = 'light' | 'dark'

export const ACCENTS = [
  { name: 'Windows blue', hex: '#0067c0' },
  { name: 'Teal', hex: '#0e7a72' },
  { name: 'Violet', hex: '#6b4bd6' },
  { name: 'Rose', hex: '#c0325e' },
  { name: 'Amber', hex: '#b35c00' },
  { name: 'Graphite', hex: '#4a5160' },
] as const

const FONT = "'Segoe UI Variable Text', 'Segoe UI', system-ui, sans-serif"
const FONT_DISPLAY = "'Segoe UI Variable Display', 'Segoe UI', system-ui, sans-serif"

function hexToRgb(hex: string): [number, number, number] {
  const n = parseInt(hex.slice(1), 16)
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255]
}

function mix(a: [number, number, number], b: [number, number, number], t: number) {
  const c = a.map((v, i) => Math.round(v + (b[i] - v) * t))
  return '#' + c.map((v) => v.toString(16).padStart(2, '0')).join('')
}

export function brandRamp(hex: string): BrandVariants {
  const base = hexToRgb(hex)
  const ramp: Record<number, string> = {}
  for (let k = 10; k <= 160; k += 10) {
    if (k < 80) ramp[k] = mix(base, [8, 8, 12], ((80 - k) / 70) * 0.82)
    else if (k === 80) ramp[k] = hex
    else ramp[k] = mix(base, [255, 255, 255], ((k - 80) / 80) * 0.9)
  }
  return ramp as unknown as BrandVariants
}

export function makeTheme(accent: string, mode: Mode): Theme {
  const brand = brandRamp(accent)
  const t = mode === 'light' ? createLightTheme(brand) : createDarkTheme(brand)
  if (mode === 'dark') {
    t.colorBrandForeground1 = brand[110]
    t.colorBrandForeground2 = brand[120]
    t.colorBrandForegroundLink = brand[120]
    t.colorCompoundBrandForeground1 = brand[110]
    t.colorCompoundBrandBackground = brand[110]
    t.colorCompoundBrandStroke = brand[110]
    t.colorNeutralForeground2BrandSelected = brand[110]
  }
  t.fontFamilyBase = FONT
  return t
}

export function bridgeToShadcn(t: Theme, mode: Mode) {
  const r = document.documentElement
  const set = (k: string, v: string) => r.style.setProperty(k, v)
  set('--background', t.colorNeutralBackground2)
  set('--foreground', t.colorNeutralForeground1)
  set('--card', t.colorNeutralBackground1)
  set('--card-foreground', t.colorNeutralForeground1)
  set('--popover', t.colorNeutralBackground1)
  set('--popover-foreground', t.colorNeutralForeground1)
  set('--primary', t.colorBrandBackground)
  set('--primary-foreground', t.colorNeutralForegroundOnBrand)
  set('--secondary', t.colorNeutralBackground3)
  set('--secondary-foreground', t.colorNeutralForeground1)
  set('--muted', t.colorNeutralBackground3)
  set('--muted-foreground', t.colorNeutralForeground3)
  set('--accent', t.colorNeutralBackground1Hover)
  set('--accent-foreground', t.colorNeutralForeground1)
  set('--border', t.colorNeutralStroke2)
  set('--input', t.colorNeutralStroke1)
  set('--ring', t.colorStrokeFocus2)
  set('--brand-soft', t.colorBrandBackground2)
  set('--brand-fg', t.colorBrandForeground1)
  set('--ok', t.colorStatusSuccessForeground1)
  set('--warn', t.colorStatusWarningForeground1)
  set('--bad', t.colorStatusDangerForeground1)
  set('--radius', '0.5rem')
  set('--font-sans', FONT)
  set('--font-display', FONT_DISPLAY)
  r.classList.toggle('dark', mode === 'dark')
  r.style.colorScheme = mode
}
