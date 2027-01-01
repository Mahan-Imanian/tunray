// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//
// Uses the Mac app for real: a WARP connection in all three modes, the kill switch, crashes and pictures of the window.
// It changes the Mac's network while it runs, so it's for a throwaway machine such as a CI runner, with sudo open.
// Usage: node scripts/mac-live.mjs <TunRay.app> <folder for pictures>, after `sudo tunray-svc install`.
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, writeFileSync } from 'node:fs'
import { connect } from 'node:net'
import { join } from 'node:path'

const [app, out] = process.argv.slice(2)
const data = join(process.env.HOME, 'Library/Application Support/app.tunray.desktop')
mkdirSync(out, { recursive: true })
const nap = (s) => new Promise((done) => setTimeout(done, s * 1000))
const sh = (cmd) => spawnSync('/bin/bash', ['-c', cmd], { encoding: 'utf8', timeout: 60_000 })
const said = (cmd) => (sh(cmd).stdout ?? '').trim()

let failed = 0
const check = (name, ok, note = '') => {
  if (!ok) failed++
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}${note ? ' · ' + note : ''}`)
}

function ask(type, fields = {}, patience = 60) {
  return new Promise((done, fail) => {
    const s = connect(join(data, 'run/engine.sock'))
    const end = (f, v) => (s.destroy(), clearTimeout(late), f(v))
    const late = setTimeout(() => end(fail, new Error(`${type}: no answer`)), patience * 1000)
    let text = ''
    s.on('error', (e) => end(fail, e))
    s.on('connect', () => s.write(`{"id":1,"req":{"type":"hello","version":1}}\n${JSON.stringify({ id: 2, req: { type, ...fields } })}\n`))
    s.setEncoding('utf8')
    s.on('data', (d) => {
      const lines = (text += d).split('\n')
      text = lines.pop()
      for (const l of lines) {
        const m = JSON.parse(l)
        if (m.id === 2) m.ok ? end(done, m.data) : end(fail, new Error(`${type}: ${JSON.stringify(m.data)}`))
      }
    })
  })
}
const state = () => ask('get_state')
async function until(what, seconds) {
  for (const end = Date.now() + seconds * 1000; Date.now() < end; await nap(0.5)) {
    const s = await state().catch(() => null)
    if (s && what(s)) return s
  }
  return null
}

// How sites see this Mac. "warp=on" only shows up behind WARP.
const trace = (how = '') => said(`curl -s -m 12 ${how} https://www.cloudflare.com/cdn-cgi/trace`)
const warped = (how) => trace(how).includes('warp=on')
const card = said("route -n get default | awk '/interface:/{print $2}'")

async function open(page, args = '') {
  writeFileSync(join(data, 'view.json'), JSON.stringify({ page, group: null, filter: 'all' }))
  sh(`open "${app}" ${args ? '--args ' + args : ''}`)
  return until(() => true, 40)
}
const lines = async (n) => (await ask('get_logs', {}, 5).catch(() => [])).slice(-n).map((l) => `${l.level} ${l.source} ${l.line}`).join('\n')
async function quit() {
  sh(`osascript -e 'tell application id "app.tunray.desktop" to quit'`)
  for (let i = 0; i < 20 && said('pgrep -x TunRay; pgrep -x tunrayd'); i++) await nap(0.5)
}
// Seconds until the command says yes, or null.
async function soon(yes, seconds) {
  const start = Date.now()
  while (Date.now() - start < seconds * 1000) {
    if (yes()) return (Date.now() - start) / 1000
    await nap(0.2)
  }
  return null
}
async function picture(name, wait = 4) {
  await nap(wait)
  sh(`screencapture -x "${join(out, name)}.png"`)
}

