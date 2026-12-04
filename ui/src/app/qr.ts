// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

export async function readQrCodes(image: Blob): Promise<string[]> {
  const { default: jsQR } = await import('jsqr')
  const bitmap = await createImageBitmap(image)
  // Big screenshots are scaled down. A QR code still has plenty of pixels at 2560 px.
  const scale = Math.min(1, 2560 / Math.max(bitmap.width, bitmap.height))
  const w = Math.max(1, Math.round(bitmap.width * scale))
  const h = Math.max(1, Math.round(bitmap.height * scale))
  const canvas = new OffscreenCanvas(w, h)
  const g = canvas.getContext('2d', { willReadFrequently: true })
  if (!g) return []
  g.fillStyle = '#fff'
  g.fillRect(0, 0, w, h)
  g.drawImage(bitmap, 0, 0, w, h)
  bitmap.close()
  const found: string[] = []
  // jsQR finds one code at a time, so each one found is painted over and the image searched again.
  for (let i = 0; i < 12; i++) {
    const data = g.getImageData(0, 0, w, h)
    const code = jsQR(data.data, w, h, { inversionAttempts: 'attemptBoth' })
    if (!code) break
    if (code.data && !found.includes(code.data)) found.push(code.data)
    const pts = [code.location.topLeftCorner, code.location.topRightCorner, code.location.bottomLeftCorner, code.location.bottomRightCorner]
    const xs = pts.map((p) => p.x)
    const ys = pts.map((p) => p.y)
    const pad = 8
    g.fillStyle = '#fff'
    g.fillRect(Math.min(...xs) - pad, Math.min(...ys) - pad, Math.max(...xs) - Math.min(...xs) + 2 * pad, Math.max(...ys) - Math.min(...ys) + 2 * pad)
  }
  return found
}
