# Competitor main-window controls

Inventory of what the main windows of Throne, NekoBox for PC and v2rayN offer, read from their source on 2026-11-25.
Nothing here comes from memory or screenshots. Cached copies of the files are in `D:/tmp/competitor-measure/controls/`.

Source prefixes used in citations:
- **T:** `throneproj/Throne@dev`. `ui` = `include/ui/mainwindow.ui`, `mw/x` = `src/ui/mainWindow/mainwindow_x.cpp`, `PTM` = `src/ui/utils/ProfilesTableModel.{h,cpp}`.
- **N:** `qr243vbi/nekobox@main`. `ui` = `src/nekobox/ui/mainwindow.ui`, `cpp` = `src/gharqad/ui/mainwindow.cpp`, `tbl` = `src/gharqad/ui/mainwindow_table.cpp`.
- **V:** `2dust/v2rayN@master/v2rayN`. `MW` = `v2rayN.Windows/Views/MainWindow.xaml(.cs)`, `PV` = `.../ProfilesView.xaml(.cs)`, `SB` = `.../StatusBarView.xaml`, `MV` = `.../MsgView.xaml`. Strings were resolved through `ServiceLib/Resx/ResUI.resx`. The Avalonia `v2rayN.Desktop/Views/*.axaml` files mirror these (spot-checked in `ProfilesView.axaml`).

---

## 1. Throne (Qt)

**Toolbar** (T:ui l.27-310): five drop-down buttons (Program, Settings, Groups, Routing, Tools), a Start/Stop button (its right-click menu holds "Disable kill switch", T:mw/system l.250), **Tun mode** and **System proxy** checkboxes, and a `data_view` info pane. The tab corner has a funnel button that toggles the per-column filters (Ctrl+F) (T:mw/setup l.302-311).

**Menus** (T:ui l.714-892):
- *Program*: Hide window (Ctrl+H); New profile (Ctrl+N); Paste from clipboard (Ctrl+V); Import from file (Ctrl+O); Scan QR code (Ctrl+Shift+Q); Start with system; Remember last profile; Allow other devices to connect; Check for updates; About; Quit.
- *Settings*: Basic, Routing, Tun, Preset and Integration settings; Open config folder.
- *Groups*: New/Edit/Delete group. A **Test** submenu with URL test (Ctrl+Shift+G), Speed test (Ctrl+Alt+P), Service check, Exit IP, Resolve domains (Ctrl+Shift+I), Stop testing (Ctrl+.) and Clear results (Ctrl+Shift+C). A **Clean up** submenu with Remove duplicates, Remove unavailable, Remove invalid and Remove insecure profiles. Then Update subscription (Ctrl+U), Update all subscriptions and Manage groups.
- *Routing* (built in T:mw/menus l.215-330): Routing Settings; Edit current profile; an Exit submenu (Selected profile or Cloudflare WARP); Block ads (checkable); a "Choose profile:" radio list of routes with an overflow "More"; Route lookup; Update rule-sets; Download routing profile (China, Iran, Russia). Right-clicking a route edits it (T:mw/events l.249-256).
- *Tools*: Search Settings, a **command palette** on Ctrl+K that searches every menu and settings dialog (T:mw/palette l.21-52). Also Auto Selector Stats (hidden by default), Open web dashboard, Speed test current connection (F6), OTP Manager, IP Scanner and Traffic Statistics.
- *Hidden menu*: Proxy-mode submenu, Restart core, Toggle WARP and duplicate group actions. It exists only so that its shortcuts stay live (T:mw/hotkeys l.105-122).

