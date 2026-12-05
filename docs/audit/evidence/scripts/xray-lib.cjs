// Shared helpers for the Xray startup experiments (XR-0nn). Starts only the pinned xray.exe, tracks every PID it
// starts and kills them all on exit. Xray processes that existed before the run are recorded and never touched.
const { spawn, execFileSync } = require('child_process');
const net = require('net');
const fs = require('fs');
const path = require('path');

const XRAY = 'D:\\tunray\\core\\cores\\26.11.9\\xray.exe';
const RAW = path.join(__dirname, '..', 'xray-raw');
fs.mkdirSync(RAW, { recursive: true });

const now = () => Number(process.hrtime.bigint() / 1000n) / 1000; // ms, float

function xrayPids() {
  const out = execFileSync('tasklist', ['/FI', 'IMAGENAME eq xray.exe', '/FO', 'CSV', '/NH'], { encoding: 'utf8' });
  return out.split(/\r?\n/).filter((l) => l.startsWith('"xray.exe"')).map((l) => Number(l.split('","')[1]));
}
const PRE_EXISTING = new Set(xrayPids());
const started = new Map(); // pid -> child

function cleanup() {
  for (const [pid, c] of started) {
    if (PRE_EXISTING.has(pid)) continue; // never ours, cannot happen, but be explicit
    try { c.kill(); } catch {}
  }
}
process.on('exit', cleanup);
process.on('SIGINT', () => { cleanup(); process.exit(130); });

// Spawns xray the way TunRay does: `run -config stdin:`, stdin/stdout/stderr piped, config written then stdin closed.
function startXray(config, { raw = false, env } = {}) {
  const t0 = now();
  const child = spawn(XRAY, ['run', '-config', 'stdin:'], { stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true, env: env ? { ...process.env, ...env } : process.env });
  started.set(child.pid, child);
  const rec = { pid: child.pid, t0, stdout: [], stderr: [], exit: null, exitAt: null, child };
  child.stdout.on('data', (d) => rec.stdout.push([+(now() - t0).toFixed(1), d.toString()]));
  child.stderr.on('data', (d) => rec.stderr.push([+(now() - t0).toFixed(1), d.toString()]));
  rec.exited = new Promise((res) => child.on('exit', (code, sig) => { rec.exit = code ?? sig; rec.exitAt = +(now() - t0).toFixed(1); started.delete(child.pid); res(); }));
  child.stdin.on('error', () => {});
  child.stdin.end(raw ? config : JSON.stringify(config));
  return rec;
}

async function kill(rec) {
  if (rec.exit === null) { try { rec.child.kill(); } catch {} }
  await Promise.race([rec.exited, new Promise((r) => setTimeout(r, 3000))]);
}

// Same idea as process.rs port_open: a new connect every 2 ms, each with a 25 ms timeout, first success wins.
// Stops early when the process exits. Returns ms from rec.t0, or null.
function waitPort(port, timeoutMs, rec) {
  return new Promise((resolve) => {
    let done = false;
    const socks = new Set();
    const finish = (v) => { if (done) return; done = true; clearInterval(iv); for (const s of socks) s.destroy(); resolve(v); };
    const iv = setInterval(() => {
      if (rec && rec.exit !== null) return finish(null);
      if (now() - (rec ? rec.t0 : 0) >= timeoutMs) return finish(null);
      const s = net.connect({ host: '127.0.0.1', port });
      socks.add(s);
      const to = setTimeout(() => { s.destroy(); socks.delete(s); }, 25);
      s.on('connect', () => { clearTimeout(to); finish(+(now() - rec.t0).toFixed(1)); });
      s.on('error', () => { clearTimeout(to); socks.delete(s); });
    }, 2);
  });
}

function freePorts(n) {
  return new Promise((resolve, reject) => {
    const servers = [];
    let ready = 0;
    for (let i = 0; i < n; i++) {
      const s = net.createServer();
      servers.push(s);
      s.on('error', reject);
      s.listen(0, '127.0.0.1', () => {
        if (++ready === n) {
          const ports = servers.map((x) => x.address().port);
          let closed = 0;
          servers.forEach((x) => x.close(() => { if (++closed === n) resolve(ports); }));
        }
      });
    }
  });
}

function stats(a) {
  const s = a.filter((x) => x != null).sort((x, y) => x - y);
  if (!s.length) return { n: 0 };
  const med = s.length % 2 ? s[(s.length - 1) / 2] : (s[s.length / 2 - 1] + s[s.length / 2]) / 2;
  return { n: s.length, min: s[0], median: +med.toFixed(1), max: s[s.length - 1] };
}

const CREDS = { user: 'audit', pass: 'audit-pass-1' };
function appConfig(socks, http, { loglevel = 'warning', outbound = 'ss' } = {}) {
  const proxy = outbound === 'ss'
    ? { tag: 'proxy', protocol: 'shadowsocks', settings: { servers: [{ address: '127.0.0.1', port: 21001, method: 'aes-128-gcm', password: 'bench-pass-1' }] } }
    : { tag: 'proxy', protocol: 'freedom' };
  return {
    log: { loglevel },
    inbounds: [
      { tag: 'in-socks', listen: '127.0.0.1', port: socks, protocol: 'socks', settings: { auth: 'password', accounts: [CREDS], udp: true }, sniffing: { enabled: true, destOverride: ['http', 'tls', 'quic'], routeOnly: true } },
      { tag: 'in-http', listen: '127.0.0.1', port: http, protocol: 'http', settings: { accounts: [CREDS] } },
    ],
    outbounds: [proxy, { tag: 'direct', protocol: 'freedom' }, { tag: 'block', protocol: 'blackhole' }],
    routing: { domainStrategy: 'AsIs', rules: [] },
  };
}

function save(name, obj) {
  const f = path.join(RAW, name);
  const clean = JSON.parse(JSON.stringify(obj, (k, v) => (k === 'child' || k === 'exited' ? undefined : v)));
  fs.writeFileSync(f, JSON.stringify(clean, null, 2));
  return f;
}
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

module.exports = { XRAY, RAW, now, xrayPids, PRE_EXISTING, started, startXray, kill, waitPort, freePorts, stats, appConfig, CREDS, save, sleep, cleanup };
