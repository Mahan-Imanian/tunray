# ui

The desktop front end: React 19, Fluent UI v9 for Windows controls and theme tokens, shadcn/ui on Tailwind 4 for dashboard surfaces, and react-grid-layout for the Home dashboard. It is not wired to Tauri or the cores yet, and all data is example data.

```
npm install
npm run dev      # http://127.0.0.1:5190
npm run build
npm run lint
```

- `src/theme.ts`: builds the Fluent theme from one accent colour and copies its tokens into the shadcn CSS variables, so both libraries follow the same accent and light/dark mode.
- `src/components/Dashboard.tsx`: the Home grid, edit mode, add/hide cards, and the saved layout.
- `src/components/cards.tsx`: the Home cards.
