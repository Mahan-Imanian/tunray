// XR-008: is inbound start order config order or random? Runs the non-admin TUN config (which must fail with
// Access is denied) many times and records, per run, which local ports accepted a connect before Xray exited, and
// the order of "listening tcp on" lines at loglevel debug. Same safety measures as XR-004: no WFP, routing table only
// TEST-NET-1 192.0.2.0/30, kill at 15 s, adapter check after every run, full adapter/route diff before and after.
const { execFileSync } = require('child_process');
const net = require('net');
const L = require('./xray-lib.cjs');

const ps = (cmd) => execFileSync('powershell', ['-NoProfile', '-Command', cmd], { encoding: 'utf8' });
const adapters = () => ps("Get-NetAdapter -IncludeHidden | Sort-Object Name | ForEach-Object { \"$($_.Name)|$($_.InterfaceDescription)|$($_.ifIndex)\" }").trim().split(/\r?\n/);
const routes = () => ps("Get-NetRoute | Sort-Object DestinationPrefix,ifIndex | ForEach-Object { \"$($_.DestinationPrefix)|$($_.NextHop)|$($_.ifIndex)\" }").trim().split(/\r?\n/);
const isAdmin = () => ps('([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)').trim();

const tun = { tag: 'in-tun', protocol: 'tun', settings: { name: 'TunRay-audit-test', desc: 'TunRay audit test', mtu: 1500, gateway: ['10.255.254.1/30'], dns: ['1.1.1.1'], autoSystemRoutingTable: ['192.0.2.0/30'], autoOutboundsInterface: 'auto' }, sniffing: { enabled: true, destOverride: ['http', 'tls', 'quic'], routeOnly: true } };

// Polls one port like port_open until it accepts or Xray exits; returns ms from t0 or null.
function firstAccept(port, rec) {
  return new Promise((resolve) => {
    let done = false;
    const finish = (v) => { if (!done) { done = true; clearInterval(iv); resolve(v); } };
    const iv = setInterval(() => {
      if (rec.exit !== null || L.now() - rec.t0 > 15000) return finish(null);
      const s = net.connect({ host: '127.0.0.1', port });
      const to = setTimeout(() => s.destroy(), 25);
      s.on('connect', () => { clearTimeout(to); const t = +(L.now() - rec.t0).toFixed(1); s.destroy(); finish(rec.exit === null ? t : null); });
      s.on('error', () => clearTimeout(to));
    }, 2);
  });
}

async function run(variant) {
  const [socks, http, extra] = await L.freePorts(3);
  const cfg = L.appConfig(socks, http, { outbound: 'freedom', loglevel: 'debug' });
  cfg.outbounds.push({ tag: 'dns-out', protocol: 'dns' });
  if (variant === 'extra') cfg.inbounds.push({ tag: 'in-extra', listen: '127.0.0.1', port: extra, protocol: 'socks', settings: { auth: 'noauth', udp: false } });
  if (variant === 'tunFirst') cfg.inbounds.unshift(tun); else cfg.inbounds.push(tun);
  const rec = L.startXray(cfg);
  const watchdog = setTimeout(() => { try { rec.child.kill(); } catch {} }, 15000);
  const [s, h, x] = await Promise.all([firstAccept(socks, rec), firstAccept(http, rec), variant === 'extra' ? firstAccept(extra, rec) : Promise.resolve(null)]);
  await Promise.race([rec.exited, L.sleep(15000)]);
  clearTimeout(watchdog);
  const killedAt15 = rec.exit === null;
  await L.kill(rec);
  const text = rec.stdout.map((c) => c[1]).join('');
  const listenOrder = [...text.matchAll(/listening tcp on 127\.0\.0\.1:(\d+)/g)].map((m) => ({ [socks]: 'socks', [http]: 'http', [extra]: 'extra' }[m[1]] || m[1]));
  const workerOrder = [...text.matchAll(/creating stream worker on 127\.0\.0\.1:(\d+)/g)].map((m) => ({ [socks]: 'socks', [http]: 'http', [extra]: 'extra' }[m[1]] || m[1]));
  const tunFailIdx = text.indexOf('Failed to start');
  const listensBeforeFail = [...text.slice(0, tunFailIdx < 0 ? undefined : tunFailIdx).matchAll(/listening tcp on 127\.0\.0\.1:(\d+)/g)].length;
  return { variant, socks, http, extra: variant === 'extra' ? extra : null, socksAcceptMs: s, httpAcceptMs: h, extraAcceptMs: x, exit: killedAt15 ? 'killed at 15 s' : rec.exit, exitMs: rec.exitAt, listenOrder, workerOrder, listensBeforeFail, failLine: (text.match(/Failed to start[^\n]*/) || [''])[0], stdout: rec.stdout, stderr: rec.stderr };
}

(async () => {
  const admin = isAdmin();
  if (admin !== 'False') { console.log('ABORT: elevated'); process.exit(2); }
  const aBefore = adapters(), rBefore = routes();
  const plan = [['tunLast', 40], ['tunFirst', 20], ['extra', 40]];
  const out = {};
  let stopped = false;
  for (const [v, n] of plan) {
    out[v] = [];
    for (let i = 0; i < n && !stopped; i++) {
      out[v].push(await run(v));
      const seen = ps("@(Get-NetAdapter -IncludeHidden | Where-Object { $_.Name -match 'audit' -or $_.InterfaceDescription -match 'audit' }).Count").trim();
      if (seen !== '0') { console.log('STOP: audit adapter present after', v, i); stopped = true; }
    }
  }
  const aAfter = adapters(), rAfter = routes();
  const diff = { newAdapters: aAfter.filter((a) => !aBefore.includes(a)), goneAdapters: aBefore.filter((a) => !aAfter.includes(a)), newRoutes: rAfter.filter((r) => !rBefore.includes(r)), goneRoutes: rBefore.filter((r) => !rAfter.includes(r)) };
  const summary = {};
  for (const [v] of plan) {
    const R = out[v];
    const cnt = (f) => R.filter(f).length;
    const orders = {};
    for (const r of R) { const k = r.listenOrder.join('>') || '(none)'; orders[k] = (orders[k] || 0) + 1; }
    summary[v] = {
      runs: R.length,
      socksAcceptedBeforeExit: cnt((r) => r.socksAcceptMs != null),
      httpAcceptedBeforeExit: cnt((r) => r.httpAcceptMs != null),
      extraAcceptedBeforeExit: v === 'extra' ? cnt((r) => r.extraAcceptMs != null) : undefined,
      exitedAccessDenied: cnt((r) => /Access is denied/.test(r.failLine)),
      exitCodes: [...new Set(R.map((r) => r.exit))],
      listenOrderCounts: orders,
      socksAcceptMs: L.stats(R.map((r) => r.socksAcceptMs)),
      httpAcceptMs: L.stats(R.map((r) => r.httpAcceptMs)),
      exitMs: L.stats(R.map((r) => r.exitMs)),
      acceptToExitGapMs: L.stats(R.filter((r) => r.socksAcceptMs != null).map((r) => +(r.exitMs - r.socksAcceptMs).toFixed(1))),
    };
  }
  L.save('xr-008-start-order.json', { isAdmin: admin, summary, diff, runs: out });
  console.log(JSON.stringify({ summary, diff, leftover: L.xrayPids().filter((p) => !L.PRE_EXISTING.has(p)) }, null, 1));
  process.exit(0);
})();
