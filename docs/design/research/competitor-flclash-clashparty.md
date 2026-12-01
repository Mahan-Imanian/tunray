# Competitor source measurements: FlClash and Clash Party

Measured on 2026-11-24 from source files fetched at fixed commits. Nothing here comes from reviews or screenshots. "Not found" means I looked in the listed files and the value is not set there.

- FlClash: `chen08209/FlClash` at [`afe7136`](https://github.com/chen08209/FlClash/tree/afe7136002271fd64f098b154e7fff40be721eb8). Its UI kit is the `plugins/prism_ui` submodule, `chen08209/prism_ui` at [`6c47901`](https://github.com/chen08209/prism_ui/tree/6c47901cc80b5325bdb9650579ca2e000a60b39e).
- Clash Party: `mihomo-party-org/clash-party`, default branch `smart_core`, at [`b953756`](https://github.com/mihomo-party-org/clash-party/tree/b953756405f48bed509d4ba97e5ce353f9496bfa).

Link prefixes used below: `FC/` = `https://github.com/chen08209/FlClash/blob/afe7136002271fd64f098b154e7fff40be721eb8/`, `PU/` = `https://github.com/chen08209/prism_ui/blob/6c47901cc80b5325bdb9650579ca2e000a60b39e/`, `CP/` = `https://github.com/mihomo-party-org/clash-party/blob/b953756405f48bed509d4ba97e5ce353f9496bfa/`.

Note: current FlClash is no longer a stock Material 3 app. It builds Material-style `ColorScheme`s from a seed with its own HCT code, but the components, type scale and corners follow iOS/macOS conventions (prism_ui). Older field names such as `prueBlack` and `schemeVariant` are gone; `schemeVariant` survives only as a legacy JSON migration.

## A. FlClash

### A1. Dashboard files

| Item | Source |
|---|---|
| View, desktop grid and mobile list | `FC/lib/views/dashboard/dashboard.dart` |
| Editor (mobile only) | `FC/lib/views/dashboard/edit.dart` |
| Breakpoints and density | `FC/lib/views/dashboard/layout.dart` |
| Dashboard colours, shadows, corners, text roles | `FC/lib/views/dashboard/style.dart` |
| Widget to card, glyph, label; `removable` | `FC/lib/views/dashboard/widget_registry.dart` |
| `enum DashboardWidget` (with platforms) | `FC/lib/enum/enum.dart` (line 454) |
| Default list and legacy migration | `FC/lib/models/config.dart` (lines 130-212) |
| Cards | `FC/lib/views/dashboard/widgets/*.dart` |

### A2. Dashboard widgets (11 in the enum)

| Enum value | Card | What it shows (from source doc comments) | Platforms | Removable |
|---|---|---|---|---|
| currentOutbound | CurrentOutboundCard | Exit address and country (tap re-checks) next to the start/stop button; the morphing button is a circle with a play glyph when stopped and a "cookie-9" shape when running. Run time moved here | all | No (holds the start button) |
| networkSpeed | NetworkSpeedCard / SpeedCard | Up and down speed with a live chart; desktop uses one SpeedCard per direction. Traffic sample length 30 (`constant.dart`) | all | Yes |
| outboundMode | OutboundModeCard / OutboundModeBar | Outbound mode switch; a segmented bar on desktop | all | Yes |
| vpnButton | VpnCard / VpnTile | VPN switch | Android only | Yes |
| networkTakeover | NetworkTakeoverCard / NetworkTakeoverTile | System proxy and TUN switches; one tile each on desktop | desktop | Yes |
| serviceStatus | ServiceStatusCard | Reachability of enabled services, each with a flag and exit address and a status dot; checked on request; opens a sheet | all | Yes |
| profiles | ProfilesCard | Current profile with a wavy linear progress indicator (M3 Expressive style) | all | Yes |
| proxyGroups | ProxyGroupsCard / ProxyGroupsSummaryCard | Proxy group tiles with icons; a group count when space is short | all | Yes |
| connectionStats | ConnectionStatsCard | Counts of three feeds, each opening its list (legacy connections, requests and dnsQueries widgets migrate into it) | all | Yes |
| intranetIp | IntranetIpCard | LAN IP (shrink-to-fit text for IPv6) | all | Yes |
| memoryInfo | MemoryInfo | Memory use; opens MemoryDetailSheet | all | Yes |

The desktop also shows a ConnectionsTableCard (live connections table), which is not in the enum and cannot be added or removed.

Default order (`defaultDashboardWidgets`, desktop and iOS/macOS): currentOutbound, networkSpeed, outboundMode, vpnButton, networkTakeover, intranetIp, serviceStatus, profiles, proxyGroups, connectionStats. memoryInfo is off by default but can be added. Android default: currentOutbound, networkSpeed, outboundMode, profiles, proxyGroups. Source: `FC/lib/models/config.dart`.

Per-widget size setting: not found. There is no size field per widget; sizes come from the fixed desktop layout below.

### A3. Desktop layout (fixed, not user-editable)

Source: `FC/lib/views/dashboard/dashboard.dart`, `layout.dart`.

| Measure | Value |
|---|---|
| Columns | 2 below 860 px of content width, 4 from 860 px |
| Mobile layout | content width under 640 px |
| Compact density | 4 columns and width under 1040 px, or height under 824 px |
| Max column width | 440 px, scaled by text size; leftover width is split into side insets |
| Page padding | start 16, end 24, bottom 24, top = content top padding |
| Card gap (`cardSpacingOf`, `FC/lib/common/layout.dart`) | 8 mobile / 12 laptop / 16 desktop |
| Row heights, standard / compact | top 208 / 176; control 64 / 56; middle 176 / 152; summary 120 / 112 |
| 4-column rows | Row 1: Current outbound (span 2), Upload (1), Download (1). Row 2: Outbound mode bar (2), System proxy tile (1), TUN tile (1). Row 3: Intranet IP, Profiles, Service status, Memory (1 each). Row 4: Connections table (flex 3) and Proxy groups (flex 2) if the window is tall enough, else Connection stats and Proxy groups summary (half each) |
| 2-column layout | The same cards stacked into pairs in a scrolling column |
| Service status inner columns | 2 when the column is at least 290 px, else 1 |

### A4. Editing (mobile layout only)

Source: `FC/lib/views/dashboard/dashboard.dart`, `edit.dart`.

| Behaviour | Detail |
|---|---|
| Availability | `editable = !DashboardDensity.of(size).isDesktop`, so editing only exists under 640 px. On desktop the edit button is hidden and the grid is fixed |
| Enter / exit | Edit icon in the app bar (tooltip "Edit dashboard"); a check button marks it done |
| Reorder | `SliverReorderableList`; hold and drag a card (`ReorderDragStartListener`). The lifted card grows by 3% (`_liftGrowth = 0.03`) |
| Remove | A round remove badge at the top end of each removable card (errorContainer colours) |
| Add | An "addable" section below the list, rows 64 px high with 8 px gaps, 14 px top gap |
| Edit animation | Cards sway like iOS jiggle mode: 3600 ms loop, 0.7 degree turn, 1.25 px bob; room opens in 260 ms, cards appear in 200 ms from scale 0.92 |
| Persistence | Saves on every change to `dashboardWidgets`, keeping widgets for other platforms |

### A5. Theme

| Setting | Value | Source |
|---|---|---|
| Default seed colour | `0xFF007AFF` (iOS blue) | `FC/lib/common/constant.dart` line 180 |
| Preset colours | `007AFF, CB30E0, FF2D55, FF383C, FF8D28, FFCC00, 34C759, 8E8E93`, plus user-added custom colours and an eyedropper | `constant.dart` lines 193-202; `FC/lib/views/theme.dart` |
| System accent | Dynamic seed from the OS (light and dark seeds) | `FC/lib/providers/state/theme.dart`; `plugins/dynamic_color` |
| Colour styles | `vivid` (default), `tinted`, `soft`, `monochrome`; mapped to HCT variants content, content, tonalSpot, monochrome | `PU/lib/color.dart` |
| Pure black | `pureBlack` bool, default false; applied as `.toPureBlack(pureBlack)` on the generated scheme | `FC/lib/models/config.dart`; `providers/state/theme.dart` |
| Theme mode | system (default), light, dark | `config.dart` ThemeProps |
| Other user settings | navigation bar style (floating/docked), tab animation (slide/fade), liquid glass (none/standard/ultra), sidebar blur (default off), font family (system default), text scale | `FC/lib/views/theme.dart`; `config.dart` |
| Text scale | 0.8 to 1.4, step 0.05, off by default | `constant.dart` lines 28-29; `views/theme.dart` line 864 |
| Font on Windows | Segoe UI, Han fallback Microsoft YaHei UI / JhengHei UI / Yu Gothic UI / Malgun Gothic; JetBrainsMono and Twemoji bundled | `PU/lib/theme_data.dart` line 106; `PU/lib/font.dart`; `FC/pubspec.yaml` |
| Type scale (size/leading) | display 40/44, largeTitle 34/41, title1 28/34, pageTitle 24/30, title2 22/28, title3 20/25, headline 17/22 w600, body 17/22, callout 16/21, subheadline 15/20, footnote 13/18, caption1 12/16, caption2 11/13 | `PU/lib/typography.dart` |
| Corner scale (`AppCorner`) | none 0, xs 4, sm 8, md 16, lg 20, xl 24, xxl 28, alert 34, full 1000 | `PU/lib/shape.dart` |
| Dashboard corners | desktop card 32, mobile card 34, block 20, mobile block 22, tab 16, table header 12, badge 14 | `FC/lib/views/dashboard/style.dart` |
| Surface levels | page = dark: surface / light: surfaceContainer; card = surfaceContainer / surfaceBright; block = surfaceContainerHigh / surfaceContainer; inset = surfaceContainerHighest | `PU/lib/surface.dart` |
| Dashboard shadows | Light e1: (alpha 0x0D, y 0.5, blur 1), (0x0A, 2, 6), (0x17, 12, 32, spread -6). Dark e1: (0x80, 1, 2), (0x8C, 10, 28, -6). CSS blur values converted for Flutter | `style.dart` |
| Figures | Tabular digits, letter spacing -0.02 x size | `style.dart` |

### A6. Window and navigation

| Item | Value | Source |
|---|---|---|
| Default size | 1280 x 880, capped at 90% of the primary display work area | `FC/lib/models/config.dart` line 357; `FC/lib/common/window.dart` lines 58-66, 264 |
| Minimum size | 380 x 400 | `window.dart` line 53 |
| Title bar | Hidden (custom) on Windows | `window.dart` line 50 |
| Saved geometry | width, height, top, left, scale | `config.dart` WindowProps |
| View modes | mobile up to 600 px, laptop up to 840 px, desktop above | `constant.dart` lines 138-139; `layout.dart` |
| Desktop navigation | Custom sidebar (not NavigationRail, not a drawer): 48 px compact, 220 px expanded; items 40 px, 4 px gap, 24 px icons, 3 x 16 px indicator; 250 ms expand. Expansion allowed only in desktop mode; narrower windows overlay the expanded pane | `PU/lib/sidebar.dart` lines 18-30; `layout.dart` line 43 |
| Mobile navigation | Bottom bar, docked or floating (`NavigationDock`) | `FC/lib/pages/home.dart` |

## B. Clash Party

### B1. Stack (`CP/package.json`)

| Role | Package |
|---|---|
| UI library | `@heroui/react` ^2.8.10 (HeroUI, not NextUI). Plugin set up as `heroui()` with no options (`CP/src/renderer/src/assets/hero.ts`) |
| CSS | `tailwindcss` ^4.3.5 with `@tailwindcss/vite` |
| Icons | `react-icons` ^5.7.0 (cards use the Lucide set, e.g. `LuGroup`); `flag-icons` ^7.6.0 |
| Drag and drop | `@dnd-kit/core` ^6.3.1, `@dnd-kit/sortable` ^10.0.0, `@dnd-kit/utilities` ^3.2.2 |
| Charts | `chart.js` ^4.6.1 with `react-chartjs-2` ^5.3.1 |
| Motion | `motion` 12.23.26 |
| Other | React ^19.3.1, Electron ^43.8.11, electron-vite 4.0.1, Vite ^7.3.8, react-router-dom ^7.18.5, react-virtuoso, next-themes |

### B2. Sidebar cards (there is no separate Home page)

Sources: `CP/src/renderer/src/components/sider/sider-cards.tsx`, `CP/src/shared/appConfig.ts`, `CP/src/renderer/src/utils/sider.ts`, `CP/src/renderer/src/components/settings/sider-config.tsx`.

| # (default order) | Key | Route | What it shows | Default size |
|---|---|---|---|---|
| 1 | sysproxy | /sysproxy | System proxy switch | small (1 col) |
| 2 | tun | /tun | TUN switch, with an admin-permission flow | small |
| 3 | profile | /profiles | Profile name, last update (relative time), used/total traffic with a progress bar; a "view runtime config" action | large (2 col) |
| 4 | proxy | /proxies | Proxy group count chip | small |
| 5 | rule | /rules | Rule count chip | small |
| 6 | resource | /resources | Navigation card | small |
| 7 | override | /override | Navigation card | small |
| 8 | connection | /connections | Upload and download speed with a Chart.js line chart of 10 points (the "wave", can be hidden) | large |
| 9 | mihomo | /mihomo | Core version, memory use, restart | large |
| 10 | dns | /dns | DNS switch | small |
| 11 | sniff | /sniffer | Sniffer switch | small |
| 12 | log | /logs | Navigation card | small |
| 13 | substore | /substore | Navigation card | small |
| 14 | network | /network | Navigation card for the network page (which has its own ip / topology / latency card order) | small |
| 15 | usage | /traffic | Subscription traffic with a progress bar; traffic-logger toggle | small |

| Behaviour | Detail |
|---|---|
| Grid | `grid grid-cols-2 gap-2 m-2` (2 columns, 8 px gap and margin) inside the sidebar |
| Reorder | dnd-kit `DndContext` with `PointerSensor` and `closestCorners`; on drop the order is spliced and saved as `siderOrder`. The dragged card scales to 0.95 |
| Click vs drag | Dropping a card on itself (a plain click) navigates to its route |
| Lock | `lockSiderCards` setting (default false) zeroes the drag transform and turns off collision detection |
| Show / hide and size | Settings > Sider: one radio group per card with Large (`col-span-2`), Small (`col-span-1`) and Hidden (Tailwind `hidden`). The values are Tailwind class names stored in config (`<key>CardStatus`) |
| Merge on upgrade | `mergeSiderOrder` keeps the saved valid keys and appends new ones at the end |
| Other | "Remember selected sider card" (default `lastSelectedSiderCard: 'proxy'`); `disableAnimations`; `hideConnectionCardWave` |
| Sidebar width | Default 250 px (`CP/src/main/utils/template.ts`). Drag handle snaps: at or under 150 px it collapses to an icon rail of 60 px (70 on macOS), 150-250 snaps to 250, maximum 400. The collapsed rail expands to rail + 120 px on hover. CSS width transition 280 ms `cubic-bezier(0.22, 1, 0.36, 1)` (`CP/src/renderer/src/App.tsx` lines 64-74, 178-190; `assets/main.css`) |
| Nav items in rail | 32 px high (`h-8`), `rounded-lg`, 44 px icon column; active item `bg-primary` (`sider-item.tsx`) |

### B3. Theme

| Item | Value | Source |
|---|---|---|
| Colour tokens | Not set in the repo. `heroui()` is called with no theme options, so HeroUI's built-in light/dark tokens apply. CSS refers to them as `--heroui-primary`, `--heroui-content2`, `--heroui-background`, `--heroui-divider`, `--heroui-default-500` | `CP/src/renderer/src/assets/hero.ts`, `main.css` |
| Radius | No custom radius tokens found. Uses HeroUI defaults and Tailwind classes (`rounded-lg`); scrollbar thumb 5 px; tour popover 8 px | `main.css`, `sider-item.tsx` |
| Font | `--default-font-family: system-ui, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, ...`; bundled Noto Color Emoji for flags | `main.css` lines 7-16 |
| Light / dark | `appTheme`: system (default), dark, light, via next-themes | `CP/src/main/utils/template.ts` line 32; `general-config.tsx` lines 819-832 |
| Custom themes | `.css` files in a themes folder injected with `webContents.insertCSS` into the main and floating windows; default `default.css`. Users can fetch a theme pack (`theme-hub` release zip), import files, edit CSS in an editor modal, and pick one from a select | `CP/src/main/resolve/theme.ts`; `general-config.tsx` |
| Accent / seed picker | Not found (colour changes only through custom CSS) | `general-config.tsx` |
| Sidebar material | `backdrop-filter: blur(var(--blur-lg, 16px))`, 1 px right border in divider colour | `main.css` |

### B4. Window

| Item | Value | Source |
|---|---|---|
| Default size | 800 x 600 (used when no saved state) | `CP/src/main/window.ts` lines 23, 53 |
| Minimum size | 800 x 600 | `window.ts` lines 193-194 |
| Frame | Frameless by default (`useWindowFrame: false`), `titleBarStyle: 'hidden'` with a 47 px title bar overlay | `window.ts` lines 200-206 |
| Saved state | width, height, x, y, maximised; moved back on screen if off-screen | `window.ts` |
| Navigation | Left sidebar of cards, resizable, collapsible to an icon rail (see B2) | `App.tsx` |
