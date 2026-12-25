// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useRef, useState } from 'react'
import { toast } from 'sonner'
import { FileDown, FileUp, Loader2 } from 'lucide-react'
import { Switch } from '@/components/ui/switch'
import { Choice } from '../controls'
import { revealReport } from '../backend'
import { base64Of } from '../importing'
import { isKnown, known, t } from '../i18n'
import { engineText, notify } from '../notify'
import type { RestoreMode, RestoreReport } from '../types'
import type { PageCtx } from './common'

const SWITCH_CLS = 'data-checked:bg-[var(--accent)]'
// The engine refuses more. Checked here too, so a wrong pick isn't read and sent first.
const MAX_BYTES = 20 * 1024 * 1024

/** Engine sentences about backups that carry a name or a reason, matched by shape so they show in the current language. */
const SHAPES: [RegExp, string][] = [
  [/^(?<name>.+): its User-Agent couldn't be used, so TunRay's own is sent\.$/s, "{name}: its User-Agent couldn't be used, so TunRay's own is sent."],
  [/^(?<name>.+): its name filter couldn't be read, so all its servers are kept\.$/s, "{name}: its name filter couldn't be read, so all its servers are kept."],
  [/^(?<file>\S+) couldn't be saved, so what was restored into it lasts only until TunRay closes\.$/, "{file} couldn't be saved, so what was restored into it lasts only until TunRay closes."],
  [/^(?<file>\S+) couldn't be read when TunRay started, so a backup now would miss what's in it\. Fix or remove the file and restart TunRay first$/, "{file} couldn't be read when TunRay started, so a backup now would miss what's in it. Fix or remove the file and restart TunRay first"],
  [/^Your current list couldn't be saved first, so nothing was replaced: (?<reason>.+)$/s, "Your current list couldn't be saved first, so nothing was replaced: {reason}"],
  [/^The restored settings couldn't be applied: (?<reason>.+)$/s, "The restored settings couldn't be applied: {reason}"],
  [/^The settings in this backup can't be used: (?<reason>.+)$/s, "The settings in this backup can't be used: {reason}"],
]

function backupText(text: string): string | null {
  for (const [re, key] of SHAPES) {
    const g = re.exec(text)?.groups
    if (g) return t(key, { ...g, ...(g.reason ? { reason: known(g.reason) } : {}) })
  }
  return isKnown(text) ? known(text) : null
}

function failed(e: unknown, title: string) {
  const s = String(e).trim()
  const lead = backupText(s)
  notify('error', title, lead ? { lead } : engineText(s))
}

function summary(r: RestoreReport) {
  const parts = [t('{servers} servers, {subs} subscriptions and {rules} rules added', { servers: r.servers_added, subs: r.subs_added, rules: r.rules_added })]
  if (r.duplicates) parts.push(t('{n} were already there', { n: r.duplicates }))
  if (r.skipped) parts.push(t("{n} couldn't be read", { n: r.skipped }))
  if (r.settings) parts.push(t('Settings restored'))
  if (r.need_sign_in) parts.push(t('{n} OpenVPN servers need their username and password again', { n: r.need_sign_in }))
  if (r.kept) parts.push(t('Your old list is saved as {file}', { file: r.kept }))
  return [...parts, ...r.notes.map((n) => backupText(n) ?? n)].join(' · ')
}

/** Save everything to one file, or bring a file back by adding to the list or replacing it. */
export function BackupRows({ ctx, onRestored }: { ctx: PageCtx; onRestored: () => void }) {
  const [mode, setMode] = useState<RestoreMode>('merge')
  const [withSettings, setWithSettings] = useState(false)
  const [busy, setBusy] = useState<'save' | 'restore' | null>(null)
  // A Replace waits for a yes, with the file already read.
  const [pending, setPending] = useState<{ name: string; base64: string } | null>(null)
  const picker = useRef<HTMLInputElement>(null)
  const disabled = ctx.engineDown || busy != null

  const save = async () => {
    setBusy('save')
    try {
      const r = await ctx.call<{ path: string }>({ type: 'save_backup' }, { quiet: true })
      revealReport(r.path)
      toast(t('Backup saved'), { description: r.path.split(/[\\/]/).pop(), duration: 2400 })
    } catch (e) {
      failed(e, t("Couldn't save the backup"))
    } finally {
      setBusy(null)
    }
  }

  const restore = async (base64: string, how: RestoreMode) => {
    setPending(null)
    setBusy('restore')
    try {
      const r = await ctx.call<RestoreReport>({ type: 'restore_backup', base64, mode: how, settings: withSettings }, { quiet: true })
      onRestored()
      toast.success(t('Backup restored'), { description: summary(r), duration: 8000 })
    } catch (e) {
      failed(e, t("Couldn't restore the backup"))
    } finally {
      setBusy(null)
    }
  }

  const picked = async (file: File | undefined) => {
    if (!file) return
    if (file.size > MAX_BYTES) return failed('This file is too large to be a TunRay backup', t("Couldn't restore the backup"))
    const base64 = await base64Of(file)
    if (mode === 'replace') setPending({ name: file.name, base64 })
    else void restore(base64, 'merge')
  }

  return (
    <div className="srows">
      <div className="srow">
        <span>
          <b>{t('Save a backup')}</b>
          <small>{t("Your servers, subscriptions, rules and settings in one file in your Downloads folder. It holds your servers' passwords and keys in plain text, like share links, so keep it private. OpenVPN passwords and the local-port password are left out.")}</small>
        </span>
        <button className="btn ghost wrap" disabled={disabled} onClick={() => void save()}>
          {busy === 'save' ? <Loader2 size={14} className="animate-spin" aria-hidden /> : <FileDown size={14} aria-hidden />}
          {busy === 'save' ? t('Saving…') : t('Save a backup')}
        </button>
      </div>
      <div className="srow">
        <span>
          <b>{t('When restoring')}</b>
          <small>{mode === 'merge' ? t("Add brings in the servers, subscriptions and rules you don't have yet, and keeps everything else.") : t('Replace swaps your servers, subscriptions and rules for the ones in the file, and disconnects you first.')}</small>
        </span>
        <Choice
          label={t('When restoring')}
          value={mode}
          disabled={disabled}
          onChange={(v) => {
            setMode(v)
            setPending(null)
          }}
          items={[
            { value: 'merge', label: t('Add') },
            { value: 'replace', label: t('Replace') },
          ]}
        />
      </div>
      <label className="srow">
        <span>
          <b>{t('Also restore settings')}</b>
          <small>{t('Ports, tests, censorship and the other settings come from the file too. The connection mode stays as it is.')}</small>
        </span>
        <Switch checked={withSettings} disabled={disabled} onCheckedChange={setWithSettings} aria-label={t('Also restore settings')} className={SWITCH_CLS} />
      </label>
      <div className="srow">
        <span>
          <b>{t('Restore from a file')}</b>
          <small>{t('A file saved with Save a backup, from this PC or another one.')}</small>
        </span>
        <button className="btn ghost wrap" disabled={disabled} onClick={() => picker.current?.click()}>
          {busy === 'restore' ? <Loader2 size={14} className="animate-spin" aria-hidden /> : <FileUp size={14} aria-hidden />}
          {busy === 'restore' ? t('Restoring…') : t('Restore from a file…')}
        </button>
        <input
          ref={picker}
          type="file"
          accept=".json,application/json"
          hidden
          onChange={(e) => {
            const f = e.target.files?.[0]
            e.target.value = ''
            void picked(f)
          }}
        />
      </div>
      {pending && (
        <div className="srow col backup-confirm" role="alertdialog" aria-labelledby="backup-confirm-q">
          <span>
            <b id="backup-confirm-q">{t('Replace your list with {file}?', { file: pending.name })}</b>
            <small>{t('Your servers, subscriptions and rules are swapped for the ones in the file. Your current list is saved as a backup in Downloads first, so you can restore it.')}</small>
          </span>
          <div className="backup-confirm-btns">
            <button className="btn ghost" autoFocus onClick={() => setPending(null)}>
              {t('Cancel')}
            </button>
            <button className="btn primary" onClick={() => void restore(pending.base64, 'replace')}>
              {t('Replace')}
            </button>
          </div>
        </div>
      )}
    </div>
  )
}
