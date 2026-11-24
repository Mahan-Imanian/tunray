# Premium reference: Linear, Raycast, Arc, cmdk

Measured 2026-11-25 from live CSS, published source and official posts. Every value below was read from a file or page, not recalled.
"not found" means the source wasn't public or didn't state it. Marketing-site mockups of an app are labelled "mockup": they are hand-built replicas, close to the real app but not the app's own CSS.

Short source keys (full URLs):
- **L-tok**: https://static.linear.app/web/_next/static/css/CJXEDK3i.css (theme blocks `[data-theme=dark|light|glass]`)
- **L-app**: https://static.linear.app/client/assets/style-hAjCBLN0.css (web app stylesheet, linked from https://linear.app/login)
- **L-menu**: https://static.linear.app/web/_next/static/css/D7fSgGbB.css · **L-dlg**: .../BTQ-VOOr.css · **L-tip**: .../Cj2HgZSq.css · **L-mock**: .../D7oY0szr.css · **L-shim**: .../R1bMIsN1.css (all under `static.linear.app/web/_next/static/css/`)
- **L-2024**: https://linear.app/now/how-we-redesigned-the-linear-ui (Mar 28 2024) · **L-2026**: https://linear.app/now/behind-the-latest-design-refresh (Mar 12 2026)
- **R-web**: https://www.raycast.com/_next/static/immutable/chunks/05hh-jx308ajy.css (window mockups, `[data-platform=windows]` overrides) · **R-base**: .../179qly6l__6ig.css
- **R-win**: https://www.raycast.com/_next/static/immutable/chunks/35vke9fddir6b.css (from https://www.raycast.com/windows)
- **A-web**: https://arc.net/_next/static/css/11bf1c679fbe75cb.css (`.farewell .window--arc` mockup)
- **cmdk**: https://registry.npmjs.org/cmdk/latest, https://unpkg.com/cmdk@1.1.1/dist/index.d.ts, https://github.com/pacocoursey/cmdk

## 1. Linear

### Colour tokens (marketing site, L-tok)
The web app's colours are **not in static CSS**: L-app only declares `--color-bg-primary: initial` etc. They are generated at runtime from three inputs (base colour, accent colour, contrast) in LCH (L-2024). The 2026 refresh moved defaults from "a cool, blue-ish hue" to "a warmer gray", dimmed the sidebar "a few notches" and softened border contrast (L-2026). No numbers were published for those.

| Token | Dark | Light |
|---|---|---|
| bg-level-0 / 1 / 2 / 3 | `#08090a` / `#0f1011` / `#141516` / `#191a1b` | `#fff` / `#f8f8f8` / `#f4f4f4` / `#f0f0f0` |
| bg-primary / secondary / tertiary / quaternary | `#08090a` / `#1c1c1f` / `#232326` / `#28282c` | `#fff` / `#f9f8f9` / `#f4f2f4` / `#eeedef` |
| bg-panel · bg-translucent | `#0f1011` · `#ffffff0d` | n/a · `#00000005` |
| border-primary / secondary / tertiary | `#23252a` / `#34343a` / `#3e3e44` | `#e9e8ea` / `#e4e2e4` / `#dcdbdd` |
| border-translucent / -strong | `#ffffff0d` / `#ffffff14` | `#0000000d` / `#00000014` |
| line-primary / secondary / tertiary | `#37393a` / `#202122` / `#18191a` | `#d4d4d6` / `#eaeaeb` / `#f0f0f0` |
| text primary / secondary / tertiary / quaternary | `#f7f8f8` / `#d0d6e0` / `#8a8f98` / `#62666d` | `#282a30` / `#3c4149` / `#6f6e77` / `#86848d` |
| accent / hover / tint | `#7170ff` / `#828fff` / `#18182f` | `#7170ff` / `#8989f0` / `#f1f1ff` |
| brand-bg (indigo) | `#5e6ad2` | `#7070ff` |
| selection-bg | `color-mix(in lch, brand, black 10%)` | `color-mix(in lch, brand, transparent 64%)` |
| overlay | `#000000d9` | `#ffffffa6` |
| status | red `#eb5757`, green `#27a644`, orange `#fc7840`, yellow `#f0bf00`, blue `#4ea7fc`, teal `#00b8cc` | same |

A "glass" theme also exists: bg `#000212`, surfaces `#ffffff08/12/26`, borders `#ffffff14/1f/26`, text-secondary `#b4bcd0` (L-tok).

