# Critique: Hybrid (server list screen)

Tested on 2026-11-25 at 1440x860 in the built-in browser, using `?directions&d=hybrid`. Same method and rubric as
`critic-apple-vs-meta.md`: hover, click, double-click, every filter by mouse and arrow keys, Delay sort, Test all (twice),
search, a full Tab pass, arrows/Home/End/Enter in the list, and computed styles with WCAG ratios worked out in JS
(alpha blended onto the real background). Font check: **Segoe UI Variable Text** is the face actually used.

Caveat: the browser reports `prefers-reduced-motion: reduce`, and every swap I saw was instant. The motion score combines
that with the code in `ui/src/directions/Hybrid.tsx`.

## Scores

| # | Component | Apple | Meta | Hybrid | Earlier issue fixed? |
|---|-----------|:-----:|:----:|:------:|----------------------|
| 1 | Sidebar / navigation | 5 | 7 | 7 | Yes (headers, hover). Meta's "to 9" items not done |
| 2 | Connection status/control | 6 | 3 | 5 | Partly: no false "Connected", but new and worse failure modes |
| 3 | Top toolbar | 6 | 4 | 7 | Yes (search ring, Test all tooltip) |
| 4 | Filter (segmented) | 6 | 7 | 7 | Yes (roving, counts, left-aligned, honest label) |
| 5 | Server list / table | 6 | 4 | 6 | Mostly (contrast, hover, whole-row click). Health still hidden on selection |
| 6 | Detail / inspector | 7 | 6 | 7 | Yes (Group row, severity colour) |
| 7 | Primary Connect button | 5 | 7 | 7 | Yes (5.69:1, spinner, demoted on failed) |
| 8 | Test progress feedback | 3 | 6 | 3 | No. The bar is now invisible |
| 9 | Typography and hierarchy | 5 | 7 | 7 | Mostly (title > inspector, 13px body, Variable cut). Weight 600 still everywhere |
| 10 | Colour, contrast, depth | 5 | 6 | 7 | Mostly. Four non-text and small-text misses remain |
| 11 | Motion and feedback | 7 | 4 | 7 | Mostly (hover tint, faster inspector). Spring still on keyboard moves |
| 12 | Accessibility | 4 | 3 | 6 | Mostly (list ring, roving filter, all reachable). New ARIA defects |

Better than both earlier versions on paper, but it still has no 8, and two of its failures (2 and 8) are behavioural, not cosmetic.

## Per component

**1. Sidebar: 7.** Section header 8.06:1, hover 6% white, current item gets fill plus accent icon, 32px pitch, tabular counts.
Still has the 44px "vpn-app" brand row, Subscriptions isn't collapsible, and Overview/Rules/Activity/Settings plus 3 groups
are 8 Tab stops before the main area that do nothing when activated.
*To 9:* drop the brand row, use a 28px pitch, make Subscriptions a collapsible group that filters the list, add a skip link.

**2. Connection status: 5.** us-nyc-04 no longer ends in a false "Connected" (it shows "Not protected" plus an error toast). But:
(a) trying the failed server while on Berlin **drops the working tunnel**: the result is "Not protected", not "Still on Berlin";
(b) while switching, the card reads "Connecting… / Traffic goes out directly", which is the Apple issue again, now stated outright;
(c) **double-clicking the live row disconnects** (verified: de-fra-01 went to "Not protected" with one gesture);
(d) the off track is 1.06:1 against the card, and the switch's focus ring is grey at 50%, so **1.77:1**; (e) the switch is 32x18.
*To 9:* keep the old tunnel until the new one confirms, and fall back to it on failure ("Couldn't reach us-nyc-04, still on Berlin").
Make double-click connect-only, never toggle. Give the track a 3:1 border and the switch the `.hy` ring. Show the exit IP and uptime.

**3. Toolbar: 7.** 22px title with a useful subtitle, search with a 2px inset `#4c9dff` ring on focus, 32px controls,
"Real delay test through Xray" tooltip. But Add servers is a solid accent button, so there are two blue primaries on screen
(Add and Connect). There's no Ctrl+F/Ctrl+K hint, Escape doesn't clear the search, and Add has no tooltip.
*To 9:* demote Add to ghost or an icon button with a tooltip, put a `Ctrl F` kbd in the search, clear on Escape.

**4. Filter: 7.** Roving radiogroup, arrows wrap (Failed to All verified), 1.6px ring, unselected labels 5.44:1, counts on
every segment, left edge 276px vs rows at 262px. Defects: the count on the selected segment is **3.48:1** at 11px (4.29 unselected);
"Working 6" and "Under 150 ms 6" return the **same six servers** here, so one segment is redundant; and still no sort.
*To 9:* raise counts to `--t2` (and to `--t1` on the selected segment). Replace "Under 150 ms" with a sort or a "Not tested" filter.

**5. List: 6.** Real column header, 52px rows (all 12 fit, last row ends at 835 of 852), hover tint, a click on the Delay cell
selects, selected text 5.69:1, secondary 4.78:1. But: **Delay descending puts the five "—" rows first** (null maps to 1e9 and
flips sign); when a filter or search hides the selected server, **no row is selected and the inspector keeps showing it**;
on selection the Failed/Works pill goes white (4.05:1) and "● Live" goes white, so health is hidden again (the old Apple issue);
selection never goes to an inactive grey on blur; a no-match search shows a **blank list** with no empty state.
*To 9:* always sort unknowns last, select the first visible row (or show "Selected server is hidden") when filtering, keep coloured
pills on the selected row on a darker chip, use an inactive selection colour, add an empty state with "Clear search".

