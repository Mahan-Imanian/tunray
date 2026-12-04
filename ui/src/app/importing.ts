// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import type { ImportSource } from './types'

export function imageOf(items: DataTransferItemList | undefined): Blob | null {
  for (const it of items ?? []) if (it.kind === 'file' && it.type.startsWith('image/')) return it.getAsFile()
  return null
}

export function sourceFor(text: string): ImportSource {
  const s = text.trim()
  return /^https?:\/\/\S+$/i.test(s) ? { from: 'url', url: s } : { from: 'text', text: s }
}

const CONFIG_EXT = /\.(ovpn|conf|txt)$/i

export function importable(files: FileList | File[] | undefined): { configs: File[]; images: File[] } {
  const list = [...(files ?? [])]
  const configs = list.filter((f) => CONFIG_EXT.test(f.name))
  const images = list.filter((f) => !CONFIG_EXT.test(f.name) && f.type.startsWith('image/'))
  return { configs, images }
}

/** Files go to the engine as base64, so any text encoding arrives intact. */
export async function fileSource(file: File): Promise<ImportSource> {
  const bytes = new Uint8Array(await file.arrayBuffer())
  let bin = ''
  for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000))
  return { from: 'file', name: file.name, base64: btoa(bin) }
}
