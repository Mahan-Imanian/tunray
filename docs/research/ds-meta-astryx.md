# Meta Astryx: published values (read 2026-11-25)

Every value below was read from a live file, not recalled. Raw copies are in `D:/tmp/ds-measure/meta/`.

**Source keys**
- **R**: the package defaults on `:root`, from https://astryx.atmeta.com/_next/static/css/5e35f3c270940fb2.css
- **B**: the "astryx" brand theme of the docs site itself, from https://astryx.atmeta.com/_next/static/css/b0d958381f93f416.css
- **N**: the "neutral" theme that wraps every docs demo, from https://astryx.atmeta.com/_next/static/css/7c4a6d08d9a90204.css
- **G/x**: https://github.com/meta/astryx/blob/main/packages/core/src/x (StyleX source)
- **D/x**: https://astryx.atmeta.com/docs/x
- **L/x**: measured live with computed styles on https://astryx.atmeta.com/components/x. These demos render in theme N, dark mode.
- **K**: dev.meta.ai, theme `data-astryx-theme="kadabra"`. The token map is inline in the HTML, plus `/_next/static/immutable/chunks/*.css`.

## Package and licence
| Item | Value | Source |
|---|---|---|
| Official package | `@astryxdesign/core` **0.7.17**, MIT | https://registry.npmjs.org/@astryxdesign%2Fcore/latest |
| Repo | github.com/meta/astryx, public, MIT, "Copyright (c) 2026 Meta Platforms, Inc." | https://github.com/meta/astryx/blob/main/LICENSE |
| Peer deps | react >=19, react-dom >=19, @stylexjs/stylex ^0.19.0 | npm metadata |
| CSS entry points | `astryx.css`, `reset.css`, `tailwind-theme.css`, `theme/tokens(.stylex)` | npm `exports` |
| Sibling packages | cli, build, richtext, charts, native, vega, theme-{neutral, stone, matcha, gothic, y2k, butter, chocolate} | npm search `@astryxdesign` |
| Use outside Meta | Yes. MIT permits commercial use with the licence notice kept. | LICENSE |
| Name traps | `astryx` (unscoped, 0.0.0, ISC) is an unrelated third-party package. `@astryx-vue/*` and `@astryx-sv/*` are ports whose ownership was not checked. | npm |
| Fonts | "Astryx never loads font files". The default stack is the system font. | D/typography |

## Colour: default theme (R), `light-dark(light, dark)`
| Token | Light | Dark |
|---|---|---|
| background-body | #F1F4F7 | #111112 |
| background-surface / card | #FFFFFF | #1F1F22 |
| background-popover | #FFFFFF | #28292C |
| background-muted | #0536590C | #1111127F |
| background-inverted | #0A1317 | #FFFFFF |
| neutral (secondary button / selected fill) | rgba(5,54,89,.1) | rgba(223,226,229,.2) |
| overlay (scrim) | #01122866 | #11111299 |
| overlay-hover / overlay-pressed | #0536590C / #05365919 | #FFFFFF0C / #FFFFFF19 |
| text-primary | #0A1317 | #DFE2E5 |
| text-secondary | #445564 | #B0B5BB |
| text-disabled | #A4B0BC | #6F747C |
| text-accent | #0064E0 | #3E9EFB |
| icon-secondary | #4E606F | #AAAFB5 |
| border | #05365919 | #F2F4F619 |
| border-emphasized (input border) | #CCD3DB | #494D53 |
| track / skeleton | #CCD3DB | #5A5E66 |
| accent (primary) / on-accent | #0064E0 / #FFF | #0171E3 / #FFF |
| accent-muted | #0082FB33 | #0082FB3F |
| info | #0064E0 | #0064E0 |
| success | #0D8626 | #0D8626 |
| warning / on-warning | #E9AF08 / #0A1317 | #F2C00B / #0A1317 |
| error / on-error | #E3193B / #FFF | #F5394F / #0A1317 |
| *-muted (status) | the base colour at 33 alpha | the base colour at 3F alpha |
| text-green / red / yellow / blue | #09441F / #7B0210 / #753F07 / #042F97 | #A5F690 / #FFB2B8 / #FBCE03 / #AFD7FF |
| error-inverted (error toast) | #AA071E | #E3193B |
| shadow colour | rgba(5,54,89,.1) | rgba(0,0,0,.3) |

