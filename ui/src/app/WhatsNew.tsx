// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useMemo, useRef, useState, useSyncExternalStore, type ReactNode } from 'react'
import { ExternalLink } from 'lucide-react'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { openLink } from './backend'
import { arrows } from './controls'
import { countriesIn } from './country'
import { t } from './i18n'
import type { Row } from './rows'
import { useDark } from './theme'
import { WorldMap } from './WorldMap'

type Seen = { home: string | null; to: [string, number][] }
type Part = { id: string; name: string; text: string | ((p: Seen) => string); setting: string; show: (p: Seen) => ReactNode }

/** How long the same test took before and after, drawn at a tenth of the real time. */
function TestTimes() {
  const run = (name: string, seconds: number, now?: boolean) => (
    <div className={`nw-run${now ? ' now' : ''}`} style={{ ['--share' as string]: seconds / 47.5, ['--took' as string]: `${seconds / 10}s` }}>
      <span>{name}</span>
      <b>{t('{n} seconds', { n: seconds })}</b>
      <i />
    </div>
  )
  return (
    <div className="nw-times">
      {run(t('Before@update'), 47.5)}
      {run(t('Now@update'), 10.9, true)}
      <p>{t('A list of 61 servers, 60 of them dead.')}</p>
    </div>
  )
}

/** What the network lets through: the allowed name ends at it, the server's own connection goes on. */
function Decoy() {
  return (
    <div className="nw-decoy">
      <div className="nw-stops">
        <span>{t('This PC')}</span>
        <span>{t('Your network')}</span>
        <span>{t('Your server')}</span>
      </div>
      <div className="nw-lane first">
        <b>{t('Name of an allowed site')}</b>
      </div>
      <div className="nw-lane second">
        <b>{t('Your connection')}</b>
      </div>
    </div>
  )
}

/** The changes worth a picture, by version. A version without any only gets the short message. */
const NEWS: Record<string, () => Part[]> = {
  '0.3.1': () => [
    {
      id: 'decoy',
      name: t('Blocked servers can connect'),
      text: t("When a TLS server fails a test, TunRay tries it again with a decoy. The network sees an allowed site's name first, then lets your connection through."),
      setting: 'splits',
      show: () => <Decoy />,
    },
    {
      id: 'tests',
      name: t('Tests finish sooner'),
      text: t('The one working server in this list showed up after 2.6 seconds. It took 9.9 before. You can also test several groups at the same time.'),
      setting: 'at-once',
      show: () => <TestTimes />,
    },
    {
      id: 'countries',
      name: t('You choose the countries'),
      text: (p) => (p.to.length ? t('When TunRay changes the server by itself, it stays in the countries you allow. The map shows where your servers are, going by their names.') : t('When TunRay changes the server by itself, it stays in the countries you allow.')),
      setting: 'countries',
      show: (p) => <WorldMap {...p} />,
    },
  ],
}
// Many people come to this one from 0.2.x.
NEWS['0.3.2'] = NEWS['0.3.1']

// A test build carries the news of the version it leads to.
const newsOf = (version: string) => NEWS[version.replace(/-.*$/, '')]
export const hasNews = (version: string) => newsOf(version) != null

const asked = import.meta.env.DEV || !('__TAURI_INTERNALS__' in window) ? new URLSearchParams(location.search).get('news') : null
let version: string | null = asked && hasNews(asked) ? asked : null
const listeners = new Set<() => void>()
export function showNews(v: string | null) {
  version = v
  listeners.forEach((f) => f())
}
const subscribe = (f: () => void) => {
  listeners.add(f)
  return () => void listeners.delete(f)
}

/** Opens once after an update, and from Settings › About. */
export function WhatsNew({ home, servers, openSetting }: { home: string | null; servers: Row[]; openSetting: (id: string) => void }) {
  const v = useSyncExternalStore(subscribe, () => version)
  return (
    <Dialog open={v != null} onOpenChange={(o) => !o && showNews(null)}>
      {v && <News version={v} home={home} servers={servers} openSetting={openSetting} />}
    </Dialog>
  )
}

/** Settings may still be opening, so this waits for the row. */
function focusSetting(id: string, tries = 20) {
  setTimeout(() => {
    const at = document.getElementById(`set-${id}`)?.querySelector<HTMLElement>('button, input, [role=switch]')
    if (at) at.focus({ preventScroll: true })
    else if (tries) focusSetting(id, tries - 1)
  }, 100)
}

function News({ version, home, servers, openSetting }: { version: string; home: string | null; servers: Row[]; openSetting: (id: string) => void }) {
  const dark = useDark()
  const parts = newsOf(version)?.() ?? []
  const popup = useRef<HTMLDivElement>(null)
  const leaving = useRef(false)
  const seen: Seen = { home, to: useMemo(() => countriesIn(servers.map((s) => s.name)).filter(([c]) => c !== home).slice(0, 8), [servers, home]) }
  const [id, setId] = useState(parts[0]?.id)
  const part = parts.find((p) => p.id === id) ?? parts[0]
  if (!part) return null
  return (
    <DialogContent ref={popup} initialFocus={popup} finalFocus={() => !leaving.current} className={`hy-dlg nw-dlg${dark}`}>
      <div className="nw-side">
        <DialogTitle>{t('New in TunRay {v}', { v: version })}</DialogTitle>
        <div className="nw-list" role="tablist" aria-orientation="vertical" aria-label={t('New in TunRay {v}', { v: version })}>
          {parts.map((p) => (
            <button
              key={p.id}
              type="button"
              role="tab"
              id={`nw-${p.id}`}
              data-v={p.id}
              aria-selected={p === part}
              aria-controls="nw-part"
              tabIndex={p === part ? 0 : -1}
              onClick={() => setId(p.id)}
              onKeyDown={(e) => arrows(e, parts.map((x) => ({ value: x.id, label: x.name })), part.id, setId)}
            >
              {p.name}
            </button>
          ))}
        </div>
        <button type="button" className="nw-all" onClick={() => openLink(`https://github.com/Mahan-Imanian/tunray/releases/tag/v${version}`)}>
          {t('Every change')}
          <ExternalLink size={13} aria-hidden />
        </button>
      </div>
      <div className="nw-part" id="nw-part" role="tabpanel" aria-labelledby={`nw-${part.id}`}>
        <div className="nw-stage" key={part.id} aria-hidden={part.id !== 'tests' || undefined}>
          {part.show(seen)}
        </div>
        <div className="nw-say">
          <p>{typeof part.text === 'string' ? part.text : part.text(seen)}</p>
          <button
            type="button"
            className="btn ghost"
            onClick={() => {
              leaving.current = true
              showNews(null)
              openSetting(part.setting)
              focusSetting(part.setting)
            }}
          >
            {t('Open its settings')}
          </button>
        </div>
      </div>
    </DialogContent>
  )
}