**Profile list** (`ProfilesTableView`, a `QAbstractTableModel`):
- Columns: Type, Address, Name, Latency, Exit IP, Speed, Traffic (T:PTM.h l.25-32). Visibility is set per group from the header right-click "Show:" checklist and stored as the `visible_columns` bitmask. Column widths are saved per group (T:mw/setup l.470-540).
- Sorting: click a header to sort and click again to flip direction. The header menu also offers a sort sub-key: Type or Security, Download or Upload speed, Total, Downloaded or Uploaded traffic. It has "Restore original order" and "Refresh column widths" too. On the Latency, Exit IP and Speed columns, the header menu can **run that test on the whole group** or clear its results (T:mw/setup l.492-660).
- Filtering: per-column filter fields in the header (type, address, name, test), with a **50 ms debounce** (T:mw/setup l.676-700).
- Grouping: one movable tab per group, with the tab order saved. The tab right-click menu opens the Groups menu, or New group / Manage groups on empty space (T:mw/setup l.284-301, T:mw/groups l.168-185).
- Multi-select: row selection, Ctrl+A, and Esc clears the selection (T:ui l.405, T:ProfilesTableView.cpp l.206). Drag to reorder uses `InternalMove` (T:ProfilesTableView.cpp l.156).
- **Row context menu** (`menu_server`, T:ui l.745-790, T:mw/menus l.71-118):
  - Start (Enter) or Stop (Ctrl+S), whichever applies; Edit.
  - Test: URL test (Ctrl+Shift+S), Speed test (Ctrl+Shift+P), Service check, Exit IP, Resolve domain, Stop testing, Clear results.
  - Share: QR code and link; Copy link (Ctrl+C); Copy deep link (Ctrl+Alt+C); Copy test result; Export config (Ctrl+E).
  - Clone (Ctrl+D); Pin to top; Move to group (group list plus "New group"); Reset traffic (Ctrl+R); Delete (Del).
  - Right-clicking empty space gives New profile, Paste, Import file, Scan QR, Add subscription and Select all.

**Shortcuts:** all of the above, plus Return or Enter to start (T:mw/setup l.273) and Esc to cancel "select mode" (T:mw/events l.282). Users can rebind in-app shortcuts, which are saved under action ids (T:mw/hotkeys l.124-225). **Global hotkeys** are user-defined: Trigger main window, Manage groups, Open Routing Settings, Proxy-mode menu, Toggle system proxy, Start/Stop profile, Toggle Tun. Registration failures are logged (T:mw/hotkeys l.50-66).

**Status bar** (T:ui l.673-700, T:mw/view l.208-275):
- Running label: `[group] profile` plus exit-country or VPN state. Clicking it runs a URL test on the current profile and shows "Test Result: N ms" (T:mw/events l.263).
- Inbound label: "Mixed: host:port", showing the LAN IP when listening on all interfaces. Clicking it opens Basic Settings.
- Speed label: "Proxy: x / Direct: y".

The bottom splitter has tabs for **Logs, Connections, Traffic Graph and Runtime Stats**. Double-clicking the splitter resets it to 50/50.

**Log panel** (T:ui l.509-577, T:mw/log): text filter with Match case (Aa), Regex (.*) and a match count. Level chips (Error, Warn, Info, Debug) each show a live count. While you are scrolled up, new lines are held and a **"Jump to latest (N new)"** button appears, so it pauses without a pause button. Keeps 500 lines by default (`max_log_line`). The search is debounced, appends are batched, and Clear is in the context menu.

**Quick toggles:** Tun and System proxy checkboxes; route radio list and Block ads in the Routing menu; WARP toggle; tray menu with Connect, Profile, Routing, the two proxy modes and Restart core or program (T:mw/menus l.337-370).

## 2. NekoBox for PC (Qt, Nekoray lineage)

**Toolbar** (N:ui; wired in N:cpp l.1160-1165): drop-downs NekoBox (Program), Profiles, Settings, Routing and Info; a `start_stop_button`; **Tun Mode**, **System Proxy** and an optional **System DNS** checkbox (N:cpp l.1506-1517); a hidden search box; and a **Test** button whose menu holds Url Test Group (Ctrl+Shift+G) and Speedtest Current. The real menubar is hidden (N:cpp l.1195).

**Menus** (N:ui):
- *Program*: Hide window; Reset panel layout (Ctrl+Shift+L); Start with system; Remember last profile; Allow LAN; Register Windows elevated task; System Proxy submenu (Enable System Proxy, Enable Tun, Disable); Restart Proxy; Restart Program; Exit.
- *Preferences*: Groups; Basic, Routing, Tun and **Hotkey** settings; Open Config Folder.
- *Profiles*: Add from clipboard (Ctrl+V); Add new Group; New profile; Add from File; Toggle filter (Ctrl+S); Toggle searchbox; Scan QR Code; plus the *Current Selected* and *Current Group* submenus.
- *Info*: Check for updates, Statistics, About. *Routing* is built at runtime.

