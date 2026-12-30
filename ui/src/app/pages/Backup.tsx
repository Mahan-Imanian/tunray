// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useMemo, useRef, useState, type DragEvent, type ReactNode } from 'react'
import { toast } from 'sonner'
import { Loader2 } from 'lucide-react'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { Choice } from '../controls'
import { countriesIn } from '../country'
import { FlagIcon } from '../Flag'
import { revealReport } from '../backend'
import { base64Of } from '../importing'
import { getLang, isKnown, known, t } from '../i18n'
import { engineText, notify } from '../notify'
import type { RestoreMode, RestoreReport } from '../types'
import { useDark } from '../theme'
import type { PageCtx } from './common'
import { Toggle } from './SettingsParts'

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

type Holds = { servers: string[]; subs: number; rules: number }
type Read = Holds & { file: string; base64: string; created: number | null; settings: boolean }

/** What a backup says it holds. The engine checks every entry when it restores. */
function readBackup(file: string, text: string): Omit<Read, 'base64'> {
  const none = "This file isn't a TunRay backup"
  let b: Record<string, unknown>
  try {
    b = JSON.parse(text)
  } catch {
    throw none
  }
  if (b?.format !== 'tunray-backup' || typeof b.version !== 'number') throw none
  if (b.version > 1) throw 'This backup was saved by a newer TunRay. Update TunRay, then restore it'
  const list = (v: unknown) => (Array.isArray(v) ? v : [])
  return {
    file,
    created: typeof b.created === 'number' ? b.created : null,
    servers: list(b.profiles).map((p) => String(p?.name ?? '')),
    subs: list(b.subs).length,
    rules: list((b.rules as { rules?: unknown } | undefined)?.rules).length,
    settings: typeof b.settings === 'object' && b.settings !== null,
  }
}

/** The countries of these servers, the most common first. */
function Flags({ names }: { names: string[] }) {
  const codes = useMemo(() => countriesIn(names).slice(0, 5).map(([c]) => c), [names])
  return (
    <span className="bk-flags" aria-hidden>
      {codes.map((c) => (
        <FlagIcon key={c} country={c} />
      ))}
    </span>
  )
}

