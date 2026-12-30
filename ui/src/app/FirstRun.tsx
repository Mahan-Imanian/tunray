// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useRef, useState } from 'react'
import { CheckCircle2, ChevronRight, CircleAlert, ClipboardPaste, Cloud, Database, FileUp, Loader2 } from 'lucide-react'
import type { Source } from './AddDialog'
import { t } from './i18n'
import { describe, imageOf, sourceFor } from './importing'
import type { DetectedApp, ImportSource, Request } from './types'
import { linkCountries } from './world'
import { WorldMap } from './WorldMap'

/** What Servers shows until there is a server: one field that takes anything, and the other ways below it. */
export function FirstRun({ home, call, onImport, onImage, onPick }: { home: string | null; call: <T>(req: Request, opts?: { quiet?: boolean }) => Promise<T>; onImport: (s: ImportSource) => Promise<boolean>; onImage: (image: Blob) => void; onPick: (source: Source) => void }) {
  const field = useRef<HTMLTextAreaElement>(null)
  const [text, setText] = useState('')
  const [hint, setHint] = useState('')
  const [busy, setBusy] = useState(false)
  const [app, setApp] = useState<DetectedApp | null>(null)

  useEffect(() => {
    let on = true
    call<DetectedApp[]>({ type: 'detect_apps' }, { quiet: true })
      .then((list) => on && setApp(list.filter((a) => !a.note && a.profiles > 0).sort((a, b) => b.profiles - a.profiles)[0] ?? null))
      .catch(() => {})
    return () => {
      on = false
    }
  }, [call])

  const seen = describe(text)
  const src = seen?.ok ? sourceFor(text) : null
  const add = async (s: ImportSource) => {
    if (busy) return
    setBusy(true)
    if (await onImport(s)) setText('')
    setBusy(false)
  }
  // A long paste leaves the caret at its end, which hides where the links begin.
  const top = () => field.current?.scrollTo(0, 0)
  const paste = async () => {
    try {
      const clip = (await navigator.clipboard.readText()).trim()
      setText(clip)
      setHint(clip ? '' : t('There is no text on the clipboard. For a QR code screenshot, press Ctrl V.'))
    } catch {
      setHint(t('Press Ctrl V to paste.'))
    }
    field.current?.focus()
    requestAnimationFrame(top)
  }
  const label = src?.from === 'url' ? t('Add subscription') : seen?.links === 1 ? t('Add 1 server') : seen?.links ? t('Add {n} servers', { n: seen.links }) : t('Add servers')

  const other = (id: Source, Icon: typeof Cloud, title: string, detail: string, onClick = () => onPick(id)) => (
    <button type="button" className="fr-way" disabled={busy} onClick={onClick}>
      <Icon size={20} aria-hidden />
      <span>
        <b>{title}</b>
        <small>{detail}</small>
      </span>
      <ChevronRight size={18} className="go" aria-hidden />
    </button>
  )

  return (
    <div className="fr">
      <div className="fr-in">
        <div className="fr-side">
          <div className="fr-col">
            <h2>{t('Bring your servers')}</h2>
            <p>{t('Paste a link or a subscription address from your provider.')}</p>
            <div className={`fr-field${text ? ' filled' : ''}`}>
              <textarea
                ref={field}
                rows={1}
                value={text}
                placeholder={t('Paste a link or address')}
                aria-label={t('Links or subscription address')}
                aria-describedby="fr-seen"
                spellCheck={false}
                dir={text ? 'ltr' : undefined}
                onChange={(e) => {
                  if (e.target.value.length > text.length + 8) requestAnimationFrame(top)
                  setText(e.target.value)
                  setHint('')
                }}
                onPaste={(e) => {
                  const image = e.clipboardData.getData('text').trim() ? null : imageOf(e.clipboardData.items)
                  if (image) onImage(image)
                }}
                onKeyDown={(e) => {
                  if (e.key !== 'Enter' || e.shiftKey || !src) return
                  e.preventDefault()
                  void add(src)
                }}
              />
              {text.trim() ? (
                <button type="button" className="btn primary" disabled={!src || busy} onClick={() => src && void add(src)}>
                  {busy && <Loader2 size={15} className="animate-spin" aria-hidden />}
                  {label}
                </button>
              ) : (
                <button type="button" className="btn primary" onClick={() => void paste()}>
                  <ClipboardPaste size={15} aria-hidden />
                  {t('Paste')}
                </button>
              )}
            </div>
            <div id="fr-seen" className={`fr-seen${seen ? (seen.ok ? ' ok' : ' no') : ''}`} aria-live="polite">
              {seen && (seen.ok ? <CheckCircle2 size={14} aria-hidden /> : <CircleAlert size={14} aria-hidden />)}
              {(seen?.label ?? (hint || t('Subscriptions, share links, Clash and sing-box configs all work.'))).split(' · ').map((part) => (
                <span key={part}>{part}</span>
              ))}
            </div>
            <div className="fr-ways">
              {other('warp', Cloud, t('No servers yet?'), t('Cloudflare WARP is free. TunRay finds what works on your internet.'))}
              {app
                ? other('apps', Database, t('Import from {name}', { name: app.name }), t('{n} servers found on this PC', { n: app.profiles }), () => void add({ from: 'app', app: app.app, path: app.path }))
                : other('apps', Database, t('Import from another app'), t('v2rayN, NekoRay or Throne'))}
              {other('file', FileUp, t('File, QR code or your phone'), t('An .ovpn or .json file, or a picture of the code'))}
            </div>
          </div>
        </div>
        <WorldMap home={home} to={linkCountries(text).slice(0, 8)} />
      </div>
    </div>
  )
}