Status text, icon and border tokens alias the colour scale, for example `text-error = text-red`. There are nine hues (blue, cyan, gray, green, orange, pink, purple, red, teal, yellow), each with background (`…33`), border, icon and text tokens (R).

**Brand theme of the site (B)** overrides these values:
- accent and text-primary: #15110C (light) / #DFE2E5 (dark)
- on-accent: #FFF (light) / #15110C (dark)
- accent-muted: rgba(21,17,12,.08) / rgba(223,226,229,.14)
- background-body: #F8F4ED / #111112
- color-brand: #225BFF / #3D87FF
- display weights: 600

## Typography (R, D/typography)
| Item | Value |
|---|---|
| Family (R default) | `-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif`. Code: `"SF Mono", Monaco, Consolas, monospace`. |
| Family on the Astryx site (B, N) | Figtree, falling back to the system stack |
| Optimistic | **Not in Astryx.** Found only on Meta sites: K and meta.com (see the last section). |
| Scale rule | base 14px × 1.2^step. Line height snaps to a 4px grid, with a minimum of size + 4. |
| Weights | 400 normal, 500 medium, 600 semibold, 700 bold |
| font-size tokens (px) | 4xs 6, 3xs 7, 2xs 8, xs 10, sm 12, base 14, lg 17, xl 20, 2xl 24, 3xl 29, 4xl 35, 5xl 42 |

| Role | Size / line (px) | Weight |
|---|---|---|
| display-1 / 2 / 3 | 42/52, 35/44, 29/36 | 400 (600 in B) |
| heading-1 / 2 / 3 | 24/32, 20/28, 17/24 | 600 |
| heading-4 / 5 / 6 | 14/20, 12/20, 10/16 | 600 |
| large | 17/24 | 600 |
| body | 14/20 | 400 |
| label (buttons, field labels) | 14/20 | 500 |
| supporting (captions, chips, badges) | 12/20 | 400 |
| code | 14/20 | 400 |

## Spacing, radius, size, elevation, focus (R)
| Group | Values |
|---|---|
| Spacing (4px grid) | 0=0, 0-5=2, 1=4, 1-5=6, 2=8, 3=12, 4=16, 5=20, 6=24, 7=28, 8=32, 9=36, 10=40, 11=44, 12=48 |
| Radius | none 0, inner 4, element 8, container 12, page 28, chat = container, full 9999. B uses 8/12/16/32 (chat 28). N uses 6/10/12/28. |
| Element heights | `--size-element-sm` 28, `md` 32 (default), `lg` 36. Border width 1px. |
| shadow-low | `0 1px 1px a, 0 2px 8px a`, with a = rgba(0,0,0,.1) light / .2 dark |
| shadow-med | `0 1px 2px a, 0 2px 12px a` |
| shadow-high | `0 2px 2px a, 0 8px 24px b`, with b = .1 light / .3 dark |
| Inset rings | hover `inset 0 0 0 2px` rgba(5,54,89,.15) / rgba(223,226,229,.2). selected rgba(1,113,227,.5). success rgba(38,167,86,.3). warning rgba(226,164,0,.3). error rgba(227,25,59,.3). |
| Elevation use | none = embedded, low = in-flow but distinct, med = over page content (menus), high = over the whole UI (modal) (D/elevation) |
| Focus ring | `2px solid var(--color-accent)`, offset 3px. The outline is applied only on `:focus-visible`. Destructive buttons ring in error colour (G/Button). |
| Input focus | border turns accent, plus `inset 0 0 0 2px accent-muted`. Hover: inset 2px of border-emphasized at 30%. (G/Field/inputStyles.stylex.ts) |

