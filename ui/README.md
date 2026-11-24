# ui

The desktop front end: React 19 with shadcn/ui (Base UI + Tailwind 4) for every component, including Sidebar, Card, Table, Tabs, Chart (Recharts) and Command (cmdk). It also uses the Magic UI globe (cobe), NumberFlow for animated numbers, Geist type, TanStack Table and Virtual for the server list, shadcn Resizable and Context Menu, react-hotkeys-hook, sonner, and react-grid-layout for the Overview cards. It is not wired to Tauri or the cores yet, and all data is example data.

```
npm install
npm run dev      # http://127.0.0.1:5190
npm run build
npm run lint
```

- `src/lib/appearance.ts`: theme (dark/light) and accent, picked from the Tailwind palette.
- `src/components/workspace/`: the Servers workspace: toolbar, virtualized server table (TanStack Table and Virtual), inspector, log drawer, status bar and shortcuts.
- `src/components/Dashboard.tsx`: the Overview page, a card grid you can customise and save.
- `src/lib/useServers.ts`: server list state, simulated tests (ping, delay, speed), import, bulk actions and clean-up.
- `src/components/home.tsx`: the Home cards. `ConnectionGlobe.tsx` turns the globe to face the server.
