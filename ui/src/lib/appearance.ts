// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

export type Mode = 'light' | 'dark'

export const ACCENTS = [
  { name: 'Emerald', light: 'oklch(0.696 0.17 162.48)', dark: 'oklch(0.765 0.177 163.223)', rgb: [0.2, 0.83, 0.6] },
  { name: 'Sky', light: 'oklch(0.685 0.169 237.323)', dark: 'oklch(0.746 0.16 232.661)', rgb: [0.22, 0.74, 0.97] },
  { name: 'Violet', light: 'oklch(0.606 0.25 292.717)', dark: 'oklch(0.702 0.183 293.541)', rgb: [0.65, 0.55, 0.98] },
  { name: 'Rose', light: 'oklch(0.645 0.246 16.439)', dark: 'oklch(0.712 0.194 13.428)', rgb: [0.98, 0.44, 0.52] },
  { name: 'Amber', light: 'oklch(0.769 0.188 70.08)', dark: 'oklch(0.828 0.189 84.429)', rgb: [0.98, 0.75, 0.14] },
] as const

export type Accent = (typeof ACCENTS)[number]

export function applyAppearance(accent: Accent, mode: Mode) {
  const r = document.documentElement
  r.classList.toggle('dark', mode === 'dark')
  r.style.colorScheme = mode
  r.style.setProperty('--protected', mode === 'dark' ? accent.dark : accent.light)
}

export function readPref(key: string, fallback: string) {
  try {
    return localStorage.getItem(key) ?? fallback
  } catch {
    return fallback
  }
}

export function writePref(key: string, v: string) {
  try {
    localStorage.setItem(key, v)
  } catch {
    return
  }
}
