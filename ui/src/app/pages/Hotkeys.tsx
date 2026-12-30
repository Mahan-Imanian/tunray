// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useRef, useState, type KeyboardEvent } from 'react'
import { pauseHotkeys, setHotkey, type HotkeyAction, type Hotkeys } from '../backend'
import { Keyboard, X } from 'lucide-react'
import { t } from '../i18n'
import { keyName } from '../system'
import { Group, Rows } from './SettingsParts'
import { setHotkeys, useHotkeys } from './useSettings'

const MODIFIER_CODES = /^(Control|Alt|Shift|Meta|OS)(Left|Right)?$/

type Mods = Pick<globalThis.KeyboardEvent, 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>
const modsOf = (e: Mods) => [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Win'].filter(Boolean) as string[]

/** The keys pressed, like "Ctrl+Alt+V", or null while only modifiers are down. */
function comboOf(e: Mods & { code: string }): string | null {
  if (!e.code || MODIFIER_CODES.test(e.code)) return null
  const mods = modsOf(e)
  // e.code, not e.key, so a Persian or Russian layout records the same keys.
  const key = e.code.replace(/^Key(?=[A-Z]$)/, '').replace(/^Digit(?=\d$)/, '')
  return [...mods, key].join('+')
}

const needsModifier = (combo: string) => !/(^|\+)(Ctrl|Alt|Win)\+/.test(combo)

function problemText(code: unknown) {
  switch (code) {
    case 'needs_modifier':
      return t('Use Ctrl, Alt or Win together with another key.')
    case 'same_as_other':
      return t('The other shortcut already uses these keys.')
    case 'in_use':
      return t('Another app already uses these keys. Try others.')
    default:
      return t("These keys can't be used. Try others.")
  }
}

function Keys({ combo }: { combo: string }) {
  return (
    <span className="hk-keys">
      {combo.split('+').map((k) => (
        <kbd key={k}>{keyName(k)}</kbd>
      ))}
    </span>
  )
}

function Row({ action, title, desc, hotkeys, onChange }: { action: HotkeyAction; title: string; desc: string; hotkeys: Hotkeys; onChange: (h: Hotkeys) => void }) {
  const [recording, setRecording] = useState(false)
  const [held, setHeld] = useState('')
  const [error, setError] = useState<string | null>(null)
  const keys = hotkeys[action]
  const refused = keys != null && hotkeys.refused.includes(action)

  const recordingRef = useRef(false)
  // Leaving the page mid-recording must not leave the shortcuts let go.
  useEffect(() => () => void (recordingRef.current && pauseHotkeys(false)), [])

  const begin = () => {
    setError(null)
    recordingRef.current = true
    setRecording(true)
    void pauseHotkeys(true)
  }
  const stop = async () => {
    recordingRef.current = false
    setRecording(false)
    setHeld('')
    const h = await pauseHotkeys(false)
    if (h) onChange(h)
  }

  const save = async (combo: string | null) => {
    try {
      onChange(await setHotkey(action, combo))
      setError(null)
    } catch (e) {
      setError(problemText(e))
    }
  }

  const onKeyDown = (e: KeyboardEvent<HTMLButtonElement>) => {
    if (!recording) return
    // Tab still moves on, so the keyboard never gets stuck here.
    if (e.key === 'Tab' && !e.ctrlKey && !e.altKey && !e.metaKey) return void stop()
    // The app's own shortcuts and the browser's stay out of it while keys are recorded.
    e.preventDefault()
    e.stopPropagation()
    if (e.key === 'Escape' && !e.ctrlKey && !e.altKey && !e.metaKey) return void stop()
    const combo = comboOf(e.nativeEvent)
    if (!combo) {
      setHeld(modsOf(e).join('+'))
      return
    }
    if (needsModifier(combo)) {
      setHeld('')
      setError(problemText('needs_modifier'))
      return
    }
    // Saved once the shortcuts are held again, so the system really checks the new keys.
    void stop().then(() => save(combo))
  }

  const errId = `hk-${action}-err`
  return (
    <div className="srow">
      <span className="srow-t">
        <b>{title}</b>
        <small>{desc}</small>
        {(error || refused) && (
          <small className="hk-err" id={errId} role="alert">
            {error ?? t('Another app took these keys when TunRay started, so this shortcut is off. Pick other keys.')}
          </small>
        )}
      </span>
      <span className="hk-set">
        <button
          type="button"
          className={`hk-field${recording ? ' rec' : keys ? '' : ' unset'}`}
          aria-label={recording ? t('Press the keys for {action}. Esc cancels.', { action: title }) : keys ? t('{action}: {keys}. Change', { action: title, keys: keys.split('+').map((k) => keyName(k)).join('+') }) : t('{action}: not set. Set', { action: title })}
          aria-describedby={error || refused ? errId : undefined}
          onClick={(e) => {
            // Safari's engine leaves a clicked button without focus, and the keys would go elsewhere.
            e.currentTarget.focus()
            if (!recording) begin()
          }}
          onKeyDown={onKeyDown}
          onKeyUp={(e) => recording && setHeld(modsOf(e).join('+'))}
          onBlur={() => recording && void stop()}
        >
          {recording ? held ? <Keys combo={held} /> : <span className="hk-hint">{t('Press the keys…')}</span> : keys ? <Keys combo={keys} /> : (
            <>
              <Keyboard size={16} aria-hidden />
              {t('Set keys')}
            </>
          )}
        </button>
        {keys && !recording && (
          <button type="button" className="icon-btn" onClick={() => void save(null)} aria-label={t('Clear the shortcut for {action}', { action: title })} title={t('Clear')}>
            <X size={16} aria-hidden />
          </button>
        )}
      </span>
    </div>
  )
}

/** Settings > Keyboard: shortcuts that work outside the window. The shell keeps and registers them. */
export function GlobalShortcuts() {
  const hotkeys = useHotkeys()
  if (!hotkeys) return null
  return (
    <div id="set-hotkeys">
    <Group title={t('Global shortcuts')}>
      <p className="group-p">{t('These work while another app is in front or TunRay is in the tray. They are off until you set them.')}</p>
      {hotkeys.wayland && <p className="group-p" role="note">{t('On Wayland most desktops keep these from apps, so they may only work while TunRay is in front. An X11 session runs them everywhere.')}</p>}
      <Rows>
        <Row action="toggle" title={t('Connect or disconnect')} desc={t('Connects to the server you used last, or the fastest one, like Connect in the tray menu.')} hotkeys={hotkeys} onChange={setHotkeys} />
        <Row action="show" title={t('Show TunRay')} desc={t('Brings the window to the front, also when TunRay started quietly in the tray.')} hotkeys={hotkeys} onChange={setHotkeys} />
      </Rows>
    </Group>
    </div>
  )
}
