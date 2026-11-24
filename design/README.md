# Design prototypes

Static HTML prototypes for the app's screens, built on the shared tokens. Open `home.html` in a browser. A small toolbar in the bottom-right corner switches between states (Off, Connecting, Connected, Failed, Other VPN, No servers) and between light and dark.

- `tokens.css`: colour (light and dark), type scale, spacing, radii, control heights and motion timings. The Tauri front end will import this same file.
- `home.html`: the Home screen.

## Decisions

- **Colour:** warm off-white and warm greys, with one teal accent. Teal also means "connected", so the connected state is the brand moment. Amber means trying and red means failed, and each comes with its own icon.
- **Type:** Figtree, one family for everything, with tabular numbers for latency, traffic and data amounts. The prototype loads it from Google Fonts; the app will bundle it locally (OFL licence).
- **Layout:** the status headline and its one main action come first. Below them sit the route from this PC through the server to the internet, live reachability checks, the fallback list and the subscription. The window works down to 400px wide, where the sidebar becomes an icon row.
- **Motion:** only on state changes. The route line fills when connected and animates while connecting, and controls ease on hover and press. Durations drop to near zero when Windows asks for reduced motion.

## Known gaps

- The VPN mode / Proxy only switch is hidden at compact widths. It needs a place there.
- Example data (server names, the 203.0.113.24 address, plan figures) is made up.
- "vpn-app" is a placeholder name.
