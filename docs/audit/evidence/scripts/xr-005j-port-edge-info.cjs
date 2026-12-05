// XR-005j: port 0 and port 70000 again at loglevel info, to see what Xray actually listens on.
const L = require('./xray-lib.cjs');
(async () => {
  const R = [];
  for (const p of [0, 70000, 65536]) {
    const [s, h] = await L.freePorts(2);
    const c = L.appConfig(s, h, { outbound: 'freedom', loglevel: 'info' }); c.inbounds[0].port = p;
    const rec = L.startXray(c);
    await L.sleep(1500);
    R.push({ port: p, exit: rec.exit, stdout: rec.stdout, stderr: rec.stderr });
    await L.kill(rec);
  }
  L.save('xr-005j-port-edge-info.json', R);
  for (const r of R) console.log(r.port, r.exit, r.stdout.map((x) => x[1].trim()).join(' | ').replace(/\d{4}\/\d\d\/\d\d [\d:.]+ /g, '').slice(0, 600));
  console.log('leftover', L.xrayPids().filter((p) => !L.PRE_EXISTING.has(p)));
  process.exit(0);
})();
