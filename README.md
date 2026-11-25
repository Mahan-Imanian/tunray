# vpn-app (working name)

A Windows-first desktop proxy client built on Xray-core, for VLESS + REALITY and XHTTP servers.

Status: M1 done (engine core, proxy mode). See `docs/plan.md` for the milestones.

- `docs/direction.md` covers the chosen product direction and architecture.
- `docs/research/` holds the background research and the directions that were compared.
- `design/` holds earlier static prototypes, kept for reference.
- `core/` is the Rust engine: parser, Xray manager, tester and the `vpnctl` command line. See `core/README.md`.
- `ui/` is the desktop front end (React, shadcn/ui on Base UI, Tailwind 4). Run `npm install` and `npm run dev` inside it. It runs on example data and is not wired to the engine yet; open `?directions` to compare the design directions, including the chosen hybrid.

The name "vpn-app" is a placeholder until a real name is chosen.

## Licence

Not chosen yet.
