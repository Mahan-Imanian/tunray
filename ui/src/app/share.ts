// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { toast } from 'sonner'
import { t } from './i18n'
import type { ExportedLinks, Request } from './types'

type Call = <T>(req: Request, opts?: { quiet?: boolean }) => Promise<T>

/** OpenVPN servers are their config file, so they have no share link. */
export const canShare = (s: { protocol: string }) => s.protocol !== 'OpenVPN'

/** Copies the share links of these servers, one per line, and says what was left out. */
export async function copyLinks(call: Call, ids: string[]) {
  const out = await call<ExportedLinks>({ type: 'export_links', ids })
  if (!out.links.length) {
    toast(t('No link to copy'), { description: t("OpenVPN servers can't be shared as a link. Share their .ovpn file instead."), duration: 4000 })
    return
  }
  try {
    await navigator.clipboard.writeText(out.links.join('\n'))
  } catch {
    toast.error(t("Couldn't copy to the clipboard"))
    return
  }
  const left = out.skipped.length
  toast(out.links.length === 1 ? t('Link copied') : t('{n} links copied', { n: out.links.length }), {
    description: left
      ? left === 1
        ? t("Left out 1 OpenVPN server, which can't be shared as a link.")
        : t("Left out {n} OpenVPN servers, which can't be shared as a link.", { n: left })
      : t('A link holds the server password. Share it only with people you trust.'),
    duration: 4000,
  })
}
