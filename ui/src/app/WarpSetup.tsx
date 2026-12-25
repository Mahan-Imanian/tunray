// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useRef, useState, type ReactNode } from 'react'
import { toast } from 'sonner'
import { Check, CircleAlert, Cloud, Loader2, RotateCcw, Square } from 'lucide-react'
import { known, mbps, ms, t } from './i18n'
import { ERROR_MS, dismiss } from './notify'
import type { Request, ServerView, WarpLaneId, WarpScan } from './types'
import { useClock } from './useClock'
import { useKeepFocus } from './useKeepFocus'
import { endSeen, markEndSeen, scanIsFor, scanRunning, useWarpScan } from './warpScan'

type Call = <T>(req: Request, opts?: { quiet?: boolean }) => Promise<T>
type Names = Pick<ServerView, 'id' | 'name'>[]

const LANES: { id: WarpLaneId; name: string; what: () => string }[] = [
  { id: 'wireguard', name: 'WireGuard', what: () => t('A direct tunnel') },
  { id: 'http2', name: 'HTTP/2', what: () => t('Like a website visit') },
  { id: 'http3', name: 'HTTP/3', what: () => t('Like a call') },
]
const laneName = (id: WarpLaneId) => LANES.find((l) => l.id === id)?.name ?? id

const STAGES = ['keys', 'search', 'confirm', 'upload'] as const
const STAGE = {
  keys: () => t('Getting keys from Cloudflare'),
  search: () => t('Trying ways through your network'),
  confirm: () => t('Connecting again with the best ones'),
  upload: () => t('Sending data to check they hold'),
}

/** A press this soon after the buttons changed was meant for the one that was there before. */
const SWAP_MS = 600
/** More tries than this share marks, so the marks stay wide enough to read. */
const MARKS = 40
const TOAST = 'warp-scan'

// Panels showing the setup right now. With none, its end is told in a toast instead.
let watching = 0

/** One mark for an address tried, or for a few of them: tall when one answered, short when none did. */
function Tries({ tries }: { tries: boolean[] }) {
  const each = Math.ceil(tries.length / MARKS)
  const marks = each > 1 ? Array.from({ length: Math.ceil(tries.length / each) }, (_, i) => tries.slice(i * each, (i + 1) * each).some(Boolean)) : tries
  return (
    <span className="wl-tries" aria-hidden>
      {marks.map((ok, i) => (
        <i key={i} className={ok ? 'ok' : undefined} />
      ))}
    </span>
  )
}

function Lanes({ scan }: { scan: WarpScan | null }) {
  const checking = scan?.stage === 'confirm' || scan?.stage === 'upload'
  return (
    <ul className="warp-lanes">
      {LANES.map((l) => {
        const seen = scan?.lanes.find((x) => x.lane === l.id)
        const ok = seen?.tries.filter(Boolean).length ?? 0
        return (
          <li key={l.id} className={checking ? (ok ? 'hit' : 'out') : ok ? 'hit' : undefined}>
            <span className="wl-name">
              <b>{l.what()}</b>
              <small>{l.name}</small>
            </span>
            {scan && <Tries tries={seen?.tries ?? []} />}
            {scan && <span className="wl-n">{checking && ok ? t('checking…') : seen?.tries.length ? t('{ok} of {n} work', { ok, n: seen.tries.length }) : ''}</span>}
          </li>
        )
      })}
    </ul>
  )
}

function Elapsed({ scan }: { scan: WarpScan }) {
  const now = useClock(true)
  const step = STAGES.indexOf(scan.stage as (typeof STAGES)[number]) + 1
  return <span className="warp-time">{t('Step {n} of {total}, {s} s', { n: step, total: STAGES.length, s: Math.max(0, Math.round((now - scan.started_at) / 1000)) })}</span>
}

/** The servers the setup saved, the best one first. */
function Found({ scan, servers }: { scan: WarpScan; servers: Names }) {
  const [best, spare] = scan.found
  // The best one can have the slower answer, so the row says what made it the best.
  const faster = !!best?.upload && !!spare?.upload && best.upload >= spare.upload * 2
  return (
    <ul className="warp-found">
      {scan.found.map((f, i) => (
        <li key={f.id}>
          <span className="wf-ico" aria-hidden>
            <Check size={14} strokeWidth={2.6} />
          </span>
          <span className="wf-who">
            <b>
              <bdi>{nameOf(f, servers)}</bdi>
            </b>
            <small>{i > 0 ? t('A spare, for when your network changes') : !spare ? t('Works on this network') : faster ? t('The best one here, it sends data much faster') : t('The best one here')}</small>
          </span>
          <span className="wf-nums">
            <b>{ms(f.ms)}</b>
            {f.upload != null && <small>{t('Upload {speed}', { speed: mbps(f.upload) })}</small>}
          </span>
        </li>
      ))}
    </ul>
  )
}

