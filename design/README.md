# Design prototypes

Static HTML prototypes for the app's screens, built on the shared tokens. Open `home.html` in a browser. A small toolbar in the bottom-right corner switches between states (Off, Connecting, Connected, Failed, Other VPN, No servers) and between light and dark.

- `tokens.css`: colour (light and dark), type scale, spacing, radii, control heights and motion timings. The Tauri front end will import this same file.
- `home.html`: the first Home screen. It was rejected because it looked like a consumer VPN, not a proxy client people already know, and it offered nothing to customise.
- `home-options.html`: three layouts that follow familiar proxy-client patterns, with live accent, theme and row-size settings. Layout C ("Your own dashboard": cards you can move, hide and add, in the Clash Verge Rev / FlClash style) was chosen on 2026-11-24.

## Decisions

- **Colour:** warm off-white and warm greys, with one teal accent. Teal also means "connected", so the connected state is the brand moment. Amber means trying and red means failed, and each comes with its own icon.
- **Type:** Figtree, one family for everything, with tabular numbers for latency, traffic and data amounts. The prototype loads it from Google Fonts; the app will bundle it locally (OFL licence).
- **Layout:** the status headline and its one main action come first. Below them sit the route from this PC through the server to the internet, live reachability checks, the fallback list and the subscription. The window works down to 400px wide, where the sidebar becomes an icon row.
- **Motion:** only on state changes. The route line fills when connected and animates while connecting, and controls ease on hover and press. Durations drop to near zero when Windows asks for reduced motion.

## Compared with Mullvad and Proton VPN

The measured values are in `../docs/design/research/vpn-ui-measurements.md`.

- **Window:** close to Proton's (default 1016 x 659, home content capped at 856 px). Mullvad is a fixed 320 x 568 tray popover.
- **Headline:** 36 px, larger than Proton's 28 px card title or Mullvad's 18 px status line. That's deliberate, since the status sentence is the one bold element.
- **Connect button:** 52 px tall, against about 38 px at Proton and 32 px at Mullvad. That suits a one-button home, but drop it to 48 px if it feels heavy.
- **Wording:** "Protected" and "Not protected" match the words both apps use.
- **Timings:** in the same range as Mullvad's 0.1–0.4 s.

## Known gaps

- The VPN mode / Proxy only switch is hidden at compact widths. It needs a place there.
- Example data (server names, the 203.0.113.24 address, plan figures) is made up.
- These prototypes predate the name TunRay.
