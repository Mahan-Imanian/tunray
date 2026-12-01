# Critique round 3: Hybrid (server list screen)

Tested 2026-11-25 at 1440x860 (`?directions&d=hybrid`), rubric of `critic-apple-vs-meta.md`, fixes from `critic-hybrid-r2.md`.
Real clicks/keys, 150ms JS sampling of the status card, toolbar and live region, a Tab pass, read_page, blended WCAG ratios.
Reduced motion on. Code checked in `ui/src/directions/Hybrid.tsx`.

## Scores

| # | Component | R2 | R3 | Round-2 fixes done? |
|---|-----------|:--:|:--:|---------------------|
| 1 | Sidebar / navigation | 7 | 7 | No (brand row, 32px pitch, subscriptions/Settings dead, no skip link) |
| 2 | Connection status/control | 6 | 8 | Mostly (both bugs fixed, ring, track). Live badge still drops during switch |
| 3 | Top toolbar | 7 | 8 | Mostly (fixed width, Ctrl F, Escape). Add still has no tooltip |
| 4 | Filter (segmented) | 7 | 7 | Partly (12px counts). Names "All12", "Under 150 ms" still a filter |
| 5 | Server list / table | 8 | 8 | Partly (inactive grey, focus after Clear). No restore, colour mismatch |
| 6 | Detail / inspector | 7 | 7 | No (no copy, unexplained "—", remount) |
| 7 | Primary Connect button | 7 | 7 | Done (Test again / Try anyway), but new focus and copy bugs |
| 8 | Test progress feedback | 7 | 8 | Mostly (width fixed, quiet live region). Bare "3/12", new concurrency bug |
| 9 | Typography and hierarchy | 7 | 7 | Partly (600 → 500 everywhere). Still flat, 11px remains |
| 10 | Colour, contrast, depth | 7 | 8 | Mostly (ring 6.14:1, track 3.63:1). Delay/status colours still disagree |
| 11 | Motion and feedback | 8 | 8 | No (inspector remount, ungated CSS, sticky `kbMove`) |
| 12 | Accessibility | 7 | 8 | Mostly (no grid, ring, Clear focus, quiet regions). Names and status gaps |

## Round-2 top fixes