/** Why a setup found nothing, and what to do about it. */
function failure(scan: WarpScan, hasServers: boolean): { title: string; text: string } {
  if (scan.error === 'keys')
    return {
      title: t("Couldn't get keys from Cloudflare"),
      text: hasServers
        ? t('WARP needs keys from Cloudflare, and this network blocks that step or your internet is down. Connect to one of your servers first, then try again.')
        : t('WARP needs keys from Cloudflare, and this network blocks that step or your internet is down. Set WARP up once on another network, such as a phone hotspot. TunRay keeps the keys, so it can look again here.'),
    }
  return {
    title: t('Nothing got through'),
    text: scan.error === 'nothing' ? t('TunRay tried {n} ways and none of them worked. This network may be blocking WARP right now. Try again later, or on another network.', { n: scan.lanes.reduce((n, l) => n + l.tries.length, 0) }) : known(scan.error ?? ''),
  }
}

const nameOf = (f: WarpScan['found'][number], servers: Names) => servers.find((s) => s.id === f.id)?.name ?? laneName(f.lane)

/** `own`: the panel belongs to the server the setup repaired, so it can be called "this server". */
function success(scan: WarpScan, servers: Names, own: boolean): { title: string; text: string } {
  const title = t('WARP works on your internet')
  const repaired = scan.found.find((f) => f.repaired)
  if (repaired) return { title, text: own ? t('This server is updated, and it passed a test with real data.') : t('{name} is updated, and it passed a test with real data.', { name: nameOf(repaired, servers) }) }
  if (scan.repair) {
    const name = nameOf(scan.found[0], servers)
    return { title, text: own ? t("This server wasn't changed, but {name} works here and passed a test with real data.", { name }) : t('{name} works here and passed a test with real data.', { name }) }
  }
  return { title, text: scan.found.length > 1 ? t('Both are in your server list now, and each one passed a test with real data.') : t('It is in your server list now, and it passed a test with real data.') }
}

/**
 * Sets WARP up in one press: the engine looks for connections that get through this network and saves the best ones.
 * `repair` is a saved server that takes what's found for its kind. `autoStart` starts it at once, for a button elsewhere
 * that already asked for it.
 */