try {
  mkdirSync(data, { recursive: true })
  check('the app starts its engine', await open('servers'))
  await picture('empty-light')
  check('direct before anything', trace().includes('warp=off'))

  await ask('scan_warp')
  const scan = await until((s) => ['done', 'failed'].includes(s.warp_scan?.stage), 240)
  const servers = (await state()).servers
  check('WARP is found', servers.length > 0, `${scan?.warp_scan?.stage}, ${servers.length} servers`)
  if (!servers.length) throw new Error('nothing to connect to')
  // By name, since a server's id changes with its link.
  const idOf = (s, name) => s.servers.find((x) => x.name === name)?.id
  const now = async (name) => ({ id: idOf(await state(), name) })
  await picture('servers-light')

  const up = async () => {
    await ask('connect', await now(servers[0].name))
    return until((s) => s.conn.phase === 'on', 45)
  }
  const down = async () => {
    await ask('disconnect')
    await nap(2)
  }

  // App ports
  await ask('set_vpn_mode', { enabled: false })
  await ask('set_system_proxy', { enabled: false })
  let on = await up()
  check('App ports connects', on)
  if (on) check('App ports carries traffic', warped(`-x socks5h://${on.conn.auth ? on.conn.auth + '@' : ''}${on.conn.socks}`))
  check('App ports leaves other apps alone', trace().includes('warp=off'))
  if (servers[1]) {
    await ask('connect', await now(servers[1].name))
    on = await until((s) => s.conn.phase === 'on' && s.conn.live_id === idOf(s, servers[1].name), 45)
    check('App ports works with the second server', on && warped(`-x socks5h://${on.conn.auth ? on.conn.auth + '@' : ''}${on.conn.socks}`), servers[1].name)
  }
  await down()

  // A decoy, which only the service can send. The network has to see it end before the server.
  await ask('add_warp', { name: 'Decoy', http2: true, sni: '', ipv6: false, opener: false, stun: false, decoy: true, wireguard: false, port: 443, address: '' }, 90)
  const decoyed = async (mode) => {
    const seen = join(out, `decoy-${mode.replaceAll(' ', '-')}.txt`)
    sh(`sudo -b tcpdump -ni ${card} -s 0 -v -A 'tcp dst port 443' > "${seen}" 2>/dev/null; sleep 2`)
    await ask('connect', await now('Decoy'))
    const live = await until((s) => s.conn.phase === 'on' && s.conn.live_id === idOf(s, 'Decoy'), 45)
    const through = live && warped(mode === 'App ports' ? `-x socks5h://${live.conn.auth ? live.conn.auth + '@' : ''}${live.conn.socks}` : '')
    sh('sleep 1; sudo pkill tcpdump; sleep 1')
    const packets = said(`cat "${seen}"`).split(/^(?=.*\bIP \(tos)/m)
    const ttls = packets.filter((p) => p.includes('chatgpt.com')).map((p) => +p.match(/ttl (\d+)/)?.[1])
    check(`${mode} connects behind a decoy`, through && ttls.length > 0 && ttls.every((n) => n < 40), `${ttls.length} decoys, TTL ${ttls}`)
    if (!through || !ttls.length) console.log(await lines(60))
  }
  await decoyed('App ports')
  await down()

  // Whole PC
  // Turning a proxy off writes it out as 0, where a new Mac has nothing.
  const proxies = () => said("scutil --proxy | grep -v 'Enable : 0'")
  const before = proxies()
  await ask('set_system_proxy', { enabled: true })
  on = await up()
  const set = await soon(() => /HTTPSEnable : 1/.test(said('scutil --proxy')), 15)
  check('Whole PC sets the proxy', on && set !== null, set === null ? said('scutil --proxy; networksetup -listallnetworkservices') : `${set} s after connecting`)
  await picture('overview-light')
  await ask('disconnect')
  const back = await soon(() => proxies() === before, 15)
  check('Whole PC puts the old proxy back', back !== null, back === null ? `${before}\n${proxies()}` : `${back} s after disconnecting`)
  await ask('set_system_proxy', { enabled: false })

  // VPN mode
  await ask('set_vpn_mode', { enabled: true })
  on = await up()
  check('VPN mode connects', on)
  check('VPN mode carries every app', warped())
  check('the route goes into the tunnel', /interface: utun/.test(said('route -n get 1.1.1.1')), said("route -n get 1.1.1.1 | awk '/interface:/{print $2}'"))
  check('names are looked up', said('dscacheutil -q host -a name example.com').includes('ip_address'))
  check('nothing leaks over IPv6', !said('curl -6 -s -m 6 https://api64.ipify.org') || warped('-6'))
  const usual = await ask('get_settings')
  const direct = { id: 'live', match: 'domain:cloudflare.com', action: 'direct' }
  await ask('set_settings', { settings: { ...usual, log_level: 'debug', routing: { ...usual.routing, rules: [direct] } } })
  await nap(4)
  check('a site set to direct goes around the tunnel', trace().includes('warp=off'))
  await ask('set_settings', { settings: { ...usual, log_level: 'debug' } })
  await nap(4)
  if (servers[1]) {
    await ask('connect', await now(servers[1].name))
    const switched = (await until((s) => s.conn.phase === 'on' && s.conn.live_id === idOf(s, servers[1].name), 45)) && warped()
    check('switching keeps it up', switched, servers[1].name)
    if (!switched) console.log(await lines(150))
  }
  await decoyed('VPN mode')
  await up()
  await ask('set_settings', { settings: usual })
  sh(`osascript -e 'tell application "System Events" to tell appearance preferences to set dark mode to true'`)
  await picture('overview-dark')

  // Kill switch
  const settings = await ask('get_settings')
  await ask('set_settings', { settings: { ...settings, kill_switch: true } })
  await nap(3)
  const kept = await soon(warped, 20)
  check('still up with the kill switch', kept !== null, kept === null ? await lines(40) : `${kept} s`)
  check('the kill switch stops an app that goes around', sh(`curl -s -m 6 --interface ${card} https://1.1.1.1 -o /dev/null`).status !== 0)
  sh('sudo pkill -STOP xray-')
  check('no way out while the connection hangs', sh('curl -s -m 5 https://1.1.1.1 -o /dev/null').status !== 0 && sh(`curl -s -m 5 --interface ${card} https://1.1.1.1 -o /dev/null`).status !== 0)
  check('Xray is killed', sh('sudo pkill -KILL xray-').status === 0)
  await nap(4)
  await until((s) => s.conn.phase === 'on', 60)
  check('it comes back after a crash of Xray', (await soon(warped, 60)) !== null)
  check('the engine is killed', sh('pkill -KILL -x tunrayd').status === 0)
  await nap(3)
  check('VPN mode comes back after a crash of the engine', (await until((s) => s.conn.phase === 'on', 90)) && (await soon(warped, 20)) !== null)
  check('the kill switch works after it too', sh(`curl -s -m 6 --interface ${card} https://1.1.1.1 -o /dev/null`).status !== 0)
  await ask('set_settings', { settings: { ...(await ask('get_settings')), kill_switch: false } })
  await down()
  check('direct again after disconnecting', trace().includes('warp=off'))
  check('no firewall rules stay', !said("for a in 100.TunRayKill 110.TunRayGuard; do sudo pfctl -a com.apple/$a -sr 2>/dev/null; done"))
  check('the default route is back', said("route -n get default | awk '/interface:/{print $2}'") === card)

  // The service dies while connected
  await up()
  sh('sudo pkill -KILL -x tunray-svc')
  const again = await soon(() => trace('-m 4').includes('warp='), 40)
  check('the internet works after the service was killed', again !== null, again === null ? said("ps -axo pid,ppid,command | grep -i '[t]unray'; scutil --dns | head -30; netstat -rnf inet | head -20; sudo launchctl print system/app.tunray.svc | grep -E 'state|pid|exit'") : `${again} s later`)
  await down().catch(() => {})
  await ask('set_vpn_mode', { enabled: false })
  await decoyed('App ports')
  await down()

  // Pictures in the other languages. The app follows the system's language on a first start.
  for (const [page, lang] of [['servers', 'fa'], ['settings', 'fa'], ['rules', 'en'], ['settings', 'en']]) {
    await quit()
    await open(page, `-AppleLanguages "(${lang})"`)
    await picture(`${page}-dark-${lang}`, 9)
  }
  await quit()
  // The service stays for a few seconds, and longer if it still had a connection.
  const gone = await soon(() => !said('pgrep xray-'), 45)
  check('no Xray stays running', gone !== null && gone < 12, gone === null ? said('ps -axo pid,ppid,user,lstart,command | grep "[x]ray-"') : `${gone} s`)
  check('nothing of TunRay stays running', !said('pgrep -x tunrayd; pgrep -u $(id -u) xray-'), said('pgrep -lf "tunrayd|xray-"'))
} catch (e) {
  check('the test ran to its end', false, e.message)
} finally {
  if (existsSync(join(data, 'run/engine.sock'))) {
    if (failed) console.log(await lines(60))
    await ask('disconnect', {}, 5).catch(() => {})
  }
  sh('pkill -x TunRay; sudo pkill -x tunrayd; sudo pkill -KILL xray-')
}
console.log(failed ? `${failed} checks failed` : 'every check passed')
process.exit(failed ? 1 : 0)
