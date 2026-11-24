export type Server = {
  id: string
  name: string
  country: string
  city: string
  protocol: string
  transport: string
  group: string
  delay: number | null
  loc: [number, number]
}

export const YOU: [number, number] = [30.04, 31.24]

export const SERVERS: Server[] = [
  { id: 'de-fra-01', name: 'de-fra-01', country: 'Germany', city: 'Frankfurt', protocol: 'VLESS', transport: 'REALITY · Vision', group: 'Main subscription', delay: 82, loc: [50.11, 8.68] },
  { id: 'nl-ams-02', name: 'nl-ams-02', country: 'Netherlands', city: 'Amsterdam', protocol: 'VLESS', transport: 'XHTTP', group: 'Main subscription', delay: 95, loc: [52.37, 4.9] },
  { id: 'home-vps', name: 'home-vps', country: 'Netherlands', city: 'Rotterdam', protocol: 'VLESS', transport: 'REALITY · Vision', group: 'Added by hand', delay: 88, loc: [51.92, 4.48] },
  { id: 'fi-hel-01', name: 'fi-hel-01', country: 'Finland', city: 'Helsinki', protocol: 'VLESS', transport: 'REALITY · Vision', group: 'Main subscription', delay: 140, loc: [60.17, 24.94] },
  { id: 'tr-ist-03', name: 'tr-ist-03', country: 'Türkiye', city: 'Istanbul', protocol: 'Hysteria2', transport: 'QUIC', group: 'Main subscription', delay: 188, loc: [41.01, 28.98] },
  { id: 'us-nyc-04', name: 'us-nyc-04', country: 'United States', city: 'New York', protocol: 'Trojan', transport: 'TLS', group: 'Backup provider', delay: null, loc: [40.71, -74.0] },
]

export const SITE_TESTS = [
  { site: 'Google', delay: 74 },
  { site: 'YouTube', delay: 96 },
  { site: 'GitHub', delay: 91 },
  { site: 'Telegram', delay: 218 },
]

export function delayTone(d: number | null): 'ok' | 'warn' | 'bad' | 'none' {
  if (d == null) return 'none'
  if (d < 150) return 'ok'
  if (d < 300) return 'warn'
  return 'bad'
}
