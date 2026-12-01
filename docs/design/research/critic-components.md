# Critic: component directions (2026-11-25)

Owner feedback: the boxes, components, selectors and the sidebar connection card were "still generic". Three directions were built side by side on a dev-only page (`ui/src/directions/Components.tsx`, open `?components` in `npm run dev`) and scored by an independent critic from screenshots.

## Round 1 (1-10)

| Component | A Route | B Instrument | C Layers |
|---|:-:|:-:|:-:|
| Connection module | 7 | 5 | 6 |
| Selector | 6 | 4 | 6 |
| Surfaces | 7 | 4 | 5 |
| Coherence | 8 | 6 | 5 |

- **Winner:** A (levels and hairlines instead of boxes, the connection drawn as This PC → server → Internet), plus C's large state title and explicit Connect button.
- **Rejected:**
  - B: terminal styling, a 24-cell meter for 5 servers, made-up delay bars, number-key hints on every tab.
  - C: state-tinted gradients, red when off, a check that is always ticked.
- **Fixes applied:**
  - shape glyphs for state (ring, turning arc, check);
  - no "Off" inside the mode control, and one hint line;
  - a visible off line (#6b6b72) and a connecting animation that actually moves;
  - a contrast floor (#8a8f98 minimum) and 13px/600 headings;
  - 40×20 toggles;
  - hairlines #ffffff14 between sections and #ffffff0a between rows;
  - 28px tabular numbers, with Failed neutral at 0.

## Round 2, on the real app (1-10)

Connection module 8, selector 7, surfaces 6, coherence 7.

Fixes applied after round 2:
- **One connection control per screen:** on Overview the sidebar module collapses to a status row.
- **One vocabulary:** "App ports" and "Whole PC" everywhere, one clock format (`02:14:09`), and the hero button reads "Connect · fastest, N ms".
- **Readable connecting button:** #2a2a2e background, #c7c7cc text and the arc glyph.
- **Conflict warning:** it moved to its own 32px row with Details.
- **Overview:** the decorative section icons are gone, and the empty states are left-aligned one-liners.
- **Horizontal route:** capped at 720px, with a 3px line.
- **Toasts:** no success toast for a connect or disconnect you just did, and toasts use a neutral surface with only the icon coloured.

Also fixed in this pass:
- **Window height:** the window overflowed by 16px, so the bottom was clipped and a light strip showed.
- **Responsive layout:** checked at 960×600, 1280×800, 1920×1040 and 2560×1400, with no clipping and no sideways scroll.
- **Text wrapping:** `text-wrap: pretty` and balanced headings app-wide.
- **Settings:** redesigned with a section rail, mode tiles, sliders, a privacy checklist and a shortcut grid.
