// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { toast } from 'sonner'
import { t } from './i18n'
import type { ExportedLinks, Request } from './types'

type Call = <T>(req: Request, opts?: { quiet?: boolean }) => Promise<T>

/** OpenVPN servers are their config file, an http:// address is a subscription, and a WARP server's keys are this
 * PC's own, so none of them has a share link. */
export const canShare = (s: { protocol: string }) => s.protocol !== 'OpenVPN' && s.protocol !== 'HTTP' && s.protocol !== 'WARP MASQUE'

/** Copies the share links of these servers, one per line, and says what was left out. */
export async function copyLinks(call: Call, ids: string[]) {
  const out = await call<ExportedLinks>({ type: 'export_links', ids })
  if (!out.links.length) {
    toast(t('No link to copy'), { description: t("OpenVPN servers and HTTP proxies can't be shared as a link. Share an OpenVPN server's .ovpn file instead."), duration: 4000 })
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
        ? t("Left out 1 server that can't be shared as a link, such as OpenVPN or an HTTP proxy.")
        : t("Left out {n} servers that can't be shared as a link, such as OpenVPN or HTTP proxies.", { n: left })
      : t('A link holds the server password. Share it only with people you trust.'),
    duration: 4000,
  })
}
