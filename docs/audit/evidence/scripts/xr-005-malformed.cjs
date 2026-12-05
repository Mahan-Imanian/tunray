// XR-005: malformed configs on stdin. Exit code, time to exit, which stream carries the error.
const { spawn } = require('child_process');
const L = require('./xray-lib.cjs');

async function run(id, desc, payload, raw = false) {
  const [socks, http] = await L.freePorts(2);
  const cfg = typeof payload === 'function' ? payload(socks, http) : payload;
  const rec = L.startXray(cfg, { raw });
  const socksMs = await L.waitPort(socks, 5000, rec);
  await Promise.race([rec.exited, L.sleep(5000)]);
  const running = rec.exit === null;
  await L.kill(rec);
  return { id, desc, exit: running ? 'still running at 5 s (killed)' : rec.exit, exitMs: rec.exitAt, socksOpenMs: socksMs, stdout: rec.stdout, stderr: rec.stderr };
}

(async () => {
  const R = [];
  R.push(await run('XR-005a', 'truncated JSON', (s, h) => JSON.stringify(L.appConfig(s, h, { outbound: 'freedom' })).slice(0, 120), true));
  R.push(await run('XR-005b', 'unknown inbound protocol "sockz"', (s, h) => { const c = L.appConfig(s, h, { outbound: 'freedom' }); c.inbounds[0].protocol = 'sockz'; return c; }));
  R.push(await run('XR-005c', 'socks inbound port 0', (s, h) => { const c = L.appConfig(s, h, { outbound: 'freedom' }); c.inbounds[0].port = 0; return c; }));
  R.push(await run('XR-005d', 'socks inbound port 70000', (s, h) => { const c = L.appConfig(s, h, { outbound: 'freedom' }); c.inbounds[0].port = 70000; return c; }));
  R.push(await run('XR-005e', 'no outbounds key', (s, h) => { const c = L.appConfig(s, h, { outbound: 'freedom' }); delete c.outbounds; return c; }));
  R.push(await run('XR-005f', 'empty stdin', '', true));
  R.push(await run('XR-005g', 'unknown outbound protocol "shadowsockz"', (s, h) => { const c = L.appConfig(s, h); c.outbounds[0].protocol = 'shadowsockz'; return c; }));

  // XR-005h: stdin left open with no config (a spare that never gets its config written).
  {
    const [socks] = await L.freePorts(1);
    const t0 = L.now();
    const c = spawn(L.XRAY, ['run', '-config', 'stdin:'], { stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true });
    L.started.set(c.pid, c);
    const rec = { t0, exit: null, stdout: [], stderr: [] };
    c.stdout.on('data', (d) => rec.stdout.push([+(L.now() - t0).toFixed(1), d.toString()]));
    c.stderr.on('data', (d) => rec.stderr.push([+(L.now() - t0).toFixed(1), d.toString()]));
    c.on('exit', (code) => { rec.exit = code; rec.exitAt = +(L.now() - t0).toFixed(1); });
    await L.sleep(8000);
    const running = rec.exit === null;
    c.kill(); await L.sleep(300); L.started.delete(c.pid);
    R.push({ id: 'XR-005h', desc: 'stdin left open, nothing written, observed 8 s', exit: running ? 'still running at 8 s (killed)' : rec.exit, exitMs: rec.exitAt, stdout: rec.stdout, stderr: rec.stderr });
  }
  // XR-005i: valid config written but stdin never closed (no EOF).
  {
    const [socks, http] = await L.freePorts(2);
    const t0 = L.now();
    const c = spawn(L.XRAY, ['run', '-config', 'stdin:'], { stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true });
    L.started.set(c.pid, c);
    const rec = { t0, exit: null, stdout: [], stderr: [] };
    c.stdout.on('data', (d) => rec.stdout.push([+(L.now() - t0).toFixed(1), d.toString()]));
    c.stderr.on('data', (d) => rec.stderr.push([+(L.now() - t0).toFixed(1), d.toString()]));
    c.on('exit', (code) => { rec.exit = code; rec.exitAt = +(L.now() - t0).toFixed(1); });
    c.stdin.write(JSON.stringify(L.appConfig(socks, http, { outbound: 'freedom' })));
    const socksMs = await L.waitPort(socks, 8000, rec);
    const running = rec.exit === null;
    c.kill(); await L.sleep(300); L.started.delete(c.pid);
    R.push({ id: 'XR-005i', desc: 'valid config written, stdin not closed, polled 8 s', exit: running ? 'still running (killed)' : rec.exit, exitMs: rec.exitAt, socksOpenMs: socksMs, stdout: rec.stdout, stderr: rec.stderr });
  }
  L.save('xr-005-malformed.json', R);
  for (const r of R) console.log(JSON.stringify({ id: r.id, desc: r.desc, exit: r.exit, exitMs: r.exitMs, socksOpenMs: r.socksOpenMs, stdoutChunks: r.stdout.length, stderrChunks: r.stderr.length, last: ((r.stdout.at(-1) || r.stderr.at(-1) || [])[1] || '').trim().slice(0, 300) }));
  console.log('leftover', L.xrayPids().filter((p) => !L.PRE_EXISTING.has(p)));
  process.exit(0);
})();
