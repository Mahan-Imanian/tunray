// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useRef, useState, type KeyboardEvent } from 'react'
import { CheckCircle2, CircleAlert, ClipboardPaste, Database, FileUp, ImageUp, Loader2, QrCode, Smartphone, X } from 'lucide-react'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { t } from './i18n'
import { imageOf, importable, sourceFor } from './importing'
import type { DetectedApp, ImportSource, Request } from './types'
import { useDark } from './theme'

export type Source = 'paste' | 'file' | 'qr' | 'apps' | 'phone'

const PROTOCOL: Record<string, string> = { vless: 'VLESS', vmess: 'VMess', trojan: 'Trojan', ss: 'Shadowsocks', hy2: 'Hysteria2', hysteria2: 'Hysteria2', wireguard: 'WireGuard', wg: 'WireGuard' }

function describe(text: string): { ok: boolean; label: string; links?: number } | null {
  const s = text.trim()
  if (!s) return null
  if (/^https?:\/\/\S+$/i.test(s)) return { ok: true, label: t('A subscription address. It updates by itself from now on.') }
  if (/^\s*proxies\s*:/m.test(s)) return { ok: true, label: t('A Clash config') }
  if (/"outbounds"\s*:/.test(s)) return { ok: true, label: t('A sing-box config') }
  if (/^\s*remote\s+\S+/m.test(s) && (/^\s*client\s*$/m.test(s) || /<ca>/.test(s)) && !s.includes('://')) return { ok: true, label: t('An OpenVPN config. It runs in VPN mode.'), links: 1 }
  const counts = new Map<string, number>()
  for (const m of s.matchAll(/(^|\s)([a-z][a-z0-9+]{1,15}):\/\//gim)) {
    const k = m[2].toLowerCase()
    counts.set(k, (counts.get(k) ?? 0) + 1)
  }
  const total = [...counts.values()].reduce((a, b) => a + b, 0)
  if (total) {
    const kinds = [...counts.entries()].map(([k, n]) => `${PROTOCOL[k] ?? k} ${n}`).join(' · ')
    return { ok: true, label: `${total === 1 ? t('1 link') : t('{n} links', { n: total })} · ${kinds}`, links: total }
  }
  if (/^[A-Za-z0-9+/=_\-\s]{40,}$/.test(s)) return { ok: true, label: t('A base64 server list') }
  return { ok: false, label: t("This doesn't look like server links yet.") }
}

const FORMATS = ['vless://', 'vmess://', 'trojan://', 'ss://', 'hy2://', 'https://', 'base64', 'Clash', 'sing-box', '.ovpn']

const SOURCES = (): [Source, typeof QrCode, string, string][] => [
  ['paste', ClipboardPaste, t('Links or subscription'), t('Share links, a subscription or a config')],
  ['file', FileUp, t('Config file'), t('An OpenVPN .ovpn file')],
  ['qr', QrCode, t('QR code'), t('A screenshot or a photo')],
  ['apps', Database, t('Another app'), t('v2rayN, NekoRay or Throne')],
  ['phone', Smartphone, t('Your phone'), t('v2rayNG, Hiddify or NekoBox')],
]

export function AddDialog({
  open,
  onOpenChange,
  onImport,
  onFiles,
  demo,
  call,
  initialSource,
}: {
  open: boolean
  onOpenChange: (v: boolean) => void
  onImport: (s: ImportSource) => Promise<boolean>
  onFiles: (files: Blob[]) => Promise<boolean>
  demo: boolean
  call: <T>(req: Request, opts?: { quiet?: boolean }) => Promise<T>
  /** The tab to open on, when the dialog was opened for one way of adding. */
  initialSource?: Source
}) {
  const dark = useDark()
  const [source, setSource] = useState<Source>('paste')
  const [wasOpen, setWasOpen] = useState(open)
  if (open !== wasOpen) {
    setWasOpen(open)
    if (open && initialSource) setSource(initialSource)
  }
  const [text, setText] = useState('')
  const [busy, setBusy] = useState(false)
  const [dragging, setDragging] = useState(false)
  const [dragMany, setDragMany] = useState(false)
  const [apps, setApps] = useState<DetectedApp[] | null>(null)
  const [clipHint, setClipHint] = useState('')
  const fileRef = useRef<HTMLInputElement>(null)
  const configRef = useRef<HTMLInputElement>(null)
  const textRef = useRef<HTMLTextAreaElement>(null)
  const tabRefs = useRef<(HTMLButtonElement | null)[]>([])

  useEffect(() => {
    if (!open) return
    call<DetectedApp[]>({ type: 'detect_apps' }, { quiet: true })
      .then((list) => setApps(list.filter((a) => !a.note && a.profiles > 0)))
      .catch(() => setApps([]))
  }, [open, call])

  const finish = (ok: boolean) => {
    setBusy(false)
    if (ok) {
      setText('')
      onOpenChange(false)
    }
  }
  const fromFiles = async (files: Blob[]) => {
    if (!files.length || busy) return
    setBusy(true)
    finish(await onFiles(files))
  }
  const fromImage = (img: Blob | null | undefined) => fromFiles(img ? [img] : [])
  const submit = async (s: ImportSource) => {
    if (busy) return
    setBusy(true)
    finish(await onImport(s))
  }

  const seen = describe(text)
  const src = seen?.ok ? sourceFor(text) : null
  const addLabel = src?.from === 'url' ? t('Add subscription') : seen?.links === 1 ? t('Add 1 server') : seen?.links ? t('Add {n} servers', { n: seen.links }) : t('Add servers')
  // Reading the clipboard can be refused, but Ctrl V always works, so the hint points there.
  const pasteClipboard = async () => {
    try {
      const clip = (await navigator.clipboard.readText()).trim()
      if (clip) {
        setText(clip)
        setClipHint('')
      } else setClipHint(t('There is no text on the clipboard. For a QR code screenshot, press Ctrl V.'))
    } catch {
      setClipHint(t('Press Ctrl V to paste.'))
    }
    requestAnimationFrame(() => textRef.current?.focus())
  }
  const sources = SOURCES()
  const appCount = apps?.length ?? 0

  const onRailKey = (e: KeyboardEvent, i: number) => {
    const step = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0
    if (!step && e.key !== 'Home' && e.key !== 'End') return
    e.preventDefault()
    const next = e.key === 'Home' ? 0 : e.key === 'End' ? sources.length - 1 : (i + step + sources.length) % sources.length
    setSource(sources[next][0])
    tabRefs.current[next]?.focus()
  }

  const openImage = (
    <>
      <button className="btn ghost" disabled={busy} onClick={() => fileRef.current?.click()}>
        <ImageUp size={15} aria-hidden />
        {t('Open image')}
      </button>
      <input
        ref={fileRef}
        type="file"
        accept="image/png,image/jpeg,image/webp,image/bmp,image/gif"
        multiple
        hidden
        onChange={(e) => {
          const files = [...(e.target.files ?? [])]
          e.target.value = ''
          void fromFiles(files)
        }}
      />
    </>
  )

  return (
    <Dialog
      open={open}
      onOpenChange={(o) => {
        if (!o) setApps(null)
        onOpenChange(o)
      }}
    >
      <DialogContent
        className={`hy-dlg add-dlg${dark}${dragging ? ' dropping' : ''}`}
        onDragOver={(e) => {
          const files = [...e.dataTransfer.items].filter((i) => i.kind === 'file')
          if (!files.length) return
          e.preventDefault()
          e.dataTransfer.dropEffect = 'copy'
          if (!dragging) {
            setDragging(true)
            setDragMany(files.length > 1)
            const want: Source = files.some((i) => i.type.startsWith('image/')) ? 'qr' : 'file'
            if (source !== want) setSource(want)
          }
        }}
        onDragLeave={(e) => {
          if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDragging(false)
        }}
        onDrop={(e) => {
          setDragging(false)
          const { configs, images } = importable(e.dataTransfer.files)
          if (!configs.length && !images.length) return
          e.preventDefault()
          void fromFiles([...configs, ...images])
        }}
        onPaste={(e) => {
          // Ctrl V works on every source. An image is read as a QR code, text lands in the paste box.
          const pasted = e.clipboardData.getData('text')
          const img = pasted.trim() ? null : imageOf(e.clipboardData.items)
          if (img) {
            e.preventDefault()
            void fromImage(img)
          } else if (pasted.trim() && e.target !== textRef.current) {
            e.preventDefault()
            setSource('paste')
            setText((v) => (v.trim() ? `${v.trimEnd()}\n${pasted}` : pasted))
            requestAnimationFrame(() => textRef.current?.focus())
          }
        }}
      >
        <div className="add-head">
          <DialogTitle>{t('Add servers')}</DialogTitle>
          <DialogDescription>{t('Links, a subscription, a QR code or another app. Ctrl V works anywhere here.')}</DialogDescription>
        </div>
        <div className="add-body">
          <div className="add-rail" role="tablist" aria-orientation="vertical" aria-label={t('Where your servers are')}>
            {sources.map(([id, Icon, title, detail], i) => (
              <button
                key={id}
                ref={(el) => {
                  tabRefs.current[i] = el
                }}
                role="tab"
                id={`add-tab-${id}`}
                aria-selected={source === id}
                aria-controls={`add-panel-${id}`}
                tabIndex={source === id ? 0 : -1}
                className="add-src"
                onClick={() => setSource(id)}
                onKeyDown={(e) => onRailKey(e, i)}
              >
                <span className="add-src-ico" aria-hidden>
                  <Icon size={16} />
                </span>
                <span className="add-src-t">
                  <b>
                    {title}
                    {id === 'apps' && appCount > 0 && <span className="add-badge">{appCount}</span>}
                  </b>
                  <small>{detail}</small>
                </span>
              </button>
            ))}
          </div>

          <div className="add-panel" role="tabpanel" id={`add-panel-${source}`} aria-labelledby={`add-tab-${source}`}>
            {source === 'paste' && (
              <>
                <div className={`add-editor${text ? ' filled' : ''}`}>
                  <textarea
                    ref={textRef}
                    autoFocus
                    value={text}
                    onChange={(e) => {
                      setText(e.target.value)
                      setClipHint('')
                    }}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter' && (e.ctrlKey || e.metaKey) && src) void submit(src)
                    }}
                    aria-label={t('Links or subscription address')}
                    aria-describedby="add-seen"
                    spellCheck={false}
                  />
                  {!text && (
                    <div className="add-empty" onClick={() => textRef.current?.focus()}>
                      <span className="add-empty-ico" aria-hidden>
                        <ClipboardPaste size={20} />
                      </span>
                      <b>{t('Paste links or a subscription address')}</b>
                      <span className="add-formats" aria-label={t('Supported formats')}>
                        {FORMATS.map((x) => (
                          <code key={x}>{x}</code>
                        ))}
                      </span>
                      <button
                        className="btn tonal"
                        onClick={(e) => {
                          e.stopPropagation()
                          void pasteClipboard()
                        }}
                      >
                        <ClipboardPaste size={14} aria-hidden />
                        {t('Paste from clipboard')}
                      </button>
                      <small aria-live="polite">{clipHint || t('Or press Ctrl V, or type them in.')}</small>
                    </div>
                  )}
                </div>
                <div className="add-foot">
                  <span id="add-seen" className={`add-seen${seen ? (seen.ok ? ' ok' : ' no') : ''}`} aria-live="polite">
                    {seen && (seen.ok ? <CheckCircle2 size={14} aria-hidden /> : <CircleAlert size={14} aria-hidden />)}
                    {seen ? seen.label : t('One link per line, or a whole subscription.')}
                  </span>
                  {text && (
                    <button className="btn ghost" onClick={() => setText('')}>
                      <X size={14} aria-hidden />
                      {t('Clear')}
                    </button>
                  )}
                  <button className="btn primary" disabled={!src || busy} onClick={() => src && void submit(src)} aria-keyshortcuts="Control+Enter">
                    {busy && <Loader2 size={14} className="animate-spin" aria-hidden />}
                    {addLabel}
                  </button>
                </div>
              </>
            )}

            {source === 'file' && (
              <div className="add-drop">
                <FileUp size={34} aria-hidden />
                <b>{busy ? t('Reading the file…') : dragging ? (dragMany ? t('Release to add them') : t('Release to add it')) : t('Drop one or more .ovpn files here')}</b>
                <span className="add-file-note">{t('OpenVPN servers run in VPN mode only. Options that run programs or write files are removed for safety, and TunRay lists them.')}</span>
                <button className="btn ghost" disabled={busy} onClick={() => configRef.current?.click()}>
                  <FileUp size={15} aria-hidden />
                  {t('Open files')}
                </button>
                <input
                  ref={configRef}
                  type="file"
                  accept=".ovpn,.conf,.txt"
                  multiple
                  hidden
                  onChange={(e) => {
                    const files = [...(e.target.files ?? [])]
                    e.target.value = ''
                    void fromFiles(files)
                  }}
                />
              </div>
            )}

            {source === 'qr' && (
              <div className="add-drop">
                <QrCode size={34} aria-hidden />
                <b>{busy ? t('Reading the QR code…') : dragging ? t('Release to read the code') : t('Drop a screenshot or photo of the code here')}</b>
                <span>{t('Or paste it with Ctrl V. Several codes in one image all come in.')}</span>
                {openImage}
                <small>{t('Windows: press Win Shift S, select the code, then Ctrl V here.')}</small>
              </div>
            )}

            {source === 'apps' && (
              <div className="add-apps">
                {apps == null ? (
                  <div className="apps-empty">
                    <Loader2 size={14} className="animate-spin" aria-hidden /> {t('Looking for other apps…')}
                  </div>
                ) : apps.length === 0 ? (
                  <div className="add-none">
                    <Database size={22} aria-hidden />
                    <b>{demo ? t('Works in the desktop app') : t('No servers to bring over from v2rayN or NekoRay on this PC.')}</b>
                    <span>{t('If the other app is on a phone, use Your phone instead.')}</span>
                  </div>
                ) : (
                  <ul className="apps-list">
                    {apps.map((a) => (
                      <li key={a.app + a.path}>
                        <Database size={16} aria-hidden />
                        <span className="apps-who">
                          <b>{a.name}</b>
                          <small title={a.path}>{t('{n} servers', { n: a.profiles })} · {a.path}</small>
                        </span>
                        <button className="btn primary" disabled={busy} onClick={() => void submit({ from: 'app', app: a.app, path: a.path })}>
                          {t('Import {n}', { n: a.profiles })}
                        </button>
                      </li>
                    ))}
                  </ul>
                )}
                <p className="add-note">{t('The other app is only read, never changed. Its subscriptions come along and keep updating here.')}</p>
              </div>
            )}

            {source === 'phone' && (
              <div className="add-phone">
                <ol>
                  <li>
                    <b>{t('On the phone, share your servers')}</b>
                    <span>{t('In v2rayNG, Hiddify or NekoBox, open a server or group and choose Share, then QR code. Or export them to the clipboard as links.')}</span>
                  </li>
                  <li>
                    <b>{t('Send them to this PC')}</b>
                    <span>{t('Take a screenshot of the QR code, or send the copied links, through any messenger or email you use on both.')}</span>
                  </li>
                  <li>
                    <b>{t('Bring them in here')}</b>
                    <span>{t('Drop the screenshot on this window, open it below, or paste the links or image with Ctrl V.')}</span>
                  </li>
                </ol>
                <div className="add-phone-act">{openImage}</div>
              </div>
            )}
          </div>
        </div>
      </DialogContent>
    </Dialog>
  )
}
