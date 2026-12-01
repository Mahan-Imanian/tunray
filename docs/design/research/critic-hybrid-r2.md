# Critique round 2: Hybrid (server list screen)

Tested 2026-11-25 at 1440x860 (`?directions&d=hybrid`), rubric of `critic-apple-vs-meta.md`, fixes from `critic-hybrid.md`.
Real clicks/keys, full Tab pass, 150ms JS sampling during Test all and connects, read_page, blended WCAG ratios. Reduced motion on.

## Scores

| # | Component | R1 | R2 | Requested fixes done? |
|---|-----------|:--:|:--:|-----------------------|
| 1 | Sidebar / navigation | 7 | 7 | No (brand row, 32px pitch, dead nav items, no skip link) |
| 2 | Connection status/control | 5 | 6 | Mostly. New false-protection bug when connecting from off |
| 3 | Top toolbar | 7 | 7 | Partly (Add demoted). No search hint, Escape doesn't clear, Test all resizes |
| 4 | Filter (segmented) | 7 | 7 | Partly (counts readable). Still 11px, "Under 150 ms" still a filter |
| 5 | Server list / table | 6 | 8 | Yes (nulls last, aria-sort, reselect on filter, empty state, coloured pills) |
| 6 | Detail / inspector | 7 | 7 | Partly (sentence fixed, empty state). No copy, "Speed —" unexplained |
| 7 | Primary Connect button | 7 | 7 | Partly (double-click/Enter guarded). No "Test first", no elapsed time |
| 8 | Test progress feedback | 3 | 7 | Mostly (in toolbar, per-row state, values update, focus kept). Toolbar shifts, chatty |
| 9 | Typography and hierarchy | 7 | 7 | No (600 on every header, 11px counts) |
| 10 | Colour, contrast, depth | 7 | 7 | Mostly (pills, counts). Switch ring 1.73:1, off track 2.84:1 |
| 11 | Motion and feedback | 7 | 8 | Yes (instant keyboard moves, no height animation). Inspector still remounts |
| 12 | Accessibility | 6 | 7 | Mostly (option labels, aria-sort, valid activedescendant, focus kept). New gaps |

## Per component

**1. Sidebar: 7.** Unchanged: 44px brand row, 32px pitch, 8 Tab stops (Overview…Settings) that do nothing, no filtering.
*To 9:* drop the brand row, 28px pitch, make subscription items filter the list (with `aria-pressed`), add a skip link to the list.

