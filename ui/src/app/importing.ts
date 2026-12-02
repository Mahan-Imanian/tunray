import type { ImportSource } from './types'

export function imageOf(items: DataTransferItemList | undefined): Blob | null {
  for (const it of items ?? []) if (it.kind === 'file' && it.type.startsWith('image/')) return it.getAsFile()
  return null
}

export function sourceFor(text: string): ImportSource {
  const s = text.trim()
  return /^https?:\/\/\S+$/i.test(s) ? { from: 'url', url: s } : { from: 'text', text: s }
}

const CONFIG_EXT = /\.(ovpn|conf|npvt|txt)$/i

/** An .ovpn, .npvt or text file among dropped files; images are read as QR codes instead. */
export function configFileOf(files: FileList | undefined): File | null {
  for (const f of files ?? []) if (CONFIG_EXT.test(f.name)) return f
  return null
}

/** Files go to the engine as base64, so binary ones (locked .npvt) arrive intact. */
export async function fileSource(file: File): Promise<ImportSource> {
  const bytes = new Uint8Array(await file.arrayBuffer())
  let bin = ''
  for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000))
  return { from: 'file', name: file.name, base64: btoa(bin) }
}
