# Material 3 (incl. M3 Expressive): published values for a desktop server list

Collected 2026-11-25. Sources and their short keys:
- **[MW]** material-web generated tokens v0.192: https://github.com/material-components/material-web/tree/main/tokens/versions/v0_192 (Design system v0.192, "3P", "Web", "Dynamic"). Top-level tokens (padding): https://github.com/material-components/material-web/tree/main/tokens
- **[M3T]** the m3.material.io token database (DSDB v41.1.12, published 2026-11-12), read from the token tables on each component's Specs page, e.g. https://m3.material.io/components/navigation-rail/specs. Values are for the context `3p + web` (light unless stated otherwise).
- **[M3]** m3.material.io guideline pages (linked per row).
- **[MCU]** https://github.com/material-foundation/material-color-utilities (typescript/) and https://www.npmjs.com/package/@material/material-color-utilities

Where [MW] and [M3T] differ, the [M3T] value is the newer one (Expressive). dp = CSS px at 1x.

## 1. Type scale
Baseline from [MW] `_md-sys-typescale.scss` (rem converted to px); emphasized weights from [M3T] https://m3.material.io/styles/typography/type-scale-tokens

| Style | Size / line height | Weight (base / emph.) | Tracking | Face token |
|---|---|---|---|---|
| Display L | 57 / 64 | 400 / 500 | -0.25px | brand |
| Display M | 45 / 52 | 400 / 500 | 0 | brand |
| Display S | 36 / 44 | 400 / 500 | 0 | brand |
| Headline L | 32 / 40 | 400 / 500 | 0 | brand |
| Headline M | 28 / 36 | 400 / 500 | 0 | brand |
| Headline S | 24 / 32 | 400 / 500 | 0 | brand |
| Title L | 22 / 28 | 400 / 500 | 0 | brand |
| Title M | 16 / 24 | 500 / 700 | 0.15px | plain |
| Title S | 14 / 20 | 500 / 700 | 0.1px | plain |
| Body L | 16 / 24 | 400 / 500 | 0.5px | plain |
| Body M | 14 / 20 | 400 / 500 | 0.25px | plain |
| Body S | 12 / 16 | 400 / 500 | 0.4px | plain |
| Label L | 14 / 20 | 500 / 700 (also "prominent" 700) | 0.1px | plain |
| Label M | 12 / 16 | 500 / 700 (prominent 700) | 0.5px | plain |
| Label S | 11 / 16 | 500 / 700 | 0.5px | plain |

