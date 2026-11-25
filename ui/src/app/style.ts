export const CSS = `
.hy { --accent:#0b63ce; --accent-ink:#4c9dff; --bg:#141416; --panel:#1c1c1e; --raised:#232326; --line:rgba(255,255,255,.08); --line2:rgba(255,255,255,.14);
  --t1:#f2f2f7; --t2:#a1a1a8; --t3:#8e8e95; --ok:#32d74b;
  font-family:"Segoe UI Variable Text","Segoe UI",-apple-system,system-ui,sans-serif; font-size:13px; line-height:18px; color:var(--t1); background:var(--bg); height:100%; display:flex; gap:8px; padding:8px; }
.hy * { box-sizing:border-box; }
.hy, .hy-menu, .hy-dlg { color-scheme:dark; }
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

.hy .nav.sub { height:28px; padding-left:30px; font-size:12.5px; color:var(--t2); }
.hy .nav.sub svg { width:14px; height:14px; }
.hy .nav.sub[aria-current] { color:var(--t1); }
.hy .cnt.err { background:rgba(255,105,97,.18); color:#ff8a84; }
.hy nav { display:flex; flex-direction:column; gap:1px; }
.hy .pg { flex:1; min-height:0; overflow:auto; display:flex; flex-direction:column; }
.hy .pg.flat { overflow:hidden; }
.hy .pg > .stack, .hy .pg > .ov { padding:4px 20px 24px; }
.hy .stack { display:flex; flex-direction:column; gap:16px; }
.hy .stack.narrow { max-width:760px; width:100%; }
.hy .card { border-radius:14px; background:var(--raised); box-shadow:inset 0 0 0 1px var(--line); padding:16px; min-width:0; }
.hy .card-h { display:flex; align-items:center; gap:8px; margin-bottom:12px; color:var(--t2); }
.hy .card-h h2 { margin:0; font-size:14px; line-height:20px; font-weight:600; color:var(--t1); }
.hy .card-note { font-size:12px; color:var(--t2); margin:0; }
.hy .card-h .card-note { margin-left:auto; }
.hy .card-empty { color:var(--t2); padding:8px 0 2px; max-width:60ch; }
.hy .card-actions { display:flex; align-items:center; gap:8px; margin-top:14px; }
.hy .ov { display:grid; grid-template-columns:minmax(0,1.35fr) minmax(0,1fr); gap:16px; align-content:start; }
.hy .ov .hero { grid-column:1 / -1; }
.hy .ov .wide { grid-column:1 / 2; }
.hy .hero { padding:20px; }
.hy .hero.on { background:linear-gradient(0deg, rgba(50,215,75,.06), rgba(50,215,75,.06)), var(--raised); box-shadow:inset 0 0 0 1px rgba(50,215,75,.28); }
.hy .hero-top { display:flex; align-items:center; gap:14px; }
.hy .hero-icon { width:44px; height:44px; border-radius:12px; display:grid; place-items:center; background:rgba(255,255,255,.08); color:var(--t2); flex:none; }
.hy .hero.on .hero-icon { background:rgba(50,215,75,.16); color:#5fe07a; }
.hy .hero-title { font-size:20px; line-height:26px; font-weight:700; letter-spacing:-.2px; }
.hy .hero-sub { color:var(--t2); }
.hy .modes { display:grid; grid-template-columns:repeat(3, minmax(0,1fr)); margin:18px 0 0; border-top:1px solid var(--line); padding-top:14px; gap:12px; }
.hy .modes div { min-width:0; }
.hy .modes dt { font-size:12px; color:var(--t2); }
.hy .modes dd { margin:2px 0 0; font-weight:500; }
.hy .stats { display:grid; grid-template-columns:repeat(3, 1fr); gap:8px; }
.hy .stats b { display:block; font-size:18px; line-height:24px; font-weight:600; font-variant-numeric:tabular-nums; }
.hy .stats span { font-size:12px; color:var(--t2); }
.hy .spark { height:84px; margin-top:12px; }
.hy .meter { display:flex; height:8px; border-radius:4px; overflow:hidden; background:rgba(255,255,255,.08); gap:2px; }
.hy .meter i { display:block; height:100%; }
.hy .legend { list-style:none; margin:12px 0 0; padding:0; display:grid; grid-template-columns:1fr 1fr; gap:6px 16px; }
.hy .legend li { display:flex; align-items:center; gap:8px; color:var(--t2); }
.hy .legend li i { width:8px; height:8px; border-radius:2px; flex:none; }
.hy .legend li b { margin-left:auto; color:var(--t1); font-weight:500; font-variant-numeric:tabular-nums; }
.hy .toplist { list-style:none; margin:0; padding:0; }
.hy .toplist li { display:grid; grid-template-columns:minmax(0,1fr) auto 104px; align-items:center; gap:12px; min-height:38px; }
.hy .toplist li + li { border-top:1px solid var(--line); }
.hy .toplist .th { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; font-weight:500; }
.hy .toplist .tc { text-align:right; color:var(--t2); font-variant-numeric:tabular-nums; }
.hy .mono { font-family:"Cascadia Mono", Consolas, monospace; font-size:12px; display:inline-flex; align-items:center; gap:6px; justify-content:flex-end; }
.hy .btn.primary { background:var(--accent); color:#fff; }
.hy .btn.primary:hover { background:#1570e0; }
.hy .btn:disabled, .hy .btn[disabled] { opacity:.5; cursor:default; transform:none; }
.hy .btn.link { background:none; color:var(--accent-ink); padding:0 4px; height:28px; }
.hy .btn.link:hover { text-decoration:underline; }
.hy .btn.link.inline { display:inline; height:auto; padding:0; font:inherit; }
.hy .btn.small { height:28px; padding:0 10px; gap:4px; font-size:12px; }
.hy .icon-btn { width:28px; height:28px; border-radius:7px; border:0; background:none; display:inline-grid; place-items:center; color:var(--t2); cursor:pointer; flex:none; }
.hy .icon-btn:hover:not(:disabled) { background:rgba(255,255,255,.08); color:var(--t1); }
.hy .icon-btn:disabled { opacity:.35; cursor:default; }
.hy .icon-btn.danger:hover:not(:disabled) { color:#ff8a84; background:rgba(255,105,97,.12); }
.hy .addrule { display:flex; align-items:center; gap:10px; padding:12px; }
.hy .field { display:flex; align-items:center; gap:8px; height:36px; border-radius:9px; background:rgba(255,255,255,.06); box-shadow:inset 0 0 0 1px var(--line); padding:0 12px; color:var(--t2); }
.hy .field:focus-within { box-shadow:inset 0 0 0 2px var(--accent-ink); }
.hy .field input { flex:1; min-width:0; background:none; border:0; outline:none; color:var(--t1); font:inherit; }
.hy .field.grow { flex:1; min-width:0; }
.hy .field.compact { height:32px; width:280px; }
.hy .seg button.on { color:var(--t1); }
.hy .seg .thumb.static { position:absolute; inset:0; }
.hy .seg button:disabled { cursor:default; }
.hy .seg.small button { height:30px; padding:0 12px; }
.hy .rules { list-style:none; margin:0; padding:0; }
.hy .rules li { display:grid; grid-template-columns:28px minmax(0,1fr) auto auto; align-items:center; gap:12px; min-height:48px; }
.hy .rules li + li { border-top:1px solid var(--line); }
.hy .rules li.off .rm, .hy .rules li.off .pill { opacity:.45; }
.hy .rules .rn { color:var(--t3); font-variant-numeric:tabular-nums; text-align:center; font-size:12px; }
.hy .rm { display:flex; flex-direction:column; min-width:0; }
.hy .rm b { font-weight:500; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .rm small, .hy .preset small { font-size:12px; color:var(--t2); }
.hy .ra { display:flex; align-items:center; gap:2px; }
.hy .ra [data-slot=switch] { margin:0 6px; }
.hy .preset { display:flex; align-items:center; justify-content:space-between; gap:16px; min-height:56px; padding:10px 12px; cursor:default; }
.hy .preset + .preset { border-top:1px solid var(--line); }
.hy .preset > span:first-child { display:flex; flex-direction:column; min-width:0; max-width:62ch; }
.hy .preset b { font-weight:500; }
.hy .verdict { display:flex; align-items:center; gap:10px; margin-top:12px; color:var(--t2); }
.hy .table { flex:1; min-height:0; display:flex; flex-direction:column; border-top:1px solid var(--line); position:relative; }
.hy .tbody { flex:1; overflow:auto; padding:2px 8px 8px; }
.hy .acols { display:grid; grid-template-columns:minmax(0,1.6fr) 96px minmax(0,1.2fr) 84px 104px 84px; align-items:center; gap:12px; }
.hy .table .thead { padding:0 20px; white-space:nowrap; }
@media (max-width: 1100px) {
  .hy .acols { grid-template-columns:minmax(0,1.5fr) 84px minmax(0,1.1fr) 72px 76px; }
  .hy .acols > :nth-child(5) { display:none; }
}
.hy .trow { padding:0 12px; border-radius:8px; }
.hy .trow:hover { background:rgba(255,255,255,.04); }
.hy .trow .th { font-weight:500; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .trow .th small { color:var(--t3); font-weight:400; margin-left:1px; }
.hy .trow .tr { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .tn { text-align:right; font-variant-numeric:tabular-nums; }
.hy .muted { color:var(--t2); }
.hy .logs .tbody { font-family:"Cascadia Mono", Consolas, monospace; font-size:12px; padding:6px 8px; }
.hy .lrow { font-weight:400; display:grid; grid-template-columns:64px 64px 40px minmax(0,1fr); gap:12px; align-items:center; padding:0 12px; border-radius:6px; }
.hy .lrow:hover { background:rgba(255,255,255,.04); }
.hy .lt, .hy .ls { color:var(--t3); }
.hy .lx { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; color:var(--t1); }
.hy .newlines { position:absolute; left:50%; bottom:14px; transform:translateX(-50%); height:30px; padding:0 12px; border-radius:15px; border:0; background:var(--accent); color:#fff; font:inherit; font-size:12px; font-weight:500; display:inline-flex; align-items:center; gap:6px; cursor:pointer; box-shadow:0 6px 18px rgba(0,0,0,.4); }
.hy .inline-switch { display:inline-flex; align-items:center; gap:8px; color:var(--t2); font-size:12px; cursor:pointer; }
.hy .stepper { display:inline-flex; align-items:center; gap:4px; border-radius:9px; background:rgba(255,255,255,.06); box-shadow:inset 0 0 0 1px var(--line); padding:2px; }
.hy .stepper output { min-width:48px; text-align:center; font-variant-numeric:tabular-nums; font-weight:500; }
.hy .stepper output small { color:var(--t2); font-weight:400; }
.hy .kv.keys span:first-child { display:flex; gap:4px; color:var(--t1); }
.hy .kv.keys span:last-child { color:var(--t2); white-space:normal; text-align:right; }
.hy .prose { padding:12px 14px; color:var(--t2); }
.hy .prose p { margin:0; max-width:68ch; }
.hy .stack.narrow .kv { grid-template-columns:200px minmax(0,1fr); }
.hy .spark.empty { display:flex; align-items:flex-end; }
.hy .spark.empty i { display:block; width:100%; border-top:2px dashed rgba(255,255,255,.12); margin-bottom:24px; }
.hy .ports .kv { grid-template-columns:64px minmax(0,1fr); }
.hy .ports .kv span:last-child { overflow:visible; }
.hy .rule-act { color:var(--t1); font-weight:500; margin-right:6px; }
.hy .rule-act::after { content:"·"; margin-left:6px; color:var(--t3); }
.hy .pg .gh { font-size:12px; font-weight:500; color:var(--t2); margin:0 2px 6px; }
.hy-menu { background:#2a2a2e !important; color:#f2f2f7 !important; border:0; box-shadow:0 12px 32px rgba(0,0,0,.5), inset 0 0 0 1px rgba(255,255,255,.1) !important; font-family:"Segoe UI Variable Text","Segoe UI",system-ui,sans-serif; font-size:13px; min-width:200px; }
.hy-menu [data-slot=dropdown-menu-item] { gap:8px; border-radius:6px; }
.hy-menu [data-slot=dropdown-menu-item][data-highlighted] { background:rgba(255,255,255,.1); color:#fff; }
.hy-menu [data-slot=dropdown-menu-separator] { background:rgba(255,255,255,.1); }
`
