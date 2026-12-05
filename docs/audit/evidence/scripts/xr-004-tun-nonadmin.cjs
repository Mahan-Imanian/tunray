// XR-004: TunRay's "tun" inbound started as a non-admin user. Must fail to create the adapter. Snapshots adapters and
// routes before/after, kills Xray at 15 s regardless, and aborts on any sign an adapter appeared.
// Safety deviations from tun_config: no autoSystemWfpBlockLeak (WFP DNS block), and autoSystemRoutingTable holds only
// TEST-NET-1 192.0.2.0/30 instead of TunRay's /2 blocks, so nothing real could be rerouted even if creation succeeded.
const { execFileSync } = require('child_process');
const L = require('./xray-lib.cjs');

const ps = (cmd) => execFileSync('powershell', ['-NoProfile', '-Command', cmd], { encoding: 'utf8' });
const adapters = () => ps("Get-NetAdapter -IncludeHidden | Sort-Object Name | ForEach-Object { \"$($_.Name)|$($_.InterfaceDescription)|$($_.Status)|$($_.ifIndex)\" }").trim().split(/\r?\n/);
const routes = () => ps("Get-NetRoute | Sort-Object DestinationPrefix,ifIndex | ForEach-Object { \"$($_.DestinationPrefix)|$($_.NextHop)|$($_.ifIndex)\" }").trim().split(/\r?\n/);
const isAdmin = () => ps('([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)').trim();

function tunInbound(full) {
  const s = { name: 'TunRay-audit-test', desc: 'TunRay audit test', mtu: 1500, gateway: ['10.255.254.1/30'], dns: ['1.1.1.1'] };
  if (full) { s.autoSystemRoutingTable = ['192.0.2.0/30']; s.autoOutboundsInterface = 'auto'; }
  return { tag: 'in-tun', protocol: 'tun', settings: s, sniffing: { enabled: true, destOverride: ['http', 'tls', 'quic'], routeOnly: true } };
}

async function trial(id, full, tunFirst) {
  const [socks, http] = await L.freePorts(2);
  const cfg = L.appConfig(socks, http, { outbound: 'freedom', loglevel: 'debug' });
  if (tunFirst) cfg.inbounds.unshift(tunInbound(full)); else cfg.inbounds.push(tunInbound(full));
  cfg.outbounds.push({ tag: 'dns-out', protocol: 'dns' });
  const aBefore = adapters(), rBefore = routes();
  const rec = L.startXray(cfg);
  const watchdog = setTimeout(() => { try { rec.child.kill(); } catch {} }, 15000);
  const socksMs = await L.waitPort(socks, 14000, { t0: rec.t0, exit: null, get _e() { return rec.exit; } });
  await Promise.race([rec.exited, L.sleep(Math.max(0, 15000 - (L.now() - rec.t0)))]);
  const ranFull15s = rec.exit === null;
  clearTimeout(watchdog);
  await L.kill(rec);
  const aAfter = adapters(), rAfter = routes();
  const newAdapters = aAfter.filter((a) => !aBefore.includes(a)), goneAdapters = aBefore.filter((a) => !aAfter.includes(a));
  const newRoutes = rAfter.filter((r) => !rBefore.includes(r)), goneRoutes = rBefore.filter((r) => !rAfter.includes(r));
  const r = { id, tunFirst, full, socks, http, socksOpenMs: socksMs, xrayExit: ranFull15s ? 'still running at 15 s, killed' : rec.exit, xrayExitMs: rec.exitAt, newAdapters, goneAdapters, newRoutes, goneRoutes, auditAdapterSeen: aAfter.some((a) => /audit/i.test(a)), stdout: rec.stdout, stderr: rec.stderr, config: cfg };
  return r;
}

(async () => {
  const admin = isAdmin();
  if (admin !== 'False') { console.log('ABORT: process is elevated (' + admin + ')'); process.exit(2); }
  const results = [];
  for (const [id, full, first] of [['XR-004a', false, false], ['XR-004b', true, false], ['XR-004c', true, true]]) {
    const r = await trial(id, full, first);
    results.push(r);
    console.log(JSON.stringify({ id, tunFirst: first, full, socksOpenMs: r.socksOpenMs, exit: r.xrayExit, exitMs: r.xrayExitMs, newAdapters: r.newAdapters, goneAdapters: r.goneAdapters, newRoutes: r.newRoutes.length, goneRoutes: r.goneRoutes.length, auditAdapterSeen: r.auditAdapterSeen, lastOut: (r.stdout.at(-1) || [])[1] }));
    if (r.auditAdapterSeen || r.newAdapters.length) { console.log('STOP: adapter change seen'); break; }
  }
  L.save('xr-004-tun-nonadmin.json', { isAdmin: admin, results });
  console.log('leftover', L.xrayPids().filter((p) => !L.PRE_EXISTING.has(p)));
  process.exit(0);
})();
