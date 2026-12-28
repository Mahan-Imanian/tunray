// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

const OPEN_ACTIONS = ['install-config', 'install-sub', 'import-remote-profile']

/** The subscription inside an "open in app" link from a provider's page: `hiddify://import/<address>#Name`,
 *  `clash://install-config?url=<address>&name=Name` and the like. The engine reads the same ones. */
export function importLink(text: string): { url: string; name?: string } | null {
  const m = /^([a-z][a-z0-9+.-]*):\/\/(\S+)$/i.exec(text.trim())
  if (!m || /^https?$/i.test(m[1])) return null
  const [rest, fragment] = m[2].split(/#(.*)/s)
  try {
    let url: string | null
    let name = fragment ? decodeURIComponent(fragment) : ''
    if (rest.startsWith('import/')) {
      const inner = rest.slice('import/'.length)
      url = inner.includes('://') ? inner : decodeURIComponent(inner)
    } else {
      const [action, query] = rest.split(/\?(.*)/s)
      if (!OPEN_ACTIONS.includes(action.replace(/\/+$/, ''))) return null
      const q = new URLSearchParams(query)
      url = q.get('url')
      name ||= q.get('name') ?? ''
    }
    if (!url || !/^https?:$/.test(new URL(url).protocol)) return null
    return { url, name: name.trim() || undefined }
  } catch {
    return null
  }
}
