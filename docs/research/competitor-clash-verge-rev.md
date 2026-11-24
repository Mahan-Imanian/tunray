# Competitor: Clash Verge Rev, Home page (measured from source)

Repo: github.com/clash-verge-rev/clash-verge-rev, branch `dev`, pinned to commit
[`5918918`](https://github.com/clash-verge-rev/clash-verge-rev/commit/59189189763c0784bd36210e1a15d1a8e8d88764) (2026-11-24, app version 2.6.0).
All file links below point to that commit.
MUI units: spacing 1 = 8px (theme default, not overridden); radius 1 = 4px (shape not overridden).

## 1. Stack ([package.json](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/package.json))

| Item | Value |
|---|---|
| React | `react` / `react-dom` 19.3.1 |
| UI library | `@mui/material` ^9.4.0, styled with `@emotion/react` ^11.14.0 / `@emotion/styled` ^11.14.1 |
| Icons | `@mui/icons-material` ^9.4.0 (Outlined/Rounded variants); custom SVG nav icons via `vite-plugin-svgr` |
| Fonts | No webfont package. System stack (see 4); bundled `twemoji mozilla` TTF for emoji on Windows ([font.scss](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/assets/styles/font.scss)) |
| Data / state | `swr` ^2.5.1, `ahooks` ^3.10.0, `foxact` ^0.3.12, `react-hook-form` ^7.88.0; `tauri-plugin-mihomo-api` (git) for the core API |
| Routing | `react-router` ^8.4.0 |
| Animation | No animation library. CSS `transition: all 0.2s ease-in-out` on buttons only |
| Charts | No chart library. Traffic graph is a hand-written canvas ([enhanced-canvas-traffic-graph.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/home/enhanced-canvas-traffic-graph.tsx), 1177 lines) |
| i18n | `i18next` ^27.0.0, `react-i18next` 18.0.3; locales en / zh / zhtw (+ Rust crate `clash-verge-i18n`) |
| Drag and drop | `@dnd-kit/react` ^0.5.0 (used for nav menu order, not Home cards) |
| Other | `@tanstack/react-virtual`, `monaco-editor` (CSS/YAML editors), `dayjs`, Tauri 2.12 plugins; build: Vite 8, Sass |

## 2. Home page and cards

Page: [src/pages/home.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/pages/home.tsx). Wrapper `BasePage` ([base-page.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/base/base-page.tsx)).
Grid: `<Grid container spacing={1.5} columns={{ xs: 6, sm: 6, md: 12 }}>` = 12px gaps. Default card `size={6}`, so
below 900px (MUI `md`) every card is full width; at 900px and up, two per row. Traffic is `size={12}` (always full width).
Breakpoints are custom: xs 0, sm 650, md 900, lg 1200, xl 1536 ([use-custom-theme.ts](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/pages/_layout/hooks/use-custom-theme.ts)).
Page header actions (top right, `IconButton size="small"`): Lightweight Mode, Manual (opens docs site), Home Settings.
Last four cards are `React.lazy` with a `Skeleton` 200px tall as fallback.

| # | Key | Card (title, icon, colour) | File | Size | Shows | Controls |
|---|---|---|---|---|---|---|
| 1 | `profile` | Profile name, `CloudUploadOutlined`, info | [home-profile-card.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/home/home-profile-card.tsx) | 6 | From (sub URL host), update time `YYYY-MM-DD HH:mm`, used/total, expire date, `LinearProgress` 8px tall; empty state "click to import" | Update profile, open URL, "Profiles" outlined button |
| 2 | `proxy` | "Current Node", status-coloured icon | [current-proxy-card.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/home/current-proxy-card.tsx) | 6 | Node name, delay chip, Global/Direct mode chips, UDP/TFO/XUDP/MPTCP/SMUX chips, "Default · N rules" | Group/Rule Target select + Proxy select, Delay check (`NetworkCheckRounded`), sort toggle, "Proxies" outlined button |
| 3 | `network` | "Network Settings", `DnsOutlined`, primary | [proxy-tun-card.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/home/proxy-tun-card.tsx) (wrapper in home.tsx) | 6 | Two tabs + status line (see 6) | System Proxy / TUN tab, one switch, settings gear, service uninstall |
| 4 | `mode` | "Proxy Mode", `RouterOutlined`, info | [clash-mode-card.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/home/clash-mode-card.tsx) | 6 | Rule / Global / Direct segmented buttons + description | Click a mode (optimistic update) |
| 5 | `traffic` | "Traffic Stats", `SpeedOutlined`, secondary | [enhanced-traffic-stats.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/home/enhanced-traffic-stats.tsx) | 12 | Canvas graph 130px tall (Upload/Download), then 6 stat tiles: Upload Speed, Download Speed, Active Connections, Uploaded, Downloaded, Core Usage | Click graph toggles Smooth/Linear; tiles `size={4}` in a 8/8/12-column grid (2 per row narrow, 3 wide), 32px icon square |
| 6 | `test` | "Website Tests", `NetworkCheck` | [test-card.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/home/test-card.tsx) | 6 | Tiles in `repeat(auto-fill, minmax(80px, 1fr))` | Test all, Create test, edit per tile |
| 7 | `ip` | "IP Information", `LocationOnOutlined`, info | [ip-info-card.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/home/ip-info-card.tsx) | 6 | Country/flag, IP (masked, eye toggle), ASN, ISP, ORG, Location, Timezone | Refresh, show/hide IP, auto-refresh countdown (`IP_REFRESH_SECONDS = 300`), Retry on error |
| 8 | `clashinfo` | "Clash Info", `DeveloperBoardOutlined`, warning | [clash-info-card.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/home/clash-info-card.tsx) | 6 | Core Version, System Proxy Address, Mixed Port, Uptime, Rules Count (body2 label/value rows, `Stack spacing 1.5`) | Restart core |
| 9 | `systeminfo` | "System Info", `InfoOutlined`, error | [system-info-card.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/home/system-info-card.tsx) | 6 | OS Info, Auto Launch chip, Running Mode (User / Service / Administrator / Admin + Service / Core Not Running), Last Check Update, Verge Version | Settings gear |

Delay chip thresholds (current-proxy-card.tsx ~L203-229): 0 or >=10000 ms timeout/error, >=500 High, >=300 Moderate, >=200 Good, else Excellent.

Shared card shell: [enhanced-card.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/home/enhanced-card.tsx)

| Token | Value |
|---|---|
| Background | dark `#282a36`, light `#ffffff` (hard-coded, not from theme) |
| Radius | `borderRadius: 2` = 8px |
| Border / shadow | none; header has `borderBottom: 1` divider |
| Header padding | `px: 2, py: 1` = 16px / 8px |
| Icon tile | 38 x 38px, radius 1.5 = 6px, bg `alpha(color, 0.12)`, fg colour main, `mr: 1.5` (12px) |
| Title | Typography h6, `fontSize: 18`, `fontWeight: medium`, single line with ellipsis |
| Body padding | `p: 2` = 16px (`noContentPadding` prop sets 0); optional `minHeight` |

## 3. Home customisation

| Item | Value | Source |
|---|---|---|
| UI | "Home Settings" `Dialog maxWidth="xs"`, one `Checkbox` per card, Cancel / Save | [home.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/pages/home.tsx) `HomeSettingsDialog` |
| Stored as | `patchVerge({ home_cards })`, a map of booleans only | home.tsx |
| Reorder | Not supported. Order is hard-coded in `criticalCards` then `nonCriticalCards` | home.tsx; open request [#8667](https://github.com/clash-verge-rev/clash-verge-rev/issues/8667) |
| Resize per card | Not supported (sizes fixed in code) | home.tsx |
| Default set | all `true` except `info: false` (`info` has no card rendered and no checkbox) | `DEFAULT_HOME_CARDS` |
| Default order | profile, proxy, network, mode, traffic, test, ip, clashinfo, systeminfo | home.tsx |

## 4. Theme tokens

Defaults: [src/pages/_theme.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/pages/_theme.tsx). Theme built in [use-custom-theme.ts](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/pages/_layout/hooks/use-custom-theme.ts) with `createTheme`.

| Token | Light | Dark |
|---|---|---|
| primary | `#007AFF` | `#0A84FF` |
| secondary | `#FC9B76` | `#FF9F0A` |
| info | `#007AFF` | `#0A84FF` |
| error | `#FF3B30` | `#FF453A` |
| warning | `#FF9500` | `#FF9F0A` |
| success | `#06943D` | `#30D158` |
| text primary / secondary | `#000000` / `#3C3C4399` | `#FFFFFF` / `#EBEBF599` |
| palette background (paper + default) | `#F5F5F5` | `#2E303D` |
| CSS `--background-color` (page section) | `#ECECEC` | `#2E303D` (BasePage overrides section to `#1e1f27`) |
| Card bg (enhanced-card) | `#ffffff` | `#282a36` |
| Divider `--divider-color` | `rgba(0,0,0,0.06)` | `rgba(255,255,255,0.06)` |
| Window border `--window-border-color` | `#cccccc` | `#1E1E1E` |
| Scrollbar | 8px, thumb `#c1c1c1`, radius 4px | thumb `#555555` |

| Other | Value |
|---|---|
| Font family | `-apple-system, BlinkMacSystemFont, "Microsoft YaHei UI", "Microsoft YaHei", Roboto, "Helvetica Neue", Arial, sans-serif, "Apple Color Emoji"` + `twemoji mozilla` on Windows. Sizes: MUI defaults, no typography scale set |
| Font sizes seen | Page title 20px / 700 (base-page.tsx); card title 18px; body2 / caption for content; sidebar labels 700 weight |
| Shape / spacing | Not set: MUI defaults 4px radius, 8px spacing |
| Shadows | `shadows: Array(25).fill('none')` plus global `* { box-shadow: none !important; outline: none !important }`, so the `elevation` and hover `boxShadow` on mode buttons have no visible effect (and focus outlines are removed) |
| Page layout | Header 58px, padding 0 20px, bottom divider; content `width: calc(100% - 20px)`, section `padding: 10px 0`, `scrollbar-gutter: stable` ([page.scss](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/assets/styles/page.scss)); Home also passes `contentStyle={{ padding: 2 }}` (2px, a CSS value) |

User customisation ([theme-viewer.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/setting/mods/theme-viewer.tsx), [layout-viewer.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/setting/mods/layout-viewer.tsx)):

| Feature | Detail |
|---|---|
| Theme mode | light / dark / system (follows OS via Tauri `onThemeChanged`) |
| Colours | primary, secondary, primary text, secondary text, info, warning, error, success (one value, applies to both modes) |
| Font family | free text, prepended to the default stack |
| CSS injection | Monaco editor; wrapped in `@scope ([data-css-injection-root])` when supported; scoping is skipped (CSS injected unscoped) if it contains `@import`, `@font-face`, `@keyframes` etc. |
| Background image | `theme_setting.background_image`, `background_blend_mode`, `background_opacity` are read by the theme hook (cover, fixed); no editor for them found in theme-viewer.tsx |
| Layout options | Prefer System Titlebar, Traffic Graph (sidebar), Core Usage, Toast Position, Nav Icon (monochrome / colorful / disable), Collapse Navigation Bar, tray icons |

## 5. Window, sidebar, title bar

| Item | Value | Source |
|---|---|---|
| Window config in tauri.conf.json | `app.windows: []`; window is created in Rust | [tauri.windows.conf.json](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src-tauri/tauri.windows.conf.json) |
| Default size | 940 x 700 (logical), centred, hidden until page load (avoids theme flash) | [resolve/window.rs](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src-tauri/src/utils/resolve/window.rs) L16-17, L84-91 |
| Minimum size | 520 x 520; restored sizes below this reset to default | window.rs L19-20, L27-42 |
| Native background | light `#F5F5F5`, dark `#2E303D` | window.rs L10-13 |
| Decorations | native on Windows/macOS by default (`DEFAULT_DECORATIONS = true`), off on Linux; user toggle "Prefer System Titlebar" | window.rs L22-25 |
| Custom title bar | when undecorated: drag region + `WindowControls` (min / max-restore / close, 16px icons, close hover red); 6px edge / 12px corner resize handles | [window-controller.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/layout/window-controller.tsx), [_layout.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/pages/_layout.tsx) |
| Right column top bar | `.the-bar` 36px drag strip | [layout.scss](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/assets/styles/layout.scss) |
| Sidebar width | `flex: 1 0 200px`, right border 1px divider; collapsed 72px, items 52px, radius 12px, logo 56px | layout.scss L14-29, L265-269 |
| Sidebar parts | logo (58px block, padding 0 20px), menu (8 items: Home, Proxies, Profiles, Connections, Rules, Logs, Unlock, Settings; drag-reorderable), traffic block 60px at bottom | layout.scss, [layout-sidebar.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/layout/layout-sidebar.tsx), [_navigation.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/pages/_navigation.tsx) |
| Nav item | radius 8px, margin 0 10px, label weight 700; selected bg `alpha(primary, 0.15)` light / `0.35` dark | [layout-item.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/layout/layout-item.tsx) |

## 6. Mode and proxy controls on Home

Proxy Mode card ([clash-mode-card.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/home/clash-mode-card.tsx)):

| Item | Value |
|---|---|
| Buttons | Rule (`MultipleStopRounded`), Global (`LanguageRounded`), Direct (`DirectionsRounded`); `Paper`, `px 2, py 1.2`, radius 6px, gap 8px, centred row |
| Active state | bg primary, contrast text, weight 600, plus a 2 x 16px primary line dropping to the description |
| Hover / press | translateY(-1px) / (1px), 0.2s |
| Descriptions | Rule: "Automatically choose proxies according to the rule set." Global: "Forward all network requests through the selected proxy." Direct: "Bypass the proxy and connect to the internet directly." Shown as caption in a 1px primary-bordered box, 95% width, radius 4px |
| Error text | "Core communication error, please restart your computer and try again" |

Network Settings card ([proxy-tun-card.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/home/proxy-tun-card.tsx), [proxy-control-switches.tsx](https://github.com/clash-verge-rev/clash-verge-rev/blob/59189189763c0784bd36210e1a15d1a8e8d88764/src/components/shared/proxy-control-switches.tsx)):

| Item | Value |
|---|---|
| Tabs | "System Proxy" (`ComputerRounded`), "Tun Mode" (`TroubleshootRounded`); flex 1, max 160px, active style as mode buttons; 8px green dot top-right when on; tab remembered in localStorage |
| Status line | "System Proxy Enabled / Disabled"; "TUN Mode Enabled / Disabled / Service Required"; info tooltip "System Proxy Info" / "TUN Mode Intercept Info" |
| Switch row | one switch for the active tab, in a box `p: 1`, radius 8px, bg `alpha(primary, 0.04)`; gear opens Sysproxy / TUN dialog |
| Helper tooltips | System Proxy: "Enable to modify the operating system's proxy settings. If enabling fails, modify the operating system's proxy settings manually". TUN: "Tun (Virtual NIC) mode: Captures all system traffic, when enabled, there is no need to enable system proxy." |
| TUN extras | warning icon "TUN requires Service Mode or Admin Mode"; "Uninstall Service" icon when service is installed |
| Truth source | system proxy state is read from the OS, not from config (code comment) |

Note: only one of System Proxy / TUN is visible at a time; there is no single "Connect" control.

## 7. User complaints about Home / UI (GitHub issues)

| # | Issue | Complaint |
|---|---|---|
| 1 | [#6848](https://github.com/clash-verge-rev/clash-verge-rev/issues/6848) (open) | Reorganize Home: in a narrow window you must scroll down to turn the proxy on or off; wants main controls reachable at small sizes |
| 2 | [#8667](https://github.com/clash-verge-rev/clash-verge-rev/issues/8667) (open), [#3442](https://github.com/clash-verge-rev/clash-verge-rev/issues/3442), [#3074](https://github.com/clash-verge-rev/clash-verge-rev/issues/3074) | Card order is hard-coded; `home_cards` stores only on/off, users want drag-to-reorder (e.g. IP card next to profile) |
| 3 | [#8589](https://github.com/clash-verge-rev/clash-verge-rev/issues/8589) | Narrow window (~968 x 374): long node name not truncated, delay chip pushed out of the card, horizontal scrollbar |
| 4 | [#5361](https://github.com/clash-verge-rev/clash-verge-rev/issues/5361), [#4528](https://github.com/clash-verge-rev/clash-verge-rev/issues/4528) | Home traffic graph + sidebar graph cost ~20% CPU (2.8-6% when hidden); resizing the window on Home froze the UI (2.4.0) |
| 5 | [#8299](https://github.com/clash-verge-rev/clash-verge-rev/issues/8299), [#7308](https://github.com/clash-verge-rev/clash-verge-rev/issues/7308), [#6257](https://github.com/clash-verge-rev/clash-verge-rev/issues/6257) | IP card queries 6 third-party services every 5 min by default (privacy); Current Node / Clash Info cards blank while proxy works |

Older style complaints: [#535](https://github.com/clash-verge-rev/clash-verge-rev/issues/535), [#602](https://github.com/clash-verge-rev/clash-verge-rev/issues/602) (asked to revert a 2024 UI redesign), [#263](https://github.com/clash-verge-rev/clash-verge-rev/issues/263) (asked for a nicer UI).
Searches used title keywords 首页, 卡片, 主页, 界面, home, UI, 主题, theme, sorted by reactions; reaction counts on all of these are low (0-7).