**Profile list** (`QTableView` with `QSortFilterProxyModel`, `dynamicSortFilter=false`, N:tbl l.440):
- Columns: Type, Address, Name, Test Result, Traffic (N:tbl l.897-909). No show/hide UI was found.
- Sorting: header click sorts by type, address, name, latency or total data. A second click sorts descending, and the order is saved. A button restores ID order (N:cpp l.1286-1312).
- Filtering: per-column header filters (`FilterHeader`) plus a global search box (N:cpp l.1937-1952). Grouping uses one tab per group.
- Multi-select: Select All (Ctrl+A) and Unselect.
- **Row context menu** = Profiles submenu + *Current Selected* + *Current Group* (N:cpp l.1166-1191):
  - Start (Return); Stop (Ctrl+S); Edit (Ctrl+E).
  - Share: QR Code and link (Ctrl+Q); Export config (Ctrl+E); Copy links (Ctrl+C); Copy Nekoray links (Ctrl+Alt+C).
  - **Update profile** from clipboard or from file; Clone (Ctrl+D); Move (Ctrl+M); Delete (Del); Resolve Domain (Ctrl+Shift+I); Reset Traffic (Ctrl+R).
  - Test: Url Test (Ctrl+Shift+S), Clear Test Result, Full test, Download test, Upload test, **Country test**, Simple download test. Stop testing is added while a test runs (N:cpp l.308).
- **Group/tab menu** (N:cpp l.4656-4770): Add, Edit, Delete group; Url Test Group; Speedtest Group; Resolve Domain; Clear Test Result (Ctrl+Shift+C); Reset Traffic; Remove Duplicates (Ctrl+Shift+D); Remove Unavailable (Ctrl+Shift+R); Remove Invalid (Ctrl+Alt+I); Update subscription (Ctrl+U); Stop testing.

**Shortcuts:** as listed. Two collisions ship in the defaults: **Ctrl+S** is both Stop and Toggle filter, and **Ctrl+E** is both Edit and Export (N:ui). The hotkey dialog has a "Shortcuts" tab for in-app remapping (N:`setting/dialog_hotkey.ui`). There are 5 **global hotkeys** through QHotkey: Trigger main window, Show groups, Show routes, Proxy-mode menu, Toggle System Proxy (N:cpp l.4822-4875, 5060-5072).

**Status bar** (N:cpp l.2970-3030): running label `[group] name`, cut to 30 characters; clicking it URL-tests the current profile. Inbound label "Inbound: type host:port" or "Off"; clicking it opens Basic Settings. A speed label. The bottom tabs are Logs and Connections.

**Log panel** (N:cpp l.4561-4655): the context menu offers **"Add to route"** for the selected domain (Direct, Proxy or Block by suffix; Direct or Proxy by exact domain). It also has Enable auto-scroll, **Show errors only**, Clear, and Stop/Start logging. The buffer holds 2000 lines (N:mainwindow.h l.383).

## 3. v2rayN (WPF; Avalonia on other platforms)

**Top bar** (V:MW l.49-330), as menu buttons:
- *Configuration*: Import share links from clipboard (Ctrl+V); Scan QR on screen (Ctrl+S); Scan QR in image; Add custom config; Add policy group; Add proxy chain; Add custom outbound; then Add per protocol: VMess, VLESS, Shadowsocks, Trojan, Hysteria2, WireGuard, MASQUE, SOCKS, HTTP, TUIC, AnyTLS, NaiveProxy.
- *Subscription Group*: Settings; Update all without proxy; Update all with proxy; Update current without proxy; Update current with proxy.
- *Settings*: Option, Routing and DNS settings; Full config template; Global hotkey; Restart as Administrator; Set Win10 UWP loopback; Clear all service statistics; Regional presets (Default, Russia, Iran); Backup and Restore; Open storage location.
- *Help* (Check update), *Reload* (F5, V:MW.cs l.234), *Promotion*, *Close*, a theme switch and a new-update badge.

The main area has three layouts: side by side, stacked, or all tabs (`MainGirdOrientation`, V:MW.cs l.333-350). Tabs: Information (log), Proxies (Clash API), Connections.

