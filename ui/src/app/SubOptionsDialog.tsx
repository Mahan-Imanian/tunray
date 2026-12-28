// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useState } from 'react'
import { Loader2, SlidersHorizontal } from 'lucide-react'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { known, ms, t } from './i18n'
import { Switch } from '@/components/ui/switch'
import { Picker } from './Picker'
import { updateSubs } from './subsActions'
import type { Request, ServerView, SubView } from './types'
import { useDark } from './theme'

type Call = <T = unknown>(req: Request, opts?: { quiet?: boolean }) => Promise<T>

/** A guess at what the engine's filter keeps. JavaScript patterns are close to the engine's, and the engine checks again. */
function preview(filter: string, names: string[]): { kept: number } | { bad: true } | null {
  const f = filter.trim()
  if (!f) return null
  const exclude = f.startsWith('!')
  const pattern = exclude ? f.slice(1).trim() : f
  if (!pattern) return { bad: true }
  try {
    // Clash-style filters often start with (?i), which the engine reads but JavaScript doesn't. Names are one line,
    // so dropping a leading flag group changes nothing here.
    const re = new RegExp(pattern.replace(/^\(\?[imsuxU]+\)/, ''), 'iu')
    return { kept: names.filter((n) => re.test(n) !== exclude).length }
  } catch {
    return { bad: true }
  }
}

/** Servers that can carry this subscription's servers: from outside it, not OpenVPN, without an entry of their own.
 *  WARP servers come first, since that's what most people pick. */
function entryChoices(sub: SubView, subs: SubView[], servers: ServerView[]) {
  const chained = new Set(subs.filter((s) => s.entry).map((s) => s.name))
  const warp = (s: ServerView) => (s.group === 'WARP' ? 0 : 1)
  return servers.filter((s) => s.group !== sub.name && s.protocol !== 'OpenVPN' && !chained.has(s.group)).sort((a, b) => warp(a) - warp(b))
}

