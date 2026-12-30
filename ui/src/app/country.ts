// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

// Capital pairs in server names that mean something else than a country.
const NOT_COUNTRY = new Set(['WS', 'TV', 'IP', 'ID', 'VIP', 'TCP', 'UDP', 'TLS', 'SS', 'CF', 'LA'])
// Codes that are also English words. They count only next to a number or a separator, as in NO-1.
const ALSO_WORDS = new Set(['AM', 'AS', 'AT', 'BE', 'DO', 'IN', 'IS', 'IT', 'ME', 'MY', 'NO', 'SO', 'TO'])
const MORE_NAMES: Record<string, string> = { US: 'USA America', GB: 'UK Britain England', AE: 'UAE Emirates' }
/** Every country, by its two letters. */
export const COUNTRIES = 'AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ BR BS BT BV BW BY BZ CA CC CD CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ DE DJ DK DM DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO FR GA GB GD GE GF GG GH GI GL GM GN GP GQ GR GS GT GU GW GY HK HM HN HR HT HU ID IE IL IM IN IO IQ IR IS IT JE JM JO JP KE KG KH KI KM KN KP KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MF MG MH MK ML MM MN MO MP MQ MR MS MT MU MV MW MX MY MZ NA NC NE NF NG NI NL NO NP NR NU NZ OM PA PE PF PG PH PK PL PM PN PR PS PT PW PY QA RE RO RS RU RW SA SB SC SD SE SG SH SI SJ SK SL SM SN SO SR SS ST SV SX SY SZ TC TD TF TG TH TJ TK TL TM TN TO TR TT TV TW TZ UA UG UM US UY UZ VA VC VE VG VI VN VU WF WS YE YT ZA ZM ZW XK'.split(' ')
const EN = new Intl.DisplayNames(['en'], { type: 'region' })

/** The country a server's name gives, from a flag emoji or a separate code such as DE. */
export function countryOf(name: string): string | null {
  const flag = /[\u{1F1E6}-\u{1F1FF}]{2}/u.exec(name)
  if (flag) return String.fromCharCode(...[...flag[0]].map((c) => c.codePointAt(0)! - 0x1f1e6 + 65))
  if (/(?<![A-Za-z0-9])USA(?![A-Za-z])/.test(name)) return 'US'
  for (const m of name.matchAll(/(?<![A-Za-z0-9])[A-Z]{2}(?![A-Za-z])/g)) {
    const code = m[0]
    const before = name.slice(0, m.index)
    const after = name.slice(m.index + 2)
    if (NOT_COUNTRY.has(code)) continue
    // 50 GB is an amount of data.
    if (code === 'GB' && /\d\s*$/.test(before)) continue
    if (ALSO_WORDS.has(code) && !/^(\s*\d|\s*[-_|\])])/.test(after) && !/[-_|[(]\s*$/.test(before)) continue
    if (EN.of(code) !== code) return code === 'UK' ? 'GB' : code
  }
  return null
}

/** The country a server's name spells out in English, such as Germany 1. */
export const countryNamed = (name: string) => COUNTRIES.find((c) => new RegExp(`(?<!\\p{L}|New )${EN.of(c)}(?!\\p{L})`, 'iu').test(name)) ?? null

/** What people type for a country: its code, its English name and other common names. */
export const countryTerms = (code: string) => `${code} ${EN.of(code) ?? ''} ${MORE_NAMES[code] ?? ''}`

/** Whether `needle` starts a word of `words`, so "oman" doesn't find Romania. Both in lower case. */
export const startsWord = (words: string, needle: string) => ` ${words}`.includes(` ${needle}`)
