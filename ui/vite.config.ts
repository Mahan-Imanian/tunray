// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import path from 'node:path'
import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { readFileSync } from 'node:fs'
import { defineConfig, type Plugin } from 'vite'

const version = JSON.parse(readFileSync(path.resolve(import.meta.dirname, 'src-tauri/tauri.conf.json'), 'utf8')).version as string

/** Only the app's own Reduce motion setting turns animations off, so libraries can't ask Windows either. */
const ignoreSystemMotion: Plugin = {
  name: 'ignore-system-motion',
  apply: 'build',
  enforce: 'post',
  generateBundle(_, bundle) {
    const off = (s: string) => s.replace(/\(prefers-reduced-motion(:\s*reduce)?\)/g, 'not all').replace(/\(prefers-reduced-motion:\s*no-preference\)/g, 'all')
    for (const f of Object.values(bundle)) {
      if (f.type === 'chunk') f.code = off(f.code)
      else if (f.fileName.endsWith('.css')) f.source = off(String(f.source))
      const text = f.type === 'chunk' ? f.code : f.fileName.endsWith('.css') ? String(f.source) : ''
      if (text.includes('prefers-reduced-motion')) this.error(`${f.fileName} still follows the Windows animation setting`)
    }
  },
}

export default defineConfig({
  plugins: [react(), tailwindcss(), ignoreSystemMotion],
  define: { __APP_VERSION__: JSON.stringify(version) },
  resolve: {
    alias: { '@': path.resolve(import.meta.dirname, './src') },
  },
  // The world map is shared with the Android app.
  server: { host: '127.0.0.1', port: 5190, strictPort: true, fs: { allow: ['..'] } },
})
