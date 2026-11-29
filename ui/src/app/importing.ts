import type { ImportSource } from './types'

/** The first image on the clipboard or in a drop, if any. */
export function imageOf(items: DataTransferItemList | undefined): Blob | null {
  for (const it of items ?? []) if (it.kind === 'file' && it.type.startsWith('image/')) return it.getAsFile()
  return null
}

export function sourceFor(text: string): ImportSource {
  const s = text.trim()
  return /^https?:\/\/\S+$/i.test(s) ? { from: 'url', url: s } : { from: 'text', text: s }
}