**2. Connection status: 6.** Fixed: trying us-nyc-04 while on Frankfurt keeps the tunnel ("Switching to New York… / Still protected
via de-fra-01", then "Protected · Frankfurt" plus toast "Couldn't reach us-nyc-04. Still connected through de-fra-01"); double-click
and Enter on the live row are no-ops. **New bug:** from "Not protected", connecting to nl-ams-02 shows "Switching to Amsterdam… /
Still protected via de-fra-01", a green card and a checked switch for 1.1s. Cause: `statusSub` tests `on || live` and
`protectedNow` tests `!!live`, and `live` is always set. **Second bug:** the switch is `disabled={... || !cur}`, so while connected,
a no-match search disables the only sidebar Disconnect. Also: the "Live" badge vanishes from the Frankfurt row during a switch
while the card says it is still in use; switch ring is grey 50% outline, **1.73:1** (the `ring-[#4c9dff]` classes never apply;
box-shadow stays transparent); off track #6b6b72 is **2.84:1**; target still 32x18.
*To 9:* gate both on `wasOn` ("Connecting to Amsterdam… / Not protected yet"), never disable Disconnect because of the list, keep
"Live" on the old row until handover, force the `.hy` outline on the switch, track at 3:1+, 40x24 hit area, add exit IP and uptime.

**3. Toolbar: 7.** Add servers is now ghost with a `Ctrl V` kbd (done). But Test all grows from 91px to 175px while testing, so
the search field **jumps 84px left** (891 to 807). No `Ctrl F` hint or shortcut, **Escape doesn't clear** the search (verified),
Add has no tooltip and no handler.
*To 9:* fixed button width (min-width 176px or progress overlaid inside), `Ctrl F` kbd in the field, Escape clears, Add tooltip.

**4. Filter: 7.** Counts now 6.47:1 (unselected) and 6.72:1 (selected), up from 3.48/4.29 (done). Still 11px. On load "Working 6"
and "Under 150 ms 6" are the same six servers; after a test they differ (10 vs 8), so it's data-dependent but still a filter, not
a sort. Radio names are "All12", "Working6" with no separator.
*To 9:* 12px counts, `aria-label="Working, 6 servers"`, replace "Under 150 ms" with "Not tested" or make Fastest sort.

**5. List: 8.** All requested fixes landed: Delay asc and desc both put "—" last, `aria-sort` cycles none/ascending/descending,
hiding the selection moves it to the first visible row (search "ber" selected de-ber-02, activedescendant valid), no-match shows
"No servers match "berzz"." with "Clear search and filters", selected pills are coloured on a white chip (Works 5.38, Failed
5.44, Slow 5.14:1) and "Live" is 5.38:1. Left: selection is always accent blue, no inactive grey on blur; the user's selection is
not restored after clearing a filter; "Clear" drops focus to `<body>`; a 182 ms row is orange while its pill says green "Works"
(150 ms colour threshold vs 300 ms result threshold).
*To 9:* inactive selection colour when the list isn't focused, restore the previous selection when it reappears, focus the
search after Clear, align the delay colour with the result thresholds.

**6. Inspector: 7.** Warning reads correctly ("No reply: blocked or offline. Update the subscription…"); empty search shows
"No server selected." (done). Still no copy for SNI/port, "Speed —" and "Delay —" with "Ping 88 ms" on ae-dxb-01 are unexplained,
and every selection remounts the panel (120ms out + 120ms in).
*To 9:* "Not measured · Test" in place of "—", copy buttons on SNI/Port/whole link, cross-fade values only.

**7. Connect button: 7.** Double-click and Enter on a failed row now select it, show a warning toast and move focus to "Try to
connect" (verified both). Ghost style on failed, neutral Disconnect, spinner, 5.69:1. But a failed server still has no positive
next step: no "Test this server" primary, no elapsed time ("Connecting… 2s"), no Enter hint, and the false "Still protected"
text (2) appears under this button's flow.
*To 9:* on failed servers make "Test again" the primary and "Try anyway" secondary; show elapsed time; kbd hint for Enter.

**8. Test progress: 7.** Big step up. Keyboard Enter on Test all: button shows spinner, "0/12…11/12" and a 72px accent bar;
all 12 rows flip to "Testing…" pills and "…" delays, then resolve one by one with new values (10 rows changed); list top fixed at
207px throughout, no scrollbar; focus stays on the button (`aria-disabled`); no stale 12/12 flash; "Test finished" toast. Left:
the 84px toolbar shift (3); the sr-only live region and `aria-describedby` still announce every step (13 announcements);
the visible label is a bare "3/12" with no word; the live-server delay change also re-fires the sidebar card's `aria-live`.
*To 9:* fixed width, "Testing 3/12" visibly, announce start and finish only, take `aria-live` off the whole status card.

**9. Typography: 7.** Unchanged: 600 on names, column/group/section headers, pills and Live; 11px counts, kbd and Live badge.
*To 9:* regular weight for column, section and group headers in `--t2`, 600 for names and buttons only, 12px floor.

**10. Colour/contrast: 7.** Fixed: selected pills 5.14–5.44:1, segment counts 6.47/6.72:1, off track up from 1.06 to 2.84:1.
Still failing: switch focus ring **1.73:1**, off track just under 3:1. Two blues remain (#0b63ce fill, #4c9dff ring/bar), and the
orange-delay-with-green-pill mismatch (5) muddies the status colour code.
*To 9:* switch ring #4c9dff (6.14:1 on panel), track #77777e or a 1px border, one delay/status colour scale.

**11. Motion: 8.** Keyboard moves are instant (`kbMove`), the progress row and its height animation are gone, filter thumb and
selection springs are gated by `useReducedMotion` (verified instant). Left: inspector `mode="wait"` remount (240ms total); CSS
`:active` scale, hover fades and `animate-spin` ignore reduced motion; `kbMove` stays true until the next mousedown, so a later
sort also loses its row animation.
*To 9:* cross-fade values in place, wrap CSS transitions in `@media (prefers-reduced-motion: no-preference)`, reset `kbMove`
after each move.

**12. Accessibility: 7.** Options now read "nl-ams-02, Amsterdam, VLESS, 103 milliseconds, Works, connected";
activedescendant stays valid; aria-sort works; focus kept during Test all; list ring 6.14:1; Tab order is complete
(direction tabs, 8 nav, switch, search, Test all, Add, filter, Delay, list, CTA). Defects: `role="grid"` contains a header row and
then a `listbox`, which is invalid ownership, so aria-sort describes nothing a screen reader links to the options; switch ring
1.73:1; switch named "Disconnect" while also announcing "checked"; focus drops to `<body>` after "Clear search and filters";
the empty state isn't announced; two chatty live regions (8); radio names without separators (4).
*To 9:* use `role="table"` (or plain header) above the listbox, or a real grid with rows; name the switch "VPN"; focus the search
after Clear; add a `role="status"` result count ("3 servers" / "No servers match"); fix the ring.

## Top remaining fixes, most damaging first

1. **False "Still protected via de-fra-01" plus green switch when connecting from off** (2). Gate on `wasOn`.
2. **Disconnect switch disabled when the list is empty** while connected (2). Decouple it from `cur`.
3. **Switch focus ring 1.73:1 and track 2.84:1** (2, 10, 12). Apply the `.hy` outline, raise the track.
4. **Test all button resizes and pushes search 84px** (3, 8). Fixed width.
5. **Grid wrapping a listbox** (12). Pick one pattern so headers, sort and options relate.
6. **Chatty live regions** (8, 12): announce test start/end only; drop `aria-live` from the status card.
7. **Focus to `<body>` after Clear**, Escape doesn't clear search (3, 5, 12).
8. **Failed server has no positive action** (7): "Test again" primary, "Try anyway" secondary. Then 9, 1, 6 polish.