## Components (G source unless marked L)
| Component | Values |
|---|---|
| Button | 28/32/36 (sm/md/lg; default md); padding 8/12; gap 8; radius element; text 14/500 |
| Button variants | primary = accent on on-accent. secondary = neutral fill. ghost = transparent. destructive = error. |
| Button states | hover overlays `linear-gradient(overlay-hover)`; press uses overlay-pressed plus `scale(0.98)`. There is no scale under a coarse pointer, under reduced motion, or while the button's popup is open. Transition: duration-fast, ease-standard. |
| Icon button | `isIconOnly` makes the button square (aspect 1/1, padding 0) at 28/32/36. Icon size: sm for sm/md, md for lg. Live: 28px round "copy" buttons, 32px round header buttons in B. |
| Text input / search | height 28/32/36; padding 4/8; gap 8; 1px border-emphasized; radius element; surface background; text 14/20; placeholder in text-secondary. L: search in B measured 32h, radius 12. |
| Select (Selector) | trigger padding 8/12, gap 8; chevron rotates 180° over duration-fast; option list padding 4; options use the menu-item styling |
| Chip (Token) | height size-element − 8 = 20/24/28; padding-x 8; gap 4; radius inner (4); 12px/500; colour background tokens (neutral, blue …) |
| Badge | 20h, padding-x 8, radius full, 12px/500. Solid info/success/warning/error, or tinted hue (`background-*` with `text-*`). |
| Segmented control | track: neutral fill, padding 2 (N renders 4), radius element. L(N): 32h track, 24h segments, padding 0/12. Selected segment: 600 weight on a raised surface; others 500 in text-secondary. Arrow-key hint "←→ to navigate". |
| Tabs (TabList) | 28/32/36 tall; padding 0/12; 1px bottom border in border colour. Selected: 600 text-primary; others 400 text-secondary. L: indicator is a 2px pill in accent, sized to the label. |
| Switch | track 40×24 (md) / 32×20 (sm), radius full. Thumb 16 off / 20 on (md), 14/16 (sm). Off track: background-gray. On track: accent; on hover, accent mixed with 15% tint. |
| Checkbox | box 20 (sm) / 24 (md), radius inner (4) |
| List row (Item) | padding-x 8; padding-y 4 compact / 8 balanced / 12 spacious; radius element; body 14 |
| List row states | hover overlay-hover; selected accent-muted; background transition 130ms (duration-fast-min) |
| Table | L: rows ~37px; cells padding 8/12, 14px; header 600 in text-secondary; 1px row divider in border colour |
| Side nav | width 260, collapsed 48; padding 8. Item 32 (md; 28/36), padding-x 8, gap 8, radius element, 400 text-primary. Active item (`aria-current`): neutral fill, weight 500. Section heading: 600 in text-secondary. Mobile top bar 48. (G/NavItem/navItemStyles.stylex.ts, G/SideNav) |
| Card | radius container (12); background-card; padding from `--container-padding-*`; optional elevation low/med/high |
| Dialog | default width 400; max-height 75dvh; surface background; radius container; shadow-high; scrim `--color-overlay` |
| Tooltip | L(N): 28h, padding 4/8, radius container, inverted background, 14/20, max-width 300. Entrance: duration-fast-max with ease-standard (165ms in N, so 230ms in R). |
| Toast | width 400; padding 16; radius container; shadow-med; inverted background (error variant uses error-inverted); gap 12; enters with an 8px translateY; example auto-hide 5000ms |
| Popover / menu | padding 4; radius container; gap 2; offset 4 from the anchor. L(N): items padding 6/8 (32h), popover background, entrance duration-fast-max. Elevation med (D/elevation). |
| Banner / inline alert | radius container; padding 12/16; title 14/600; body 12/400 in text-secondary. Tones: info/success/warning/error-muted backgrounds with on-*-muted text. Floating banners use shadow-low. |
| Status dot | 8px circle; colours icon-success / warning / error / accent; pulse animation 2s |