/** Per-subscription options: the User-Agent sent to the provider, a filter on server names, and an entry server. */
export function SubOptionsDialog({ sub, subs, servers, call, onClose }: { sub: SubView | null; subs: SubView[]; servers: ServerView[]; call: Call; onClose: () => void }) {
  const dark = useDark()
  // Drafts tagged with the subscription they belong to, so each opening starts from its saved values.
  const [draft, setDraft] = useState<{ for: string; ua: string; filter: string; entry: string; device: boolean; error?: string } | null>(null)
  const [saving, setSaving] = useState(false)
  const cur = sub && draft?.for === sub.id ? draft : sub ? { for: sub.id, ua: sub.user_agent ?? '', filter: sub.filter ?? '', entry: sub.entry ?? '', device: !!sub.device_id } : null
  const names = sub ? servers.filter((s) => s.group === sub.name).map((s) => s.name) : []
  const seen = cur ? preview(cur.filter, names) : null
  const uaOk = !cur || (cur.ua.trim().length <= 200 && /^[\x20-\x7e]*$/.test(cur.ua.trim()))
  const changed = !!sub && !!cur && (cur.ua.trim() !== (sub.user_agent ?? '') || cur.filter.trim() !== (sub.filter ?? '') || cur.entry !== (sub.entry ?? '') || cur.device !== !!sub.device_id)
  const choices = sub ? entryChoices(sub, subs, servers) : []

  const close = () => {
    setDraft(null)
    onClose()
  }

  const save = async () => {
    if (!sub || !cur || !changed || !uaOk || saving) return
    setSaving(true)
    try {
      await call({ type: 'edit_sub', id: sub.id, user_agent: cur.ua.trim(), filter: cur.filter.trim(), entry: cur.entry, device_id: cur.device }, { quiet: true })
      close()
      // The new options apply to a fresh download.
      void updateSubs(call, [sub.id])
    } catch (e) {
      setDraft({ ...cur, error: known(String(e)) })
    } finally {
      setSaving(false)
    }
  }

  return (
    <Dialog open={sub != null} onOpenChange={(o) => !o && close()}>
      <DialogContent className={`hy-dlg auth-dlg${dark}`}>
        <div className="add-head">
          <DialogTitle>
            <SlidersHorizontal size={16} aria-hidden /> {t('Options for {name}', { name: sub?.name ?? '' })}
          </DialogTitle>
          <DialogDescription>{t('How TunRay downloads this subscription and which of its servers it keeps. Saving updates it once.')}</DialogDescription>
        </div>
        {cur && (
          <form
            className="auth-form sub-form"
            onSubmit={(e) => {
              e.preventDefault()
              void save()
            }}
          >
            <div className="sub-fields">
              <label>
                {t('User-Agent')}
                <input value={cur.ua} onChange={(e) => setDraft({ ...cur, ua: e.target.value, error: undefined })} placeholder={t('Default')} spellCheck={false} dir="ltr" aria-invalid={!uaOk || undefined} aria-describedby="sub-ua-note" />
              </label>
              <p id="sub-ua-note" className={`link-seen${uaOk ? '' : ' no'}`}>
                {uaOk ? t("Some providers send a different list to each app. Leave it empty to send TunRay's own.") : t('A User-Agent can have up to 200 plain characters: English letters, digits, spaces and punctuation')}
              </p>
              <label className="sub-device">
                {t('Send a device id')}
                <Switch checked={cur.device} onCheckedChange={(device) => setDraft({ ...cur, device, error: undefined })} aria-describedby="sub-device-note" />
              </label>
              <p id="sub-device-note" className="link-seen">
                {t('For providers that limit the number of devices. The id is a random value made on this PC for this provider only.')}
              </p>
              <label>
                {t('Only keep servers whose name matches')}
                <input value={cur.filter} onChange={(e) => setDraft({ ...cur, filter: e.target.value, error: undefined })} placeholder="Germany|NL" spellCheck={false} dir="ltr" aria-invalid={(seen && 'bad' in seen) || undefined} aria-describedby="sub-filter-note" />
              </label>
              <p id="sub-filter-note" className={`link-seen${seen && 'bad' in seen ? ' no' : ''}`} aria-live="polite">
                {seen && 'bad' in seen
                  ? t("That name filter isn't a pattern TunRay can read")
                  : !seen || !names.length
                    ? t('A regular expression, case ignored. Start it with ! to drop the servers that match instead. Leave it empty to keep them all.')
                    : t('Keeps {kept} of the {total} servers in your list now.', { kept: seen.kept, total: names.length })}
              </p>
              <div className="auth-field">
                <span id="sub-entry">{t('Entry server')}</span>
                <Picker
                  aria-labelledby="sub-entry"
                  aria-describedby="sub-entry-note"
                  value={cur.entry}
                  onChange={(entry) => setDraft({ ...cur, entry, error: undefined })}
                  items={[
                    { value: '', label: t('None: connect to its servers directly') },
                    ...(cur.entry && !choices.some((s) => s.id === cur.entry) ? [{ value: cur.entry, label: t('A server that is no longer in your list') }] : []),
                    ...choices.map((s) => ({ value: s.id, label: s.name, hint: [s.group, s.protocol].filter(Boolean).join(' · '), meta: s.real?.result === 'ok' ? ms(s.real.ms) : s.real?.result === 'failed' ? <i>{t('failed')}</i> : undefined })),
                  ]}
                />
              </div>
              <p id="sub-entry-note" className="link-seen">
                {t("Its servers are reached through this server, for servers that are blocked where you are. Pick a WARP server for providers that turn away addresses from your country. Some apps call it the previous proxy.")}
              </p>
            </div>
            {cur.error && (
              <p className="auth-err" role="alert">
                {cur.error}
              </p>
            )}
            <div className="add-foot">
              <button type="button" className="btn ghost" onClick={close}>
                {t('Cancel')}
              </button>
              <button type="submit" className="btn primary" disabled={!changed || !uaOk || saving}>
                {saving && <Loader2 size={14} className="animate-spin" aria-hidden />}
                {t('Save and update')}
              </button>
            </div>
          </form>
        )}
      </DialogContent>
    </Dialog>
  )
}
