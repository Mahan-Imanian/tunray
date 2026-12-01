# Critique: Apple HIG vs Meta Astryx (server list screen)

Tested on 2026-11-25 at 1440x860 in the built-in browser, using `?directions&d=apple` and `?directions&d=meta`.
Method: screenshots and zooms per region, hover, click, double-click, every filter, Test all, Tab/arrow/Enter, read_page,
and computed styles with WCAG ratios worked out in JS (alpha blended onto the real background).

Caveat: the browser reports `prefers-reduced-motion: reduce`, so both builds correctly drop most motion. Motion scores
therefore combine what I saw (instant swaps, Meta's exit fade still running) with the motion code in `ui/src/directions/*.tsx`.

Fonts on Windows: Apple's stack (`-apple-system, ..., "Inter Variable", "Segoe UI Variable Text"`) falls through to
**Segoe UI Variable Text**. Inter is not loaded; canvas width matches Segoe Variable exactly. Meta renders in **Segoe UI**
(not the Variable cut).

## Scores

| # | Component | Apple | Meta | Winner |
|---|-----------|:-----:|:----:|--------|
| 1 | Sidebar / navigation | 5 | 7 | Meta |
| 2 | Connection status/control | 6 | 3 | Apple |
| 3 | Top toolbar | 6 | 4 | Apple |
| 4 | Filter (segmented) | 6 | 7 | Meta |
| 5 | Server list / table | 6 | 4 | Apple |
| 6 | Detail / inspector | 7 | 6 | Apple |
| 7 | Primary Connect button | 5 | 7 | Meta |
| 8 | Test progress feedback | 3 | 6 | Meta |
| 9 | Typography and hierarchy | 5 | 7 | Meta |
| 10 | Colour, contrast, depth | 5 | 6 | Meta |
| 11 | Motion and feedback | 7 | 4 | Apple |
| 12 | Accessibility | 4 | 3 | Apple (barely) |

Tally: 6 to 6. Neither version reaches 8 on any component.

## Per component

**1. Sidebar.** Apple 5: the glass panel and 28px rows with tabular counts feel right, but the "Library"/"Subscriptions"
headers measure **2.28:1** (white at 25%), there is no `:hover` on `.nav`, and every icon is accent blue, so nothing stands out.
Meta 7: 14px items on a 34px pitch, 14.5:1 text, a selected fill (rgb 58,59,60), hover states and count badges. Generic, but solid.
*Meta to 9+:* drop the "vpn-app" logo row and the "App" header (they add no information), tighten the pitch to 28–30px like
Linear or Raycast, and make Subscriptions collapsible.

**2. Connection status.** Apple 6: a visible green switch with the city and "server · ms", like Proton's quick-connect card.
While switching servers it reads "Connecting… / Not protected", which implies the tunnel dropped. A known-failed server
shows "us-nyc-04 · – ms" next to a green switch. Meta 3: the switch is **clipped off-screen** (top 852px, bottom 876px in an
860px viewport, `body{overflow:hidden}`), because AppShell assumes it owns the full viewport height.
*Apple to 9+:* make it a status card (state colour bar, IP or exit country, uptime). While switching, keep the old server
shown until the new one confirms, and don't show green when the delay is unknown.

**3. Top toolbar.** Apple 6: a compact 52px bar with a 15px title and a useful subtitle ("12 servers · 6 working"). But the
search field shows **no focus indicator** (`outline:none` on the input, no `:focus-within`), and the capsule icon buttons are
32x28 with no tooltips. Meta 4: the visible "Search servers" label sits above the input (input y=104 vs h1 y=86), which
breaks the toolbar's baseline. Worse, Search, Test all and Add are **not reachable by Tab** (see issue 1).
*Apple to 9+:* add a focus ring on the search capsule, a Ctrl+F / Ctrl+K shortcut hint inside it, and tooltips with
shortcuts on Test all and Add, like Linear.

**4. Filter.** Apple 6: a spring-driven sliding thumb, but each radio is its own Tab stop with no arrow-key support. The thumb
is only 16% white, and the control is centred on the main column, so it sits **160px right of the list's centre**
(830 vs 670). Meta 7: roving tabindex, a visible 1.6px ring (#0171E3, 3.5:1 on the track), unselected labels at 5.44:1, and a
175ms colour fade. It is also off-centre, by 186px.
Both: "Fastest" only filters to under 150 ms and doesn't sort (88 ms is listed last), and no segment shows a count.
*Meta to 9+:* left-align the filter to the table, add counts ("Working 6"), and make Fastest actually sort by delay.

**5. List / table.** Apple 6: 52px rows fit all 12 servers, with right-aligned tabular "ms" and a status dot. But there are no
column headers and no hover state. On the selected row, white on #0091FF is **3.23:1**, the secondary text and delay are
**2.57:1**, and the status dot turns white, so the selected server's health is hidden. Meta 4: real columns and badges, but
**no selected-row styling at all** (the selected `tr` background is transparent, same as the others). Only the name cell is
clickable; clicking the Delay cell does nothing. 62px rows show about 10 of 12. Columns are a naive equal 190px each. The
header isn't sticky, and the left dot repeats the Result badge.
*Apple to 9+:* use a sortable column header (Name / Protocol / Delay), a hover tint, and a darker selection (about #0060C0,
or an inactive grey when the list loses focus, like macOS Mail). Keep the coloured dot on the selected row.

**6. Inspector.** Apple 7: a Settings-style hero plus inset groups with 36px rows and labels at 5.81:1. Defects: the Group row
is broken (the Layers icon stacks above the text because preflight sets `svg{display:block}`, and an unexplained Gauge icon
sits on the right). A "Slow" result (orange) gets a red reason line. Meta 6: a compact card with an H2 and badge, 14px
metadata and labels at 7.96:1. But all 8 rows are flat with no grouping, and a Slow server gets a red error badge.
*Apple to 9+:* fix the Group row, colour the reason by severity, add copy buttons for SNI and port, and shrink the 56px code
tile and hero padding so the configuration fits without scrolling.

**7. Connect button.** Apple 5: a full-width 36px pill with press scale 0.97, but white on #0091FF is **3.23:1**, which fails AA
for 15px/600. "Connecting…" has no spinner. Meta 7: 36px, #0171E3 at **4.70:1**, an `isLoading` spinner, and a secondary
style for Disconnect.
Both offer a primary Connect on a server marked Failed, with no warning.
*Meta to 9+:* use a demoted or warning style plus a "Test first" action on failed servers, show Connecting… with elapsed time,
and add an Enter shortcut hint.

**8. Test progress.** Apple 3: a 3px unlabelled bar, no live region, and the play button doesn't change, so pressing it again
silently restarts the test. The bar pushes the list down 13px. Meta 6: a labelled "Testing servers" `progressbar` with
`aria-valuenow`, a spinner on the button and `aria-busy`. But it pushes the table down about 40px, and rows show no per-server
"testing…" state. Neither updates any delay value.
*Meta to 9+:* put progress in the toolbar ("Testing 7/12") without shifting layout, and show a per-row shimmer that resolves
into the new delay, like Clash Verge Rev's latency chips but calmer.

**9. Typography.** Apple 5: an 11/13/15/22 scale, so the page title (15px) is outranked by the inspector name (22px), and 11px
is used for subtitles, section headers and the toolbar count, which is small at Windows 100% scaling. Meta 7: 12/14/20/24
with correct H1 > H2 order. But weight 600 is used for headers, names, labels and the selected filter alike, so nothing leads.
*Meta to 9+:* use one semibold level for names only and regular weight for column headers in a muted colour, switch to the
Segoe UI Variable cut, and use 13px body text for density.

**10. Colour, contrast, depth.** Apple 5: cohesive, but it fails AA in six places (2.28, 2.57, 3.23 twice, a 2.51 focus ring,
1.36 separators). The group fill against the window is 1.13:1, so panels barely separate. Meta 6: most text is at 5.4:1 or
better, but the "Works" badge is 4.71 (borderline), the surface against the background is 1.15:1, and it reads as generic grey.
*Meta to 9+:* raise the surface step (or add a 1px border at about 8% white), use one restrained accent, and test badges at
4.5:1 or better with margin.

**11. Motion.** Apple 7: layoutId springs for the filter thumb and selection highlight, the inspector fades and rises 8px over
220ms, the Connect press scales, and the switch knob springs. All of it is gated on reduced motion, and I verified it goes
instant. The 0.5s highlight spring will trail when arrowing quickly. Meta 4: `mode="wait"` gives a 175ms exit plus a 410ms
enter, about 585ms per selection. The exit **ignores reduced motion** (I watched it fade with reduce on). A double-click
flashes the inspector twice. There is no selection motion because there is no selection state.
*Apple to 9+:* cut the highlight to about 0.25s with no bounce for keyboard moves, add a 120ms hover tint, and cross-fade
inspector values instead of remounting the panel.

**12. Accessibility.** Apple 4: every control is reachable and arrows and Enter work in the list. But **listbox focus is
invisible** (`.ap .list{outline:none}` overrides `.ap :focus-visible`, which has equal specificity and comes earlier), the
search field has no ring, the ring that does exist is 2.51:1, options never get focus or `aria-activedescendant`, and each
segment is a separate Tab stop. Meta 3: Search, Test all and Add are unreachable (issue 1). Row buttons use `all:unset`, so
focus is invisible. There are no arrow keys in the table. Rows use `aria-pressed` toggle semantics for selection, and the
StatusDot is announced as "ok". On the plus side, labels are good, the switch has a description, and progress is live.
*Apple to 9+:* give the list a visible focus ring and `aria-activedescendant` (or roving focus on options), make the filter
a roving radiogroup, and raise the ring to 3:1 or more.

## Five most damaging issues

1. **Meta: Search, Test all and Add can't be reached by keyboard.** The Astryx Toolbar sets them to `tabIndex=-1`. Tab jumps
   from the "All" radio straight into the table, and arrow keys wrap inside the segmented control.
2. **Meta: the table has no selection state, and clicks only work in the name cell.** Clicking Delay, Protocol or Result does
   nothing, and row focus is invisible (`all:unset`). The inspector changes with no visible link to a row.
3. **Both: Connect on a failed server ends in a false "Connected".** us-nyc-04 (Failed, no reply) gets a primary Connect, then a
   green switch, a "Connected" label and "– ms". For a VPN client, a false sense of protection is the worst outcome.
4. **Apple: the most-used state fails contrast.** The selected row is 3.23:1, its secondary text 2.57:1, the Connect button
   3.23:1, sidebar headers 2.28:1 and the focus ring 2.51:1. List focus is invisible as well.
5. **Meta: the connection switch is off-screen, and Astryx's global reset leaks.** The switch sits at 852–876px in an 860px
   viewport. Astryx's `reset.css`/`astryx.css` also turn the shared direction-switcher tabs dark-on-dark (oklch 0.145 on
   neutral-950), so the CSS isn't scoped.

Smaller things worth fixing: Apple's Group row icon stacks above the text; "Fastest" doesn't sort; both filters sit off-centre
from the list; Apple has no hover state anywhere; Apple's test bar has no label; Meta's inspector takes about 585ms to swap.
