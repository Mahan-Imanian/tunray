# Home: adopt and improve

Desktop only. Built from measured competitor source, not invented. The measurements are in `research/competitor-clash-verge-rev.md`, `research/competitor-flclash-clashparty.md` and `research/ui-library-choice.md`.

## What the leaders ship

| | Clash Verge Rev 2.6 | FlClash | Clash Party |
|---|---|---|---|
| Home model | 9 fixed cards, 12-col grid, 2 per row ≥ 900px | 11 widgets, 4-col grid ≥ 860px | 15 cards in a 2-col sidebar grid |
| Customise | Show/hide checkboxes only; reorder requested (#8667) | Add/remove/drag, **mobile layout only** | Drag reorder, size Large/Small/Hidden, lock switch |
| Connect control | None on Home; System Proxy / TUN share one tabbed card | Status widget (can't remove) | Switch cards |
| Mode control | Rule/Global/Direct segmented, with a one-line description of the active mode | Outbound mode widget | Small switch card |
| Theme | Primary `#007AFF`, shadows and focus outlines forced off | Seed colour or OS accent, 4 colour styles, text scale | HeroUI defaults, CSS theme files |
| Window | 940×700, min 520×520 | 1280×880, min 380×400 | 800×600 |
| Known pain | Scroll to turn proxy on (#6848); long names overflow (#8589); graph costs about 20% CPU (#5361); IP check polls 6 services every 5 min (#8299) | No desktop editing | Cards live in the sidebar, Home is separate |

## What we adopt

- A card dashboard in the CVR / FlClash style, with that kind of card set: profile/subscription, current server, network (system proxy, TUN), proxy mode, traffic, site tests, IP info, core/system info.
- CVR's mode control: a segmented control plus a description line for the active mode.
- FlClash's editing model: an edit mode, a remove badge on each card, an "add cards" tray of hidden cards, and instant save. FlClash's seed accent with an OS-accent option.
- Clash Party's per-card size (Large / Small / Hidden) and a lock switch.

## Where we beat them

1. **One Connect card, first and always visible** at the minimum window size. This fixes CVR #6848. It can be resized but not removed (as in FlClash), and it holds the status, the server, the delay and the main switch.
2. **Full layout editing on desktop:** drag to reorder and resize from a corner on a 12-column grid, saved as JSON. This covers CVR #8667 and the editing FlClash only has on mobile. Every card's ⋯ menu also offers move and resize, so the keyboard works too.
3. **Proxy and TUN shown together** as a VPN mode / Proxy only control with one explanation line, not hidden behind tabs.
4. **Visible keyboard focus and real elevation tokens.** CVR forces both off.
5. **Cheap traffic graph:** one small canvas sparkline updated once a second, which pauses while the window is hidden.
6. **IP check only when asked,** with one service and a manual refresh. CVR polls 6 every 5 minutes.
7. **Long server names truncate with a tooltip** instead of overflowing.
8. **Native Windows 11 look:** Fluent 2 controls, Segoe UI Variable, a Mica window and the native title bar (which keeps Snap Layouts). Every competitor uses an Android, iOS or web look.

## Window

Default 1120×740, minimum 760×560. Sidebar 220px, collapsing to a 48px rail (the FlClash values).

## Default layout (12 columns)

| Card | Size | Default |
|---|---|---|
| Connection | 8 | shown, can't be removed |
| Proxy mode | 4 | shown |
| Current server + quick switch | 6 | shown |
| Traffic | 6 | shown |
| Subscription | 4 | shown |
| Site tests | 4 | shown |
| Network (VPN mode / Proxy only) | 4 | shown |
| IP info | 4 | hidden (opt-in) |
| Core and system | 4 | hidden |

## Revision 2026-11-25: premium pass

The Fluent-styled version was rejected as generic. The bar is now Linear, Raycast and Arc, applied to the patterns proxy clients use (measured in `research/premium-reference-linear-raycast.md`). Three hooks make the app stand out from v2rayN, Hiddify and Clash Verge Rev at first glance:

- **Live route map:** a dot-matrix world map in the hero card, with an arc from you to the server. It draws while connecting, and a packet dot travels along it once connected.
- **Health at a glance:** a score ring plus checks for DNS leaks, IPv6, reachability and the kill switch.
- **Premium motion and depth:** layered surfaces, a shimmer on the connect button while connecting, spring presses, animated status text, and a Ctrl+K command palette (cmdk).

Both libraries stay, with a narrower role for Fluent UI v9: icons, menus and popovers. The surfaces use Linear-measured tokens, with dark as the default. The accent is our own (Aurora mint), not Linear's violet.

## Revision 2026-11-25 (b): library-first

Feedback on the premium pass: the sidebar was clean except the status chip and the subscription dots, and only the Traffic card looked right. Everything else looked hand-made. Changes:

- **Components:** every surface now uses official shadcn/ui components, following their dashboard block patterns: Sidebar (inset), section cards with CardAction badges, Table, Tabs, Chart and Command. The theme is shadcn's own neutral one with Geist type.
- **Globe:** the hero uses the Magic UI globe (cobe). It turns to face the selected server and marks you, the server and the fallbacks.
- **Numbers:** NumberFlow animates the delay, session time and stats.
- **Fluent UI v9 removed:** two design systems side by side looked inconsistent. Lucide icons now come with shadcn.
- **Accent:** chosen from the Tailwind palette (emerald by default).

## Revision 2026-11-25 (c): servers first

Feedback: this is not a VPN with built-in locations like ExpressVPN or Hotspot Shield. People bring their own configs, and first-time users want to see their server list and test it before anything else. So Home now leads with servers:

- **Servers card (main area):** a table of servers with group tabs, a filter, and Ping all (quick TCP check) next to Test all (a full test through Xray, the default action). Columns show ping, real delay and the result: Works, Slow, Failed or Untested, with the reason as a tooltip, for example "Handshake rejected: the server may have new keys". It also has a live test progress bar, sorting by real delay, per-row actions (connect, test, copy link, QR, edit, remove) and double-click to connect.
- **Add servers:** a dialog with Links, Subscription and File tabs. It counts the links it finds, and everything is tested straight after import. Ctrl+V anywhere opens it.
- **First run:** an empty state that offers Paste links, Add subscription and Import file.
- **Connection bar:** connecting is now a compact bar at the top, with status, session time, speeds, Smart/Global/Direct, All apps/Browsers and Connect.
- **Selected server panel:** a small globe, ping, real delay and result, the full config (protocol, transport, security, flow, SNI, fingerprint, port), and Test and Connect buttons.
- **Other cards:** Traffic and Health stay below. The stat cards can be added from Customise.

## Revision 2026-11-25 (d): pro workspace

Feedback: closer, but the layout and components still looked generic. The app needed enough controls, with easy and fast access, to clearly beat NekoRay and similar clients on UI, UX and performance. The competitor control inventory is in `research/competitor-controls.md`.

The Servers view is now the main screen, laid out as a pro desktop workspace:

- **Toolbar:**
  - a split Connect button with "Test and connect to fastest";
  - a split Test button: delay test (the default), TCP ping and download speed test;
  - Stop with Esc;
  - Add (paste, subscription, file, QR), Update subscriptions (F5) and Clean up (failed, duplicates);
  - Find (Ctrl+F), a column picker, panel toggles and a shortcuts sheet.
- **Filter row:**
  - a group selector;
  - filter chips for Works, Under 150 ms, REALITY, XHTTP and Untested;
  - live counts.
- **Bulk bar:** appears when servers are selected, with test, ping, speed, move to group, copy links and remove. A progress bar with an ETA appears while tests run.
- **Server table:** TanStack Table plus TanStack Virtual.
  - sortable columns, which you can show or hide (saved);
  - Ctrl/Shift multi-select, a select-all checkbox;
  - arrow keys, Enter to connect, Space to select;
  - one shared right-click menu: connect, three test types, copy link, QR, export, move, pin and remove.
- **Panels:** resizable panels. The Inspector shows the selected server's results, failure reason and full config. A bottom drawer holds Logs (level chips with counts, regex filter, pause, clear, capped at 2000 lines), Connections and Traffic.
- **Status bar:** the effective state in one strip:
  - core state;
  - the inbound address (click to copy);
  - VPN mode (TUN) and System proxy switches;
  - routing;
  - speeds;
  - the live server and its delay (click to retest).
- **Toasts:** test results and actions show as sonner toasts.
- **Shortcuts:** 16 shortcuts with no clashes, listed in a "?" sheet.

Gaps in competitors that this closes: no test progress or ETA, no single action to test and connect to the fastest server, no filter chips, no shortcut clash check, and no single strip showing the effective mode.

Performance check (production build, 5,012 servers, preview pane in the background):
- 37 rows in the DOM;
- about 36 MB of JS heap;
- about 16 ms median and 25 ms p95 per scroll step.

These are approximate. Repeat them in the Tauri window.

The earlier card dashboard is now the Overview page.

## Revision 2026-11-25 (e): polishing the generic sections

The user flagged six sections as still generic. Each now follows a pattern that polished pro apps ship:

- **Filters:** view tabs with counts (All, Working, Fastest, Failed, Untested) and a Linear-style "+ Filter" builder using cmdk. It covers result, delay, protocol, transport, security, country and group, each with live counts, and active filters show as removable "Field is value" pills.
- **Inspector:** a header with a status badge, a metric strip (delay, ping, speed, uptime), a 24-minute delay history chart (Recharts through shadcn Chart), and a failure alert with "Update subscription" and "Test again". The config is grouped into Connection and REALITY/Security fields with copy-on-hover, and an action footer has test, copy link, QR and Connect.
- **Status bar:** clickable items in the VS Code style. They show the protection state, the core, the inbound address (click to copy), TUN and System proxy (click to toggle), a routing menu with an explanation for each mode, live speeds, and the live server with its delay (click to retest).
- **Traffic:** a two-series area chart with axes, tooltip and legend, plus download, upload, peak and last-minute totals.
- **Sidebar connection card:** a one-click power toggle, the state and city, the server and delay, and a Quick connect menu below it.
- **Drawer tabs:** editor-style tabs with icons, an error count on Logs, a connection count, and maximise and close buttons.

## Revision 2026-11-25 (f): real design systems

The user rejected the hand-tuned look as generic. Instead of mixing styles, the Servers screen is now built three times, each to one AAA design system, using measured values (`research/ds-*.md`). Priorities: fluid motion, accessibility, and fewer, bigger controls.

- **Material 3 (Google):**
  - colours generated by Google's @material/material-color-utilities (SchemeTonalSpot, seed #1a73e8);
  - Roboto Flex;
  - Expressive navigation rail (96 wide, 64-tall items, 56x32 indicator);
  - 56 px search bar, 32 px filter chips, 72 px two-line list rows;
  - extended FAB for Connect;
  - state layers at 0.08 and 0.10;
  - a 3 dp focus ring;
  - Expressive springs (spatial 380/0.8, fast 800/0.6).
- **Apple HIG (macOS style):**
  - 13 pt body type with HIG tracking;
  - the accent blue #0091FF;
  - a floating glass sidebar and a unified toolbar;
  - a segmented control with a sliding thumb;
  - an inset grouped list with accent-fill selection;
  - a Settings-style grouped inspector;
  - SwiftUI-like springs (0.5 s, light bounce).
  - The HIG does not publish table row heights or several system RGB values, so those follow common macOS values.
- **Meta Astryx:** Meta's own MIT-licensed components (@astryxdesign/core 0.7.17): AppShell, SideNav, Toolbar, SegmentedControl, Table (spacious), MetadataList, StatusDot, Badge, Switch, ProgressBar. They use the default tokens and Astryx motion (410 ms on cubic-bezier(.24,1,.4,1)).

Open the comparison at `?directions` in the dev server.