**Profile list** (V:PV):
- Header strip: subscription groups as **chips**, Edit and Add subscription, a filter box (applied on Enter), Auto-fit column widths, a **Test real delay** button, and a **one-click mixed test** of latency plus speed (Ctrl+E) (V:PV.xaml l.26-97).
- Columns (`DataGrid`, `EnableRowVirtualization=True`): Type, Remarks, Address, Port, Transport, TLS, Subs group, Delay (ms), Speed (MB/s), Upload today, Download today, Total upload, Total download, IP Info (V:PV.xaml l.286-375).
- Order and width are saved. A width of -1 hides a column, but there is no hide UI in the view. The traffic columns follow `EnableStatistics`, and IP Info needs an IP API URL (V:PV.xaml.cs l.330-381).
- Sorting: header click calls `SortServer(col)`, which writes the order to the DB. Built-in grid sorting is off (V:PV.xaml.cs l.204-212). Drag-drop reordering is opt-in through `EnableDragDropSort` (V:PV.xaml.cs l.29-35, 391-498).
- Multi-select uses the DataGrid default plus Select all.
- **Row context menu** (V:PV.xaml l.123-262):
  - Set as active (Enter); Edit (Ctrl+D); Clone; Remove (Delete/Back); **Remove duplicate**; **Remove invalid by test results**.
  - Tests: **Tcping** (Ctrl+O); **Real delay** (Ctrl+R); **UDP delay**; **Download speed** (Ctrl+T); **Sort by test result**.
  - Move to group (combo); Move top/up/down/bottom (T, U, D, B); Select all (Ctrl+A); Share QR (Ctrl+F).
  - Export: full config to file; full config to clipboard; share link (Ctrl+C); Base64 links; v2rayN internal link.
  - **Generate policy group** from all configs or by region.

**Shortcuts** (V:PV.xaml.cs l.220-292, V:MW.cs l.212-237): the list keys above, plus Ctrl+E mixed test and **Esc to stop a test**. The single-letter T/U/D/B moves work only while the list has focus. Global hotkeys (`EGlobalHotkey`, set in the Global Hotkey window) are: Show window, Clear system proxy, Set system proxy, Do-not-change, PAC mode.

**Status bar** (V:SB l.28-101): proxy speed, direct speed, local inbound, LAN inbound, **Enable Tun** toggle, **System proxy combo** (Clear, Set, Unchanged, PAC), **Routing combo**, running server summary, and running-info text (current-server test result). The tray offers the same four proxy modes, import from clipboard or screen QR, update subscriptions with or without proxy, **Copy proxy command to clipboard**, and Exit.

**Log panel** (V:MV, `MsgViewModel.cs`): regex filter (saved), Copy all, Clear all, an **Auto refresh** toggle that pauses the view, and Auto scroll to end. The context menu has Select all, Copy, Copy all and Clear. It keeps a 500-line queue and flushes **once a second, only while the window is shown** (MsgViewModel l.9, 36-40).

## 4. Large lists and bulk work (as visible in the code)

| | Throne | NekoBox | v2rayN |
|---|---|---|---|
| List model | `QAbstractTableModel`, batch profile fetch (T:mw/profiles l.125) | model + `QSortFilterProxyModel`, sort by permutation (N:tbl l.783-815) | `DataGrid` row virtualization, `BulkObservableCollection` |
| Filter | 50 ms debounce, per column | live, global + per column | applied on Enter |
| Log | batched flush, hold queue, 500 cap | `setMaximumBlockCount(2000)` | 1 s flush, 500 cap, paused when hidden |
| Bulk ops | group/selection tests, clean up x4, move, reset traffic | same set + country test | tests, remove dup/invalid, sort by result, generate policy groups |
| Test concurrency | `parallelCoreCallPool` max 10 threads (T:mw/setup l.272) | not checked | not checked |

---

## 5. Must-have controls checklist (union, deduplicated)

Key: **T** Throne, **N** NekoBox, **V** v2rayN.

**Connect and modes**
- [ ] One-click Start/Stop on the toolbar; Enter starts the selected profile (T N V)
- [ ] System proxy toggle (T N); four-state proxy combo with Clear, Set, Unchanged, PAC (V)
- [ ] TUN toggle on the main window (T N V); System DNS toggle (N)
- [ ] Routing selector on the main surface: status-bar combo (V) or menu radio list (T)
- [ ] Restart core / restart app (T N); reload config, F5 (V); allow LAN (T N); kill-switch quick off (T)
- [ ] Tray menu with connect state, profile, routing and proxy modes (T V)

