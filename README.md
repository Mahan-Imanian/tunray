# vpn-app (working name)

A Windows-first desktop proxy client built on Xray-core, for VLESS + REALITY and XHTTP servers.

Status: M1 done (engine core, proxy mode). See `docs/plan.md` for the milestones.

- `docs/direction.md` covers the chosen product direction and architecture.
- `docs/research/` holds the background research and the directions that were compared.
- `design/` holds earlier static prototypes, kept for reference.
- `core/` is the Rust engine: parser, Xray manager, tester and the `vpnctl` command line. See `core/README.md`.
- `ui/` is the desktop front end (React, Fluent UI v9, shadcn/ui). Run `npm install` and `npm run dev` inside it. Only the Home dashboard exists so far, with example data.

The name "vpn-app" is a placeholder until a real name is chosen.

## Licence

Not chosen yet.
