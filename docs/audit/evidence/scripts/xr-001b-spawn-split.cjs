// XR-001b: splits the ~250 ms: time inside spawn() (CreateProcess) vs time from spawn() return to first stdout byte,
// for xray.exe (run -config stdin:) and `xray version`.
const { spawn } = require('child_process');
const L = require('./xray-lib.cjs');
(async () => {
  const out = [];
  for (let i = 0; i < 10; i++) {
    for (const args of [['version'], ['run', '-config', 'stdin:']]) {
      const t0 = L.now();
      const c = spawn(L.XRAY, args, { stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true });
      L.started.set(c.pid, c);
      const tSpawn = L.now() - t0;
      const first = await new Promise((r) => { c.stdout.once('data', () => r(L.now() - t0)); if (args[0] === 'run') c.stdin.end('{"inbounds":[],"outbounds":[{"protocol":"freedom"}]}'); });
      c.kill(); await new Promise((r) => c.on('exit', r)); L.started.delete(c.pid);
      out.push({ args: args.join(' '), spawnCallMs: +tSpawn.toFixed(1), firstStdoutMs: +first.toFixed(1) });
    }
  }
  const by = (a) => out.filter((o) => o.args === a);
  const res = { runs: out, version: { spawn: L.stats(by('version').map((o) => o.spawnCallMs)), first: L.stats(by('version').map((o) => o.firstStdoutMs)) }, run: { spawn: L.stats(by('run -config stdin:').map((o) => o.spawnCallMs)), first: L.stats(by('run -config stdin:').map((o) => o.firstStdoutMs)) } };
  L.save('xr-001b-spawn-split.json', res);
  console.log(JSON.stringify({ version: res.version, run: res.run, leftover: L.xrayPids().filter((p) => !L.PRE_EXISTING.has(p)) }));
  process.exit(0);
})();
