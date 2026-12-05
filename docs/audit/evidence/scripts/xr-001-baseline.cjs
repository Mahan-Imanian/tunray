// XR-001 baseline time-to-socks-port, XR-006 loglevel output, XR-007 geo rules. Uses a local Shadowsocks server
// (D:\trbench\server-xray.exe + server.json, loopback only) as the outbound.
const { spawn } = require('child_process');
const net = require('net');
const L = require('./xray-lib.cjs');

function startServer() {
  const s = spawn('D:\\trbench\\server-xray.exe', ['run', '-c', 'D:\\trbench\\server.json'], { stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true });
  s.out = '';
  s.stdout.on('data', (d) => (s.out += d));
  s.stderr.on('data', (d) => (s.out += d));
  return s;
}

// One SOCKS5 CONNECT (user/pass) through the client to a throwaway local HTTP server, to prove the chain works.
function socksProbe(port, target) {
  return new Promise((resolve) => {
    const s = net.connect(port, '127.0.0.1');
    let stage = 0, buf = Buffer.alloc(0);
    const t = setTimeout(() => { s.destroy(); resolve('timeout'); }, 5000);
    s.on('error', (e) => { clearTimeout(t); resolve('error ' + e.code); });
    s.on('connect', () => s.write(Buffer.from([5, 1, 2])));
    s.on('data', (d) => {
      buf = Buffer.concat([buf, d]);
      if (stage === 0 && buf.length >= 2) {
        const u = Buffer.from(L.CREDS.user), p = Buffer.from(L.CREDS.pass);
        s.write(Buffer.concat([Buffer.from([1, u.length]), u, Buffer.from([p.length]), p])); stage = 1; buf = buf.subarray(2);
      }
      if (stage === 1 && buf.length >= 2) {
        if (buf[1] !== 0) { clearTimeout(t); s.destroy(); return resolve('auth failed'); }
        const pb = Buffer.alloc(2); pb.writeUInt16BE(target);
        s.write(Buffer.concat([Buffer.from([5, 1, 0, 1, 127, 0, 0, 1]), pb])); stage = 2; buf = buf.subarray(2);
      }
      if (stage === 2 && buf.length >= 10) {
        if (buf[1] !== 0) { clearTimeout(t); s.destroy(); return resolve('connect rep=' + buf[1]); }
        s.write('GET / HTTP/1.0\r\nHost: x\r\n\r\n'); stage = 3; buf = buf.subarray(10);
      }
      if (stage === 3 && buf.toString().includes('audit-ok')) { clearTimeout(t); s.destroy(); resolve('ok'); }
    });
  });
}

async function timedRuns(n, cfgFn, label, extra = {}) {
  const runs = [];
  for (let i = 0; i < n; i++) {
    const [socks, http] = await L.freePorts(2);
    const rec = L.startXray(cfgFn(socks, http), extra);
    const ms = await L.waitPort(socks, 8000, rec);
    const httpMs = ms == null ? null : await L.waitPort(http, 8000, rec);
    await L.sleep(50);
    runs.push({ run: i + 1, socks, http, socksOpenMs: ms, httpOpenMs: httpMs, exitedEarly: rec.exit, exitAt: rec.exitAt, stdout: rec.stdout, stderr: rec.stderr });
    await L.kill(rec);
  }
  return { label, stats: L.stats(runs.map((r) => r.socksOpenMs)), runs };
}

(async () => {
  const pre = [...L.PRE_EXISTING];
  const srv = startServer();
  const web = net.createServer((c) => c.end('HTTP/1.0 200 OK\r\n\r\naudit-ok')).listen(0, '127.0.0.1');
  await new Promise((r) => web.on('listening', r));
  // Wait for the server's first inbound.
  const srvRec = { t0: L.now(), exit: null };
  srv.on('exit', (c) => (srvRec.exit = c));
  const srvReady = await L.waitPort(21001, 8000, srvRec);

  // Warm-up run (file cache), not counted.
  { const [a, b] = await L.freePorts(2); const r = L.startXray(L.appConfig(a, b)); await L.waitPort(a, 8000, r); await L.kill(r); }

  const base = await timedRuns(20, (s, h) => L.appConfig(s, h), 'XR-001 ss outbound, loglevel warning');

  // Chain check once.
  const [s1, h1] = await L.freePorts(2);
  const r1 = L.startXray(L.appConfig(s1, h1));
  await L.waitPort(s1, 8000, r1);
  const probe = await socksProbe(s1, web.address().port);
  await L.kill(r1);

  // XR-006: loglevel warning vs info vs debug, what each prints on a normal start and to which stream.
  const logs = {};
  for (const lv of ['warning', 'info', 'debug']) {
    const [a, b] = await L.freePorts(2);
    const r = L.startXray(L.appConfig(a, b, { loglevel: lv }));
    const ms = await L.waitPort(a, 8000, r);
    await L.sleep(500);
    logs[lv] = { socksOpenMs: ms, stdout: r.stdout, stderr: r.stderr };
    await L.kill(r);
  }
  const infoRuns = await timedRuns(10, (s, h) => L.appConfig(s, h, { loglevel: 'info' }), 'XR-006 loglevel info time-to-port');

  // XR-007: routing rules with geosite/geoip. No geosite.dat/geoip.dat exist next to the pinned xray.exe.
  const geo = (s, h) => { const c = L.appConfig(s, h); c.routing.rules = [{ type: 'field', domain: ['geosite:cn'], outboundTag: 'direct' }, { type: 'field', ip: ['geoip:private'], outboundTag: 'direct' }]; return c; };
  const geoRuns = await timedRuns(3, geo, 'XR-007 geosite:cn + geoip:private, no .dat files');
  const geoipOnly = await timedRuns(3, (s, h) => { const c = L.appConfig(s, h); c.routing.rules = [{ type: 'field', ip: ['geoip:private'], outboundTag: 'direct' }]; return c; }, 'XR-007b geoip:private only');
  // Plain IP/domain rules of similar size for comparison (what TunRay actually generates: no geo* references).
  const plain = await timedRuns(10, (s, h) => { const c = L.appConfig(s, h); c.routing.rules = [{ type: 'field', domain: ['domain:example.cn', 'full:a.example'], outboundTag: 'direct' }, { type: 'field', ip: ['10.0.0.0/8', '172.16.0.0/12', '192.168.0.0/16', '127.0.0.0/8'], outboundTag: 'direct' }]; return c; }, 'XR-007c plain domain/ip rules');

  srv.kill(); web.close();
  const leftover = L.xrayPids().filter((p) => !L.PRE_EXISTING.has(p));
  const f = L.save('xr-001-006-007.json', { preExistingXrayPids: pre, serverReadyMs: srvReady, serverOutput: srv.out, chainProbe: probe, base, logs, infoRuns, geoRuns, geoipOnly, plain, leftoverXrayPidsAfter: leftover });
  console.log(JSON.stringify({ file: f, serverReadyMs: srvReady, chainProbe: probe, base: base.stats, info: infoRuns.stats, geo: geoRuns.stats, geoExit: geoRuns.runs.map((r) => [r.exitedEarly, r.exitAt]), geoipOnly: geoipOnly.stats, plain: plain.stats, leftover }, null, 1));
  process.exit(0);
})();
