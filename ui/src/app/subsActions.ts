// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { toast } from 'sonner'
import { engineText, notify } from './notify'
import type { Request, SubInfo, SubUpdate } from './types'
import { t } from './i18n'

/** Used up nine tenths of its traffic, or ends within three days. */
export const planEnds = (i: SubInfo, now = Date.now()) => (!!i.total && ((i.upload ?? 0) + (i.download ?? 0)) / i.total >= 0.9) || (!!i.expire && Math.ceil((i.expire * 1000 - now) / 86_400_000) <= 3)

/** The engine's words for a provider that counts devices and got no id. */
export const NEEDS_DEVICE_ID = 'This provider limits the number of devices and needs a device id from TunRay'

type Call = <T = unknown>(req: Request, opts?: { quiet?: boolean }) => Promise<T>

export async function updateSubs(call: Call, ids: string[] | null) {
  try {
    const out = await call<SubUpdate[]>({ type: 'update_subs', ids })
    const failed = out.filter((u) => u.error)
    const added = out.reduce((n, u) => n + u.added, 0)
    const removed = out.reduce((n, u) => n + u.removed, 0)
    const filtered = out.reduce((n, u) => n + (u.filtered ?? 0), 0)
    if (out.length === 0) toast.info(t('No subscriptions yet'), { description: t('Paste a subscription address in Add servers.') })
    else if (failed.length === out.length) {
      const one = out.length === 1 ? out[0] : null
      const send = async () => {
        await call({ type: 'edit_sub', id: one!.id, device_id: true })
        await updateSubs(call, [one!.id])
      }
      const action = one?.error === NEEDS_DEVICE_ID ? { label: t('Send an id and try again'), run: () => void send().catch(() => {}) } : undefined
      notify('error', one ? t("Couldn't update {name}", { name: one.name }) : t("Couldn't update your subscriptions"), { ...engineText(failed[0].error), action })
    }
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
