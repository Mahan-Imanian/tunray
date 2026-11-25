export const CSS = `
.hy { --accent:#0b63ce; --accent-ink:#4c9dff; --bg:#141416; --panel:#1c1c1e; --raised:#232326; --line:rgba(255,255,255,.08); --line2:rgba(255,255,255,.14);
  --t1:#f2f2f7; --t2:#a1a1a8; --t3:#8e8e95; --ok:#32d74b;
  font-family:"Segoe UI Variable Text","Segoe UI",-apple-system,system-ui,sans-serif; font-size:13px; line-height:18px; color:var(--t1); background:var(--bg); height:100%; display:flex; gap:8px; padding:8px; }
.hy * { box-sizing:border-box; }
.hy button { font:inherit; color:inherit; }
.hy :focus-visible { outline:2px solid var(--accent-ink); outline-offset:2px; }
.hy .side { width:232px; flex:none; border-radius:14px; background:color-mix(in srgb, var(--panel) 88%, transparent); backdrop-filter:blur(30px) saturate(1.5); box-shadow:inset 0 0 0 1px var(--line), 0 10px 30px rgba(0,0,0,.35); display:flex; flex-direction:column; padding:12px 10px; min-height:0; }
.hy .brand { display:flex; align-items:center; gap:10px; padding:4px 8px 14px; font-weight:600; font-size:14px; }
.hy .brand i { width:26px; height:26px; border-radius:8px; background:var(--accent); display:grid; place-items:center; color:#fff; }
.hy .sec { font-size:12px; line-height:16px; font-weight:500; color:var(--t2); padding:14px 10px 6px; }
.hy .nav { display:flex; align-items:center; gap:10px; width:100%; height:32px; padding:0 10px; border-radius:8px; border:0; background:none; cursor:pointer; text-align:left; transition:background-color .15s; }
.hy .nav svg { width:16px; height:16px; color:var(--t2); flex:none; }
.hy .nav:hover { background:rgba(255,255,255,.06); }
.hy .nav[aria-current] { background:rgba(255,255,255,.1); font-weight:500; }
.hy .nav[aria-current] svg { color:var(--accent-ink); }
.hy .cnt { margin-left:auto; min-width:22px; height:20px; padding:0 6px; border-radius:10px; background:rgba(255,255,255,.08); color:var(--t2); font-size:12px; display:grid; place-items:center; font-variant-numeric:tabular-nums; }
.hy [data-slot=switch][data-unchecked] { background:#7c7c84 !important; }
.hy [data-slot=switch]:focus-visible { outline:none; box-shadow:0 0 0 2px #1c1c1e, 0 0 0 4px #4c9dff !important; }
.hy .conn { margin-top:auto; border-radius:12px; padding:12px; background:rgba(255,255,255,.05); box-shadow:inset 0 0 0 1px var(--line); }
.hy .conn.on { background:color-mix(in srgb, var(--ok) 10%, transparent); box-shadow:inset 0 0 0 1px color-mix(in srgb, var(--ok) 30%, transparent); }
.hy .conn .t { font-weight:600; }
.hy .conn .s { font-size:12px; color:var(--t2); }
.hy .main { flex:1; min-width:0; display:flex; flex-direction:column; border-radius:14px; background:var(--panel); box-shadow:inset 0 0 0 1px var(--line); overflow:hidden; }
.hy .bar { display:flex; align-items:center; gap:12px; padding:18px 20px 12px; }
.hy .bar h1 { font-size:22px; line-height:28px; font-weight:700; letter-spacing:-.2px; margin:0; }
.hy .bar .sub { color:var(--t2); }
.hy .search { display:flex; align-items:center; gap:8px; height:32px; width:240px; border-radius:8px; background:rgba(255,255,255,.07); box-shadow:inset 0 0 0 1px var(--line); padding:0 10px; color:var(--t2); }
.hy .search:focus-within { box-shadow:inset 0 0 0 2px var(--accent-ink); }
.hy .search input { flex:1; min-width:0; background:none; border:0; outline:none; color:var(--t1); font:inherit; }
.hy .btn { height:32px; padding:0 14px; border-radius:8px; border:0; display:inline-flex; align-items:center; gap:8px; font-weight:500; cursor:pointer; transition:background-color .15s, transform .1s; white-space:nowrap; }
.hy .btn:active { transform:scale(.98); }
.hy .btn.ghost { background:rgba(255,255,255,.08); }
.hy .btn.ghost:hover { background:rgba(255,255,255,.13); }
.hy .btn[aria-disabled="true"] { cursor:default; }
.hy .btn.test { width:176px; justify-content:flex-start; }
.hy .btn.test svg { flex:none; }
.hy .btn .track { flex:none; width:56px; height:4px; border-radius:2px; background:rgba(255,255,255,.14); overflow:hidden; }
.hy .btn .track i { display:block; height:100%; background:var(--accent-ink); border-radius:2px; transition:width .12s linear; }
.hy kbd { font:inherit; font-size:11px; color:var(--t2); padding:1px 5px; border-radius:4px; box-shadow:inset 0 0 0 1px var(--line2); }
.hy .row2 { display:flex; align-items:center; gap:12px; padding:0 20px 12px; }
.hy .seg { display:inline-flex; padding:3px; border-radius:9px; background:rgba(255,255,255,.07); box-shadow:inset 0 0 0 1px var(--line); }
.hy .seg button { position:relative; height:28px; padding:0 14px; border:0; background:none; border-radius:7px; cursor:pointer; color:var(--t2); font-weight:500; }
.hy .seg button[aria-checked="true"] { color:var(--t1); }
.hy .seg .thumb { position:absolute; inset:0; border-radius:7px; background:#3a3a3e; box-shadow:0 1px 2px rgba(0,0,0,.4), inset 0 0 0 1px rgba(255,255,255,.08); }
.hy .seg .lab { position:relative; display:flex; align-items:center; gap:6px; }
.hy .seg .n { font-size:12px; color:#b0b0b6; font-variant-numeric:tabular-nums; }
.hy .seg button[aria-checked="true"] .n { color:#c7c7cc; }
.hy .body { flex:1; min-height:0; display:flex; border-top:1px solid var(--line); }
.hy .listwrap { flex:1; min-width:0; display:flex; flex-direction:column; }
.hy .cols { display:grid; grid-template-columns:44px minmax(0,1fr) 176px 84px 112px; align-items:center; }
.hy .thead { height:32px; padding:0 12px; color:var(--t2); font-size:12px; font-weight:500; border-bottom:1px solid var(--line); }
.hy .thead button { border:0; background:none; cursor:pointer; display:inline-flex; align-items:center; gap:4px; color:inherit; font:inherit; justify-self:end; border-radius:4px; }
.hy .list { flex:1; overflow:auto; outline:none; padding:4px 6px; }
.hy .row { position:relative; height:52px; padding:0 6px; border-radius:9px; cursor:pointer; }
.hy .row:hover .bgh { opacity:1; }
.hy .row .bgh { position:absolute; inset:0; border-radius:9px; background:rgba(255,255,255,.05); opacity:0; transition:opacity .12s; }
.hy .row .sel { position:absolute; inset:0; border-radius:9px; background:var(--accent); transition:background-color .15s; }
.hy .list:not(:focus-within) .row .sel { background:#3a3a3e; }
.hy .row > span:not(.sel):not(.bgh) { position:relative; }
.hy .list:focus-visible .row.active { box-shadow:0 0 0 2px var(--accent-ink), 0 0 0 4px var(--panel); }
.hy .flag { width:32px; height:32px; border-radius:8px; display:grid; place-items:center; font-size:11px; font-weight:600; background:rgba(255,255,255,.09); }
.hy .nm { font-weight:500; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; display:flex; align-items:center; gap:8px; }
.hy .sb { font-size:12px; color:var(--t2); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .proto { color:var(--t2); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; padding-right:8px; }
.hy .ms { text-align:right; font-variant-numeric:tabular-nums; }
.hy .pill { justify-self:end; display:inline-flex; align-items:center; gap:6px; height:22px; padding:0 9px; border-radius:11px; font-size:12px; font-weight:500; white-space:nowrap; }
.hy .live { height:18px; padding:0 7px; border-radius:9px; font-size:11px; font-weight:600; background:rgba(50,215,75,.16); color:#5fe07a; display:inline-flex; align-items:center; }
.hy .row[aria-selected="true"] { color:#fff; }
.hy .row[aria-selected="true"] .sb, .hy .row[aria-selected="true"] .proto { color:rgba(255,255,255,.9); }
.hy .row[aria-selected="true"] .flag { background:rgba(255,255,255,.2); }
.hy .row[aria-selected="true"] .pill, .hy .row[aria-selected="true"] .live { background:#fff !important; }
.hy .placeholder { flex:1; display:grid; place-items:center; color:var(--t2); }
.hy .empty { display:flex; flex-direction:column; align-items:center; gap:10px; padding:56px 20px; color:var(--t2); text-align:center; }
.hy .insp { width:330px; flex:none; border-left:1px solid var(--line); overflow:auto; padding:20px; display:flex; flex-direction:column; gap:16px; }
.hy .ih { display:flex; align-items:center; gap:12px; }
.hy .ih .flag { width:44px; height:44px; border-radius:12px; font-size:13px; }
.hy .ih h2 { font-size:18px; line-height:24px; font-weight:600; margin:0; }
.hy .cta { height:40px; width:100%; border-radius:10px; border:0; display:flex; align-items:center; justify-content:center; gap:8px; font-size:14px; font-weight:600; cursor:pointer; }
.hy .warn { display:flex; gap:10px; padding:10px 12px; border-radius:10px; background:rgba(255,105,97,.12); box-shadow:inset 0 0 0 1px rgba(255,105,97,.35); color:#ffd2cf; }
.hy .gh { font-size:12px; font-weight:500; color:var(--t2); margin:0 2px 6px; }
.hy .grp { border-radius:10px; background:var(--raised); box-shadow:inset 0 0 0 1px var(--line); }
.hy .kv { display:grid; grid-template-columns:110px minmax(0,1fr); gap:12px; align-items:center; min-height:36px; padding:0 12px; }
.hy .kv + .kv { border-top:1px solid var(--line); }
.hy .kv span:first-child { color:var(--t2); }
.hy .kv span:last-child { text-align:right; font-variant-numeric:tabular-nums; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.hy .brand .demo { margin-left:auto; font-size:11px; font-weight:500; color:#ffc266; background:rgba(255,179,64,.12); padding:2px 7px; border-radius:6px; }
.hy .nav .gname { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; min-width:0; }
.hy nav { overflow:auto; min-height:0; flex:1; }
.hy .conn { margin-top:12px; display:flex; flex-direction:column; gap:10px; }
.hy .sysp { display:flex; align-items:center; gap:10px; justify-content:space-between; padding-top:10px; border-top:1px solid var(--line); cursor:pointer; }
.hy .sysp > span:first-child { display:flex; flex-direction:column; min-width:0; }
.hy .sysp .sl { font-weight:500; }
.hy .sysp .sd { font-size:12px; color:var(--t2); }
.hy .heads { display:flex; align-items:center; gap:6px; padding-top:10px; border-top:1px solid var(--line); font-size:12px; color:#ffc266; cursor:default; border-radius:4px; }
.hy .heads svg { flex:none; }
.hy .banner { display:flex; align-items:center; gap:8px; padding:8px 20px; background:rgba(255,179,64,.1); color:#ffd9a0; border-bottom:1px solid rgba(255,179,64,.25); }
.hy .btn.danger { color:#ff8a84; justify-content:center; }
.hy .btn.danger:hover { background:rgba(255,105,97,.14); }
.hy .onb { flex:1; display:flex; flex-direction:column; align-items:center; justify-content:center; gap:12px; padding:32px; border-top:1px solid var(--line); text-align:center; }
.hy .onb h2 { margin:0; font-size:20px; line-height:26px; font-weight:600; }
.hy .onb p { margin:0; max-width:520px; color:var(--t2); }
.hy .onb-grid { display:grid; grid-template-columns:repeat(3, 200px); gap:12px; margin-top:12px; }
.hy .onb-card { display:flex; flex-direction:column; align-items:flex-start; gap:6px; text-align:left; padding:16px; border-radius:12px; border:0; background:var(--raised); box-shadow:inset 0 0 0 1px var(--line); cursor:pointer; transition:background-color .15s, box-shadow .15s; }
.hy .onb-card:hover { background:#2a2a2e; box-shadow:inset 0 0 0 1px var(--line2); }
.hy .onb-card svg { color:var(--accent-ink); margin-bottom:4px; }
.hy .onb-card .t { font-weight:600; }
.hy .onb-card .d { font-size:12px; color:var(--t2); }
.hy [data-sonner-toaster][data-sonner-theme] { --normal-bg:#2a2a2e; --normal-border:rgba(255,255,255,.12); --normal-text:#f2f2f7; }
.hy-dlg { --line:rgba(255,255,255,.08); --line2:rgba(255,255,255,.14); background:#1c1c1e !important; color:#f2f2f7 !important; font-family:"Segoe UI Variable Text","Segoe UI",system-ui,sans-serif; font-size:13px; padding:20px !important; gap:12px !important; box-shadow:0 24px 60px rgba(0,0,0,.5), inset 0 0 0 1px rgba(255,255,255,.1); }
.hy-dlg [data-slot=dialog-title] { font-size:17px; font-weight:600; }
.hy-dlg [data-slot=dialog-description] { color:#a1a1a8; }
.hy-dlg textarea { width:100%; resize:vertical; min-height:120px; border-radius:10px; border:0; padding:10px 12px; background:rgba(255,255,255,.06); box-shadow:inset 0 0 0 1px var(--line); color:#f2f2f7; font:12px/18px "Cascadia Mono",Consolas,monospace; outline:none; }
.hy-dlg textarea:focus { box-shadow:inset 0 0 0 2px #4c9dff; }
.hy-dlg .dlg-foot { display:flex; align-items:center; gap:8px; }
.hy-dlg .btn { height:32px; padding:0 14px; border-radius:8px; border:0; display:inline-flex; align-items:center; gap:8px; font:inherit; font-weight:500; cursor:pointer; color:inherit; }
.hy-dlg .btn.ghost { background:rgba(255,255,255,.08); }
.hy-dlg .btn.ghost:hover { background:rgba(255,255,255,.13); }
.hy-dlg .btn.primary { background:#0b63ce; color:#fff; }
.hy-dlg .btn.primary:disabled { opacity:.45; cursor:default; }
.hy-dlg kbd { font:inherit; font-size:11px; opacity:.8; padding:1px 5px; border-radius:4px; box-shadow:inset 0 0 0 1px rgba(255,255,255,.3); }
.hy-dlg :focus-visible { outline:2px solid #4c9dff; outline-offset:2px; }
`
