// XR-002: the check-then-bind race. Picks ports like free_ports (bind 127.0.0.1:0, read, close), lets another
// process take one, then starts Xray on it. Records exit, code, streams, timing, and whether a TCP connect to the
// socks port succeeds anyway (what TunRay's port_open would take as "ready").
const { spawn } = require('child_process');
const L = require('./xray-lib.cjs');

const NODE_LISTEN = (host, port) => ['node', ['-e', `require('net').createServer(c=>c.destroy()).listen(${port},'${host}',()=>console.log('ready'));setInterval(()=>{},1e6)`]];
const NODE_UDP = (host, port) => ['node', ['-e', `const s=require('dgram').createSocket('udp4');s.bind(${port},'${host}',()=>console.log('ready'));setInterval(()=>{},1e6)`]];
// A connected socket whose local end is 127.0.0.1:port (no listener on it), like another app's outgoing loopback connection.
const NODE_OUTBOUND = (port) => ['node', ['-e', `const n=require('net');const srv=n.createServer(()=>{}).listen(0,'127.0.0.1',()=>{const c=n.connect({host:'127.0.0.1',port:srv.address().port,localAddress:'127.0.0.1',localPort:${port}},()=>console.log('ready'));c.on('error',e=>console.log('err '+e.code))});setInterval(()=>{},1e6)`]];
const PS_LISTEN = (host, port) => ['powershell', ['-NoProfile', '-Command', `$l=[System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Parse('${host}'),${port});$l.Start();Write-Output ready;[Console]::Out.Flush();Start-Sleep 60`]];

function startBlocker([cmd, args]) {
  return new Promise((resolve) => {
    const b = spawn(cmd, args, { stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true });
    let out = '';
    const t = setTimeout(() => resolve({ b, out: out + ' [no ready in 15s]' }), 15000);
    b.stdout.on('data', (d) => { out += d; if (out.includes('ready') || out.includes('err')) { clearTimeout(t); resolve({ b, out: out.trim() }); } });
    b.stderr.on('data', (d) => (out += d));
  });
}

async function trial(id, desc, which, blockerFn) {
  const [socks, http] = await L.freePorts(2);
  const port = which === 'http' ? http : socks;
  const blk = await startBlocker(blockerFn(port));
  const rec = L.startXray(L.appConfig(socks, http, { outbound: 'freedom' }));
  // TunRay port_open semantics: exit-aware (wait_port_or_exit) and exit-blind (wait_port).
  const [exitAware, exitBlind] = await Promise.all([L.waitPort(socks, 8000, rec), L.waitPort(socks, 3000, { t0: rec.t0, exit: null })]);
  await Promise.race([rec.exited, L.sleep(3000)]);
  const stillRunning = rec.exit === null;
  await L.kill(rec);
  blk.b.kill();
  return { id, desc, socks, http, blockedPort: port, blocker: blk.out, xrayExitCode: stillRunning ? 'still running after 3 s (killed)' : rec.exit, xrayExitMs: rec.exitAt, connectOkMs_exitAware: exitAware, connectOkMs_exitBlind: exitBlind, falseReady: exitAware != null && (rec.exitAt == null || exitAware < rec.exitAt) && !stillRunning, stdout: rec.stdout, stderr: rec.stderr };
}

(async () => {
  const results = [];
  results.push(await trial('XR-002a', 'node TCP listener on 127.0.0.1:socksPort', 'socks', (p) => NODE_LISTEN('127.0.0.1', p)));
  results.push(await trial('XR-002b', 'node TCP listener on 0.0.0.0:socksPort', 'socks', (p) => NODE_LISTEN('0.0.0.0', p)));
  results.push(await trial('XR-002c', '.NET TcpListener on 127.0.0.1:socksPort', 'socks', (p) => PS_LISTEN('127.0.0.1', p)));
  results.push(await trial('XR-002d', '.NET TcpListener on 0.0.0.0:socksPort', 'socks', (p) => PS_LISTEN('0.0.0.0', p)));
  results.push(await trial('XR-002e', 'node TCP listener on 127.0.0.1:httpPort (socks port free)', 'http', (p) => NODE_LISTEN('127.0.0.1', p)));
  results.push(await trial('XR-002f', 'connected outbound socket with local end 127.0.0.1:socksPort, no listener', 'socks', (p) => NODE_OUTBOUND(p)));
  results.push(await trial('XR-002g', 'node UDP socket on 127.0.0.1:socksPort (socks inbound has udp:true)', 'socks', (p) => NODE_UDP('127.0.0.1', p)));
  L.save('xr-002-port-race.json', results);
  for (const r of results) console.log(JSON.stringify({ id: r.id, blocker: r.blocker, exit: r.xrayExitCode, exitMs: r.xrayExitMs, connAware: r.connectOkMs_exitAware, connBlind: r.connectOkMs_exitBlind, falseReady: r.falseReady, stdoutLast: (r.stdout.at(-1) || [])[1], stderr: r.stderr.length }));
  console.log('leftover', L.xrayPids().filter((p) => !L.PRE_EXISTING.has(p)));
  process.exit(0);
})();