export function WarpSetup({
  call,
  servers,
  repair: asked,
  autoStart,
  aside,
  hasSubs,
  onConnect,
  onOther,
}: {
  call: Call
  servers: Names
  repair?: string
  autoStart?: boolean
  aside?: ReactNode
  hasSubs?: boolean
  onConnect: (id: string) => void
  /** Leads to the other ways of adding a server. */
  onOther?: () => void
}) {
  const all = useWarpScan()
  // A setup seen running here is followed to its end, wherever it was started.
  const [followed, setFollowed] = useState(0)
  if (all && scanRunning(all) && followed !== all.started_at) setFollowed(all.started_at)
  // A look the scout took on its own shows here only when it gave servers, not as a failure the user never saw start.
  const mine = !!all && scanIsFor(all, asked) && ((all.stage === 'failed' && !all.background) || all.found.some((f) => servers.some((s) => s.id === f.id)))
  const scan = all && all.stage !== 'cancelled' && (all.started_at === followed || mine) ? all : null
  const [starting, setStarting] = useState(false)
  const [error, setError] = useState('')
  const running = scanRunning(scan) ? scan : null
  const done = scan?.stage === 'done' ? scan : null
  const failed = scan?.stage === 'failed' ? scan : null
  const noKeys = failed?.error === 'keys'
  const best = done?.found.find((f) => servers.some((s) => s.id === f.id))
  // A repaired server gets a new id, so looking again asks for that one.
  const repair = asked && !servers.some((s) => s.id === asked) ? (scan?.found.find((f) => f.repaired)?.id ?? undefined) : asked
  const state = running ? 'running' : (scan?.stage ?? 'idle')

  const panel = useRef<HTMLElement>(null)
  useKeepFocus(panel, state)
  const swapped = useRef(0)
  useEffect(() => {
    swapped.current = Date.now()
  }, [state])
  const meant = (f: () => void) => () => {
    if (Date.now() - swapped.current > SWAP_MS) f()
  }

  useEffect(() => {
    watching++
    dismiss(TOAST)
    return () => {
      watching--
    }
  }, [])

  const start = async () => {
    if (starting || running) return
    setStarting(true)
    setError('')
    try {
      await call({ type: 'scan_warp', ...(repair ? { id: repair } : {}) }, { quiet: true })
    } catch (e) {
      setError(known(String(e)))
    } finally {
      setStarting(false)
    }
  }
  const began = useRef(false)
  useEffect(() => {
    if (!autoStart || began.current) return
    began.current = true
    if (!(done || failed) || (scan && endSeen(scan))) void start()
  })
  useEffect(() => {
    if (done || failed) markEndSeen((done ?? failed)!)
  })

  const { title, text } = running
    ? { title: STAGE[running.stage as keyof typeof STAGE](), text: t('It usually takes 20 to 45 seconds and up to 10 MB. You can close this panel and keep using TunRay. The result will be waiting here.') }
    : done
      ? success(done, servers, scanIsFor(done, asked))
      : failed
        ? failure(failed, servers.length > 0)
        : repair
          ? { title: t('Find a connection that works'), text: t('What gets through is different on every network and changes over time. TunRay tries many ways on yours and updates this server with the best one.') }
          : { title: t('Set up WARP for your internet'), text: t("WARP is Cloudflare's free VPN. What gets through is different on every network, so TunRay tries many ways on yours and saves the best ones.") }
  const connectTo = best && asked && best.id !== repair ? t('Connect to {name}', { name: nameOf(best, servers) }) : t('Connect')
  const main = { 'data-main': true, type: 'button' } as const

  return (
    <section ref={panel} className="warp-setup" data-state={state}>
      <p className="sr-only" role="status">
        {running ? title : done || failed ? `${title}. ${text}` : ''}
      </p>
      <header>
        <span className="warp-mark" aria-hidden>
          {running ? <Loader2 size={18} className="animate-spin" /> : done ? <Check size={18} strokeWidth={2.4} /> : failed ? <CircleAlert size={18} /> : <Cloud size={18} />}
        </span>
        <div>
          <h3>{title}</h3>
          <p>{text}</p>
        </div>
      </header>
      {done ? <Found scan={done} servers={servers} /> : !noKeys && <Lanes scan={scan} />}
      {error && (
        <p className="auth-err" role="alert">
          {error}
        </p>
      )}
      {done && !done.repair && (
        <p className="warp-note">
          {t("Sites see an IP address of Cloudflare instead of yours, but still your country. WARP doesn't change that.")}{' '}
          {hasSubs ? t("To appear in another country, or reach servers blocked here, pick a WARP server as the entry server in a subscription's options.") : t('To appear in another country, use a server there.')}
        </p>
      )}
      {state === 'idle' && <p className="warp-note">{t('It usually takes 20 to 45 seconds and up to 10 MB, and needs no account. Cloudflare gets a device key and the test traffic.')}</p>}
      <footer>
        {running ? (
          <Elapsed scan={running} />
        ) : noKeys ? (
          onOther && (
            <button type="button" className="btn link" onClick={onOther}>
              {t('Add a server another way')}
            </button>
          )
        ) : (
          aside
        )}
        {running ? (
          <button {...main} className="btn ghost" onClick={meant(() => void call({ type: 'cancel_warp_scan' }).catch(() => {}))}>
            <Square size={12} aria-hidden />
            {t('Stop')}
          </button>
        ) : best ? (
          <span className="warp-acts">
            <button type="button" className="btn ghost" aria-disabled={starting} onClick={() => void start()}>
              <RotateCcw size={14} aria-hidden />
              {t('Look again')}
            </button>
            <button {...main} className="btn primary" title={connectTo.length > 30 ? connectTo : undefined} onClick={meant(() => onConnect(best.id))}>
              <span>{connectTo}</span>
            </button>
          </span>
        ) : (
          <button {...main} className="btn primary" aria-disabled={starting} onClick={() => void start()}>
            {failed || done ? t('Try again') : repair ? t('Find one') : t('Set up WARP')}
          </button>
        )}
      </footer>
    </section>
  )
}

/**
 * Picks the best server once the setup ends, unless another was picked meanwhile, and says how it went when no panel
 * shows it.
 */
export function WarpSetupToast({ servers, selected, onConnect, onPick, onOpen }: { servers: Names; selected: string | null; onConnect: (id: string) => void; onPick: (id: string) => void; onOpen: (repair: string | null) => void }) {
  const scan = useWarpScan()
  const was = useRef<{ selected: string | null } | null>(null)
  useEffect(() => {
    if (scanRunning(scan)) {
      was.current ??= { selected }
      return
    }
    const before = was.current
    was.current = null
    if (!before || !scan) return
    const best = scan.found[0]
    // One the engine started on its own only tells what it found, and moves nothing on screen.
    if (scan.background) {
      if (best && watching === 0) toast.success(t('TunRay found a WARP connection that works here'), { id: TOAST, duration: ERROR_MS, description: t('{name} is set to it.', { name: nameOf(best, servers) }), action: { label: t('Connect'), onClick: () => onConnect(best.id) } })
      return
    }
    if (best && selected === before.selected) onPick(best.id)
    if (watching > 0) return
    // It stays when nobody is looking, so it's there when they come back.
    const duration = document.hasFocus() ? ERROR_MS : Infinity
    if (best) {
      const name = nameOf(best, servers)
      toast.success(t('WARP works on your internet'), { id: TOAST, duration, description: t('{name} is the best one here.', { name }), action: { label: t('Connect'), onClick: () => onConnect(best.id) } })
    } else if (scan.stage === 'failed') {
      toast.error(scan.error === 'keys' ? t("Couldn't get keys from Cloudflare") : t('WARP setup found nothing that works'), { id: TOAST, duration, action: { label: t('Show'), onClick: () => onOpen(scan.repair) } })
    }
  }, [scan, servers, selected, onConnect, onPick, onOpen])
  return null
}
