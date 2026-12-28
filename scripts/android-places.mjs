// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

// Makes android/app/src/main/assets/places.bin: which country each IPv4 address is in, for a flag before a server is
// tested. Leaves out networks whose addresses are used from everywhere, such as Cloudflare's.
//
// node scripts/android-places.mjs <countries.csv> <networks.tsv.gz>
// countries.csv: geo-whois-asn-country-ipv4-num.csv from the npm package @ip-location-db/geo-whois-asn-country (CC0)
// networks.tsv.gz: https://iptoasn.com/data/ip2asn-v4.tsv.gz (public domain)
//
// The file: the number of countries, their codes of two letters, then for each range the addresses skipped since the
// last one, its length less one (both 7 bits a byte, lowest first) and its country's place in the list.

import { readFileSync, writeFileSync } from 'node:fs'
import { gunzipSync } from 'node:zlib'

const [, , countries, networks] = process.argv
const number = (ip) => ip.split('.').reduce((a, b) => a * 256 + Number(b), 0)
const anywhere = /cloudflare|fastly|akamai|prolexic|g-core|gcore|cdn77|bunny|edgecast|imperva|incapsula|arvancloud|abr arvan/i

const spread = gunzipSync(readFileSync(networks)).toString().trim().split('\n').map((l) => l.split('\t'))
  .filter((r) => r[2] === '0' || (anywhere.test(r[4]) && !/linode/i.test(r[4])))
  .map((r) => [number(r[0]), number(r[1])])

// A few networks lie inside another country's. The smaller one wins, and the larger one goes on after it.
const lines = []
for (const line of readFileSync(countries, 'utf8').trim().split('\n')) {
  const [a, b, code] = line.split(',')
  const [from, to] = [Number(a), Number(b)]
  const over = []
  while (lines.length && lines.at(-1)[1] >= from) over.unshift(lines.pop())
  for (const [x, y, c] of over) if (x < from) lines.push([x, from - 1, c])
  lines.push([from, to, code])
  for (const [x, y, c] of over) if (y > to) lines.push([Math.max(x, to + 1), y, c])
}

const ranges = []
let at = 0
for (const [start, to, code] of lines) {
  let from = start
  while (at > 0 && spread[at - 1][1] >= from) at--
  while (at < spread.length && spread[at][1] < from) at++
  const add = (x, y) => {
    if (y < x) return
    const last = ranges.at(-1)
    if (last && last[2] === code && x - last[1] === 1) last[1] = y
    else ranges.push([x, y, code])
  }
  for (let i = at; i < spread.length && spread[i][0] <= to; i++) {
    add(from, spread[i][0] - 1)
    from = Math.max(from, spread[i][1] + 1)
  }
  add(from, to)
}

const codes = [...new Set(ranges.map((r) => r[2]))].sort()
const out = [codes.length, ...codes.flatMap((c) => [c.charCodeAt(0), c.charCodeAt(1)])]
const put = (n) => {
  for (; n > 127; n = Math.floor(n / 128)) out.push((n % 128) + 128)
  out.push(n)
}
let next = 0
for (const [a, b, c] of ranges) {
  if (a < next || b < a) throw new Error(`ranges overlap at ${a}`)
  put(a - next)
  put(b - a)
  out.push(codes.indexOf(c))
  next = b + 1
}
writeFileSync(new URL('../android/app/src/main/assets/places.bin', import.meta.url), Buffer.from(out))
console.log(`${ranges.length} ranges, ${codes.length} countries, ${out.length} bytes`)