### Typography
| Item | Value | Source |
|---|---|---|
| UI family | `"Inter Variable", "SF Pro Display", -apple-system, …, "Segoe UI", Roboto…` (InterVariable.woff2 v4.1, weight 100–900) | L-app, login.html `@font-face` |
| Headings | Inter Display for headings, regular Inter for everything else (stated) | L-2024 |
| Inter Display in CSS | not found in any fetched stylesheet | L-tok, L-app |
| Features | `font-feature-settings: "cv01","ss03"`; `font-variation-settings: "opsz" auto` | L-tok |
| Mono | `"Berkeley Mono"`, features `"cv01","ss02"` | L-tok |
| App sizes | micro 11px (.6875rem), mini 12px, small 13px (.8125rem), regular 15px (.9375rem), large 18px; title3/2/1 20/24/36px | L-app |
| App weights | normal **450**, medium 500, semibold 600, bold 700 | L-app |
| Marketing weights | 400 / **510** / **590** / 680 | L-tok |
| Text scale (size / line-height / tracking) | tiny 10/1.5/−.015em · micro 12/1.4/0 · mini 13/1.5/−.01em · small 14/1.5/−.013em · regular 15/1.6/−.011em · large 17/1.6/0 | L-tok |
| Titles | title-1 17px/1.4/−.012em · title-2 20/1.33 · title-3 24/1.33 · title-4 32/1.125/−.022em · title-6 48/1/−.022em; all weight semibold | L-tok |

### Shape, depth, blur
| Item | Value | Source |
|---|---|---|
| Radius scale | 4, 6, 8, 12, 16, 24, 32, 9999px | L-tok |
| Menu popup | radius **14px**, 1px border `#ffffff14`, bg `#08090ae6`, `blur(20px)`, shadow `0 8px 32px #08090a`, padding 5px 0, min-width 175px | L-menu |
| Menu item | height **32px**, padding 0 15px, gap 8px, 13px, weight 450; highlight pill inset 0 5px, radius 8px, `#ffffff14` | L-menu |
| Hairline | `--border-hairline: 1px`, **0.5px** on ≥2x displays | L-tok |
| Inset border trick | `box-shadow: inset 0 0 0 1px var(--color-border-primary)`; edge highlight border `#ffffff0f`–`#ffffff1f` | L-tok, L-mock |
| Shadows (dark) | low `0 2px 4px #0000001a` · medium `0 4px 24px #0003` · high `0 7px 32px #00000059` | L-tok |
| Shadows (light) | tiny `0 1px 1px #00000017` · low `0 1px 4px -1px #00000017` · medium `0 3px 12px #00000017` · high `0 7px 24px #0000000f`; stack-low starts with `0 -1px 1px #0000001c inset` | L-tok |
| Blur | header `blur(20px)` on `#0b0b0bcc` (dark) / `#fffc` (light); app floating surfaces `blur(30px) saturate(180%)` | L-tok, L-app |
| Focus ring | 2px solid, offset 2px (light `#0006`) | L-tok |

### Layout and density
| Item | Value | Source |
|---|---|---|
| Sidebar width | **232px** (mockup); app frame radius 12px, frame padding 8px | L-mock |
| Sidebar nav item | **28px** tall, radius 8px, padding-inline 7px, 13px medium, icon box 20px | L-mock |
| List row | 40px (mockup issue row); property rows 24px | L-mock |
| Real app sidebar width / row height | not found (app layout values are runtime/atomic classes) | L-app |
| Scrollbar | 12px, min thumb 32px | L-app |

### Motion
| Item | Value | Source |
|---|---|---|
| Speeds | highlightFadeIn **0s**, highlightFadeOut **.15s**, quick **.1s**, regular **.25s**, slow **.35s** | L-app |
| Most common transition | `.16s var(--ease-out-quad)` (`cubic-bezier(.25,.46,.45,.94)`) on background/color | L-tok |
| Menu enter / exit | opacity + `scale(.98)`, **80ms** in / **60ms** out, ease-out-quad | L-menu |
| Dialog | `scaleIn` .98→1 over **.18s** | L-dlg |
| Tooltip | scale .9→1 over **.12s** ease-out-quad | L-tip |
| Easing set | full Penner set, e.g. out-quart `(.165,.84,.44,1)`, out-quint `(.23,1,.32,1)`, out-expo `(.19,1,.22,1)` | L-tok |

## 2. Raycast
No official design doc gives window size or row height. raycast/extensions documents the API (List, Grid, ActionPanel), not pixels. The values below come from raycast.com's own window mockups, which ship a `[data-platform=windows]` variant.

