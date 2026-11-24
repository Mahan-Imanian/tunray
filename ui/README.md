# ui

The desktop front end: React 19 with shadcn/ui (Base UI + Tailwind 4) for every component, including Sidebar, Card, Table, Tabs, Chart (Recharts) and Command (cmdk). It also uses the Magic UI globe (cobe), NumberFlow for animated numbers, Geist type, and react-grid-layout for the customisable Home. It is not wired to Tauri or the cores yet, and all data is example data.

```
npm install
npm run dev      # http://127.0.0.1:5190
npm run build
npm run lint
```

- `src/lib/appearance.ts`: theme (dark/light) and accent, picked from the Tailwind palette.
- `src/components/Dashboard.tsx`: the Home grid, edit mode, add/hide cards, and the saved layout.
- `src/components/home.tsx`: the Home cards. `ConnectionGlobe.tsx` turns the globe to face the server.
