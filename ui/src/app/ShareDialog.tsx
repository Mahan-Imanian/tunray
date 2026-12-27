// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useMemo, useRef, useState } from 'react'
import { ChevronLeft, ChevronRight, Copy, ImageDown, Loader2, QrCode } from 'lucide-react'
import { toast } from 'sonner'
import { encode } from 'uqr'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { known, t } from './i18n'
import type { ExportedLinks, Request } from './types'
import { useDark } from './theme'

const SCALE = 6

/** Black on white whatever the theme, with the quiet zone drawn in, so phone cameras read it. Null when too long. */
function QrImage({ text, label }: { text: string; label: string }) {
  const ref = useRef<HTMLCanvasElement>(null)
  const qr = useMemo(() => {
    try {
      return encode(text, { ecc: 'L', boostEcc: true, border: 4 })
    } catch {
      return null
    }
  }, [text])
  useEffect(() => {
    const c = ref.current
    if (!c || !qr) return
    c.width = c.height = qr.size * SCALE
    const g = c.getContext('2d')
    if (!g) return
    g.fillStyle = '#fff'
    g.fillRect(0, 0, c.width, c.height)
    g.fillStyle = '#000'
    qr.data.forEach((row, y) => row.forEach((on, x) => on && g.fillRect(x * SCALE, y * SCALE, SCALE, SCALE)))
  }, [qr])
  if (!qr) return <p className="auth-err" role="alert">{t('This link is too long for a QR code. Copy the link instead.')}</p>
  return <canvas ref={ref} className="qr-img" role="img" aria-label={label} />
}

/** QR codes for one server or a selection, one at a time, each with its link to copy. */
export function ShareDialog({ ids, onClose, call }: { ids: string[] | null; onClose: () => void; call: <T>(req: Request, opts?: { quiet?: boolean }) => Promise<T> }) {
  const dark = useDark()
  const [got, setGot] = useState<{ for: string[]; out?: ExportedLinks; error?: string } | null>(null)
  // The page shown, tagged with the selection it belongs to, so a new opening starts on the first server.
  const [pos, setPos] = useState<{ for: string[] | null; at: number }>({ for: null, at: 0 })
  const box = useRef<HTMLDivElement>(null)
  const cur = ids && got?.for === ids ? got : null
  const out = cur?.out
  const n = out?.links.length ?? 0
  const at = pos.for === ids ? pos.at : 0
  const i = Math.min(at, Math.max(0, n - 1))
  const link = out?.links[i] ?? ''
  const name = out?.names[i] ?? ''

  useEffect(() => {
    if (!ids) return
    let live = true
    call<ExportedLinks>({ type: 'export_links', ids }, { quiet: true })
      .then((r) => live && setGot({ for: ids, out: r }))
      .catch((e) => live && setGot({ for: ids, error: known(String(e)) }))
    return () => {
      live = false
    }
  }, [ids, call])

  const copyImage = async () => {
    const c = box.current?.querySelector('canvas')
    try {
      const blob = await new Promise<Blob | null>((r) => (c ? c.toBlob(r, 'image/png') : r(null)))
      if (!blob) throw new Error('no image')
      await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })])
      toast(t('QR code copied'), { duration: 1500 })
    } catch {
      toast.error(t("Couldn't copy to the clipboard"))
    }
  }
  const copyLink = () =>
    void navigator.clipboard.writeText(link).then(
      () => toast(t('Link copied'), { duration: 1500 }),
      () => toast.error(t("Couldn't copy to the clipboard")),
    )

  const skipped = out?.skipped.length ?? 0
  return (
    <Dialog open={ids != null} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className={`hy-dlg auth-dlg qr-dlg${dark}`}>
        <div className="add-head">
          <DialogTitle>
            <QrCode size={16} aria-hidden /> {n > 1 ? t('QR codes for {n} servers', { n }) : t('QR code')}
          </DialogTitle>
          <DialogDescription>{t('Scan it with TunRay, v2rayNG, Hiddify or NekoBox on another device. Anyone who scans it can use the server, because it holds the server password.')}</DialogDescription>
        </div>
        <div className="auth-form">
          {!cur && (
            <p className="trust-note">
              <Loader2 size={14} className="animate-spin" aria-hidden /> {t('Making the code…')}
            </p>
          )}
          {cur?.error && (
            <p className="auth-err" role="alert">
              {cur.error}
            </p>
          )}
          {out && n === 0 && <p className="auth-err">{t("OpenVPN servers and HTTP proxies can't be shared as a link. Share an OpenVPN server's .ovpn file instead.")}</p>}
          {out && n > 0 && (
            <div className="qr-box" ref={box}>
              <b className="qr-name">{name}</b>
              <QrImage key={link} text={link} label={t('QR code for {name}', { name })} />
              {n > 1 && (
                <div className="qr-pager">
                  <button type="button" className="btn ghost" disabled={i === 0} onClick={() => setPos({ for: ids, at: i - 1 })} aria-label={t('Previous server')}>
                    <ChevronLeft size={16} aria-hidden />
                  </button>
                  <span aria-live="polite">{t('{i} of {n}', { i: i + 1, n })}</span>
                  <button type="button" className="btn ghost" disabled={i >= n - 1} onClick={() => setPos({ for: ids, at: i + 1 })} aria-label={t('Next server')}>
                    <ChevronRight size={16} aria-hidden />
                  </button>
                </div>
              )}
            </div>
          )}
          {skipped > 0 && n > 0 && (
            <p className="trust-note">{skipped === 1 ? t("Left out 1 server that can't be shared as a link, such as OpenVPN or an HTTP proxy.") : t("Left out {n} servers that can't be shared as a link, such as OpenVPN or HTTP proxies.", { n: skipped })}</p>
          )}
          <div className="add-foot">
            <button type="button" className="btn ghost" onClick={onClose}>
              {t('Close')}
            </button>
            <button type="button" className="btn tonal" disabled={!link} onClick={copyLink}>
              <Copy size={14} aria-hidden />
              {t('Copy link')}
            </button>
            <button type="button" className="btn primary" disabled={!link} onClick={() => void copyImage()}>
              <ImageDown size={14} aria-hidden />
              {t('Copy image')}
            </button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  )
}
