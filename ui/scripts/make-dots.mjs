import fs from 'node:fs'
import path from 'node:path'
import { geoContains } from 'd3-geo'
import { feature } from 'topojson-client'

const root = path.resolve(import.meta.dirname, '..')
const topo = JSON.parse(fs.readFileSync(path.join(root, 'node_modules/world-atlas/land-110m.json'), 'utf8'))
const land = feature(topo, topo.objects.land)
const step = 1.25
const dots = []
for (let lat = 76; lat >= -56; lat -= step) {
  for (let lon = -180 + step / 2; lon < 180; lon += step) {
    if (geoContains(land, [lon, lat])) dots.push([Math.round(lon * 10) / 10, Math.round(lat * 10) / 10])
  }
}
const out = path.join(root, 'src/assets/land-dots.json')
fs.mkdirSync(path.dirname(out), { recursive: true })
fs.writeFileSync(out, JSON.stringify(dots))
console.log(dots.length, 'dots written to', out)