1. False "Still protected" from off: **done.** Off → nl-ams-02 sampled "Connecting to Amsterdam… / Not protected yet", grey card, switch unchecked.
2. Disconnect disabled on an empty list: **done.** "berzz" while connected: switch enabled (`disabled` only when `!on && !cur`).
3. Switch ring and track: **done.** Ring `0 0 0 2px #1c1c1e, 0 0 0 4px #4c9dff`: 6.14:1 on the gap, 5.17:1 on the green card. Track #7c7c84: 3.63:1 on the card.
4. Test all resizing: **done.** 132px from 0/12 to 12/12, search x stays at 850. But the content is squeezed to fit (see 8).
5. Grid wrapping a listbox: **done** by removing the grid. The headers are now plain text and `aria-sort` is gone; sort state lives only in the button name.
6. Chatty live regions: **done.** The live region says only "Testing 12 servers" and "Test finished". The status card has no `aria-live`. `aria-describedby` removed.
7. Focus after Clear, Escape: **done.** Clear → focus on the search input. Escape empties the field. Ctrl+F from the list focuses search.
8. Failed server positive action: **done.** "Test again" is primary (#0b63ce), "Try anyway" is ghost. New defects in 7.

## Per component

**1. Sidebar: 7.** Overview/Rules/Activity now open a placeholder ("This page is designed next"), but the Servers h1, search, Test all
and filter stay on screen above it, so the page says "Servers" and "Overview" at once. Subscriptions and Settings still do nothing,
`aria-pressed` is absent, the brand row is still 44px, the pitch is still 32px, and there is no skip link (8 Tab stops before the switch).
*To 9:* hide the toolbar/filter on other pages (or don't make them clickable yet), make subscriptions filter the list with `aria-pressed`, drop the brand row, 28px pitch, skip link.

**2. Connection status: 8.** Both round-2 bugs are gone and the switch ring passes. The `::after` hit area is 56x34. Left: switching
nl-ams-02 → de-ber-02 sampled `live: []`, so the "Live" badge leaves the old row while the card says "Still protected via nl-ams-02". During
the switch the switch is named "Connect" but stays checked and disabled, and there is no way to cancel. No exit IP or uptime.
*To 9:* keep "Live" on the old row until handover, name the switch "VPN" (state from `aria-checked`), allow cancel, add exit IP and uptime.

**3. Toolbar: 8.** Fixed 132px, `Ctrl F` kbd and shortcut, Escape clears (all verified). Left: Add servers has no tooltip and no handler
(hover returned no tooltip). The progress content doesn't fit: the spinner renders 8px wide (declared 15, squashed by flex) and the
track shrinks from 72px to 36px.
*To 9:* tooltip and handler on Add, `flex:none` on the spinner and track (or a 176px button).

**4. Filter: 7.** Counts are now 12px (done). Radio names are still "All12", "Working6" (read_page shows unnamed radios). "Under 150 ms"
is still a filter, and it overlaps "Working" (10 vs 8 after a test).
*To 9:* `aria-label="Working, 10 servers"`, replace "Under 150 ms" with "Not tested", or turn it into a sort.

**5. List: 8.** The selection turns #3a3a3e when the list isn't focused and #0b63ce when it is (verified both). Clear focuses search.
Left: the selection isn't restored. se-sto-01 selected → "ber" → Escape → Clear leaves de-ber-02 selected. Delay colour still uses
150 ms while the pill uses 300 ms: tr-ist-03 "156 ms" and se-sto-01 "152 ms" are orange (#ffc266) next to a green "Works".
*To 9:* remember and restore the previous selection, use one threshold for the delay colour and the result.

**6. Inspector: 7.** Unchanged. No copy for SNI/Port/link, "Delay —", "Speed —" unexplained, `AnimatePresence mode="wait"` remounts on
every selection. New: on a failed server the warning plus two 40px buttons push Configuration below the fold, so the panel scrolls at 860px.
*To 9:* "Not measured · Test" in place of "—", copy buttons, cross-fade values in place, tighter failed layout.

**7. Connect button: 7.** The requested split landed, and "Try anyway" while on Berlin falls back correctly ("Couldn't reach us-nyc-04 /
Still connected through de-ber-02"). New bugs: double-click or Enter on a failed row **moves focus to "Try anyway"**, the risky
action, and the toast still says *Use "Try to connect"*, a label that no longer exists. "Test again" ends with the generic toast "Test
finished / Sort by Delay to see the fastest servers" and no verdict ("Still failing"). No elapsed time, no Enter hint.
*To 9:* focus "Test again", fix the toast copy, report the single-test result, show "Connecting… 2s".

**8. Test progress: 8.** Fixed width, per-row "Testing…" (12 → 0), focus kept, two announcements only. Left: the visible label is still
a bare "6/12"; spinner and track squeezed (3). **New bug:** "Test again" during Test all replaces the testing set and sets total to 1,
so the toolbar reads "2/1", "3/1", "4/1", then "Test finished" fires while 7 rows are still pending, and Test all re-enables over
live timers. "Test again" also borrows the toolbar ("0/1") and never announces its start.
*To 9:* "Testing 6/12" visibly, disable "Test again" while busy (or merge into the run), give single tests their own state and message.

**9. Typography: 7.** 600 was swapped for 500 almost everywhere: names, nav, column/group/section headers, segments and pills are now all
500, so it's still flat, just lighter. kbd, Live and the flag codes are still 11px.
*To 9:* 400 for headers in `--t2`, 600 for names and buttons only, 12px floor.

**10. Colour/contrast: 8.** Switch ring 6.14:1 (gap) and 5.17:1 (card), off track 3.63:1, knob 4.14:1 on the track, inactive selection.
Left: the orange-delay/green-pill clash (5) and two blues (#0b63ce fill, #4c9dff ring/bar).
*To 9:* one status colour scale for delay and result, one accent blue.

**11. Motion: 8.** Unchanged. Instant keyboard moves and reduced-motion springs are good. Inspector `mode="wait"` remount, CSS `:active`
scale, hover fades and `animate-spin` still ignore reduced motion, and `kbMove` resets only on mousedown/click.
*To 9:* cross-fade values, put CSS transitions in `@media (prefers-reduced-motion: no-preference)`, reset `kbMove` after each move.

**12. Accessibility: 8.** No more invalid ownership. Ring passes, focus returns after Clear, live regions are quiet, options read
"de-fra-01, Frankfurt, VLESS, 82 milliseconds, Works, connected". Tab order is complete. Left: radio names "All12"; switch and CTA both named
"Disconnect" (switch also "checked"); the empty state and result count are never announced (no `role="status"`); headers aren't
related to the options; "Test again" start and result are silent; double-click focus lands on the risky button; no skip link.
*To 9:* label the radios, name the switch "VPN", add a `role="status"` count ("1 server" / "No servers match"), announce single tests.

## Top remaining fixes, most damaging first

1. **"Test again" during Test all** corrupts progress ("4/1"), finishes early and re-enables Test all over running timers (7, 8).
2. **Failed-row double-click/Enter focuses "Try anyway"**, and the toast names a missing "Try to connect" button (7, 12).
3. **"Live" leaves the old row during a switch**, and the switch is named "Connect" while checked (2, 12).
4. **Delay colour vs result threshold** (150 vs 300 ms) gives orange values with green "Works" (5, 10).
5. **Squashed progress content**: 8px spinner, 36px track, bare "6/12" (3, 8).
6. **Unnamed radios, no result-count status, two "Disconnect" names** (4, 12).
7. **Placeholder pages keep the Servers toolbar**; subscriptions and Settings are dead (1).
8. Then: inspector copy/"—"/remount (6), type weights and 11px (9), ungated CSS motion (11).
