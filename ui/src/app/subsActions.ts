// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { toast } from 'sonner'
import { engineText, notify } from './notify'
import type { Request, SubUpdate } from './types'
import { t } from './i18n'

type Call = <T = unknown>(req: Request, opts?: { quiet?: boolean }) => Promise<T>

export async function updateSubs(call: Call, ids: string[] | null) {
  try {
    const out = await call<SubUpdate[]>({ type: 'update_subs', ids })
    const failed = out.filter((u) => u.error)
    const added = out.reduce((n, u) => n + u.added, 0)
    const removed = out.reduce((n, u) => n + u.removed, 0)
    const filtered = out.reduce((n, u) => n + (u.filtered ?? 0), 0)
    if (out.length === 0) toast.info(t('No subscriptions yet'), { description: t('Paste a subscription address in Add servers.') })
    else if (failed.length === out.length) notify('error', out.length === 1 ? t("Couldn't update {name}", { name: out[0].name }) : t("Couldn't update your subscriptions"), engineText(failed[0].error))
    else {
      const changes = added || removed ? t('{added} new, {removed} gone', { added, removed }) : t('No changes')
      const what = filtered ? `${changes} · ${t('{n} left out by the name filter', { n: filtered })}` : changes
      const title = out.length === 1 ? t('{name} updated', { name: out[0].name }) : t('Subscriptions updated')
      // Nothing changed and nothing failed: the spinner stopping says enough.
      if (failed.length) toast.warning(title, { id: 'subs', description: `${what} · ${t("{n} couldn't be reached", { n: failed.length })}` })
      else if (added || removed) toast(title, { id: 'subs', description: what })
    }
  } catch {
    // the call already explained it
  }
}