| Item | macOS mockup | Windows mockup | Source |
|---|---|---|---|
| Window size | 750 × 475px (`--chat-width`, `--chat-height`) | same; /windows hero 775 × 531px | R-web, R-win |
| Window radius | **26px** | **8px** | R-web |
| Window bg / font | `#111217`, Inter | `#262626`, `"Segoe UI Variable","Segoe UI"` | R-web |
| Material | bg 96–98% opaque + `blur(30px)`; shadow `0 16px 48px 8px #0003, 0 0 0 .5px #000000bf, 0 4px 8px #0006, 0 12px 32px #000c` | **no blur**, `linear-gradient(#262626f5,#1e1e1ef5)`, shadow `0 12px 24px 6px #0003` | R-web |
| Inner highlight (`:after`) | `inset 0 .5px #ffffff1a, inset 0 0 0 1px #ffffff1a` | `inset 0 0 0 1px #ffffff1a` | R-web |
| Search header | 64px, padding 0 16px, gap 12px | 66px + 1px `#ffffff1a` bottom border | R-web |
| List row | **38px**, radius 10px, padding 0 8px, gap 12px, 13px/400, icon 22px; selected `#ffffff1a`; subtitle `#fff9` | radius 4px (36→32px for menu items) | R-web |
| Press feedback | `scale(.98)`, `.15s cubic-bezier(.34,1.56,.64,1)` | same | R-web |
| Action bar (footer) | pill 36px, 12px/16px text, gap 16px | bg `#ffffff08`, top border `#ffffff1a`, padding 4px 8px | R-web |
| Key hint chip | min 18 × 18px, radius 6px, 11px, `#fff9`, `inset 0 0 0 1px #fff3`, keys gap 2px | separate Windows key glyphs (`.windowsKey`) | R-web |
| Argument chip | 28px, radius 8px, bg `#ffffff12`, focused outline 1px `#ffffff4d` | radius 4px | R-web |
| HUD toast | 52px, radius 26px, enter .3s `cubic-bezier(.3,.7,0,1.26)` from translateY 8px scale .95 | 46px, radius 8px | R-web |
| Settings sidebar | not found | 272px, `#262626` + gradient, right border `#ffffff1a` | R-web |
| Site palette | grey-900 `#07080a`, bg-100/200/300 `#101111`/`#18191a`/`#313133`, fg `#f4f4f6`/`#c2c7ca`/`#78787c`, border `#242728`, red `#ff6363`, blue `#57c1ff`, green `#59d499` | n/a | R-web |
| Radius scale (site) | 4, 6, 8, 12, 16, 20, 24px | n/a | R-web |
| Spring | `--spring-1: linear(…)`, about 4% overshoot at 40% | n/a | R-base |
| Light theme values | not found (site and mockups are dark only) | | |

## 3. Arc
The Arc help centre (resources.arc.net) returned 403, so there are no documented theme or gradient specs. The only first-party values are in arc.net's Arc window mockup (A-web):
- Window: radius 10px, padding 9.7px (no left padding, the sidebar sits on the tinted frame), bg is the theme colour (`#ff8a91` in the sample), plus a fractal-noise SVG **grain overlay** (alpha .55) and `inset 0 0 0 .5px` tinted edge.
- Sidebar: **226.5px**, 14px/500/17px text. Tab row 38px, radius 9px, gap 11.7px, icon 18px. Active tab `#fff5f4` + `0 1px 3px rgba(120,0,20,.12), 0 0 0 .5px rgba(120,0,20,.06)`.
- Space switcher dots: 6px, `rgba(0,0,0,.18)`, current `.6`. Ease `cubic-bezier(.16,1,.3,1)`.
- Gradient picker behaviour (stop count, light/dark/auto): not found in first-party sources.

## 4. cmdk
| Item | Value | Source |
|---|---|---|
| Latest | **1.1.1** (2025-03-14). No newer release, beta tag 1.0.3-beta.0 | cmdk npm |
| React | peer `react` / `react-dom`: `^18 \|\| ^19 \|\| ^19.0.0-rc`, so React 19 is supported | cmdk npm |
| Deps | @radix-ui/react-dialog ^1.1.6, react-id, react-primitive, compose-refs | cmdk npm |
| Parts | `Command`, `.Input`, `.List`, `.Item`, `.Group`, `.Separator`, `.Empty`, `.Loading`, `.Dialog`; hook `useCommandState` | GitHub README |
| Root props | `value`/`onValueChange`, `filter(value, search, keywords)`, `shouldFilter`, `loop`, `label`, `disablePointerSelection`, `vimBindings` | index.d.ts |
| Item props | `value`, `keywords`, `onSelect`, `forceMount`, `disabled` | README |
| Styling hooks | `[cmdk-item][data-selected]`, `[data-disabled]`, `[cmdk-group-heading]`, `--cmdk-list-height` for animated list height (README sample: `transition: height 100ms ease`) | README |

