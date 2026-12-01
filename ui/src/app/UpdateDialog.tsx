import { useEffect, useRef, useState } from 'react'
import { toast } from 'sonner'
import { ArrowUpCircle, ExternalLink, Loader2 } from 'lucide-react'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { t } from './i18n'
import { openLink, updates, type UpdateInfo, type UpdateState } from './backend'

type Phase = 'offer' | 'downloading' | 'installing' | 'error'

/** The bold lead of each bullet under "Highlights" in the release notes, at most five. */
function highlights(notes: string): string[] {
  const lines = notes.split(/\r?\n/)
  const start = lines.findIndex((l) => /highlights/i.test(l))
  const out: string[] = []
  for (const l of lines.slice(start + 1)) {
    if (/^\s*[-*]\s+/.test(l)) {
      const body = l.replace(/^\s*[-*]\s+/, '')
      const lead = body.match(/^\*\*(.+?)\*\*/)?.[1] ?? body.split(/(?<=\.)\s/)[0]
      out.push(lead.replace(/\*\*/g, '').replace(/[.,]$/, ''))
    } else if (out.length && l.trim() === '') {
      continue
    } else if (out.length) {
      break
    }
    if (out.length === 5) break
  }
  return out
}

const mb = (n: number) => (n / 1048576).toFixed(1)

export function UpdateDialog() {
  const [info, setInfo] = useState<UpdateInfo | null>(null)
  const [state, setState] = useState<UpdateState | null>(null)
  const [phase, setPhase] = useState<Phase>('offer')
  const [progress, setProgress] = useState<{ done: number; total: number | null } | null>(null)
  const [error, setError] = useState('')
  const phaseRef = useRef<Phase>('offer')
  phaseRef.current = phase

  useEffect(() => {
    if (!updates.available) return
    const show = (i: UpdateInfo) => {
      setInfo(i)
      setPhase('offer')
      setError('')
      setProgress(null)
    }
    void updates
      .state()
      .then((s) => {
        setState(s)
        if (s.outcome?.ok) toast.success(t('Updated to TunRay {v}', { v: s.outcome.version }), { duration: 4000 })
        else if (s.outcome) toast.error(t('The update to {v} didn’t finish', { v: s.outcome.version }), { description: t('TunRay is still on {v}. Try again from Settings › About.', { v: s.current }), duration: 10000 })
        if (s.show && s.found) {
          show(s.found)
          if (s.busy) setPhase('downloading')
        }
      })
      .catch(() => {})
    const offAvail = updates.on<UpdateInfo>('update-available', (i) => {
      // A background check must not reset a download or an error the user is looking at.
      if (phaseRef.current !== 'offer') return
      void updates.state().then(setState).catch(() => {})
      show(i)
    })
    const offProg = updates.on<{ done: number; total: number | null }>('update-progress', setProgress)
    const offInst = updates.on('update-installing', () => setPhase('installing'))
    const offFail = updates.on<{ error: string }>('update-failed', (p) => {
      setError(p.error)
      setPhase('error')
    })
    const onOpen = (e: Event) => {
      void updates.state().then(setState).catch(() => {})
      show((e as CustomEvent<UpdateInfo>).detail)
    }
    window.addEventListener('tunray:update', onOpen)
    return () => {
      offAvail()
      offProg()
      offInst()
      offFail()
      window.removeEventListener('tunray:update', onOpen)
    }
  }, [])

  const busy = phase === 'downloading' || phase === 'installing'
  const close = () => {
    if (busy || !info) return
    if (phase === 'offer') void updates.later(info.version).catch(() => {})
    setInfo(null)
  }
  const install = async () => {
    setPhase('downloading')
    setError('')
    setProgress(null)
    try {
      await updates.install()
      // On success the installer takes over and this window closes with the app.
    } catch (e) {
      // update-failed carries the same message; this covers a missed event.
      setError(String(e))
      setPhase('error')
    }
  }

  if (!info) return null
  const portable = state?.portable ?? false
  const points = highlights(info.notes)
  const pct = progress?.total ? Math.min(100, Math.round((progress.done / progress.total) * 100)) : null

  return (
    <Dialog open onOpenChange={(o) => !o && close()}>
      <DialogContent className="hy-dlg upd-dlg dark" showCloseButton={!busy}>
        <div className="upd-head">
          <ArrowUpCircle size={22} aria-hidden className="upd-ic" />
          <div>
            <DialogTitle>{phase === 'installing' ? t('Installing TunRay {v}', { v: info.version }) : t('TunRay {v} is available', { v: info.version })}</DialogTitle>
            <DialogDescription>
              {phase === 'installing'
                ? t('TunRay closes, installs the update and opens again. Windows may ask for permission first.')
                : portable
                  ? t('You have {v}. This copy runs without installing, so download the new zip and replace this folder.', { v: state?.current ?? '' })
                  : t('You have {v}. Updating takes about a minute: TunRay closes, installs and opens again, and disconnects for a moment.', { v: state?.current ?? '' })}
            </DialogDescription>
          </div>
        </div>

        {phase === 'offer' && points.length > 0 && (
          <ul className="upd-list">
            {points.map((p) => (
              <li key={p}>{p}</li>
            ))}
          </ul>
        )}

        {phase === 'downloading' && (
          <div className="upd-prog" role="status">
            <div className="upd-bar" role="progressbar" aria-label={t('Download progress')} aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct ?? undefined}>
              <span style={{ width: pct == null ? '30%' : `${pct}%` }} className={pct == null ? 'indet' : undefined} />
            </div>
            <small>{progress?.total ? t('{done} of {total} MB', { done: mb(progress.done), total: mb(progress.total) }) : t('Downloading…')}</small>
          </div>
        )}

        {phase === 'installing' && (
          <div className="upd-prog" role="status">
            <small>
              <Loader2 size={14} className="animate-spin" aria-hidden /> {t('Starting the installer…')}
            </small>
          </div>
        )}

        {phase === 'error' && (
          <p className="upd-err" role="alert">
            {error}
          </p>
        )}

        <div className="dlg-foot">
          {phase === 'offer' && (
            <button
              className="btn ghost"
              onClick={() => {
                void updates.skip(info.version).catch(() => {})
                setInfo(null)
              }}
            >
              {t('Skip this version')}
            </button>
          )}
          <button className="btn ghost link" onClick={() => openLink(info.url)}>
            {t('What’s new')}
            <ExternalLink size={13} aria-hidden />
          </button>
          <span style={{ flex: 1 }} />
          {phase === 'offer' && (
            <button className="btn ghost" onClick={close}>
              {t('Later')}
            </button>
          )}
          {phase === 'error' && (
            <button className="btn ghost" onClick={() => setInfo(null)}>
              {t('Close')}
            </button>
          )}
          {(phase === 'offer' || phase === 'error') &&
            (portable ? (
              <button className="btn primary" autoFocus onClick={() => openLink(info.url)}>
                {t('Download')}
              </button>
            ) : (
              <button className="btn primary" autoFocus onClick={() => void install()}>
                {phase === 'error' ? t('Try again') : t('Update now')}
              </button>
            ))}
          {busy && (
            <button className="btn primary" disabled>
              <Loader2 size={14} className="animate-spin" aria-hidden />
              {phase === 'downloading' ? t('Downloading…') : t('Installing…')}
            </button>
          )}
        </div>
      </DialogContent>
    </Dialog>
  )
}
