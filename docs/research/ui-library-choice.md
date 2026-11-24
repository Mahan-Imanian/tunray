# UI library choice for the desktop client

Target: Windows-first Tauri 2 + React 19 proxy/VPN client. It should feel familiar, look better than
Clash Verge Rev (MUI), Clash Party (HeroUI) and FlClash (Flutter M3), and support accent colour,
light/dark, density and a rearrangeable card dashboard, without hand-rolling components.

Data collected 2026-11-24 from the npm registry, the GitHub REST API (stars, commits and releases
since 2026-05-25), package sources on unpkg, official docs and Bundlephobia. Commit counts are for
the whole repo: Fluent's monorepo also includes v8 and web components, and Base UI is counted separately from MUI.

## 1. Component libraries: project health

| Library | npm package | Latest (date) | Commits / releases, 6 mo | Stars | Licence | React 19 |
|---|---|---|---|---|---|---|
| [Fluent UI React v9](https://github.com/microsoft/fluentui) | [`@fluentui/react-components`](https://www.npmjs.com/package/@fluentui/react-components) | 9.75.3 (2026-11-24) | 524 / weekly npm releases | 20.4k | MIT | Yes, peer `>=16.14 <20` |
| [shadcn/ui](https://github.com/shadcn-ui/ui) | [`shadcn`](https://www.npmjs.com/package/shadcn) CLI | 4.23.0 (2026-10-27) | 506 / 45 | 129.0k | MIT | Yes |
| ↳ [Radix Primitives](https://github.com/radix-ui/primitives) | [`radix-ui`](https://www.npmjs.com/package/radix-ui) | 1.8.1 (2026-10-12) | 285 / npm only | 19.6k | MIT | Yes, `^19.0` |
| ↳ [Base UI](https://github.com/mui/base-ui) | [`@base-ui/react`](https://www.npmjs.com/package/@base-ui/react) | 1.9.0 (2026-10-09) | 863 / 4 | 11.5k | MIT | Yes, `^19` |
| [HeroUI v3](https://github.com/heroui-inc/heroui) | [`@heroui/react`](https://www.npmjs.com/package/@heroui/react) | 3.2.8 (2026-11-22) | 225 / 10 | 31.3k | Apache-2.0 | Required, `>=19` |
| [MUI Material](https://github.com/mui/material-ui) | [`@mui/material`](https://www.npmjs.com/package/@mui/material) | 9.6.0 (2026-11-23) | 781 / 10 | 99.4k | MIT (X Pro/Premium paid) | Yes, `^19` |
| MUI Joy | [`@mui/joy`](https://www.npmjs.com/package/@mui/joy) | 5.0.0-beta.52 (2025-03-18) | none in 6 months | (in MUI repo) | MIT | Peer allows 19 |
| [Mantine](https://github.com/mantinedev/mantine) | [`@mantine/core`](https://www.npmjs.com/package/@mantine/core) | 9.8.2 (2026-11-20) | 664 / 23 | 32.0k | MIT | Required, `^19.2` |

Notes: HeroUI 3.0.0 (2026-03-21) was a rewrite on React Aria + Tailwind v4, and 2.8.10 is the last v2.
shadcn 4.0.0 shipped on 2026-03-06. Its components now come in Radix, Base UI or React Aria versions,
in eight styles. MUI 9.0 (2026-04-08) focused on accessibility and `sx` performance. Mantine 9.0
(2026-03-31) requires React 19.2. Joy is effectively frozen in beta, so it is ruled out.

## 2. Weight, theming and accessibility

Bundlephobia sizes are for importing everything (min / gzip). All of these tree-shake, so real cost is lower.

| Library | Full-import size | Styling engine | Tokens / runtime accent | Dark mode | Density / sizes | Accessibility |
|---|---|---|---|---|---|---|
| Fluent v9 | 1236 / 313 KB | Griffel (atomic CSS-in-JS, AOT plugin optional) | Full Fluent 2 token set. `createLightTheme(brandRamp)` from a 16-step brand ramp, swapped at runtime on `FluentProvider` | `webDarkTheme` / `createDarkTheme` | `size` small/medium/large per component. No global density switch | Microsoft a11y-tested, high-contrast support |
| shadcn/ui | 252 / 73 KB (radix-ui), 511 / 163 KB (Base UI) | Tailwind v4 + CSS variables (oklch) | Any CSS variable, change at runtime by setting `--primary` etc. | `.dark` class | You own the code, so a density class is trivial | Inherited from Radix / Base UI / React Aria |
| HeroUI v3 | 263 / 73 KB (+ React Aria) | Tailwind v4 + `tailwind-variants` | oklch CSS variables (`--accent`, `--success`…) | Built-in themes | `size` variants per component | React Aria (strong keyboard/SR) |
| MUI 9 | 564 / 160 KB (+ Emotion) | Emotion; CSS-variables mode | `createTheme` palette and `colorSchemes`, runtime via re-created theme | Built-in `colorSchemes` | `size`, `dense` props, theme `defaultProps` | Good; v9 release work on a11y |
| Mantine 9 | 627 / 188 KB | CSS modules + CSS variables (no runtime CSS-in-JS) | `primaryColor`, 10-shade colours (incl. oklch), runtime theme update | Colour-scheme manager built in | Global `xs`–`xl` scale, theme spacing/radius | Good, own implementation |

## 3. Built-in components that matter here

| Need | Fluent v9 | shadcn/ui | HeroUI v3 | MUI 9 | Mantine 9 |
|---|---|---|---|---|---|
| Table with sorting | `DataGrid` (sort, select, resize) | Data Table recipe on TanStack Table | `Table` (React Aria, sortable) | `@mui/x-data-grid` 9.18 (MIT tier sorts/filters) | `Table` (no sort). Sorting via mantine-datatable or TanStack |
| Switch | Yes | Yes | Yes | Yes | Yes |
| Segmented control | None. Use `TabList` or a `ToggleButton` group in `Toolbar` | `ToggleGroup` | `ToggleButtonGroup` | `ToggleButtonGroup` | `SegmentedControl` |
| Dialog / menu / tooltip | Yes / yes / yes | Yes / yes / yes | Modal, AlertDialog / Dropdown / Tooltip | Yes / yes / yes | Modal / Menu / Tooltip |
| Toast | `Toaster` | Sonner | `toast` | `Snackbar` | `@mantine/notifications` |
| Tabs | `TabList` | Yes | Yes | Yes | Yes |
| Charts / sparkline | [`@fluentui/react-charts`](https://www.npmjs.com/package/@fluentui/react-charts) 9.3.30: Line, Area, Donut, Gauge, Sparkline | Chart on Recharts | None | [`@mui/x-charts`](https://www.npmjs.com/package/@mui/x-charts) 9.18.1 incl. SparkLineChart | `@mantine/charts` (Recharts 3) incl. Sparkline |
| Extras | Nav, Drawer, ColorPicker, SwatchPicker, TagPicker, Skeleton | Command palette, Sidebar | ColorPicker, Toolbar | Huge catalogue | Spotlight, ColorPicker, Schedule |

## 4. How native it feels on Windows 11

None of these libraries ships a window title bar or Mica. Both come from Tauri: `windowEffects`
(`mica` / `tabbed`) with a transparent window, plus either native decorations or
`decorations: false` with a `data-tauri-drag-region` caption bar. The UI library decides whether
the inside of the window matches.

| Library | Windows 11 familiarity | Font | Works on Mica |
|---|---|---|---|
| Fluent v9 | Highest. Fluent 2 is the Windows 11 / Microsoft 365 language: same controls, focus rings, motion, corner radii | Token `fontFamilyBase` starts with `'Segoe UI'`, so override it to `"Segoe UI Variable Text"` to match WinUI | Neutral background tokens can be made translucent per theme |
| shadcn/ui | Neutral, "modern web". Can be styled toward Fluent, but by hand | Whatever you set | Easy: plain CSS variables |
| HeroUI v3 | Soft, rounded, web/mobile feel, same family as Clash Party | Inter-style by default | Easy (CSS variables) |
| MUI 9 | Android/Google Material, same as Clash Verge Rev. Feels foreign on Windows unless heavily themed | Roboto by default | Possible, Paper elevation fights translucency |
| Mantine 9 | Neutral web-app look | System stack | Easy (CSS variables) |

## 5. Dashboard grid / drag-and-drop libraries

| Library | Latest (date) | Commits / releases, 6 mo | Stars | Licence | React 19 | Size (min/gz) | Fit for a card dashboard | Keyboard / SR |
|---|---|---|---|---|---|---|---|---|
| [dnd-kit](https://github.com/clauderic/dnd-kit) | [`@dnd-kit/react`](https://www.npmjs.com/package/@dnd-kit/react) 0.5.3 (2026-10-31). Legacy `@dnd-kit/core` 6.3.1 unchanged since 2024-12 | 65 / 40 (per-package tags) | 17.8k | MIT | Yes (`^18 \|\| ^19`) | 98 / 32 KB | Sortable lists and fixed-size card grids. No resize or grid packing | Keyboard sensor and live-region announcements built in |
| [react-grid-layout](https://github.com/react-grid-layout/react-grid-layout) | [`react-grid-layout`](https://www.npmjs.com/package/react-grid-layout) 2.3.0 (2026-10-05) | 148 / 3 | 22.5k | MIT | Peer `>=16.3`, v2 is hooks + TypeScript | 77 / 24 KB | Purpose-built: drag, resize, snap to columns, compaction, responsive breakpoints, JSON layout to persist | No keyboard moving. Needs a "move/resize" menu fallback |
| [gridstack](https://github.com/gridstack/gridstack.js) | [`gridstack`](https://www.npmjs.com/package/gridstack) 14.1.1 (2026-11-17) | 325 / 10 | 9.3k | MIT | Framework-free. React through a thin wrapper/demo | 95 / 26 KB | Same feature set as RGL, but DOM-driven, so it fights React state ownership | Limited |
| [Pragmatic drag and drop](https://github.com/atlassian/pragmatic-drag-and-drop) | [`@atlaskit/pragmatic-drag-and-drop`](https://www.npmjs.com/package/@atlaskit/pragmatic-drag-and-drop) 4.0.0 (2026-09-24) | 101 / npm only | 12.8k | Apache-2.0 | Framework-free, works with any React | Core is a few KB | Low-level primitives on native HTML5 DnD. Grid layout, resize and packing are all yours to write | Guidance only. You build the accessible alternative |

## 6. Which proxy clients use what

Checked from each project's manifest on its default branch (2026-11-24) and a GitHub code search
of `package.json` files mentioning mihomo / sing-box / xray / clash.

| Project | Stars | Stack (from manifest) |
|---|---|---|
| [Clash Verge Rev](https://github.com/clash-verge-rev/clash-verge-rev) v2.5.10 | 160.4k | Tauri 2.12, React 19.3, `@mui/material` ^9.4, `@dnd-kit/react` ^0.5, TanStack Virtual, Monaco |
| [Clash Party](https://github.com/mihomo-party-org/clash-party) v2.0.5 | 27.3k | Electron 43, React 19.3, `@heroui/react` ^2.8.10 (still v2), Tailwind 4.3, `@dnd-kit/core` + `sortable`, react-virtuoso |
| [FlClash](https://github.com/chen08209/FlClash) v0.9.5-rs.1 | 65.2k | Flutter (Material 3, dynamic colour), not React |
| Fluent v9 | none found | Only small subscription/converter tools (for example clash-composer, 2 stars). No major client uses it |
| Mantine | none found | Only small Xray panels and subscription pages |
| shadcn / Radix | none found | Several zero-star sing-box GUIs and panels |
| react-grid-layout, gridstack, Pragmatic | none found | No proxy client found using them |

So the two React competitors look like Material (Verge) and HeroUI (Party), and both use dnd-kit.
A Fluent 2 client would be the only one in this space that looks like Windows 11 itself.

## 7. Recommendation

### Primary: Fluent UI React v9 (`@fluentui/react-components`)

Reasons:
- It is the Windows 11 design language. Users already know these controls from Settings, Teams,
  Outlook and Office. This is the clearest way to look different from, and more native than, Verge (MUI),
  Party (HeroUI) and FlClash (M3), while still feeling familiar.
- The strongest maintenance signal of the group: Microsoft-owned, npm releases several times a week, latest 2026-11-24.
- Theming covers the brief: a runtime accent colour comes from a 16-step brand ramp
  (`createLightTheme` / `createDarkTheme`) swapped on `FluentProvider`, and light, dark and high-contrast
  are first class.
- The main screens are covered in one ecosystem: `DataGrid` with sorting (connections, rules),
  Switch, Dialog, Menu, Tooltip, `Toaster`, `TabList`, `Nav`, `Drawer`, `SwatchPicker` and
  `ColorPicker` for the accent setting, and `@fluentui/react-charts` with Sparkline for traffic cards.
- Accessibility is tested to Microsoft's standard, including Windows high-contrast mode.

Risks and mitigations:
- Heaviest bundle (313 KB gzip full import) and Griffel runtime CSS-in-JS. It tree-shakes, assets
  load locally in Tauri, and the Griffel AOT/Vite plugin removes most runtime style cost.
- No segmented control and no global density switch. Use `TabList`/`ToggleButton` groups, and a
  small density context that passes `size="small"` or `"medium"` to components.
- The default font token is `Segoe UI`, not `Segoe UI Variable`. Override `fontFamilyBase`.
- It can look like enterprise Office. Mica (Tauri `windowEffects`), translucent surfaces and a custom
  caption bar make it feel like a Windows 11 app. A custom title bar loses the native Snap Layouts hover flyout,
  so consider keeping native decorations with Mica.
- No proxy client uses it yet, so there is no prior art to copy, and fewer community templates than shadcn or MUI.

Runner-up: shadcn/ui on Base UI. It is the best choice if a bespoke, non-Windows look is
wanted later. It is copy-in code with Tailwind variables, so density and accent are trivial. The cost is that we own
and maintain every component, and the look is "modern web", not Windows.

### Grid and drag-and-drop: react-grid-layout v2

Reasons:
- It is the only React-native option here built for a card dashboard: drag, resize, column
  snapping, compaction, responsive breakpoints, and a plain JSON layout that saves to settings.
- v2 (current 2.3.0, 2026-10-05) is a TypeScript rewrite with hooks. It is small (24 KB gzip), MIT, 22.5k stars, and actively committed.
- Unlike gridstack, it lets React own the state. Unlike Pragmatic drag and drop, packing and resize come built in.

Risks and mitigations:
- No keyboard dragging. Add an "Edit layout" mode where each card has a Fluent `Menu` with
  move and resize actions, and announce changes through a live region.
- Releases are infrequent (3 in 6 months), and its peer range does not name React 19 explicitly. Pin the version and
  smoke-test with React 19.
- If cards end up fixed-size (reorder only), `@dnd-kit/react` is the lighter and more accessible
  choice, and it is what Clash Verge Rev uses. It is still 0.x, so expect API churn. dnd-kit also suits
  reorderable lists such as proxy groups, alongside RGL.