## Motion (R, D/motion, G/motion)
| Token or use | Value |
|---|---|
| duration-fast (micro) | **175ms**; min 130, max 230 |
| duration-medium (entrance/exit) | **410ms**; min 310, max 550 |
| duration-slow (continuous, large reveals) | **975ms**; min 730, max 1300 |
| duration-exit | = duration-fast, 175ms |
| ease-standard / entrance / move | **cubic-bezier(0.24, 1, 0.4, 1)** |
| ease-exit | cubic-bezier(0.3, 0, 0.6, 0.6) |
| Theme knobs | tempo 0.75–1.5 scales every duration. Character (crisp / standard / expressive) sets entrance and move easing. |
| Press | scale 0.98 on duration-fast. Touch release fades over duration-exit with ease-exit. |
| Springs, duration/bounce (G/motion/uikit/springs.ts) | settle 0.5/0; quickChange 0.5/0.15; emphasis 0.5/0.3; timedChange 0.5/0 |
| Springs, response/ζ | stateChange 0.55/1; directChange 0.5/0.825; menuOpen 0.32/0.8; menuClose 0.35/0.85; navigation push/pop 0.3/1 |
| Springs, mass/stiffness/damping | sheet present/dismiss 3/1000/500; alert 1/522.35/45.71 |
| Reduced motion | With a mouse, changes happen instantly. Under touch, opacity cross-fades in ≤200ms. No travel, scale or clip. |
| Exits | Tooltips, hover cards and menus may vanish instantly. Panels and dialogs exit along their entrance path. |

## Accessibility
| Item | Value | Source |
|---|---|---|
| Contrast | text ≥4.5:1 (WCAG 1.4.3); non-text ≥3:1 (1.4.11); checked by the theme generator | G/theme/contrast.ts |
| Focus visibility | 2px accent outline at 3px offset on `:focus-visible`; forced-colors fallbacks (Highlight, CanvasText) | G/Button, G/utils/focusOutline.stylex.ts |
| Target size | desktop minimum 28px (size-element-sm). Under a coarse pointer, hit areas grow invisibly toward 44×44. | R, G/Switch |
| Keyboard | arrow keys inside segmented controls (live hint); menus and lists use roving focus (`useListFocus`, `useGridFocus`, `useTreeFocus` hooks listed). Full key maps per component: not verified. | L/SegmentedControl, /components index |
| Reduced motion | honoured by every theme; no theme can loosen it | D/motion |

## Meta sites (labelled as such, not Astryx defaults)
| Site | Finding |
|---|---|
| dev.meta.ai (K) | Uses Astryx (`data-astryx-theme="kadabra"`, 189 "astryx" hits). Font: "Optimistic AI VF", Optimistic, system-ui… (variable, weights 300–800). |
| K colours | accent rgba(0,64,220) / rgba(65,157,255); body #FFF / #181819; surface #FFF / #28292B; text-primary #111112 / #FFF |
| K colours (cont.) | text-secondary rgba(0,4,9,.59) / rgba(242,247,255,.53); border 10% black / 12% white; neutral 5% / 12% |
| K motion | duration-fast 150 (115–200); medium 300 (225–400); ease-standard cubic-bezier(0.2,0.7,0.2,1) |
| K shape and focus | radius-element round(height/4, 4px) (8 at 32px); container 16; base font 1rem; focus colour background-inverted |
| K shadows | elevation-1 `0 2px 4px #00000029, 0 0 0 1px #0000000a`; elevation-3 `0 8px 24px #0000001a, 0 2px 16px #0000000a, 0 0 0 1px #00000005`; elevation-5 `0 16px 56px #0000002e, 0 6px 8px #00000014, 0 0 0 1px #00000005` |
| meta.com | Homepage returned HTTP 400 to curl, but its fbcdn CSS bundle loaded. It uses Optimistic, "Optimistic AI VF", Optimistic Display and Optimistic Mono, with curves such as cubic-bezier(.4,0,.2,1) and (.165,.84,.44,1). No Astryx token names were found. |
| ai.meta.com | HTTP 400, directly and through the proxy: not found |
| Optimistic licence | not found. The files are served from Meta's CDN and are not in any npm package. |