Fonts:
- [MW] `_md-ref-typeface.scss`: brand = plain = Roboto; weights 400 / 500 / 700. [M3T] adds a semi-bold 600 and variable brand/plain = **Roboto Flex**.
- In [M3T] the `3p + variable` context resolves to Roboto Flex, and its tracking is 0 throughout, e.g. nav rail label = Roboto Flex 500, 12/16, tracking 0. The static Roboto context keeps the tracking in the table above.
- **Google Sans Flex** appears in [M3T] only under the `1p` (Google's own products) contexts. The 3P/public scheme uses Roboto Flex. Google Sans Flex is published under the OFL (https://design.google/library/google-sans-flex-font, https://fontsource.org/fonts/google-sans-flex/about), so you can choose it, but it is not the 3P default.
- Fallback order for Roboto Flex: Roboto Flex, then Roboto, then Noto Sans (https://m3.material.io/styles/typography/fonts).

## 2. Colour roles (baseline scheme, seed #6750A4)
Source: [M3T] colour roles resolved through component tokens (3p, web). Lowest is from [MW] `_md-sys-color.scss` and `_md-ref-palette.scss`, because no [M3T] component used it.

| Role | Light | Dark | Palette tone (L / D) |
|---|---|---|---|
| primary | #6750A4 | #D0BCFF | P40 / P80 |
| on-primary | #FFFFFF | #381E72 | P100 / P20 |
| primary-container | #EADDFF | #4F378B | P90 / P30 |
| on-primary-container | #4F378B | #EADDFF | P30 / P90 (in [MW] the light value is P10 #21005D) |
| secondary | #625B71 | #CCC2DC | S40 / S80 |
| secondary-container | #E8DEF8 | #4A4458 | S90 / S30 |
| on-secondary-container | #4A4458 | #E8DEF8 | S30 / S90 (in [MW] the light value is S10 #1D192B) |
| surface | #FEF7FF | #141218 | N98 / N6 |
| surface-container-lowest | #FFFFFF | #0F0D13 | N100 / N4 [MW] |
| surface-container-low | #F7F2FA | #1D1B20 | N96 / N10 |
| surface-container | #F3EDF7 | #211F26 | N94 / N12 |
| surface-container-high | #ECE6F0 | #2B2930 | N92 / N17 |
| surface-container-highest | #E6E0E9 | #36343B | N90 / N22 |
| surface-dim / surface-bright | #DED8E1 / #FEF7FF | #141218 / #3B383E | [MW] |
| on-surface | #1D1B20 | #E6E0E9 | N10 / N90 |
| on-surface-variant | #49454F | #CAC4D0 | NV30 / NV80 |
| outline | #79747E | #938F99 | NV50 / NV60 |
| outline-variant | #CAC4D0 | #49454F | NV80 / NV30 |
| error | #B3261E | #F2B8B5 | E40 / E80 |
| on-error | #FFFFFF | #601410 | E100 / E20 |
| inverse-surface | #322F35 | #E6E0E9 | N20 / N90 |

Generating a scheme from a seed with [MCU]:
- Package `@material/material-color-utilities`, latest on npm **0.4.0** (registry modified 2026-01-21). ESM only (`"type":"module"`), Apache-2.0. Install with `npm i @material/material-color-utilities`.
- npm 0.4.0 ships `SpecVersion = '2021' | '2025'` (default '2021'). GitHub main also has '2026', which is not yet on npm.
- API, verified against the 0.4.0 `.d.ts` files:
```js
import { argbFromHex, hexFromArgb, Hct, SchemeTonalSpot, MaterialDynamicColors }
  from '@material/material-color-utilities';
const s = new SchemeTonalSpot(Hct.fromInt(argbFromHex('#6750A4')), /*isDark*/ true, /*contrast*/ 0, '2025');
hexFromArgb(s.primary); hexFromArgb(s.surfaceContainerLowest); // role getters on DynamicScheme
s.getArgb(MaterialDynamicColors.onSurfaceVariant);             // equivalent form
```
- Other variants: SchemeContent, SchemeExpressive, SchemeFidelity, SchemeFruitSalad, SchemeMonochrome, SchemeNeutral, SchemeRainbow, SchemeVibrant. The README's older helper is `themeFromSourceColor` + `applyTheme`.

## 3. Shape scale
[MW] `_md-sys-shape.scss`, plus the Expressive steps from [M3] https://m3.material.io/styles/shape/corner-radius-scale

| none | extra-small | small | medium | large | large-increased | extra-large | extra-large-increased | extra-extra-large | full |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 4 | 8 | 12 | 16 | 20 | 28 | 32 | 48 | fully round ([MW] 9999px) |

## 4. Components (sizes in dp)
| Component | Value | Src |
|---|---|---|
| Nav rail, collapsed (Expressive) | width **96** (narrow 80), top space 44, item gap 4; item 64 tall (short 56) | [M3T] |
| Nav rail item, vertical | indicator **56 x 32**, shape full; icon 24; icon-label gap 4; label M | [M3T] |
| Nav rail, expanded | width 220 to 360; horizontal item indicator 56 tall, 16 leading/trailing, icon-label gap 8; modal: corner L, elevation level 2 | [M3T] |
| Nav rail, baseline (not recommended) | width 80, indicator 56 x 32 (56 x 56 without label), colours secondary-container / on-secondary-container | [MW] |
| Top app bar | small 64, medium 112 (flexible 112, or 136 with subtitle), large 152 (large flexible 120 / 152); scrolled = surface-container + level 2; leading/trailing 4 | [M3T] |
| Buttons (default = small) | height **40**, shape full (square variant: r12); padding **16** (legacy 24); icon 20; gap 8 | [M3T] |
| Button sizes | XS 32 (padding 12) / S 40 (16) / M 56 (24) / L 96 (48) / XL 136 (64) | [M3T] |
| Filled / tonal / outlined / text | colours primary / secondary-container / outline-variant 1dp border / primary label; elevated: surface-container-low + level 1 | [M3T] |
| Legacy button padding | filled and tonal 24 (16 on the icon side); text 12 (16 on the side away from the icon); icon 18 | [MW] |
| Icon button | S: 40 container, 24 icon, 8 padding (narrow 4 / wide 14); XS 32 (icon 20); M 56; L 96; XL 136; shape full or square r12 | [M3T] |
| FAB | S 40 (r12, [MW]), FAB 56 (r16, icon 24), medium 80 (r20, icon 28), large 96 (r28, icon 36); elevation level 3, hover level 4 | [M3T] |
| Extended FAB | small 56 (padding 16, gap 12), medium 80 (26, icon 28), large 96 (28, icon 36) | [M3T] |
| Filter chip | height 32, r8; unselected 1dp outline-variant; selected = secondary-container, no outline; icon 18; padding 16 (8 on the icon side), gap 8 | [M3T] [MW] |
| Input chip | 32, r8; 1dp outline-variant; selected secondary-container; avatar 24 | [M3T] [MW] |
| Segmented button | 40 tall, full shape, 1dp outline; selected secondary-container + on-secondary-container; icon 18 | [M3T] |
| List item | 1-line **56**, 2-line **72**, 3-line **88**; padding 16 left/right, 10 top/bottom (12 in [MW]); gap 12; avatar 40; icon 24 (Expressive 20); segmented gap 2, selected r16 | [M3T] |
| Cards | elevated: surface-container-low, level 1; filled: surface-container-highest, level 0; outlined: surface + 1dp outline-variant; all r12 | [M3T] |
| Search bar | 56 tall, full shape, surface-container-high, level 3; padding 16, icon 24, avatar 30 | [M3T] |
| Switch | track **52 x 32**, 2dp outline; handle 16 (off) / 24 (on, or with icon); pressed size not found; state layer 40; touch target 48 | [M3T] [MW] |
| Plain tooltip | min 40 x 24, max width 320; padding 8 x 4; r4; Body S; inverse-surface; 4 from the anchor | [M3T] mobile |
| Rich tooltip | r12, level 2, subhead Title S, text Body M | [M3T] |
| Snackbar | 48 (1 line) / 68 (2 lines); r4; level 3; inverse-surface; Body M | [M3T] |
| Side sheet | docked width **256** in tokens; the guideline page gives max width 400 and 16 margins when detached; modal: level 1, r16 at the start corners | [M3T] [M3] https://m3.material.io/components/side-sheets/specs |
| Badge | small 6 dot; large 16 tall, Label S 11/16; full shape; error / on-error | [M3T] |

## 5. State layers and focus
| Item | Value | Src |
|---|---|---|
| Hover / focus / pressed / dragged opacity | **0.08 / 0.10 / 0.10 / 0.16** | [M3] https://m3.material.io/foundations/interaction/states, [M3T] button tokens |
| Same in material-web v0.192 | 0.08 / 0.12 / 0.12 / 0.16 (older values) | [MW] `_md-sys-state.scss` |
| State layer colour | the content (on-) colour of the element | [M3] states |
| Focus ring | **3dp** thickness, **2dp** outer offset, colour **secondary**, shape follows the container; material-web: active width 8px, animation duration long4 (600ms) | [M3T] `state.focus-indicator.*`, [MW] `tokens/_md-comp-focus-ring.scss` |

## 6. Elevation (shadow colour #000)
Levels and dp from [MW] `_md-sys-elevation.scss`. Shadows are from [MW] `elevation/internal/_elevation.scss`: a key shadow at opacity 0.3 plus an ambient shadow at opacity 0.15.

| Level | dp | Key shadow (0.3) | Ambient shadow (0.15) | Used by ([M3] /styles/elevation) |
|---|---|---|---|---|
| 0 | 0 | none | none | filled/outlined cards, list, rail |
| 1 | 1 | 0 1px 2px 0 | 0 1px 3px 1px | elevated card/button, modal side sheet |
| 2 | 3 | 0 1px 2px 0 | 0 2px 6px 2px | scrolled app bar, menu, rich tooltip |
| 3 | 6 | 0 1px 3px 0 | 0 4px 8px 3px | FAB, search, snackbar, dialog |
| 4 | 8 | 0 2px 3px 0 | 0 6px 10px 4px | FAB hover |
| 5 | 12 | 0 4px 4px 0 | 0 8px 12px 6px | not used as a resting level |

Tint: "Surface tint color is deprecated" ([M3] https://m3.material.io/styles/elevation). Use the surface-container roles for tone and shadows for depth.

## 7. Motion
Spring tokens ([M3] https://m3.material.io/styles/motion/overview/specs, token tree, "Expressive" vs "Standard" scheme):

| Spring | Expressive damping / stiffness | Standard damping / stiffness | Web curve for Expressive (cubic-bezier, duration) |
|---|---|---|---|
| Fast spatial | 0.6 / 800 | 0.9 / 1400 | 0.42, 1.67, 0.21, 0.90 / 350ms |
| Default spatial | 0.8 / 380 | 0.9 / 700 | 0.38, 1.21, 0.22, 1.00 / 500ms |
| Slow spatial | 0.8 / 200 | 0.9 / 300 | 0.39, 1.29, 0.35, 0.98 / 650ms |
| Fast effects | 1 / 3800 | 1 / 3800 | 0.31, 0.94, 0.34, 1.00 / 150ms |
| Default effects | 1 / 1600 | 1 / 1600 | 0.34, 0.80, 0.34, 1.00 / 200ms |
| Slow effects | 1 / 800 | 1 / 800 | 0.34, 0.88, 0.34, 1.00 / 300ms |

Standard-scheme web curves: spatial 0.27, 1.06, 0.18, 1.00 at 350 / 500 / 750ms; effects are the same as Expressive.

Easing and durations ([MW] `_md-sys-motion.scss`; the site calls these "legacy", but they are still used for transitions):
- emphasized 0.2, 0, 0, 1; emphasized-decelerate 0.05, 0.7, 0.1, 1; emphasized-accelerate 0.3, 0, 0.8, 0.15
- standard 0.2, 0, 0, 1; standard-decelerate 0, 0, 0, 1; standard-accelerate 0.3, 0, 1, 1
- legacy 0.4, 0, 0.2, 1; linear 0, 0, 1, 1
- Durations: short 50 / 100 / 150 / 200; medium 250 / 300 / 350 / 400; long 450 / 500 / 550 / 600; extra-long 700 / 800 / 900 / 1000 ms.

## 8. Accessibility ([M3] https://m3.material.io/foundations/designing)
| Topic | Value |
|---|---|
| Text contrast | small text at least **4.5:1**; large text (14pt bold / 18pt regular and up) and graphics at least **3:1**; disabled states exempt |
| Touch target | at least **48 x 48dp** (about 9mm); e.g. a 24dp icon with padding |
| Desktop (pointer) | pointer targets at least **44 x 44dp**. Components keep a 48dp touch target in tokens (e.g. switch). Rail items span the full rail width. |
| Focus visibility | ring-like keyboard focus indicator on every tabbed element (3dp, secondary, 2dp offset); support Tab and arrow traversal and keyboard shortcuts on desktop |
| Not found | a separate desktop-specific minimum beyond the 44dp pointer guidance; a specific focus-ring contrast ratio |
