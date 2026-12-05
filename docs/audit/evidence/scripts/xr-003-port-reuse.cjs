// XR-003: how often bind(127.0.0.1:0)-then-close hands out a port that the next fresh bind(127.0.0.1:0) gets again,
// and whether two consecutive free_ports(2)-style calls overlap. Also records the range the ports come from.
const L = require('./xray-lib.cjs');
const { execFileSync } = require('child_process');

(async () => {
  const N = 1000;
  let sameAsPrev = 0, sameAsAnyOfLast2 = 0, overlap2 = 0;
  const all = [];
  const overlapSamples = [];
  let prevPair = null;
  for (let i = 0; i < N; i++) {
    const [a] = await L.freePorts(1);
    const [b] = await L.freePorts(1);
    if (a === b) sameAsPrev++;
    all.push(a, b);
    const pair = await L.freePorts(2);
    const pair2 = await L.freePorts(2);
    const ov = pair.filter((p) => pair2.includes(p));
    if (ov.length) { overlap2++; if (overlapSamples.length < 10) overlapSamples.push([pair, pair2]); }
    if (prevPair && pair.some((p) => prevPair.includes(p))) sameAsAnyOfLast2++;
    prevPair = pair2;
  }
  // Sequential pattern: how often b === a + 1.
  let plusOne = 0;
  for (let i = 0; i < all.length; i += 2) if (all[i + 1] === all[i] + 1) plusOne++;
  const range = execFileSync('netsh', ['int', 'ipv4', 'show', 'dynamicport', 'tcp'], { encoding: 'utf8' });
  const excluded = execFileSync('netsh', ['int', 'ipv4', 'show', 'excludedportrange', 'protocol=tcp'], { encoding: 'utf8' });
  const res = { iterations: N, singleCloseThenRebindSamePort: sameAsPrev, freePorts2_overlap_consecutive: overlap2, freePorts2_overlap_withPreviousIteration: sameAsAnyOfLast2, nextPortIsPlusOne: plusOne, min: Math.min(...all), max: Math.max(...all), distinct: new Set(all).size, overlapSamples, first40: all.slice(0, 40), netshDynamicPortTcp: range, netshExcludedTcp: excluded };
  L.save('xr-003-port-reuse.json', res);
  console.log(JSON.stringify({ ...res, netshExcludedTcp: undefined, first40: undefined }, null, 1));
  console.log(range);
  process.exit(0);
})();