shadcn/ui's `Command` component wraps cmdk, so these attributes carry straight through.

## 5. Connect and loading motion (short)
- **Linear**: state changes animate with opacity plus a small scale (.98 for menus and dialogs, .9 for tooltips), 80–180ms ease-out. Exits are faster than entrances (60ms vs 80ms). Hover highlight appears in 0s and fades out over .15s. Agent "working" badges use a sweeping gradient (`background-position` 0→120px, **2s linear infinite**) (L-mock), and text shimmer sweeps `background-position` 150%→−50% (L-shim). Chart dots pop in at scale .4→1 over .42s.
- **Vercel Geist**: the Status Dot has states QUEUED, BUILDING, READY, ERROR, CANCELED, DELETED. It animates only while QUEUED or BUILDING and is static once terminal (https://vercel.com/geist/status-dot). Material radii: base/small/tooltip 6px, medium/large/menu/modal 12px, fullscreen 16px. No numeric shadows are published (https://vercel.com/geist/materials).

## Token proposal (dark-first, light variant)
Derived from the values above. On Windows, follow Raycast's own Windows variant: opaque surfaces instead of blur, small radii, Segoe UI Variable as a fallback.

```css
:root, [data-theme=dark] {
  --bg-0: #08090a; --bg-1: #0f1011; --bg-2: #141516; --bg-3: #191a1b;   /* Linear levels */
  --surface-hover: #ffffff0d; --surface-selected: #ffffff1a;            /* Raycast row states */
  --border: #23252a; --border-strong: #34343a; --border-subtle: #ffffff0d;
  --edge-highlight: inset 0 0 0 1px #ffffff1a;                         /* Raycast Windows :after */
  --text-1: #f7f8f8; --text-2: #d0d6e0; --text-3: #8a8f98; --text-4: #62666d;
  --accent: #7170ff; --accent-hover: #828fff; --accent-tint: #18182f;
  --ok: #27a644; --warn: #f0bf00; --err: #eb5757; --info: #4ea7fc;
  --shadow-sm: 0 2px 4px #0000001a; --shadow-md: 0 4px 24px #0003; --shadow-lg: 0 7px 32px #00000059;
  --overlay: #000000d9;
}
[data-theme=light] {
  --bg-0: #fff; --bg-1: #f8f8f8; --bg-2: #f4f4f4; --bg-3: #f0f0f0;
  --surface-hover: #0000000d; --surface-selected: #00000014;
  --border: #e9e8ea; --border-strong: #dcdbdd; --border-subtle: #0000000d;
  --edge-highlight: inset 0 0 0 1px #00000014;
  --text-1: #282a30; --text-2: #3c4149; --text-3: #6f6e77; --text-4: #86848d;
  --accent: #7170ff; --accent-hover: #8989f0; --accent-tint: #f1f1ff;
  --shadow-sm: 0 1px 4px -1px #00000017; --shadow-md: 0 3px 12px #00000017; --shadow-lg: 0 7px 24px #0000000f;
  --overlay: #ffffffa6;
}
:root {
  --font-ui: "Inter Variable", "Segoe UI Variable", "Segoe UI", sans-serif;
  --font-features: "cv01", "ss03";
  --fs-11: .6875rem; --fs-12: .75rem; --fs-13: .8125rem; --fs-15: .9375rem; --fs-20: 1.25rem;
  --fw-normal: 450; --fw-medium: 500; --fw-semibold: 600;
  --track-13: -.01em; --track-15: -.011em; --track-title: -.012em;
  --radius-xs: 4px; --radius-sm: 6px; --radius-md: 8px; --radius-lg: 12px; --radius-menu: 14px;
  --hairline: 1px;                     /* 0.5px at >=2x DPR */
  --sidebar-w: 232px; --row-nav: 28px; --row-list: 38px; --row-menu: 32px; --search-h: 64px; --kbd-h: 18px;
  --blur-float: blur(20px);            /* skip on Windows; use 96%-opaque bg */
  --ease-out: cubic-bezier(.25,.46,.45,.94); --ease-spring: cubic-bezier(.34,1.56,.64,1);
  --dur-instant: 0s; --dur-fast: 80ms; --dur-exit: 60ms; --dur-base: 160ms; --dur-dialog: 180ms; --dur-slow: 250ms;
}
```