**Import and add**
- [ ] Paste links from clipboard, Ctrl+V (T N V); import file, Ctrl+O (T N); scan screen QR (T N V); scan QR image (V)
- [ ] New profile per protocol (V lists 15); policy group, chain, custom outbound (V)
- [ ] Update a profile in place from clipboard or file (N)

**Subscriptions and groups**
- [ ] Groups as tabs (T N) or chips (V); reorder tabs (T); new, edit, delete group (T N V)
- [ ] Update current or all subscriptions (T N V), with or without proxy (V)

**Profile list**
- [ ] Columns: type, name, address, port, transport, TLS, latency, speed, exit IP / country, traffic today and total (union of T, N, V)
- [ ] Show/hide columns from the header (T only); auto-fit widths (T V); widths saved per group (T)
- [ ] Click a header to sort with direction toggle (T N V); sort sub-keys (T); restore original order (T N)
- [ ] Filter: per-column (T N), global search (N V), case and regex (T log only)
- [ ] Multi-select, select all, clear with Esc (T N V); drag reorder (T, V opt-in); move top/up/down/bottom (V); pin to top (T)

**Context menu**
- [ ] Tests: TCP ping (V), URL / real delay (T N V), UDP delay (V), download / upload / full speed (N V T), exit IP (T), country test (N), service check (T), mixed one-click (V)
- [ ] Stop tests (T N V, Esc in V); clear results (T N); copy test result (T)
- [ ] Share: QR, copy link, copy app deep link (T N V); Base64 bundle (V); export full config to file or clipboard (T N V)
- [ ] Edit, clone, move to group (including a new group), delete, reset traffic, resolve domain (T N V mostly)
- [ ] Clean up: remove duplicates, unavailable, invalid (T N V), insecure (T); sort by test result (V)
- [ ] Generate policy group from a selection or by region (V)

**Keyboard**
- [ ] A full shortcut set for list actions (T N V); user-rebindable in-app shortcuts (T N)
- [ ] Command palette, Ctrl+K (T only)
- [ ] Global hotkeys: show window, toggle system proxy, proxy-mode menu (T N V); toggle TUN and start/stop (T); per-mode hotkeys (V)

**Status and observability**
- [ ] Running profile with exit-country, click to retest (T N); inbound port, click to open settings (T N); LAN inbound (V)
- [ ] Proxy and direct speeds (T V); traffic graph and runtime stats (T); connections tab (T N V)

**Log**
- [ ] Filter with regex (T V) and case (T); level chips with counts (T); errors only (N)
- [ ] Pause: hold-while-scrolled with "N new" (T), Auto-refresh off (V), stop logging (N); auto-scroll (N V); copy all and clear (T N V)
- [ ] Add a logged domain to a routing rule from the log (N only)

## 6. What none of them do well (our opening)

1. **Shortcut hygiene.** NekoBox ships duplicate defaults (Ctrl+S, Ctrl+E). v2rayN uses bare letters T/U/D/B for moves and Ctrl+S for screen scan. None shows a conflict checker or a shortcut cheat sheet. Throne is the only one with a palette.
2. **Column control.** Only Throne lets you hide columns from the UI. v2rayN hides them through config side effects, and NekoBox has five fixed columns.
3. **Tests at scale.** All three run tests as menu commands and show results only in a column. None shows queue progress or ETA, and none has a cancel-and-keep-partial view. Only Throne shows its concurrency (10 threads), and none exposes it as a setting.
4. **One-step "pick the best."** None has a single action that tests the visible list, sorts it and connects to the fastest. v2rayN gets closest with mixed test plus sort.
5. **Filtering.** No saved filters, no filter by latency threshold or protocol chips, and v2rayN filters only on Enter. Regex and case options exist only in Throne's log, not in the profile list.
6. **Routing from context.** Only NekoBox turns a log line into a rule, and none does it from the Connections tab. None shows which rule matched a live connection inline; Throne's "Route lookup" is a separate dialog.
7. **Mode clarity.** Proxy, TUN, routing and DNS are scattered across checkboxes, combos and menus. None shows a single always-visible mode strip with the effective state (for example "TUN on, system proxy off, rule set X").
8. **Bulk edit.** None can bulk-edit fields (SNI, fingerprint, mux) across a selection. Each offers only bulk delete, move and test.
9. **Large lists.** Only v2rayN declares row virtualization. Throne relies on Qt's model/view. None pages or lazily loads test results, and none documents performance with 10k profiles.
