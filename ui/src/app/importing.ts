import type { ImportSource } from './types'

export function imageOf(items: DataTransferItemList | undefined): Blob | null {
  for (const it of items ?? []) if (it.kind === 'file' && it.type.startsWith('image/')) return it.getAsFile()
  return null
}

export function sourceFor(text: string): ImportSource {
  const s = text.trim()
  return /^https?:\/\/\S+$/i.test(s) ? { from: 'url', url: s } : { from: 'text', text: s }
}
