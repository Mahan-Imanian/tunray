// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

export type System = 'windows' | 'macos' | 'linux'

/** The system this window runs on. The demo page can ask for another with ?os=linux. */
export const SYSTEM: System = (() => {
  if (typeof window === 'undefined') return 'windows'
  const asked = new URLSearchParams(location.search)
  const os = asked.has('demo') || !('__TAURI_INTERNALS__' in window) ? asked.get('os') : null
  if (os === 'macos' || os === 'linux' || os === 'windows') return os
  if (/Mac OS X|Macintosh/.test(navigator.userAgent)) return 'macos'
  return /Linux|X11/.test(navigator.userAgent) ? 'linux' : 'windows'
})()

/** The app's texts are written for Windows. These say something else on the other systems. */
const ELSEWHERE: Record<string, string> = {
  'Windows: press Win Shift S, select the code, then Ctrl V here.': 'Take a screenshot of the code and copy it, then press Ctrl V here.',
  'Another app has set a Windows proxy. TunRay puts it back when you disconnect.': 'Another app has set a system proxy. TunRay puts it back when you disconnect.',
  'Another app set a Windows proxy': 'Another app set a system proxy',
  'Only apps you point at the local ports. Windows settings stay as they are.': 'Only apps you point at the local ports. System settings stay as they are.',
  'Sets the Windows proxy, so browsers and most apps use it. Your old setting comes back when you disconnect, even after a crash.':
    'Sets the system proxy, so browsers and most apps use it. Your old setting comes back when you disconnect, even after a crash.',
  'Windows proxy exceptions': 'System proxy exceptions',
  'Start with Windows': 'Start when you sign in',
  'Opens quietly in the tray when you sign in.': 'Opens quietly in the tray.',
  "Couldn't change the Windows start-up setting": "Couldn't change the start-up setting",
  'Phones and PCs on your network can use these ports through this PC. Windows may ask to allow it through the firewall.':
    'Phones and PCs on your network can use these ports through this PC. If it has a firewall, allow these ports in it.',
  'TunRay closes, installs the update and opens again. Windows may ask for permission first.': 'TunRay closes, installs the update and opens again. You may be asked for your password first.',
  'This OpenVPN server asks for a username and password. TunRay keeps the password encrypted for your Windows account.':
    'This OpenVPN server asks for a username and password. TunRay keeps the password encrypted for your account on this PC.',
  'System follows the light or dark setting in Windows.': "System follows this PC's light or dark setting.",
  'Turns off the animations in the app. The Windows setting for animations is not used.': "Turns off the animations in the app. The system's setting for animations is not used.",
}

const ONLY: Partial<Record<System, Record<string, string>>> = {
  linux: {
    'Use Ctrl, Alt or Win together with another key.': 'Use Ctrl, Alt or Super together with another key.',
    'Every app, through a virtual adapter. Needs the TunRay service, which the installer adds.': 'Every app, through a virtual adapter. Needs the TunRay service, which the deb and rpm packages add.',
    'Reinstall TunRay, or use Whole PC or App ports.': 'Install the deb or rpm package, since the AppImage has no service. Whole PC and App ports work without it.',
    // Linux trays have no tooltip, but can show text.
    'Show speed in the tray tooltip': 'Show speed next to the tray icon',
    'While connected, pointing at the tray icon shows the download and upload speed.': 'While connected, the tray shows the download and upload speed.',
    "When a TLS server fails a test or doesn't answer when you connect, it is tried again with the split, with F&F and, on Windows 10 and 11, with a decoy that shows the network an allowed site first. What works is kept for that server on this network and used when it connects. Servers whose link sets its own split are left as they are.":
      "When a TLS server fails a test or doesn't answer when you connect, it is tried again with the split, with F&F and with a decoy that shows the network an allowed site first. What works is kept for that server on this network and used when it connects. Servers whose link sets its own split are left as they are.",
    'It helps on networks that block connections by site name. Windows 10 and 11 only.': 'It helps on networks that block connections by site name.',
  },
  macos: {
    'Use Ctrl, Alt or Win together with another key.': 'Use Control, Option or Command together with another key.',
    'Opens quietly in the tray when you sign in.': 'Opens quietly in the menu bar.',
    'Every app, through a virtual adapter. Needs the TunRay service, which the installer adds.': 'Every app, through a virtual adapter. It asks for your password once, to set up its service.',
    "When a TLS server fails a test or doesn't answer when you connect, it is tried again with the split, with F&F and, on Windows 10 and 11, with a decoy that shows the network an allowed site first. What works is kept for that server on this network and used when it connects. Servers whose link sets its own split are left as they are.":
      "When a TLS server fails a test or doesn't answer when you connect, it is tried again with the split, with F&F and with a decoy that shows the network an allowed site first. What works is kept for that server on this network and used when it connects. Servers whose link sets its own split are left as they are. The decoy needs the service that VPN mode sets up.",
    'It helps on networks that block connections by site name. Windows 10 and 11 only.': 'It helps on networks that block connections by site name. It needs the service that VPN mode sets up.',
  },
}

/** The sentence to show on `system` in place of one written for Windows. */
export function wording(text: string, system: System = SYSTEM) {
  return system === 'windows' ? text : (ONLY[system]?.[text] ?? ELSEWHERE[text] ?? text)
}

const THE_SYSTEM: Record<string, [string, string]> = { en: ['The system', 'the system'], ru: ['Система', 'система'], fa: ['سیستم', 'سیستم'], zh: ['系统', '系统'] }

/** Names the system and its keys in a finished sentence, in any of the app's languages. */
export function adapt(text: string, lang: string, system: System = SYSTEM) {
  if (system === 'windows') return text
  const [first, inside] = THE_SYSTEM[lang] ?? THE_SYSTEM.en
  const out = text.replace(/Windows|ویندوز/g, (_, at: number) => (at === 0 ? first : inside))
  if (system !== 'macos') return out
  // Isolated in Persian, or the ⌘ lands on the wrong side of its letter.
  const keys = out.replace(/\bCtrl[ +](\w)/g, lang === 'fa' ? '\u2066⌘$1\u2069' : '⌘$1').replace(/\btray\b/g, 'menu bar').replace(/\bPC\b(?!s)/g, 'Mac')
  return lang === 'ru' ? keys.replace(/ПК/g, 'Mac') : keys
}

/** Keys as this system names them: "Ctrl V" is ⌘V on a Mac, and Win is Super on Linux. */
export function keys(combo: string, system: System = SYSTEM) {
  if (system === 'macos') return combo.replace(/^Ctrl[ +]/, '⌘')
  return combo
}

/** The same for aria-keyshortcuts, which has its own names. */
export function ariaKeys(combo: string, system: System = SYSTEM) {
  return system === 'macos' ? combo.replace(/^Control\+/, 'Meta+') : combo
}

/** One key of a shortcut that works outside the window. Those are saved with Windows' names. */
export function keyName(key: string, system: System = SYSTEM) {
  if (system === 'windows') return key
  if (system === 'linux') return key === 'Win' ? 'Super' : key
  return { Ctrl: '⌃', Alt: '⌥', Shift: '⇧', Win: '⌘' }[key] ?? key
}
