// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
// Placeholder app icon until a real one is designed: a rounded square with a ring.
const fs = require('fs')
const zlib = require('zlib')
const N = 1024
const px = Buffer.alloc(N * N * 4)
for (let y = 0; y < N; y++)
  for (let x = 0; x < N; x++) {
    const i = (y * N + x) * 4
    const r = 200, cx = Math.min(Math.max(x, r), N - r), cy = Math.min(Math.max(y, r), N - r)
    const inside = Math.hypot(x - cx, y - cy) <= r
    if (!inside) continue
    const d = Math.hypot(x - N / 2, y - N / 2)
    const ring = d > 250 && d < 330
    const dot = d < 120
    const c = ring || dot ? [255, 176, 102] : [36, 30, 26]
    px.set([...c, 255], i)
  }
const raw = Buffer.alloc(N * (N * 4 + 1))
for (let y = 0; y < N; y++) px.copy(raw, y * (N * 4 + 1) + 1, y * N * 4, (y + 1) * N * 4)
const crcT = Array.from({ length: 256 }, (_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c >>> 0 })
const crc = (b) => { let c = 0xffffffff; for (const v of b) c = crcT[(c ^ v) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0 }
const chunk = (t, d) => { const l = Buffer.alloc(4); l.writeUInt32BE(d.length); const td = Buffer.concat([Buffer.from(t), d]); const c = Buffer.alloc(4); c.writeUInt32BE(crc(td)); return Buffer.concat([l, td, c]) }
const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(N, 0); ihdr.writeUInt32BE(N, 4); ihdr.set([8, 6, 0, 0, 0], 8)
fs.writeFileSync(process.argv[2], Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', ihdr), chunk('IDAT', zlib.deflateSync(raw)), chunk('IEND', Buffer.alloc(0))]))