**6. Inspector: 7.** Grouped Performance/Configuration, 36px rows, labels 6.10:1, red warning only for Failed (10.53:1), fits
at 860px. Copy bug: "No reply: blocked or offline Update the subscription…" is missing a full stop. "Speed —" is unexplained,
SNI/port have no copy button, and the panel goes stale when its server is filtered out (see 5).
*To 9:* fix the sentence, show "Not measured" with a Test action, add copy buttons, clear or relabel on hide.

**7. Connect button: 7.** 40px, #0b63ce at 5.69:1, spinner while connecting, Disconnect is neutral, and a failed server gets a
ghost "Try to connect" plus a warning. But double-click on the same failed row skips that demotion with no confirmation, and
a failed try costs the user their working tunnel (see 2). No elapsed time, no Enter hint.
*To 9:* route double-click and Enter through the same failed-server guard, add "Test first" as the primary there, and show "Connecting… 2s".

**8. Test progress: 3.** The `Progress` bar renders at **0px wide** (flex child with no width), so only "Testing 7 of 12" shows.
The row animates in and **pushes the list down 28px** (top 207 to 235), which brings in a scrollbar and cuts off the 12th row.
**No delay value changes.** A second run flashes "Testing 12 of 12" at 100% before resetting (stale `done`). The button disables,
so keyboard focus drops to `<body>`. The `aria-live` counter fires every 140ms. The bar indicator is near-white, not accent.
*To 9:* put "Testing 7/12" plus a 2px bar inside the toolbar button area (no layout shift), give each row a testing shimmer that
resolves into the new delay, reset `done` before `testing` flips, keep the button focusable (`aria-disabled`), announce only start and end.

**9. Typography: 7.** One face, 13/18 body, 22/700 title over 18/700 inspector name, 12px secondary. But 600 is used for names,
column headers, section headers, group headers, pills, buttons and counts, so headers compete with names. 11px segment counts are small.
*To 9:* regular weight for column, section and group headers in `--t2`, 600 only for names and buttons, 12px minimum.

**10. Colour/contrast: 7.** Body text 15.25:1, secondary 6.63:1, pills 5.27–7.95:1, Connect 5.69:1, row focus ring 6.14:1 on
the panel. Misses: selected-row pill 4.05:1, segment counts 3.48 and 4.29:1, switch track 1.06:1, switch ring 1.77:1. Panel over
background is about 1.12:1, which only works because of the 8% hairline. Two blues (#0b63ce fill, #4c9dff ring/icons) plus a
white progress fill make three accents.
*To 9:* fix the four misses, and use the accent once for the progress fill.

**11. Motion: 7.** Everything goes through `useReducedMotion` (verified instant). Spring is 0.35s with bounce 0.12. The inspector
is 140ms out plus 140ms in (`mode="wait"`, 280ms, was 585ms in Meta), and there's a 120ms hover fade. Left: the selection spring
also runs for arrow-key moves; the progress row animates `height:auto` (layout, and it causes the shift in 8); and the inspector
still remounts instead of cross-fading values.
*To 9:* make keyboard selection instant or 120ms with no bounce, remove the height animation, cross-fade values only.

**12. Accessibility: 6.** Every control is reachable, the filter is roving, the list ring is visible (2px `#4c9dff` box-shadow on the
active row), there's `aria-activedescendant`, and Home/End/Enter work. Defects: `aria-activedescendant` points at a removed id
when the selected row is filtered out; there's no `aria-sort` and the "Sort by delay" label never changes; focus is lost after
Test all; the switch ring is 1.77:1; option names are run together ("de-fra-01● LiveFrankfurt…VLESS · REALITY82 msWorks");
the counter is too chatty; and the progressbar carries a stray hidden "x" text node.
*To 9:* give each option an `aria-label` ("de-fra-01, Frankfurt, 82 ms, works, connected"), add `aria-sort`, keep the
activedescendant valid, fix focus retention and the switch ring.

## Remaining issues, most damaging first

1. **A failed connection attempt drops a working tunnel** (2, 7). Keep the old tunnel and fall back to it.
2. **Double-clicking the live row disconnects** (2). Make double-click connect-only.
3. **Test all shows no bar, shifts the layout and updates nothing** (8). Put a fixed-height bar in the toolbar, update delays per row.
4. **Selection orphaning on filter/search** (5, 6, 12): no selected row, a stale inspector, an invalid activedescendant, and no empty state.
5. **The switching state says "Traffic goes out directly"** (2). Say "Switching to Berlin… still protected via Frankfurt".
6. **Descending Delay sort puts unknown rows on top** (5). Sort nulls last in both directions, and add `aria-sort`.
7. Selected row hides health (white pill 4.05:1, white Live) (5, 10). Use coloured pills on a dark chip.
8. Switch: 1.06:1 track, 1.77:1 focus ring, 32x18 target (2, 12).
9. Focus drops to `<body>` after Test all, and the live region fires every 140ms (8, 12).
10. Two primaries (Add servers and Connect), weight 600 everywhere, 11px counts at 3.48:1 (3, 4, 9).
11. Copy and polish: the missing full stop in the warning, "Working" vs "Under 150 ms" duplicate sets, the brand row and dead nav items.