/** Save everything to one file, or bring a file back after showing what it holds. */
export function BackupPanel({ ctx, rules, onRestored }: { ctx: PageCtx; rules: number; onRestored: () => void }) {
  const dark = useDark()
  const names = useMemo(() => ctx.servers.map((s) => s.name), [ctx.servers])
  const now: Holds = { servers: names, subs: ctx.snap?.subs?.length ?? 0, rules }
  const [mode, setMode] = useState<RestoreMode>('merge')
  const [withSettings, setWithSettings] = useState(false)
  const [over, setOver] = useState(false)
  const [busy, setBusy] = useState<'save' | 'restore' | null>(null)
  // The file stays here while its window closes, so the window doesn't empty first.
  const [read, setRead] = useState<Read | null>(null)
  const [asking, setAsking] = useState(false)
  const picker = useRef<HTMLInputElement>(null)
  // While busy the buttons only look disabled, so the keyboard keeps its place.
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

  const restore = async () => {
    if (!read) return
    setAsking(false)
    setBusy('restore')
    try {
      const r = await ctx.call<RestoreReport>({ type: 'restore_backup', base64: read.base64, mode, settings: read.settings && withSettings }, { quiet: true })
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
    try {
      setRead({ ...readBackup(file.name, await file.text()), base64: await base64Of(file) })
    } catch (e) {
      return failed(e, t("Couldn't restore the backup"))
    }
    setMode('merge')
    setWithSettings(false)
    setAsking(true)
  }

  const rows: [string, ReactNode][] = [
    [
      t('Servers'),
      <>
        <Flags names={names} />
        {names.length}
      </>,
    ],
    ...(now.subs ? [[t('Subscriptions'), now.subs] as [string, ReactNode]] : []),
    ...(now.rules ? [[t('Rules'), now.rules] as [string, ReactNode]] : []),
    [t('Settings'), t('Included')],
  ]
  const holdsFiles = (e: DragEvent) => e.dataTransfer.types.includes('Files')

  return (
    <>
      <div
        className={over ? 'bk-all over' : 'bk-all'}
        onDragOver={(e) => {
          if (!holdsFiles(e)) return
          e.preventDefault()
          setOver(!disabled)
        }}
        onDragLeave={(e) => !e.currentTarget.contains(e.relatedTarget as Node | null) && setOver(false)}
        onDrop={(e) => {
          setOver(false)
          if (!holdsFiles(e)) return
          e.preventDefault()
          const files = [...e.dataTransfer.files]
          if (!disabled) void picked(files.find((f) => /\.json$/i.test(f.name)) ?? files[0])
        }}
      >
      <div className="bk" id="set-backup">
        <div className="bk-stage">
          <dl className="bk-paper">
            <div className="bk-name" dir="ltr">
              tunray-backup
            </div>
            {rows.map(([name, value]) => (
              <div key={name}>
                <dt>{name}</dt>
                <dd>{value}</dd>
              </div>
            ))}
          </dl>
        </div>
        <div className="bk-save">
          <p>{t("Saved as one file in your Downloads folder. It holds your servers' passwords and keys, so keep it private. OpenVPN passwords and the local-port password are left out.")}</p>
          <button type="button" className="btn primary" disabled={ctx.engineDown} aria-disabled={busy != null || undefined} onClick={() => !disabled && void save()}>
            {busy === 'save' && <Loader2 size={14} className="animate-spin" aria-hidden />}
            {busy === 'save' ? t('Saving…') : t('Save a backup')}
          </button>
        </div>
      </div>
      <div className="bk-drop" id="set-restore">
        <span>{t('Have a backup? Drop the file here. You see what it holds before anything changes.')}</span>
        <button type="button" className="btn ghost" disabled={ctx.engineDown} aria-disabled={busy != null || undefined} onClick={() => !disabled && picker.current?.click()}>
          {busy === 'restore' && <Loader2 size={14} className="animate-spin" aria-hidden />}
          {busy === 'restore' ? t('Restoring…') : t('Choose a file…')}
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
      </div>
      <Dialog open={asking} onOpenChange={setAsking}>
        <DialogContent className={`hy-dlg bk-dlg${dark}`}>
          <DialogTitle>{t('Restore this backup?')}</DialogTitle>
          {read && (
            <>
              <p className="bk-file">
                <bdi>{read.file}</bdi>
                {read.created && <span>{t('Saved {when}', { when: new Date(read.created).toLocaleString(getLang() + '-u-nu-latn', { dateStyle: 'long', timeStyle: 'short' }) })}</span>}
              </p>
              <table className="bk-table">
                <thead>
                  <tr>
                    <td />
                    <th scope="col">{t('In the file')}</th>
                    <th scope="col">{t('You have now')}</th>
                  </tr>
                </thead>
                <tbody>
                  {(
                    [
                      [t('Servers'), read.servers.length, now.servers.length],
                      [t('Subscriptions'), read.subs, now.subs],
                      [t('Rules'), read.rules, now.rules],
                    ] as const
                  ).map(([name, a, b]) => (
                    <tr key={name}>
                      <th scope="row">{name}</th>
                      <td>{a}</td>
                      <td>{b}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <Choice
                full
                label={t('When restoring')}
                value={mode}
                onChange={setMode}
                items={[
                  { value: 'merge', label: t('Add to my list') },
                  { value: 'replace', label: t('Replace my list') },
                ]}
              />
              <p className="bk-how">{mode === 'merge' ? t('Brings in what you don\'t have yet and keeps everything else.') : t('Swaps your list for the one in the file and disconnects you. Your current list is saved in Downloads first.')}</p>
              {read.settings && <Toggle title={t('Also restore settings')} desc={t('Ports, tests, censorship and the other settings come from the file too. The connection mode stays as it is.')} checked={withSettings} onChange={setWithSettings} />}
              <div className="bk-foot">
                <button type="button" className="btn ghost" onClick={() => setAsking(false)}>
                  {t('Cancel')}
                </button>
                <button type="button" className="btn primary" onClick={() => void restore()}>
                  {mode === 'merge' ? t('Add') : t('Replace')}
                </button>
              </div>
            </>
          )}
        </DialogContent>
      </Dialog>
    </>
  )
}
