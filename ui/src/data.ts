export type Server = {
  id: string
  name: string
  country: string
  city: string
  transport: string
  group: string
  delay: number | null
}

export const SERVERS: Server[] = [
  { id: 'de-fra-01', name: 'de-fra-01', country: 'DE', city: 'Frankfurt', transport: 'VLESS · REALITY · Vision', group: 'Main subscription', delay: 82 },
  { id: 'nl-ams-02', name: 'nl-ams-02', country: 'NL', city: 'Amsterdam', transport: 'VLESS · XHTTP', group: 'Main subscription', delay: 95 },
  { id: 'home-vps', name: 'home-vps', country: 'NL', city: 'My VPS', transport: 'VLESS · REALITY · Vision', group: 'Added by hand', delay: 88 },
  { id: 'fi-hel-01', name: 'fi-hel-01', country: 'FI', city: 'Helsinki', transport: 'VLESS · REALITY · Vision', group: 'Main subscription', delay: 140 },
  { id: 'tr-ist-03', name: 'tr-ist-03', country: 'TR', city: 'Istanbul', transport: 'Hysteria2', group: 'Main subscription', delay: 188 },
  { id: 'us-nyc-04', name: 'us-nyc-04', country: 'US', city: 'New York', transport: 'Trojan', group: 'Backup provider', delay: null },
]

export const SITE_TESTS = [
  { name: 'Google', delay: 74 },
  { name: 'YouTube', delay: 96 },
  { name: 'GitHub', delay: 91 },
  { name: 'Telegram', delay: 218 },
]

export function delayTone(d: number | null): 'ok' | 'warn' | 'bad' | 'none' {
  if (d == null) return 'none'
  if (d < 150) return 'ok'
  if (d < 300) return 'warn'
  return 'bad'
}
