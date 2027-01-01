// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

export const CSS = `
/* Theme tokens. Every colour lives here: dark first, then light. scripts/check-theme.cjs checks that. */
/* theme:dark */
:root { --accent:#0a7b77; --accent-hover:#086c68; --accent-ink:#4fd8cc; --scrim:rgba(0,0,0,.55); }
.hy, .hy-dlg { --accent:#0a7b77; --accent-hover:#086c68; }
.hy, .hy-dlg, .hy-menu { color-scheme:dark;
  --bg:#0b1112; --raised:#1a2425; --off:#6b6b72; --rest:#45454b;
  --accent-ink:#4fd8cc; --line:rgba(255,255,255,.08); --line2:rgba(255,255,255,.14); --hair:rgba(255,255,255,.08); --hair-row:rgba(255,255,255,.05); --ok:#32d74b; --busy:var(--accent-ink); --rest-node:#8a8f98;
  --on-accent:#fff; --t-strong:#fff; --pill-sel:#fff; --pv-d-bg:#141416; --pv-d-side:#232326; --pv-d-line:#4a4a50; --pv-l-bg:#ffffff; --pv-l-side:#ececf0; --pv-l-line:#c7c7cc; --pv-ink:#0a7b77; --cell:#182223; --cell-h:#1d2829; --seg:#1f2b2c; --seg-h:#273536; --pick:#17655c; --on-pick:#d6f8f2; --sw-off:#1f2b2c; --sw-edge:#82989a; --sw-rest:#a3b3b1; --sw-on:#4fd8cc; --sw-knob:#00332f; --knob:#f2f2f7; --mix-hi:white; --md-primary:#4fd8cc; --md-on-primary:#003733; --md-primary-container:#00504b;
  --md-on-primary-container:#71f5e8; --md-secondary-container:#324b48; --md-on-secondary-container:#cce8e3; --md-surface-high:#1c2728; --md-surface-highest:#253233; --md-on-surface:#dee4e2; --md-on-surface-variant:#bec9c6; --md-outline:#899391;
  --md-outline-variant:#3f4947; --md-inverse-surface:#dee4e2; --md-inverse-on-surface:#2b3230; --md-inverse-primary:#006a63; --md-error:#ff8a84; --md-warning:#ffc266; --md-surface-container:#182223; --md-surface-lowest:#0d1415;
  --amb-08:rgba(255,179,64,.08); --amb-10:rgba(255,179,64,.1); --amb-12:rgba(255,179,64,.12); --amb-14:rgba(255,179,64,.14); --amb-25:rgba(255,179,64,.25); --amb-30:rgba(255,179,64,.3); --amb-t:#ffb340; --banner-t:#ffd9a0;
  --clean-t:#ff9f97; --clean-t-hover:#ffc4be; --danger:#c4372f; --danger-hover:#a92e27; --err-10:rgba(255,105,97,.1); --err-12:rgba(255,105,97,.12); --err-14:rgba(255,105,97,.14); --err-18:rgba(255,105,97,.18);
  --err-35:rgba(255,105,97,.35); --err-dot:#ff6961; --err2-14:rgba(255,95,87,.14); --fair:#d6e05a; --fg-02:rgba(255,255,255,.02); --fg-03:rgba(255,255,255,.03); --fg-04:rgba(255,255,255,.04); --fg-05:rgba(255,255,255,.05);
  --flag-edge:rgba(255,255,255,.12); --fg-06:rgba(255,255,255,.06); --fg-07:rgba(255,255,255,.07); --fg-08:rgba(255,255,255,.08); --fg-09:rgba(255,255,255,.09); --fg-10:rgba(255,255,255,.1); --fg-12:rgba(255,255,255,.12); --fg-13:rgba(255,255,255,.13); --fg-14:rgba(255,255,255,.14);
  --fg-16:rgba(255,255,255,.16); --fg-18:rgba(255,255,255,.18); --fg-20:rgba(255,255,255,.2); --fg-28:rgba(255,255,255,.28); --fg-30:rgba(255,255,255,.3); --fg-035:rgba(255,255,255,.035); --fg-36:rgba(255,255,255,.36); --fg-055:rgba(255,255,255,.055);
  --fg-90:rgba(255,255,255,.9); --glyph-cut:#141416; --glyph-on-cut:#08240f; --go:#32d74b; --go-t:#5fe07a; --gr-06:rgba(50,215,75,.06); --gr-14:rgba(50,215,75,.14); --gr-16:rgba(50,215,75,.16);
  --gr-28:rgba(50,215,75,.28); --gr-50:rgba(50,215,75,.5); --heart:#ff5a6a; --ink-05:rgba(79,216,204,.05); --ink-07:rgba(79,216,204,.07); --ink-08:rgba(79,216,204,.08); --ink-10:rgba(79,216,204,.1); --ink-11:rgba(79,216,204,.11);
  --ink-12:rgba(79,216,204,.12); --ink-14:rgba(79,216,204,.14); --ink-16:rgba(79,216,204,.16); --ink-18:rgba(79,216,204,.18); --ink-22:rgba(79,216,204,.22); --ink-40:rgba(79,216,204,.4); --ink-50:rgba(79,216,204,.5); --ink-55:rgba(79,216,204,.55);
  --ink-t:#8fe3da; --ink-t-soft:#b5ece6; --ink-t-strong:#d3f5f1; --menu-t:#e9e9ee; --menu-t2:#9a9aa2; --org-12:rgba(255,154,61,.12); --org-t:#ffad5c; --panel:#10181a;
  --ph:#a3aba9; --pop:#172223; --rail:#0e1517; --rail2:#0e1517; --sel-blur:#3a3a3e; --sh-25:rgba(0,0,0,.25); --sh-30:rgba(0,0,0,.3); --sh-35:rgba(0,0,0,.35);
  --sh-40:rgba(0,0,0,.4); --sh-45:rgba(0,0,0,.45); --sh-50:rgba(0,0,0,.5); --sh-55:rgba(0,0,0,.55); --stop-hover:#333338; --t-choice:#b4b4bb; --t-soft:#c7c7cc; --t1:#eef4f3;
  --map-sea:#101617; --map-shallow:#1f292a; --map-coast:#4a595a; --map-land:#283334; --map-line:#3c4a4b; --map-name:#93a3a3; --map-home:#7c918e; --map-side:#3c4a49; --map-there:#38b8a7; --map-pin:#1e292a; --map-edge:#4a5a5b; --map-shade:rgba(0,0,0,.55);
  --t2:#a3b3b1; --t3:#8a8f98; --t3b:#8e8e95; --thumb:#2b393a; --thumb2:#2e2e33; --toast-bg:#172223; --tt-err:#ba1a1a; --tt-warn:#8a5100;
  --upd-hover:#34343a; --warnbox-t:#ffd2cf; --wm:#f4fbfa;
  --md-ease:cubic-bezier(.2,0,0,1); --md-ease-emph:cubic-bezier(.05,.7,.1,1);
  --glass:rgba(23,34,35,.77); --glass-thick:rgba(16,25,26,.8); --rim:rgba(255,255,255,.4); --rim-low:rgba(255,255,255,.07); --rim-on:1;
  --float:0 12px 34px rgba(0,0,0,.5), 0 1px 3px rgba(0,0,0,.35); --raise:linear-gradient(#4a5b5c,#3c4c4d); --raise-sh:inset 0 1px 0 rgba(255,255,255,.16), 0 1px 3px rgba(0,0,0,.3);
  --groove:rgba(255,255,255,.055); --lift:#1f2c2d; --lift-sh:0 10px 26px rgba(0,0,0,.45), inset 0 0 0 1px rgba(255,255,255,.09); --main:linear-gradient(#0f8078,#0a6b65);
  --main-h:linear-gradient(#0d756e,#08605a); --main-sh:inset 0 1px 0 rgba(255,255,255,.28), inset 0 0 0 .75px rgba(255,255,255,.1); --at:linear-gradient(#23605a,#1b4f4a);
  --at-sh:inset 0 1px 0 rgba(255,255,255,.2), inset 0 0 0 .75px rgba(255,255,255,.08), 0 1px 3px rgba(0,0,0,.35); --glass-off:#172223; --glass-thick-off:#10191a;
  --ic-sh:inset 0 .75px 0 rgba(255,255,255,.35); --ic-a:#7d8b8c; --ic-b:#5b6869; --ic-conn-a:#19a598; --ic-conn-b:#077a71; --ic-port-a:#6f7be0; --ic-port-b:#4a55bd; --ic-swit-a:#3f93e6;
  --ic-swit-b:#1f6bbd; --ic-subs-a:#ee8a3c; --ic-subs-b:#c05f14; --ic-test-a:#3fae62; --ic-test-b:#228044; --ic-cens-a:#a86cd6; --ic-cens-b:#7d41ad; --ic-priv-a:#2f9fc4; --ic-priv-b:#11749a;
  --ic-engi-a:#5d6a6c; --ic-engi-b:#3f4b4d;
}
/* theme:light */
:root[data-theme=light] { --accent-ink:#0a7b77; --scrim:rgba(0,0,0,.28); }
:root[data-theme=light] :is(.hy, .hy-dlg, .hy-menu) { color-scheme:light;
  --bg:#dfece8; --raised:#f3f9f7; --off:#aeaeb2; --rest:#c7c7cc;
  --accent-ink:#0a7b77; --line:rgba(0,0,0,.09); --line2:rgba(0,0,0,.16); --hair:rgba(0,0,0,.09); --hair-row:rgba(0,0,0,.06); --ok:#1e9a40; --busy:var(--accent-ink); --rest-node:#9a9aa0;
  --on-accent:#fff; --t-strong:#000; --pill-sel:#fff; --pv-d-bg:#141416; --pv-d-side:#232326; --pv-d-line:#4a4a50; --pv-l-bg:#ffffff; --pv-l-side:#ececf0; --pv-l-line:#c7c7cc; --pv-ink:#0a7b77; --cell:#edf5f2; --cell-h:#e4efeb; --seg:#e0ebe8; --seg-h:#d3e1dd; --pick:#0a6b62; --on-pick:#ffffff; --sw-off:#dfe9e6; --sw-edge:#6a7d7a; --sw-rest:#5c6d6a; --sw-on:#0a7b77; --sw-knob:#ffffff; --knob:#ffffff; --mix-hi:black; --md-primary:#006a63; --md-on-primary:#ffffff; --md-primary-container:#9ef2e7;
  --md-on-primary-container:#00201d; --md-secondary-container:#cce8e3; --md-on-secondary-container:#051f1c; --md-surface-high:#edf5f2; --md-surface-highest:#e0ebe8; --md-on-surface:#191c1b; --md-on-surface-variant:#3f4947; --md-outline:#6f7977;
  --md-outline-variant:#bec9c6; --md-inverse-surface:#2d3130; --md-inverse-on-surface:#eff1f0; --md-inverse-primary:#4fd8cc; --md-error:#ba1a1a; --md-warning:#8a5100; --md-surface-container:#edf5f2; --md-surface-lowest:#f1f7f5;
  --amb-08:rgba(176,104,0,0.08); --amb-10:rgba(176,104,0,0.1); --amb-12:rgba(176,104,0,0.12); --amb-14:rgba(176,104,0,0.14); --amb-25:rgba(176,104,0,0.25); --amb-30:rgba(176,104,0,0.3); --amb-t:#8a5100; --banner-t:#6b3f00;
  --clean-t:#b3261e; --clean-t-hover:#8c1d18; --danger:#c4372f; --danger-hover:#a92e27; --err-10:rgba(196,43,28,0.1); --err-12:rgba(196,43,28,0.12); --err-14:rgba(196,43,28,0.14); --err-18:rgba(196,43,28,0.18);
  --err-35:rgba(196,43,28,0.35); --err-dot:#d93025; --err2-14:rgba(196,43,28,0.14); --fair:#8f9a00; --fg-02:rgba(0,0,0,0.016); --fg-03:rgba(0,0,0,0.024); --fg-04:rgba(0,0,0,0.032); --fg-05:rgba(0,0,0,0.04);
  --flag-edge:rgba(0,0,0,.14); --fg-06:rgba(0,0,0,0.048); --fg-07:rgba(0,0,0,0.056); --fg-08:rgba(0,0,0,0.064); --fg-09:rgba(0,0,0,0.072); --fg-10:rgba(0,0,0,0.08); --fg-12:rgba(0,0,0,0.096); --fg-13:rgba(0,0,0,0.104); --fg-14:rgba(0,0,0,0.112);
  --fg-16:rgba(0,0,0,0.128); --fg-18:rgba(0,0,0,0.144); --fg-20:rgba(0,0,0,0.16); --fg-28:rgba(0,0,0,0.224); --fg-30:rgba(0,0,0,0.24); --fg-035:rgba(0,0,0,0.028); --fg-36:rgba(0,0,0,0.288); --fg-055:rgba(0,0,0,0.044);
  --fg-90:rgba(0,0,0,0.72); --glyph-cut:#ffffff; --glyph-on-cut:#ffffff; --go:#1e9a40; --go-t:#166a2d; --gr-06:rgba(30,154,64,0.06); --gr-14:rgba(30,154,64,0.14); --gr-16:rgba(30,154,64,0.16);
  --gr-28:rgba(30,154,64,0.28); --gr-50:rgba(30,154,64,0.5); --heart:#e0284f; --ink-05:rgba(10,123,119,0.05); --ink-07:rgba(10,123,119,0.07); --ink-08:rgba(10,123,119,0.08); --ink-10:rgba(10,123,119,0.1); --ink-11:rgba(10,123,119,0.11);
  --ink-12:rgba(10,123,119,0.12); --ink-14:rgba(10,123,119,0.14); --ink-16:rgba(10,123,119,0.16); --ink-18:rgba(10,123,119,0.18); --ink-22:rgba(10,123,119,0.22); --ink-40:rgba(10,123,119,0.4); --ink-50:rgba(10,123,119,0.5); --ink-55:rgba(10,123,119,0.55);
  --ink-t:#086863; --ink-t-soft:#0a5f5b; --ink-t-strong:#064e4a; --menu-t:#1d1d1f; --menu-t2:#63636a; --org-12:rgba(179,92,0,0.12); --org-t:#a65500; --panel:#fbfefd;
  --ph:#5c5c63; --pop:#ffffff; --rail:#f3f9f7; --rail2:#f3f9f7; --sel-blur:#e5e5ea; --sh-25:rgba(0,0,0,0.1); --sh-30:rgba(0,0,0,0.12); --sh-35:rgba(0,0,0,0.14);
  --sh-40:rgba(0,0,0,0.16); --sh-45:rgba(0,0,0,0.18); --sh-50:rgba(0,0,0,0.2); --sh-55:rgba(0,0,0,0.22); --stop-hover:#e2e2e7; --t-choice:#48484a; --t-soft:#3a3a3c; --t1:#0d1a18;
  --map-sea:#c6d2d0; --map-shallow:#dfe7e5; --map-coast:#a5b5b2; --map-land:#f7f9f8; --map-line:#cdd7d5; --map-name:#5e6e6c; --map-home:#92aaa5; --map-side:#596e6a; --map-there:#14998a; --map-pin:#ffffff; --map-edge:#b9c7c4; --map-shade:rgba(20,50,45,.35);
  --t2:#4c5f5c; --t3:#6c6c72; --t3b:#6c6c72; --thumb:#ffffff; --thumb2:#ffffff; --toast-bg:#ffffff; --tt-err:#ffb4ab; --tt-warn:#ffb951;
  --upd-hover:#e2e2e7; --warnbox-t:#8c1d18; --wm:#1d1d1f;
  --glass:rgba(255,255,255,.7); --glass-thick:rgba(249,253,251,.9); --rim-on:0;
  --float:inset 0 1.5px 0 #fff, inset 0 -7px 12px -8px rgba(11,61,54,.2), inset 0 0 0 .75px rgba(11,61,54,.16), 0 2px 5px rgba(11,61,54,.1); --raise:linear-gradient(#fff,#f1f8f6);
  --raise-sh:inset 0 1.5px 0 #fff, inset 0 -5px 9px -4px rgba(11,61,54,.14), inset 0 0 0 1px rgba(11,61,54,.2), 0 1px 3px rgba(11,61,54,.18); --groove:rgba(11,61,54,.11); --lift:#fff;
  --lift-sh:0 2px 5px rgba(11,61,54,.12), inset 0 0 0 .75px rgba(11,61,54,.14); --main:linear-gradient(#0c7a6b,#00594e); --main-h:linear-gradient(#0a7062,#005046);
  --main-sh:inset 0 1.5px 1px -.5px rgba(255,255,255,.5), inset 0 -6px 10px -5px rgba(0,52,45,.55); --at:linear-gradient(#cfe9e3,#b9dcd4);
  --at-sh:inset 0 1.5px 0 rgba(255,255,255,.85), inset 0 0 0 .75px rgba(11,61,54,.2); --glass-off:#fbfefd; --glass-thick-off:#fbfefd; --ic-sh:inset 0 .75px 0 rgba(255,255,255,.35);
  --ic-a:#7d8b8c; --ic-b:#5b6869; --ic-conn-a:#19a598; --ic-conn-b:#077a71; --ic-port-a:#6f7be0; --ic-port-b:#4a55bd; --ic-swit-a:#3f93e6; --ic-swit-b:#1f6bbd; --ic-subs-a:#ee8a3c;
  --ic-subs-b:#c05f14; --ic-test-a:#3fae62; --ic-test-b:#228044; --ic-cens-a:#a86cd6; --ic-cens-b:#7d41ad; --ic-priv-a:#2f9fc4; --ic-priv-b:#11749a; --ic-engi-a:#5d6a6c; --ic-engi-b:#3f4b4d;
  --rim:rgba(255,255,255,.4); --rim-low:rgba(255,255,255,.07);
}
/* theme:end */
:root { --ui:"TunRay Flags","Segoe UI Variable Text","Segoe UI",-apple-system,system-ui,sans-serif; }
/* A Linux desktop without its own font falls back to one too wide for the controls. */
:root[data-system=linux] { --ui:"TunRay Flags","Geist Variable",system-ui,sans-serif; }
.hy { font-family:var(--ui); font-size:13px; line-height:18px; color:var(--t1); background:var(--bg); height:100%; display:flex; gap:8px; padding:8px; }
.hy * { box-sizing:border-box; }
.hy button { font:inherit; color:inherit; }
.hy :focus-visible { outline:2px solid var(--t2); outline-offset:2px; }
.hy .side { width:232px; flex:none; border-radius:16px; background:color-mix(in srgb, var(--panel) 88%, var(--bg)); box-shadow:inset 0 0 0 1px var(--line), 0 10px 30px var(--sh-35); display:flex; flex-direction:column; padding:12px 10px; min-height:0; }
.hy .brand { display:flex; align-items:center; gap:10px; padding:4px 8px 14px; font-weight:600; font-size:14px; }
.hy .brand i { width:26px; height:26px; border-radius:8px; background:var(--accent); display:grid; place-items:center; color:var(--on-accent); }
.hy .sec { font-size:12px; line-height:16px; font-weight:500; color:var(--t2); padding:14px 10px 6px; }
.hy .nav { display:flex; align-items:center; gap:10px; width:100%; height:32px; padding:0 10px; border-radius:8px; border:0; background:none; cursor:pointer; text-align:left; transition:background-color .15s; }
.hy .nav svg { width:16px; height:16px; color:var(--t2); flex:none; }
.hy .nav:hover { background:var(--fg-06); }
.hy .nav[aria-current] { background:var(--fg-10); font-weight:500; }
.hy .nav[aria-current] svg { color:var(--accent-ink); }
.hy .nav[aria-current] .cnt:not(.err) { color:var(--t1); }
.hy .cnt { margin-left:auto; min-width:22px; height:20px; padding:0 6px; border-radius:10px; background:var(--fg-08); color:var(--t2); font-size:12px; display:grid; place-items:center; font-variant-numeric:tabular-nums; }
.hy .main { flex:1; min-width:0; display:flex; flex-direction:column; border-radius:16px; background:var(--panel); box-shadow:inset 0 0 0 1px var(--line); overflow:hidden; }
.hy .bar { display:flex; align-items:center; gap:12px; padding:18px 20px 12px; }
.hy .bar h1 { font-size:22px; line-height:28px; font-weight:700; letter-spacing:-.2px; margin:0; }
.hy .bar .sub { color:var(--t2); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .bar > div:first-child { min-width:0; }
.hy .search { display:flex; align-items:center; gap:8px; height:32px; width:240px; border-radius:8px; background:var(--fg-07); box-shadow:inset 0 0 0 1px var(--line); padding:0 10px; color:var(--t2); }
.hy .search input { flex:1; min-width:0; background:none; border:0; outline:none; color:var(--t1); font:inherit; }
.hy .btn { height:32px; padding:0 14px; border-radius:8px; border:0; display:inline-flex; align-items:center; gap:8px; font-weight:500; cursor:pointer; transition:background-color .15s, transform .1s; white-space:nowrap; }
.hy .btn:active { transform:scale(.98); }
.hy .btn.ghost { background:var(--fg-08); }
.hy .btn.ghost:hover { background:var(--fg-13); }
.hy .btn[aria-disabled="true"], .hy .cta[aria-disabled="true"], .hy-dlg .btn[aria-disabled="true"] { cursor:default; opacity:.38; transform:none; }
.hy .btn.ghost[aria-disabled="true"]:hover { background:var(--fg-08); }
.hy .btn.test { width:176px; justify-content:flex-start; }
.hy .btn.test svg { flex:none; }
.hy .btn .track { flex:none; width:56px; height:4px; border-radius:2px; background:var(--fg-14); overflow:hidden; }
.hy .btn .track i { display:block; height:100%; background:var(--accent-ink); border-radius:2px; transition:width .12s linear; }
.hy kbd { font:inherit; font-size:12px; color:var(--t2); padding:1px 5px; border-radius:4px; box-shadow:inset 0 0 0 1px var(--line2); }
.hy .row2 { display:flex; align-items:center; gap:12px; padding:0 20px 12px; }
.hy .body { flex:1; min-height:0; display:flex; border-top:1px solid var(--line); }
.hy .listwrap { flex:1; min-width:0; display:flex; flex-direction:column; }
.hy .cols { display:grid; grid-template-columns:44px minmax(0,1fr) 176px 84px 112px; align-items:center; }
.hy .thead { height:32px; padding:0 12px; color:var(--t2); font-size:12px; font-weight:500; border-bottom:1px solid var(--line); }
.hy .thead button { border:0; background:none; cursor:pointer; display:inline-flex; align-items:center; gap:4px; color:inherit; font:inherit; justify-self:end; height:32px; padding:0 8px; margin-inline-start:-8px; border-radius:8px; transition:background-color .15s; }
.hy .thead button:hover { background:var(--fg-08); color:var(--t1); }
.hy .list { flex:1; overflow:auto; outline:none; padding:4px 6px; }
.hy .row { position:relative; height:52px; padding:0 6px; border-radius:8px; cursor:pointer; }
.hy .row:hover .bgh { opacity:1; }
.hy .row .bgh { position:absolute; inset:0; border-radius:8px; background:var(--fg-05); opacity:0; transition:opacity .12s; }
.hy .row .sel { position:absolute; inset:0; border-radius:8px; background:var(--accent); transition:background-color .15s; }
.hy .list:not(:focus-within) .row .sel { background:var(--sel-blur); }
.hy .row > span:not(.sel):not(.bgh) { position:relative; }
.hy .flag { width:32px; height:32px; border-radius:8px; display:grid; place-items:center; font-size:12px; font-weight:600; background:var(--fg-09); }
.hy .nm { font-weight:500; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; display:flex; align-items:center; gap:8px; }
.hy .sb { font-size:12px; color:var(--t2); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .proto { color:var(--t2); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; padding-right:8px; }
.hy .ms { text-align:right; font-variant-numeric:tabular-nums; }
.hy .pill { justify-self:end; display:inline-flex; align-items:center; gap:6px; height:22px; padding:0 9px; border-radius:12px; font-size:12px; font-weight:500; white-space:nowrap; }
.hy .live { height:18px; padding:0 7px; border-radius:8px; font-size:12px; font-weight:600; background:var(--gr-16); color:var(--go-t); display:inline-flex; align-items:center; }
.hy .row.active { color:var(--t-strong); }
.hy .row.active .sb, .hy .row.active .proto { color:var(--fg-90); }
.hy .row.active .flag { background:var(--fg-20); }
.hy .row.active .pill, .hy .row.active .live { background:var(--pill-sel) !important; }
.hy .placeholder { flex:1; display:grid; place-items:center; color:var(--t2); }
.hy .empty { display:flex; flex-direction:column; align-items:center; gap:10px; padding:56px 20px; color:var(--t2); text-align:center; }
.hy .insp { width:330px; flex:none; border-left:1px solid var(--line); overflow:auto; padding:20px; display:flex; flex-direction:column; gap:16px; }
.hy .ih { display:flex; align-items:center; gap:12px; }
.hy .ih .flag { width:44px; height:44px; border-radius:12px; font-size:13px; }
.hy .ih .flag { position:relative; flex:none; overflow:hidden; }
.hy .ih .flag img { position:absolute; inset:0; width:100%; height:100%; object-fit:cover; border-radius:inherit; opacity:0; transform:scale(1.06); transition:opacity .22s ease-out, transform .32s cubic-bezier(.2,.8,.2,1); user-select:none; }
.hy .ih .flag.has-flag img { opacity:1; transform:none; }
.hy .ih .flag > svg { transition:opacity .16s; }
.hy .ih .flag.has-flag > svg { opacity:0; }
.hy .ih .flag.has-flag::after { content:""; position:absolute; inset:0; border-radius:inherit; box-shadow:inset 0 0 0 1px var(--flag-edge); }
.hy .ip-copy { justify-self:end; display:inline-flex; align-items:center; gap:8px; max-width:100%; margin-inline-end:-8px; padding:4px 8px; border:0; border-radius:8px; background:none; color:var(--t1); font:inherit; font-variant-numeric:tabular-nums; cursor:pointer; }
.hy .ip-copy bdi { min-width:0; overflow-wrap:anywhere; text-align:end; }
.hy .kv:has(> .ip-copy) { grid-template-columns:auto minmax(0,1fr); }
.hy .ip-copy svg { flex:none; color:var(--t2); opacity:0; transition:opacity .12s; }
.hy .ip-copy:hover { background:var(--fg-06); }
.hy .ip-copy:hover svg, .hy .ip-copy:focus-visible svg { opacity:1; }
.hy .ih h2 { font-size:18px; line-height:24px; font-weight:600; margin:0; }
.hy .cta:not([aria-disabled="true"]):hover { filter:brightness(1.12); }
.hy .cta { height:40px; width:100%; border-radius:10px; border:0; display:flex; align-items:center; justify-content:center; gap:8px; font-size:14px; font-weight:600; cursor:pointer; }
.hy .warn { display:flex; gap:10px; padding:10px 12px; border-radius:10px; background:var(--err-12); box-shadow:inset 0 0 0 1px var(--err-35); color:var(--warnbox-t); }
.hy .warn.soft { background:var(--amb-10); box-shadow:inset 0 0 0 1px var(--amb-30); color:var(--t1); }
.hy .gh { font-size:12px; font-weight:500; color:var(--t2); margin:0 2px 6px; }
.hy .grp { border-radius:10px; background:var(--raised); box-shadow:inset 0 0 0 1px var(--line); }
.hy .kv { display:grid; grid-template-columns:110px minmax(0,1fr); gap:12px; align-items:center; min-height:36px; padding:0 12px; }
.hy .kv + .kv { border-top:1px solid var(--line); }
.hy .kv span:first-child { color:var(--t2); }
.hy .kv span:last-child { text-align:right; font-variant-numeric:tabular-nums; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.hy .brand .demo { margin-left:auto; font-size:12px; font-weight:500; color:var(--md-warning); background:var(--amb-12); padding:2px 7px; border-radius:8px; }
.hy .nav .gname { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; min-width:0; }
.hy nav { min-height:0; flex:1; }
.hy .heads { display:flex; align-items:center; gap:6px; padding-top:10px; border-top:1px solid var(--line); font-size:12px; color:var(--md-warning); cursor:default; border-radius:4px; }
.hy .heads svg { flex:none; }
.hy .banner { display:flex; align-items:center; gap:8px; padding:8px 20px; background:var(--amb-10); color:var(--banner-t); border-bottom:1px solid var(--amb-25); }
.hy .btn.danger { color:var(--md-error); justify-content:center; }
.hy .btn.danger:hover { background:var(--err-14); }
.hy [data-sonner-toaster][data-sonner-theme] { --normal-bg:var(--md-surface-container); --normal-border:var(--fg-12); --normal-text:var(--t1); }
.hy-dlg { background:var(--panel) !important; color:var(--t1) !important; font-family:var(--ui); font-size:13px; padding:20px !important; gap:12px !important; box-shadow:0 24px 60px var(--sh-50), inset 0 0 0 1px var(--fg-10); }
.hy-dlg [data-slot=dialog-title] { font-size:17px; font-weight:600; }
.hy-dlg [data-slot=dialog-description] { color:var(--t2); }
.hy-dlg textarea { width:100%; resize:vertical; min-height:120px; border-radius:10px; border:0; padding:10px 12px; background:var(--fg-06); box-shadow:inset 0 0 0 1px var(--line); color:var(--t1); font:12px/18px "Cascadia Mono",Consolas,ui-monospace,Menlo,monospace; outline:none; }
.hy-dlg .dlg-foot { display:flex; align-items:center; gap:8px; }
.hy-dlg .btn { height:32px; padding:0 14px; border-radius:8px; border:0; display:inline-flex; align-items:center; gap:8px; font:inherit; font-weight:500; cursor:pointer; color:inherit; }
.hy-dlg .btn.ghost { background:var(--fg-08); }
.hy-dlg .btn.ghost:hover { background:var(--fg-13); }
.hy-dlg .btn.primary { background:var(--accent); color:var(--on-accent); }
.hy-dlg .btn.primary:not(:disabled):hover { background:var(--accent-hover); }
.hy-dlg .btn.primary:disabled { opacity:.45; cursor:default; }
.hy-dlg kbd { font:inherit; font-size:12px; opacity:.8; padding:1px 5px; border-radius:4px; box-shadow:inset 0 0 0 1px var(--fg-30); }
.hy-dlg :focus-visible { outline:2px solid var(--t2); outline-offset:2px; }
.hy .upd-pill { margin-left:auto; display:inline-flex; align-items:center; gap:5px; height:24px; padding:0 10px 0 8px; border:0; border-radius:999px; background:var(--md-primary); color:var(--md-on-primary); font:inherit; font-size:12px; font-weight:600; letter-spacing:.01em; cursor:pointer; white-space:nowrap; transition:filter .15s, transform .1s; animation:upd-in .3s var(--md-ease-emph) both; }
.hy .upd-pill:hover:not(:disabled) { filter:brightness(1.08); }
.hy .upd-pill:active:not(:disabled) { transform:scale(.96); }
.hy .upd-pill:focus-visible { outline:2px solid var(--t2); outline-offset:2px; }
.hy .upd-pill:disabled { cursor:default; opacity:.85; }
.hy .brand .demo + .upd-pill { margin-left:6px; }
[dir=rtl] .hy .upd-pill { margin-left:0; margin-right:auto; }
@keyframes upd-in { from { opacity:0; transform:translateY(4px); } }

.hy .upd-card { display:flex; flex-direction:column; gap:12px; padding:14px 16px; border-radius:12px; background:var(--raised); box-shadow:inset 0 0 0 1px var(--line); }
.hy .upd-status { display:flex; align-items:center; gap:12px; }
.hy .upd-status-ico { width:32px; height:32px; flex:none; border-radius:50%; display:grid; place-items:center; background:var(--fg-06); color:var(--t2); }
.hy .upd-status.accent .upd-status-ico { background:var(--md-primary); color:var(--md-on-primary); }
.hy .upd-status.ok .upd-status-ico { background:color-mix(in srgb, var(--ok) 14%, transparent); color:var(--ok); }
.hy .upd-status.warn .upd-status-ico { background:var(--amb-12); color:var(--amb-t); }
.hy .upd-status-txt { flex:1; min-width:0; display:flex; flex-direction:column; gap:2px; }
.hy .upd-status-txt b { font-size:13.5px; line-height:18px; font-weight:600; }
.hy .upd-status-txt small { font-size:12px; line-height:17px; color:var(--t2); }
.hy .upd-actions { flex:none; display:flex; gap:8px; }
.hy .upd-bar { height:4px; border-radius:2px; background:var(--fg-08); overflow:hidden; }
.hy .upd-bar span { display:block; height:100%; border-radius:2px; background:var(--accent-ink); transition:width .3s var(--md-ease); }
.hy .upd-bar span.indet { animation:upd-slide 1.3s var(--md-ease) infinite; }
@keyframes upd-slide { from { transform:translateX(-100%); } to { transform:translateX(360%); } }
.hy .upd-points { margin:0; padding:0 0 0 18px; list-style:disc; display:grid; gap:4px; font-size:12.5px; line-height:17px; color:var(--t1); }
.hy .upd-points li::marker { color:var(--accent-ink); }
.hy .upd-link { align-self:flex-start; display:inline-flex; align-items:center; gap:5px; padding:0; border:0; background:none; font:inherit; font-size:12.5px; color:var(--accent-ink); cursor:pointer; }
.hy .upd-link:hover { text-decoration:underline; text-underline-offset:3px; }
.hy .upd-link:focus-visible { outline:2px solid var(--t2); outline-offset:2px; border-radius:4px; }
[dir=rtl] .hy .upd-points { padding:0 18px 0 0; }
:root[data-reduce-motion] *, :root[data-reduce-motion] *::before, :root[data-reduce-motion] *::after { animation-duration:.01ms !important; animation-delay:0s !important; animation-iteration-count:1 !important; transition-duration:.01ms !important; transition-delay:0s !important; }
:root[data-reduce-motion] .hy .upd-bar span.indet { animation:none; width:100% !important; opacity:.5; }



.hy .nav.sub { height:28px; padding-left:30px; font-size:12.5px; color:var(--t2); }
.hy .nav.sub svg { width:14px; height:14px; }
.hy .nav.sub[aria-current] { color:var(--t1); }
.hy .cnt.err { background:var(--err-18); color:var(--md-error); }
.hy nav { display:flex; flex-direction:column; gap:1px; }
/* Sidebar rows get 36 px (groups 32 px) when there's room, and all shrink together on short windows instead of scrolling. */
.hy .side:not(.rail) nav { gap:2px; }
.hy .side:not(.rail) nav > .nav { height:auto; flex:0 1 36px; min-height:28px; }
.hy .side:not(.rail) nav > .nav-groups { flex:0 3 auto; min-height:32px; overflow-y:auto; display:flex; flex-direction:column; gap:2px; }
.hy .nav-groups button:focus-visible { outline-offset:-2px; }
.hy .nav-groups[data-after] { mask-image:linear-gradient(var(--t1) calc(100% - 20px), transparent); }
.hy .nav-groups[data-before] { mask-image:linear-gradient(transparent, var(--t1) 20px); }
.hy .nav-groups[data-before][data-after] { mask-image:linear-gradient(transparent, var(--t1) 12px calc(100% - 12px), transparent); }
.hy .side:not(.rail) .nav-sub-wrap { display:flex; flex:none; height:32px; }
.hy .side:not(.rail) .nav-sub-wrap > .nav.sub { height:auto; flex:1; }
.hy .pg { flex:1; min-height:0; overflow:auto; display:flex; flex-direction:column; }
.hy .pg.flat { overflow:hidden; }
.hy .pg > .stack, .hy .pg > .ov { padding:4px 20px 24px; }
.hy .stack { display:flex; flex-direction:column; gap:16px; }
.hy .stack.narrow { max-width:760px; width:100%; }
.hy .card { border-radius:16px; background:var(--raised); box-shadow:inset 0 0 0 1px var(--line); padding:16px; min-width:0; }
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
.hy .hero.on { background:linear-gradient(0deg, var(--gr-06), var(--gr-06)), var(--raised); box-shadow:inset 0 0 0 1px var(--gr-28); }
.hy .hero-top { display:flex; align-items:center; gap:14px; }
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
.hy .traffic { margin-top:20px; padding-top:16px; border-top:1px solid var(--hair-row); }
.hy .traffic h3 { margin:0; font-size:14px; line-height:20px; font-weight:600; color:var(--t1); }
.hy .stats.four { grid-template-columns:repeat(4, minmax(0,1fr)); }
.hy .stats.four b { font-size:17px; line-height:24px; white-space:nowrap; }
.hy .traffic .spark { height:56px; }
@media (max-width: 760px) { .hy .stats.four { grid-template-columns:repeat(2, minmax(0,1fr)); row-gap:12px; } }
.hy .meter { display:flex; height:8px; border-radius:4px; overflow:hidden; background:var(--fg-08); gap:2px; }
.hy .meter i { display:block; height:100%; }
.hy .legend { list-style:none; margin:12px 0 0; padding:0; display:grid; grid-template-columns:1fr 1fr; gap:6px 16px; }
.hy .legend li { display:flex; align-items:center; gap:8px; color:var(--t2); }
.hy .legend li i { width:8px; height:8px; border-radius:2px; flex:none; }
.hy .legend li b { margin-left:auto; color:var(--t1); font-weight:500; font-variant-numeric:tabular-nums; }
.hy .toplist { list-style:none; margin:0; padding:0; }
.hy .toplist li { display:grid; grid-template-columns:minmax(0,1fr) auto 104px; align-items:center; gap:12px; min-height:38px; }
.hy .toplist li + li { border-top:1px solid var(--line); }
.hy .toplist .th { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; font-weight:500; }
.hy .toplist .tc { text-align:end; color:var(--t2); font-variant-numeric:tabular-nums; }
.hy .mono { font-family:"Cascadia Mono",Consolas,ui-monospace,Menlo,monospace; font-size:12px; display:inline-flex; align-items:center; gap:6px; justify-content:flex-end; }
.hy .btn.primary { background:var(--accent); color:var(--on-accent); }
.hy .btn.primary:hover { background:var(--accent-hover); }
.hy .btn:disabled, .hy .btn[disabled] { opacity:.5; cursor:default; transform:none; }
.hy .btn.link { background:none; color:var(--accent-ink); padding:0 4px; height:28px; }
.hy .btn.link:hover { text-decoration:underline; }
.hy .btn.link.inline { display:inline; height:auto; padding:0; font:inherit; }
.hy .btn.small { height:28px; padding:0 10px; gap:4px; font-size:12px; }
.hy .icon-btn { width:28px; height:28px; border-radius:8px; border:0; background:none; display:inline-grid; place-items:center; color:var(--t2); cursor:pointer; flex:none; }
.hy .icon-btn:hover:not(:disabled) { background:var(--fg-08); color:var(--t1); }
.hy .icon-btn:disabled { opacity:.35; cursor:default; }
.hy .icon-btn.danger:hover:not(:disabled) { color:var(--md-error); background:var(--err-12); }
.hy .field { display:flex; align-items:center; gap:8px; height:36px; border-radius:8px; background:var(--fg-06); box-shadow:inset 0 0 0 1px var(--line); padding:0 12px; color:var(--t2); }
.hy .field input { flex:1; min-width:0; background:none; border:0; outline:none; color:var(--t1); font:inherit; }
.hy .field.grow { flex:1; min-width:0; }
.hy .field.compact { height:32px; width:280px; }
.hy .rules { list-style:none; margin:0; padding:0; }
.hy .rules li { display:grid; grid-template-columns:28px minmax(0,1fr) auto auto; align-items:center; gap:12px; min-height:48px; }
.hy .rules li + li { border-top:1px solid var(--line); }
.hy .rules li.off .rm, .hy .rules li.off .pill { opacity:.45; }
.hy .rules .rn { color:var(--t3); font-variant-numeric:tabular-nums; text-align:center; font-size:12px; }
.hy .rm { display:flex; flex-direction:column; min-width:0; }
.hy .rm b { font-weight:500; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .rm small, .hy .preset small { font-size:12px; color:var(--t2); }
.hy .ra { display:flex; align-items:center; gap:2px; }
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
.hy .trow:hover { background:var(--fg-04); }
.hy .trow .th { font-weight:500; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .trow .th small { color:var(--t3); font-weight:400; margin-left:1px; }
.hy .trow .tr { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .tn { text-align:end; font-variant-numeric:tabular-nums; }
.hy .muted { color:var(--t2); }
.hy .logs .tbody { font-family:"Cascadia Mono",Consolas,ui-monospace,Menlo,monospace; font-size:12px; padding:6px 8px; }
.hy .lrow { font-weight:400; display:grid; grid-template-columns:64px 64px 40px minmax(0,1fr); gap:12px; align-items:center; padding:0 12px; border-radius:8px; }
:root[lang=ru] .hy .lrow { grid-template-columns:64px 112px 82px minmax(0,1fr); }
:root[lang=fa] .hy .lrow { grid-template-columns:64px 64px 52px minmax(0,1fr); }
.hy .lrow .ll, .hy .lrow .ls { white-space:nowrap; }
.hy .lrow:hover { background:var(--fg-04); }
.hy .lt, .hy .ls { color:var(--t3); }
.hy .lx { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; color:var(--t1); }
.hy .newlines { position:absolute; left:50%; bottom:14px; transform:translateX(-50%); height:30px; padding:0 12px; border-radius:16px; border:0; background:var(--accent); color:var(--on-accent); font:inherit; font-size:12px; font-weight:500; display:inline-flex; align-items:center; gap:6px; cursor:pointer; box-shadow:0 6px 18px var(--sh-40); }
.hy .inline-switch { display:inline-flex; align-items:center; gap:8px; color:var(--t2); font-size:12px; cursor:pointer; }
.hy .stepper { display:inline-flex; align-items:center; gap:4px; border-radius:8px; background:var(--fg-06); box-shadow:inset 0 0 0 1px var(--line); padding:2px; }
.hy .stepper output { min-width:48px; text-align:center; font-variant-numeric:tabular-nums; font-weight:500; }
.hy .stepper output small { color:var(--t2); font-weight:400; }
.hy .kv.keys span:first-child { display:flex; gap:4px; color:var(--t1); }
.hy .kv.keys span:last-child { color:var(--t2); white-space:normal; text-align:end; }
.hy .prose { padding:12px 14px; color:var(--t2); }
.hy .prose p { margin:0; max-width:68ch; }
.hy .stack.narrow .kv { grid-template-columns:200px minmax(0,1fr); }
.hy .ports .kv { grid-template-columns:64px minmax(0,1fr); }
.hy .ports .kv span:last-child { overflow:visible; }
.hy .rule-act { color:var(--t1); font-weight:500; margin-right:6px; }
.hy .rule-act::after { content:"·"; margin-left:6px; color:var(--t3); }
.hy .pg .gh { font-size:12px; font-weight:500; color:var(--t2); margin:0 2px 6px; }
.hy-menu { background:var(--md-surface-container) !important; color:var(--t1) !important; border:0; box-shadow:0 12px 32px var(--sh-50), inset 0 0 0 1px var(--fg-10) !important; font-family:var(--ui); font-size:13px; min-width:200px; }
.hy-menu [data-slot=dropdown-menu-item] { gap:8px; border-radius:8px; }
.hy-menu [data-slot=dropdown-menu-item][data-highlighted] { background:var(--fg-10); color:var(--t-strong); }
.hy-menu [data-slot=dropdown-menu-separator] { background:var(--fg-10); }


.hy .cm { margin-top:12px; padding:14px 6px 2px; border-top:1px solid var(--hair); display:flex; flex-direction:column; gap:10px; }
.hy .cm-head { display:flex; align-items:center; gap:8px; }
.hy .cm-title { font-size:16px; line-height:20px; font-weight:600; letter-spacing:-.1px; }
.hy .cm-time { margin-left:auto; font:500 12px/16px "Cascadia Mono",Consolas,ui-monospace,Menlo,monospace; color:var(--t3); font-variant-numeric:tabular-nums; }
.hy .glyph { flex:none; }
.hy .glyph.off { color:var(--t3); }
.hy .glyph.on { color:var(--go); }
.hy .glyph.busy { color:var(--busy); animation:hy-spin .9s linear infinite; }
@keyframes hy-spin { to { transform:rotate(360deg) } }
.hy .route { list-style:none; margin:0 0 0 4px; padding:0 0 0 18px; position:relative; display:flex; flex-direction:column; gap:9px; }
.hy .route::before { content:""; position:absolute; left:3px; top:9px; bottom:9px; width:2px; border-radius:1px; background:repeating-linear-gradient(to bottom, var(--off) 0 4px, transparent 4px 8px); }
.hy .route.connecting::before { background:repeating-linear-gradient(to bottom, var(--busy) 0 4px, transparent 4px 8px); background-size:2px 8px; animation:hy-flow .6s linear infinite; }
.hy .route.on::before { background:var(--go); }
@keyframes hy-flow { to { background-position:0 8px } }
.hy .route li { position:relative; display:flex; flex-direction:column; min-width:0; }
.hy .route li::before { content:""; position:absolute; left:-19px; top:5px; width:8px; height:8px; border-radius:50%; background:var(--panel); box-shadow:inset 0 0 0 2px var(--off); }
.hy .route li.srv::before { background:var(--off); }
.hy .route.connecting li.srv::before { background:var(--busy); box-shadow:inset 0 0 0 2px var(--busy); }
.hy .route.on li::before { box-shadow:inset 0 0 0 2px var(--go); }
.hy .route.on li.srv::before { background:var(--go); }
.hy .route b { font-weight:500; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .route small { font-size:12px; color:var(--t2); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .lv { margin-top:2px; padding:10px 10px 8px; border-radius:10px; background:var(--md-surface-lowest); box-shadow:inset 0 0 0 1px var(--fg-06); display:flex; flex-direction:column; gap:6px; }
.hy .lv-row { display:flex; justify-content:space-between; gap:8px; }
.hy .lv-dir { display:inline-flex; align-items:center; gap:5px; min-width:0; color:var(--t3); transition:color .3s; }
.hy .lv-dir svg { flex:none; }
.hy .lv-dir b { font-weight:600; font-size:14px; line-height:18px; font-variant-numeric:tabular-nums; color:var(--t2); white-space:nowrap; transition:color .3s; }
.hy .lv.on .lv-dir.dn.busy { color:var(--ink-t); }
.hy .lv.on .lv-dir.up.busy { color:var(--t2); }
.hy .lv.on .lv-dir b { color:var(--t1); }
.hy .lv-trace { width:100%; height:34px; display:block; overflow:visible; }
.hy .lv-trace path { fill:none; stroke-width:1.5; vector-effect:non-scaling-stroke; stroke-linejoin:round; stroke-linecap:round; }
.hy .lv-trace .dn { stroke:var(--ink-t); }
.hy .lv-trace .dn-fill { fill:var(--ink-t); opacity:.14; stroke:none; }
.hy .lv-trace .up { stroke:var(--org-t); }
.hy .lv-trace .flat { stroke:var(--fg-08); stroke-dasharray:3 4; }
.hy .lv-tot { display:flex; justify-content:space-between; gap:8px; font-size:12px; line-height:15px; color:var(--t3); font-variant-numeric:tabular-nums; }
.hy .lv-tot > span { display:inline-flex; align-items:center; gap:4px; white-space:nowrap; }
.hy .cm-btn { height:36px; width:100%; border-radius:8px; border:0; display:flex; align-items:center; justify-content:center; gap:8px; font-weight:600; cursor:pointer; transition:background-color .16s, transform .1s; }
.hy .cm-btn:active:not(:disabled) { transform:scale(.98); }
.hy .cm-btn.go { background:var(--accent); color:var(--on-accent); }
.hy .cm-btn.go:hover:not(:disabled) { background:var(--accent-hover); }
.hy .cm-btn.stop { background:var(--fg-08); color:var(--t1); }
.hy .cm-btn.stop:hover { background:var(--fg-13); }
.hy .cm-btn:disabled { opacity:.5; cursor:default; }
.hy .cm .heads { padding-top:2px; border-top:0; }


.hy .row2 { padding-bottom:0; }
.hy .tabs { display:flex; gap:22px; align-self:stretch; }
.hy .tabs button { position:relative; height:36px; padding:0 1px; border:0; background:none; cursor:pointer; color:var(--t2); font-weight:500; display:inline-flex; align-items:center; white-space:nowrap; }
.hy .tabs button:hover { color:var(--t1); }
.hy .tabs button[aria-checked="true"] { color:var(--t1); }
.hy .tabs .n { margin-inline-start:6px; font-size:12px; color:var(--t3); font-variant-numeric:tabular-nums; }
.hy .tabs .n.err { color:var(--md-error); }
.hy .tabs .ul { position:absolute; left:0; right:0; bottom:-1px; height:2px; border-radius:2px; background:var(--accent-ink); z-index:1; }
.hy .tabs button:focus-visible { outline-offset:-2px; border-radius:4px; }
.hy .body, .hy .table { border-top-color:var(--hair); }

.hy .card { background:none; box-shadow:none; border-radius:0; padding:20px 0; border-top:1px solid var(--hair); }
.hy .card-h { margin-bottom:10px; min-height:28px; }
.hy .card-h h2, .hy .gh, .hy .pg .gh { font-size:14px; line-height:20px; font-weight:600; color:var(--t1); margin:0; }
.hy .pg .gh, .hy .insp .gh { margin:0 0 6px; }
.hy .grp { background:none; box-shadow:none; border-radius:0; }
.hy .kv { min-height:40px; padding:0; }
.hy .kv + .kv { border-top:1px solid var(--hair-row); }
.hy .preset { min-height:52px; padding:10px 0; }
.hy .preset + .preset { border-top-color:var(--hair-row); }
.hy .prose { padding:0; }
.hy .stack { gap:0; }
.hy .stack.narrow > section { padding:20px 0; border-top:1px solid var(--hair); }
.hy-dlg.app-pop { width:336px; max-width:calc(100vw - 32px); padding:8px 0 !important; gap:0 !important; border-radius:12px !important; background:var(--pop) !important; box-shadow:0 18px 44px var(--sh-55), 0 0 0 1px var(--fg-09) !important; font-size:14px; line-height:20px; }
.app-pop .ap-search { display:flex; align-items:center; gap:12px; height:40px; margin:-8px 0 8px; padding-inline:18px 8px; border-bottom:1px solid var(--fg-08); color:var(--t2); }
.app-pop .ap-search svg { flex:none; }
.app-pop .ap-search input { flex:1; min-width:0; height:100%; background:none; border:0; outline:none; color:var(--md-on-surface); caret-color:var(--md-primary); font:inherit; }
.app-pop .ap-search input::placeholder { color:var(--t2); }
.app-pop .ap-clear { width:32px; height:32px; flex:none; border:0; border-radius:50%; display:grid; place-items:center; background:none; color:var(--md-on-surface-variant); cursor:pointer; transition:background-color .15s var(--md-ease); }
.app-pop .ap-clear:hover { background:color-mix(in srgb, transparent, var(--md-on-surface) 8%); color:var(--md-on-surface); }
.app-pop .ap-clear:focus-visible { outline:2px solid var(--t2); outline-offset:-2px; }
.app-pop .ap-sub { display:flex; align-items:center; justify-content:space-between; gap:8px; padding:16px 16px 8px; font-size:12px; line-height:16px; font-weight:500; color:var(--md-on-surface-variant); }
.app-pop .ap-n { font-variant-numeric:tabular-nums; color:var(--t2); direction:ltr; unicode-bidi:isolate; }
.app-pop .ap-list { list-style:none; margin:0; padding:0 8px; max-height:308px; overflow-y:auto; overscroll-behavior:contain; scroll-padding-block:4px; }
.app-pop .ap-item { display:flex; align-items:center; gap:16px; min-height:56px; padding:8px; border-radius:8px; cursor:pointer; user-select:none; transition:background-color .12s var(--md-ease); }
.app-pop .ap-item[aria-selected=true] { background:color-mix(in srgb, transparent, var(--md-on-surface) 10%); }
.app-pop .ap-item:active { background:color-mix(in srgb, transparent, var(--md-on-surface) 14%); }
.app-pop .ap-ico { width:40px; height:40px; flex:none; border-radius:12px; display:grid; place-items:center; background:var(--md-secondary-container); color:var(--md-on-secondary-container); }
.app-pop .ap-txt { flex:1; min-width:0; display:flex; flex-direction:column; }
.app-pop .ap-txt b { font-size:14px; line-height:20px; font-weight:500; color:var(--t1); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.app-pop .ap-txt small { font-size:12px; line-height:16px; color:var(--t2); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; direction:ltr; unicode-bidi:isolate; text-align:start; }
.app-pop .ap-txt mark { background:none; color:var(--md-primary); }
.app-pop .ap-enter { flex:none; color:var(--t2); opacity:0; transition:opacity .12s var(--md-ease); }
.app-pop .ap-item[aria-selected=true] .ap-enter { opacity:1; }
:root[dir=rtl] .app-pop .ap-enter { transform:scaleX(-1); }
:root[dir=rtl] .app-pop .ap-txt small { text-align:right; }
.app-pop .ap-skel { cursor:default; }
.app-pop .ap-skel .ap-ico { background:var(--fg-06); }
.app-pop .ap-skel .ap-txt { gap:8px; }
.app-pop .ap-skel i { display:block; height:10px; width:45%; border-radius:4px; background:var(--fg-07); }
.app-pop .ap-skel i + i { width:65%; height:8px; }
.app-pop .ap-skel { animation:ap-pulse 1.4s ease-in-out infinite; }
@keyframes ap-pulse { 50% { opacity:.5; } }
.app-pop .ap-empty { display:flex; flex-direction:column; align-items:center; gap:4px; padding:16px 24px 24px; text-align:center; }
.app-pop .ap-empty-ico { width:40px; height:40px; border-radius:12px; display:grid; place-items:center; margin-bottom:8px; background:var(--md-surface-highest); color:var(--md-on-surface-variant); }
.app-pop .ap-empty b { font-weight:500; color:var(--t1); overflow-wrap:anywhere; }
.app-pop .ap-empty small { font-size:12px; line-height:16px; color:var(--t2); max-width:32ch; }
.app-pop .ap-foot { margin-top:8px; padding:8px 8px 0; border-top:1px solid var(--fg-08); }
.app-pop .ap-browse { width:100%; height:48px; display:flex; align-items:center; gap:16px; padding-inline:18px 16px; border:0; border-radius:8px; background:none; color:var(--md-primary); font:inherit; font-weight:500; cursor:pointer; transition:background-color .12s var(--md-ease); }
.app-pop .ap-browse:hover { background:color-mix(in srgb, transparent, var(--md-primary) 8%); }
.app-pop .ap-browse:active { background:color-mix(in srgb, transparent, var(--md-primary) 12%); }
.app-pop .ap-browse:focus-visible { outline:2px solid var(--t2); outline-offset:-2px; }
.hy .rules li + li, .hy .toplist li + li { border-top-color:var(--hair-row); }
.hy .insp { gap:20px; }
.hy .insp .grp { margin-top:2px; }

.hy .ov { column-gap:40px; row-gap:0; gap:0 40px; }
.hy .ov .card { padding:20px 0 24px; }
.hy .hero, .hy .hero.on { background:none; box-shadow:none; padding:4px 0 24px; border-top:0; }
.hy .hero-top { gap:10px; }
.hy .hero-title { font-size:22px; line-height:28px; font-weight:600; letter-spacing:-.3px; }
.hy .hroute { list-style:none; margin:20px 0 0; padding:0; display:grid; grid-template-columns:repeat(3, minmax(0,1fr)); }
.hy .hroute li { position:relative; padding:18px 12px 0 0; display:flex; flex-direction:column; min-width:0; }
.hy .hroute li::before { content:""; position:absolute; left:0; top:0; width:10px; height:10px; border-radius:50%; background:var(--panel); box-shadow:inset 0 0 0 2px var(--off); z-index:1; }
.hy .hroute li:nth-child(2)::before { background:var(--off); }
.hy .hroute li:not(:last-child)::after { content:""; position:absolute; left:16px; right:6px; top:4px; height:2px; border-radius:1px; background:repeating-linear-gradient(to right, var(--off) 0 5px, transparent 5px 10px); }
.hy .hroute.connecting li:not(:last-child)::after { background:repeating-linear-gradient(to right, var(--busy) 0 5px, transparent 5px 10px); background-size:10px 2px; animation:hy-hflow .6s linear infinite; }
@keyframes hy-hflow { to { background-position:10px 0 } }
.hy .hroute.on li:not(:last-child)::after { background:var(--go); }
.hy .hroute.on li::before { box-shadow:inset 0 0 0 2px var(--go); }
.hy .hroute.on li:nth-child(2)::before { background:var(--go); }
.hy .hroute.connecting li:nth-child(2)::before { background:var(--busy); box-shadow:inset 0 0 0 2px var(--busy); }
.hy .hroute b { font-weight:600; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .hroute small { font-size:12px; color:var(--t2); }
.hy .modes { margin-top:20px; padding-top:16px; border-top-color:var(--hair-row); }
.hy .bignums { display:grid; grid-template-columns:repeat(4, minmax(0,1fr)); gap:12px; }
.hy .bignums b { display:block; font-size:28px; line-height:32px; font-weight:600; letter-spacing:-.5px; font-variant-numeric:tabular-nums; }
.hy .bignums span { font-size:12px; color:var(--t2); }
.hy .meter { margin-top:14px; height:6px; border-radius:3px; }
.hy .stats b { font-size:22px; line-height:28px; letter-spacing:-.3px; }


.hy .cm.compact { gap:8px; padding-bottom:6px; }
.hy .cm-btn.busy { background:var(--md-surface-container); color:var(--t-soft); opacity:1; }
.hy .cm-btn.busy .glyph { color:var(--t-soft); }
.hy .cw-row { display:flex; align-items:center; gap:8px; min-height:32px; padding:0 8px; border-radius:8px; background:var(--amb-08); font-size:13px; color:var(--t1); }
.hy .cw-row svg { color:var(--md-warning); flex:none; }
.hy .cw-row { flex:none; }
.hy .cw-row span { flex:1; min-width:0; padding-block:4px; line-height:18px; display:-webkit-box; -webkit-box-orient:vertical; -webkit-line-clamp:2; overflow:hidden; overflow-wrap:anywhere; }
.hy .cw-more { border:0; background:none; padding:2px 0; color:var(--accent-ink); font-size:12px; font-weight:500; cursor:pointer; }
.hy .cw-more:hover { text-decoration:underline; }
.hy .new-ip { position:absolute; inset-inline-end:0; top:-1px; }
.hy .new-ip:disabled { color:var(--t3); text-decoration:none; cursor:default; }
.cw-pop p { margin:6px 0 0; font-size:12.5px; line-height:18px; color:var(--t2); text-wrap:pretty; }
.cw-pop > div + div { padding-top:12px; border-top:1px solid var(--line); }
.hy .glyph.blocked { color:var(--md-warning); }
.hy .cm-block, .hy .hero-block { margin:0; padding:8px 10px; border-radius:8px; background:var(--amb-08); font-size:12px; line-height:17px; color:var(--t1); }
.hy .hero-block { margin-top:12px; font-size:13px; line-height:19px; max-width:72ch; }
.hy .hero-speed { display:flex; align-items:center; flex-wrap:wrap; gap:6px 12px; margin-top:14px; padding-top:12px; border-top:1px solid var(--hair-row); }
.hy .hero-speed .hs-k { font-size:12px; color:var(--t2); }
.hy .hero-speed .hs-v { font-weight:500; font-variant-numeric:tabular-nums; }
.hy .hero-speed small { font-size:12px; color:var(--t3); }
.hy .hero-speed .btn { margin-inline-start:auto; }
.hy .speed-btn { margin-top:8px; }
:root[dir=rtl] .hy .spd, :root[dir=rtl] .hy .hero-speed .hs-v { direction:ltr; unicode-bidi:isolate; }
.hy .cm-btns { display:flex; gap:8px; }
.hy .hero.blocked .hero-top { flex-wrap:wrap; row-gap:10px; }
.hy .cm-btns .cm-btn { flex:1; min-width:0; }
.hy .cta.cta2 { height:34px; margin-top:-6px; background:var(--fg-06); color:var(--t1); font-weight:500; font-size:13px; }
.hy .cta.cta2:hover:not([aria-disabled="true"]) { background:var(--fg-10); }
.hy .cta.cta2[aria-disabled="true"] { opacity:.5; cursor:default; }
.hy .resort-at { display:flex; justify-content:flex-end; white-space:nowrap; }
.hy .thead .resort { flex:none; margin-inline:0; height:22px; padding:0 8px; border:0; border-radius:999px; background:var(--ink-16); color:var(--ink-t); font-size:12px; font-weight:600; cursor:pointer; }
.hy .new-pill { position:sticky; bottom:8px; z-index:3; display:block; margin:10px auto 0; height:28px; padding:0 12px; border:0; border-radius:999px; background:var(--accent); color:var(--on-accent); font-size:12px; font-weight:600; cursor:pointer; box-shadow:0 2px 8px var(--sh-45); }
.hy .ov { align-items:start; }
.hy .ov-side { grid-column:2; grid-row:2 / span 2; min-width:0; }
.hy.lost .row .row-btn.live, .hy.lost .row.active .row-btn.live { background:var(--fg-08) !important; color:var(--t2); }
.hy .all-failed { display:flex; flex-wrap:wrap; align-items:center; gap:8px 12px; margin:0 20px 8px; padding:10px 12px; border-radius:10px; background:var(--amb-10); box-shadow:inset 0 0 0 1px var(--amb-30); color:var(--t1); font-size:13px; line-height:18px; }
.hy .all-failed > svg { flex:none; color:var(--banner-t); }
.hy .all-failed > span { flex:1 1 260px; min-width:0; }
.hy .all-failed b { font-weight:600; }
.hy .af-acts { display:flex; flex-wrap:wrap; gap:8px; }
.hy .hero-time { font:500 13px/18px "Cascadia Mono",Consolas,ui-monospace,Menlo,monospace; color:var(--t3); font-variant-numeric:tabular-nums; margin-left:4px; }
.hy .hroute { max-width:720px; }
.hy .hroute li:not(:last-child)::after { height:3px; top:3.5px; }
.hy .empty.left { align-items:flex-start; text-align:start; padding:16px 20px; }
.hy [data-sonner-toaster][data-sonner-theme] { --normal-bg:var(--toast-bg); --normal-border:var(--fg-10); --normal-text:var(--t1); }
.hy [data-sonner-toast][data-type=success] [data-icon] { color:var(--go-t); }
.hy [data-sonner-toast][data-type=error] [data-icon] { color:var(--md-error); }
.hy [data-sonner-toast][data-type=warning] [data-icon] { color:var(--md-warning); }
.hy [data-sonner-toast][data-type=info] [data-icon] { color:var(--ink-t); }

.hy { box-sizing:border-box; height:100vh; height:100dvh; min-height:0; overflow:hidden; }
.hy .side { overflow:hidden; }
.hy .side nav { flex:1 0 auto; min-height:214px; height:0; overflow:hidden; }
.hy .side .cm { flex:0 1 auto; min-height:0; }
/* The mode and the main button never scroll away: in a short window only what's above them does. */
.hy .side .cm > * { flex:none; }
.hy .side .cm > .cm-in { flex:0 1 auto; min-height:0; overflow-y:auto; }
.hy .cm-in { display:flex; flex-direction:column; gap:inherit; }
.hy .cm-in > * { flex:none; }
.hy .cm-in[data-after] { mask-image:linear-gradient(var(--t1) calc(100% - 16px), transparent); }
.hy .main { min-height:0; }
.hy .pg:not(.flat) > * { width:100%; max-width:1440px; margin-right:auto; }
.hy .pg:not(.flat) > .bar { padding-left:20px; padding-right:20px; }
@media (min-width: 1600px) {
  .hy .insp { width:380px; }
  .hy .cols { grid-template-columns:44px minmax(0,1.6fr) minmax(200px,1fr) 110px 120px; }
}
@media (max-width: 1180px) {
  .hy .insp { width:288px; padding:16px; }
  .hy .cols { grid-template-columns:44px minmax(0,1fr) 150px 76px 104px; }
}
@media (max-width: 1060px) {
  .hy .cols { grid-template-columns:44px minmax(0,1fr) 76px 100px; }
  .hy .thead.cols > :nth-child(3), .hy .row .proto { display:none; }
  .hy .bar .search { width:180px; }
  .hy .ov { grid-template-columns:minmax(0,1fr) minmax(0,1fr); gap:0 28px; }
  .hy .modes { grid-template-columns:1fr 1fr; }
}
@media (max-height: 895px) {
  .hy .side .cm .lv { padding:8px 10px; gap:5px; }
  .hy .side .cm .lv-trace { height:24px; }
  .hy .side .cm .lv-tot, .hy .side .route li:last-child > small { display:none; }
}
@media (max-height: 680px) {
  .hy .side .cm .lv-trace { display:none; }
}
@media (max-height: 625px) {
  .hy .side .cm .lv { display:none; }
}
@media (max-height: 760px) {
  .hy .cm.blocked .route small { display:none; }
}
@media (max-height: 680px) {
  .hy .cm.blocked .route { display:none; }
  .hy .cm.blocked .cw-row span { -webkit-line-clamp:1; padding-block:0; }
}
@media (max-height: 625px) {
  .hy .cw-row span { -webkit-line-clamp:1; padding-block:0; }
}
@media (max-height: 700px) {
  .hy .route { gap:6px; }
  .hy .route small { display:none; }
  .hy .cm { margin-top:8px; padding-top:10px; gap:8px; }
  .hy .side:not(.rail) .cm { margin-top:6px; padding-top:8px; gap:7px; }
  .hy .brand { padding-bottom:8px; }
  .hy .bar { padding-top:14px; }
}

.hy { text-wrap:pretty; overflow-wrap:break-word; hyphens:manual; font-kerning:normal; text-rendering:optimizeLegibility; }
.hy h1, .hy h2, .hy h3, .hy .hero-title, .hy .cm-title, .hy .ih h2 { text-wrap:balance; }
.hy p, .hy small, .hy .card-empty, .hy .sub, .hy .prose { text-wrap:pretty; }
.hy .card-empty, .hy .prose p, .hy .preset small, .hy .rm small { max-width:68ch; }
.hy .ih h2 { overflow-wrap:anywhere; }
.hy .ih { align-items:flex-start; }
.hy .ih-sub { display:flex; align-items:center; gap:8px; margin-top:4px; min-width:0; }
.hy .ih-sub .pill { justify-self:auto; flex:none; }
.hy .ih-sub .sb { min-width:0; }
.hy-dlg, .hy-menu { text-wrap:pretty; overflow-wrap:break-word; }

.hy .set .bar { border-bottom:1px solid var(--hair); }
.hy .slider { display:flex; align-items:center; gap:12px; flex:none; }
.hy .slider output { min-width:40px; text-align:end; font-weight:600; font-variant-numeric:tabular-nums; }
.hy .slider input { -webkit-appearance:none; appearance:none; width:220px; height:20px; background:transparent; cursor:pointer; }
.hy .slider input::-webkit-slider-thumb { -webkit-appearance:none; width:16px; height:16px; margin-top:-6px; border-radius:50%; background:var(--knob); box-shadow:0 1px 3px var(--sh-50); transition:transform .12s; }
:root[data-theme=light] .hy .slider input::-webkit-slider-thumb { background:var(--accent-ink); }
.hy .slider input:active::-webkit-slider-thumb { transform:scale(1.15); }
.hy .slider input:focus-visible { outline:2px solid var(--t2); outline-offset:4px; border-radius:4px; }
.hy .slider input:disabled { opacity:.5; cursor:default; }
.hy .hk-set { display:flex; align-items:center; gap:8px; flex:none; }
.hy .hk-field { min-width:148px; height:32px; padding:0 10px; border:0; border-radius:8px; display:inline-flex; align-items:center; justify-content:center; font:inherit; color:var(--t1); background:var(--fg-05); box-shadow:inset 0 0 0 1px var(--line2); cursor:pointer; transition:background-color .15s; }
.hy .hk-field:hover { background:var(--fg-08); }
.hy .hk-field.rec { box-shadow:inset 0 0 0 2px var(--accent); }
.hy .hk-hint { color:var(--t2); font-size:12px; }
.hy .hk-keys { display:inline-flex; gap:4px; direction:ltr; }
@media (max-width: 1180px) {
  .hy .slider input { width:160px; }
}
@media (max-width: 1060px) {
}

.hy .glyph.off { color:var(--t2); }
.hy .route.off::before { background:var(--rest); }
.hy .route.off li::before { background:var(--rest-node); box-shadow:none; }
.hy .route.off li.srv::before { background:var(--t-soft); box-shadow:0 0 0 3px var(--panel), 0 0 0 4px var(--rest); }
.hy .hroute.off li:not(:last-child)::after { background:var(--rest); }
.hy .hroute.off li::before { background:var(--rest-node); box-shadow:none; }
.hy .hroute.off li:nth-child(2)::before { background:var(--t-soft); box-shadow:0 0 0 3px var(--panel), 0 0 0 4px var(--rest); }
.hy .route li::before, .hy .hroute li::before, .hy .route::before, .hy .hroute li::after { transition:background-color .25s ease, box-shadow .25s ease; }

.hy ::-webkit-scrollbar, .hy-dlg ::-webkit-scrollbar, .hy-menu ::-webkit-scrollbar { width:12px; height:12px; }
.hy ::-webkit-scrollbar-track, .hy ::-webkit-scrollbar-corner, .hy-dlg ::-webkit-scrollbar-track { background:transparent; }
.hy ::-webkit-scrollbar-button, .hy-dlg ::-webkit-scrollbar-button { display:none; width:0; height:0; }
.hy ::-webkit-scrollbar-thumb, .hy-dlg ::-webkit-scrollbar-thumb, .hy-menu ::-webkit-scrollbar-thumb { min-height:40px; border-radius:8px; border:3px solid transparent; background-clip:padding-box; background-color:var(--fg-07); transition:background-color .2s; }
.hy :hover::-webkit-scrollbar-thumb, .hy-dlg :hover::-webkit-scrollbar-thumb { background-color:var(--fg-16); }
.hy ::-webkit-scrollbar-thumb:hover, .hy-dlg ::-webkit-scrollbar-thumb:hover { background-color:var(--fg-28); }
.hy ::-webkit-scrollbar-thumb:active { background-color:var(--fg-36); }

.hy .glyph { display:block; }
.hy .hroute li:not(:last-child)::after { left:5px; right:-5px; }
.hy .hroute li::before { z-index:1; }

/* Vertical route: one segment per gap, node centre to node centre, so it ends exactly at Internet. */
.hy .route::before { display:none; }
.hy .route li:not(:last-child)::after { content:""; position:absolute; left:-16px; top:9px; bottom:-18px; width:2px; border-radius:1px; background:var(--rest); transition:background-color .25s ease; }
.hy .route.on li:not(:last-child)::after { background:var(--go); }
.hy .route.connecting li:not(:last-child)::after { background:repeating-linear-gradient(to bottom, var(--busy) 0 4px, transparent 4px 8px); background-size:2px 8px; animation:hy-flow .6s linear infinite; }
.hy .route li::before { z-index:1; }
@media (max-height: 700px) { .hy .route li:not(:last-child)::after { bottom:-15px; } }
.hy .cm-head .glyph { margin-top:1px; }
.hy .hero-top .glyph { margin-top:3px; }

.hy .route li::before, .hy .route li.srv::before, .hy .route.off li.srv::before, .hy .route.on li::before, .hy .route.on li.srv::before, .hy .route.connecting li.srv::before,
.hy .hroute li::before, .hy .hroute li:nth-child(2)::before, .hy .hroute.off li:nth-child(2)::before, .hy .hroute.on li::before, .hy .hroute.on li:nth-child(2)::before, .hy .hroute.connecting li:nth-child(2)::before { box-shadow:none; background:var(--rest-node); }
.hy .route.on li::before, .hy .route.on li.srv::before, .hy .hroute.on li::before, .hy .hroute.on li:nth-child(2)::before { background:var(--go); }
.hy .route.connecting li::before, .hy .route.connecting li.srv::before, .hy .hroute.connecting li::before, .hy .hroute.connecting li:nth-child(2)::before { background:var(--busy); }

.hy .spark { position:relative; margin-top:12px; }
.hy .spark svg { display:block; width:100%; height:100%; overflow:visible; cursor:crosshair; }
.hy .spark-tip { position:absolute; top:-6px; transform:translate(-50%,-100%); padding:4px 8px; border-radius:8px; background:var(--md-surface-container); box-shadow:0 4px 12px var(--sh-40), inset 0 0 0 1px var(--fg-10); font-size:12px; white-space:nowrap; pointer-events:none; display:flex; gap:8px; }
.hy .spark-tip span { color:var(--t2); }

.hy .cmdk-btn { display:flex; align-items:center; gap:8px; height:32px; margin:0 0 10px; padding-block:0; padding-inline:10px 8px; border:0; border-radius:8px; background:var(--fg-05); box-shadow:inset 0 0 0 1px var(--hair); color:var(--t2); cursor:pointer; text-align:start; transition:background-color .16s, color .16s; }
.hy .cmdk-btn:hover { background:var(--fg-08); color:var(--t1); }
.hy .cmdk-btn span { flex:1; min-width:0; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.tip-key { opacity:.7; white-space:nowrap; margin-inline-start:6px; }

/* The tags give way first, so a name keeps at least 150px. */
.hy .cols { grid-template-columns:104px minmax(150px,1fr) minmax(0,236px) 116px; column-gap:12px; }
.hy .thead.cols { padding:0 18px; }
.hy .thead.cols > span:first-child { justify-self:start; }
.hy .thead button { justify-self:start; }
.hy .row { height:52px; padding:0 12px; border-radius:10px; }
.hy .row .sel, .hy .list:not(:focus-within) .row .sel { background:var(--fg-07); box-shadow:inset 2px 0 0 var(--accent-ink); border-radius:10px; }
.hy .list:focus-within .row .sel { background:var(--ink-12); }
.hy .row.active, .hy .row.active .sb { color:inherit; }
.hy .row.is-live .who b .nm-t { color:var(--t1); }
.hy .sig { display:flex; align-items:center; gap:8px; min-width:0; }
.hy .sig .ms { font-variant-numeric:tabular-nums; font-weight:500; white-space:nowrap; }
.hy .sig .ms.untested, .hy .sig .ms.unsupported { color:var(--t2); font-weight:400; font-size:12px; }
.hy .sig .ms.failed { color:var(--md-error); font-size:12px; }
.hy .sig .ms.slow { color:var(--md-warning); }
:is(.hy, .hy-menu) .signal { flex:none; }
:is(.hy, .hy-menu) .signal rect { fill:var(--fg-14); transition:fill .2s; }
:is(.hy, .hy-menu) .signal.good rect.on { fill:var(--go); }
:is(.hy, .hy-menu) .signal.fair rect.on { fill:var(--fair); }
:is(.hy, .hy-menu) .signal.slow rect.on { fill:var(--md-warning); }
:is(.hy, .hy-menu) .signal.bad { color:var(--md-error); }
:is(.hy, .hy-menu) .signal.busy rect { animation:hy-bars 1s ease-in-out infinite; }
:is(.hy, .hy-menu) .signal.busy rect:nth-child(2) { animation-delay:.12s; } :is(.hy, .hy-menu) .signal.busy rect:nth-child(3) { animation-delay:.24s; } :is(.hy, .hy-menu) .signal.busy rect:nth-child(4) { animation-delay:.36s; }
@keyframes hy-bars { 0%, 100% { fill:var(--fg-14); } 50% { fill:var(--busy); } }
.hy .who { display:flex; flex-direction:column; min-width:0; }
.hy .who b { display:flex; align-items:center; gap:8px; font-weight:500; min-width:0; }
.hy .who .nm-t { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .who small { font-size:12px; color:var(--t2); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
/* Tags that don't fit wrap to a second line, which is cut off, so none shows in part. */
.hy .tags { display:flex; flex-wrap:wrap; gap:4px; height:18px; min-width:0; overflow:hidden; }
.hy .tags i { font-style:normal; font-size:12px; font-weight:500; line-height:18px; padding:0 6px; border-radius:8px; background:var(--fg-06); color:var(--t2); white-space:nowrap; letter-spacing:.01em; }
.hy .row.active :is(.tags i, .ms.untested) { color:var(--t1); }
.auth-form input::placeholder, .warp-form input::placeholder { color:var(--ph); opacity:1; }
.hy .act { display:flex; justify-content:flex-end; }
.hy .row-btn { height:28px; min-width:88px; padding:0 12px; border:0; border-radius:8px; background:var(--accent); color:var(--on-accent); font-weight:600; font-size:12px; cursor:pointer; opacity:0; transform:translateX(4px); transition:opacity .12s, transform .12s, background-color .16s; }
.hy .row:hover .row-btn, .hy .list:focus-visible .row.active .row-btn, .hy .row-btn.live { opacity:1; transform:none; }
.hy .row-btn:hover:not(:disabled) { background:var(--accent-hover); }
.hy .row-btn:disabled { opacity:.5 !important; cursor:default; }
.hy .row-btn.live { background:var(--gr-14); color:var(--go-t); }
.hy .row-btn.live .off-text { display:none; }
.hy .row-btn.live:hover { background:var(--md-surface-container); color:var(--t1); }
.hy .row-btn.live:hover .on-text { display:none; } .hy .row-btn.live:hover .off-text { display:inline; }
/* With the speed column, it sits second, after the delay. */
.hy .cols.with-speed { grid-template-columns:104px 72px minmax(150px,1fr) minmax(0,236px) 116px; }
.hy .spdc { min-width:0; }
.hy .spd { font-variant-numeric:tabular-nums; font-weight:500; white-space:nowrap; }
.hy .spd.none { color:var(--t3); font-weight:400; font-size:12px; }
.hy .spd.busy { color:var(--ink-t); font-weight:400; font-size:12px; }
@media (min-width: 1600px) { .hy .cols { grid-template-columns:112px minmax(0,1.4fr) minmax(260px,1fr) 124px; } .hy .cols.with-speed { grid-template-columns:112px 92px minmax(0,1.4fr) minmax(260px,1fr) 124px; } }
@media (max-width: 1180px) { .hy .cols { grid-template-columns:104px minmax(150px,1fr) minmax(0,168px) 104px; } .hy .cols.with-speed { grid-template-columns:104px 72px minmax(150px,1fr) minmax(0,140px) 104px; } }
/* The narrowest layout. It holds down to the 960px window minimum in tauri.conf.json, so keep the two in step. */
@media (max-width: 1060px) {
  .hy .cols { grid-template-columns:104px minmax(150px,1fr) 100px; }
  .hy .thead.cols > :nth-child(3), .hy .row .tags { display:none; }
  .hy .cols.with-speed { grid-template-columns:104px 72px minmax(150px,1fr) 100px; }
  .hy .thead.cols.with-speed > :nth-child(3) { display:revert; }
  .hy .thead.cols.with-speed > :nth-child(4) { display:none; }
  .hy .row-btn { min-width:80px; }
}


.hy .field, .hy .search { height:34px; border-radius:8px; background:var(--md-surface-lowest); box-shadow:inset 0 0 0 1px var(--fg-08), inset 0 1px 2px var(--sh-35); transition:box-shadow .16s; }
.hy .field:hover, .hy .search:hover { box-shadow:inset 0 0 0 1px var(--fg-14), inset 0 1px 2px var(--sh-35); }
.hy .field input::placeholder, .hy .search input::placeholder { color:var(--ph); }
.hy .field.labeled { flex-direction:column; align-items:stretch; justify-content:center; gap:0; height:52px; padding:6px 12px 4px; }
.hy .field.labeled .fl { font-size:12px; line-height:16px; color:var(--md-on-surface-variant); }
.hy .field.labeled:focus-within .fl { color:var(--t1); }
.hy .field.labeled input { font-size:14px; line-height:20px; }
.hy .field-clear { width:20px; height:20px; border:0; border-radius:50%; display:grid; place-items:center; background:var(--fg-10); color:var(--t2); cursor:pointer; flex:none; }
.hy .field-clear:hover { background:var(--fg-18); color:var(--t1); }
.hy-dlg textarea { background:var(--md-surface-lowest) !important; box-shadow:inset 0 0 0 1px var(--fg-08), inset 0 1px 2px var(--sh-35) !important; }

.hy .btn.wrap { height:auto; min-height:32px; padding-block:6px; white-space:normal; text-align:start; max-width:100%; }

.hy .endpoints { display:flex; flex-direction:column; gap:8px; }
.hy .endpoint { display:flex; align-items:center; gap:12px; padding:8px 8px 8px 12px; border-radius:10px; background:var(--md-surface-lowest); box-shadow:inset 0 0 0 1px var(--fg-07); }
.hy .ep-proto { font-size:12px; font-weight:600; letter-spacing:.02em; padding:2px 7px; border-radius:8px; background:var(--ink-14); color:var(--ink-t); min-width:56px; text-align:center; }
.hy .endpoint code { flex:1; min-width:0; font:500 13px/18px "Cascadia Mono",Consolas,ui-monospace,Menlo,monospace; color:var(--t1); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .endpoint.idle .ep-proto { background:var(--fg-07); color:var(--t2); }
.hy .endpoint.idle code { color:var(--t3); font-family:inherit; font-weight:400; font-size:12px; }

.hy .row.active .row-btn.live { background:var(--gr-14) !important; color:var(--go-t); }
.hy .row.active .row-btn.live:hover { background:var(--md-surface-container) !important; color:var(--t1); }
.hy .row.active .live:not(.row-btn) { background:var(--gr-16) !important; color:var(--go-t) !important; }
:is(.hy, .hy-menu) .sigtile svg { transform:scale(1.35); }

/* Right-to-left: flex and grid mirror on their own. These are the physical offsets. */
:root[dir=rtl] .hy, :root[dir=rtl] .hy-dlg, :root[dir=rtl] .hy-menu, :root[dir=rtl] .hy-cmd { font-family:"TunRay Flags","Vazirmatn Variable",var(--ui); }
:root[dir=rtl] .hy .route { margin:0 4px 0 0; padding:0 18px 0 0; }
:root[dir=rtl] .hy .route li::before { left:auto; right:-19px; }
:root[dir=rtl] .hy .route li:not(:last-child)::after { left:auto; right:-16px; }
:root[dir=rtl] .hy .hroute li { padding:18px 0 0 12px; }
:root[dir=rtl] .hy .hroute li::before { left:auto; right:0; }
:root[dir=rtl] .hy .hroute li:not(:last-child)::after { left:-5px; right:5px; }
:root[dir=rtl] .hy .row .sel, :root[dir=rtl] .hy .list:not(:focus-within) .row .sel { box-shadow:inset -2px 0 0 var(--accent-ink); }
:root[dir=rtl] .hy .nav.sub { padding-left:10px; padding-right:30px; }
:root[dir=rtl] .hy .cnt, :root[dir=rtl] .hy .cm-time, :root[dir=rtl] .hy .card-h .card-note, :root[dir=rtl] .hy .legend li b { margin-left:0; margin-right:auto; }
:root[dir=rtl] .hy .hero-time { margin-left:0; margin-right:4px; }
:root[dir=rtl] .hy .ip-copy bdi, :root[dir=rtl] .hy .kv span:last-child, :root[dir=rtl] .hy .tn, :root[dir=rtl] .hy .toplist .tc, :root[dir=rtl] .hy .slider output { text-align:left; }
:root[dir=rtl] .hy .ms { text-align:left; }
:root[dir=rtl] .hy .btn.link svg, :root[dir=rtl] .hy .cw-row + * svg.lucide-arrow-right { transform:scaleX(-1); }
:root[dir=rtl] .hy .tile-mark { right:auto; left:12px; }
:root[dir=rtl] .hy .row-btn { transform:translateX(-4px); }
:root[dir=rtl] .hy .row:hover .row-btn, :root[dir=rtl] .hy .list:focus-visible .row.active .row-btn, :root[dir=rtl] .hy .row-btn.live { transform:none; }
:root[dir=rtl] .hy .thead button, :root[dir=rtl] .hy .thead.cols > span:first-child { justify-self:start; }
:root[dir=rtl] .hy .rule-act { margin-right:0; margin-left:6px; }
:root[dir=rtl] .hy .rule-act::after { margin-left:0; margin-right:6px; }
:root[dir=rtl] .hy .endpoint { padding:8px 12px 8px 8px; }
/* Addresses, ports and code stay left-to-right inside right-to-left text. */
:root[dir=rtl] .hy-dlg code, :root[dir=rtl] .hy-dlg kbd, :root[dir=rtl] .hy-menu kbd, :root[dir=rtl] .hy code, :root[dir=rtl] .hy .mono, :root[dir=rtl] .hy .field input[spellcheck=false], :root[dir=rtl] .hy .lx, :root[dir=rtl] .hy .sig .ms, :root[dir=rtl] .hy .tags i, :root[dir=rtl] .hy kbd, :root[dir=rtl] .hy .cm-time, :root[dir=rtl] .hy .hero-time { direction:ltr; unicode-bidi:isolate; }
:root[dir=rtl] .hy .logs .tbody { direction:ltr; }

.hy-dlg .dlg-hint { font-size:12px; color:var(--t3); }
.hy-dlg .apps { border-top:1px solid var(--fg-08); padding-top:12px; display:flex; flex-direction:column; gap:8px; }
.hy-dlg .apps-h { font-size:13px; font-weight:600; }
.hy-dlg .apps-empty { display:flex; align-items:center; gap:8px; font-size:12px; color:var(--t3); padding:4px 0; }
.hy-dlg .apps-list { list-style:none; margin:0; padding:0; display:flex; flex-direction:column; }
.hy-dlg .apps-list li { display:flex; align-items:center; gap:10px; min-height:44px; }
.hy-dlg .apps-list li + li { border-top:1px solid var(--fg-05); }
.hy-dlg .apps-list li > svg { color:var(--ink-t); flex:none; }
.hy-dlg .apps-who { display:flex; flex-direction:column; min-width:0; flex:1; }
.hy-dlg .apps-who b { font-weight:500; }
.hy-dlg .apps-who small { font-size:12px; color:var(--t3); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy-dlg > * { min-width:0; }
.hy-dlg .apps-who small.note { white-space:normal; line-height:16px; }
.hy-dlg.dropping:not(.add-dlg) { box-shadow:0 24px 60px var(--sh-50), inset 0 0 0 2px var(--accent-ink); }
.hy-dlg .apps-none { font-size:12px; color:var(--t3); white-space:nowrap; }
.hy-dlg .btn.small { height:28px; padding:0 12px; font-size:12px; }

.hy .list { padding:0; }
.hy .row { border-radius:0; padding:0 18px; }
.hy .row::after { content:""; position:absolute; inset-inline:18px; bottom:0; height:1px; background:var(--fg-055); pointer-events:none; }
.hy .row .bgh { border-radius:0; background:var(--fg-03); transition:opacity .08s; }
.hy .row.active { background:var(--fg-055); }
.hy .list:focus-within .row.active { background:var(--ink-11); }
.hy .row.active .bgh { opacity:0 !important; }
.hy .row.active::after, .hy .row:has(+ .row.active)::after { opacity:0; }
.hy .row.active .who b .nm-t { color:var(--t1); }
.hy .list:focus-visible .row.active { box-shadow:inset 0 0 0 2px var(--t2); }
.hy .row-btn { transition:opacity .08s, background-color .12s; transform:none !important; }

.hy .sub-who { display:flex; flex-direction:column; flex:1; min-width:0; }
.hy .sub-who b { font-weight:500; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .sub-who small { font-size:12px; color:var(--t2); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .sub-who small.warn { display:block; padding:0; border-radius:0; background:none; box-shadow:none; color:var(--md-warning); }
.hy .sub-rename { height:26px; margin:-3px 0 1px; padding:0 8px; border:0; border-radius:8px; background:var(--md-surface-lowest); box-shadow:inset 0 0 0 1px var(--accent-ink); color:var(--t1); font:inherit; font-weight:500; outline:none; max-width:320px; }
.hy .sub-auto { display:inline-flex; align-items:center; gap:8px; font-size:12px; color:var(--t2); cursor:pointer; white-space:nowrap; }
.hy .subs-empty { display:flex; align-items:center; gap:12px; padding:14px 16px; border-radius:10px; background:var(--fg-03); box-shadow:inset 0 0 0 1px var(--hair); color:var(--t2); }
.hy .subs-empty > svg { color:var(--org-t); flex:none; }
.hy .subs-empty span { flex:1; min-width:0; }
.hy .field.port { width:96px; flex:none; }
.hy .num-field { display:flex; flex-direction:column; align-items:flex-end; gap:4px; flex:none; max-width:100%; }
.hy .num-field small, .hy .srow .frag-note { font-size:12px; line-height:16px; color:var(--md-error); }
.hy .field:has(input[aria-invalid]) { box-shadow:inset 0 0 0 1px var(--md-error); }
.sw-flag { width:20px; height:20px; flex:none; border-radius:50%; overflow:hidden; background:var(--fg-07); }
.sw-flag img { width:100%; height:100%; display:block; object-fit:cover; }
.sw-name { min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; unicode-bidi:isolate; }
.hy .sw-chips { display:flex; flex-wrap:wrap; align-items:center; gap:8px; }
.hy .sw-chip { display:inline-flex; align-items:center; gap:8px; height:32px; max-width:240px; padding-inline:8px 4px; border-radius:8px; background:var(--fg-06); box-shadow:inset 0 0 0 1px var(--hair); font-size:13px; }
.hy .sw-chip > svg { flex:none; color:var(--t2); }
.hy .sw-chip button { width:24px; height:24px; flex:none; display:grid; place-items:center; border:0; border-radius:6px; background:none; color:var(--t2); cursor:pointer; transition:background-color .15s, color .15s; }
.hy .sw-chip button:hover:not(:disabled) { background:var(--fg-09); color:var(--t1); }
.sw-cur { display:flex; align-items:center; gap:8px; min-width:0; }
.hy-dlg.app-pop.sw-pop { width:300px; }
.sw-item { display:flex; align-items:center; gap:12px; height:40px; padding:0 8px; border-radius:8px; cursor:pointer; user-select:none; }
.sw-item > svg:first-child { flex:none; color:var(--t2); }
.sw-item[data-at] { background:color-mix(in srgb, transparent, var(--md-on-surface) 10%); }
.sw-item .sw-name { flex:1; }
.sw-count { flex:none; font-size:12px; color:var(--t2); font-variant-numeric:tabular-nums; }
.sw-tick { flex:none; color:var(--accent-ink); opacity:0; }
.sw-item[aria-selected=true] .sw-tick { opacity:1; }
.sw-none { margin:0; padding:20px 16px; text-align:center; color:var(--t2); }
.hy .set-note.sw-warn { color:var(--md-warning); }
.hy .picker.set-pick { width:max-content; min-width:200px; max-width:280px; flex:none; }
.hy .field.port input { font-variant-numeric:tabular-nums; text-align:end; }

.hy .ih-name { display:flex; align-items:center; gap:4px; min-width:0; }
.hy .ih-name > span { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; min-width:0; }
.hy .ih-edit { width:24px; height:24px; opacity:0; transition:opacity .1s; }
.hy .ih:hover .ih-edit, .hy .ih-edit:focus-visible { opacity:1; }
.hy .ih-rename { width:100%; height:30px; padding:0 8px; margin:-2px 0 0 -8px; border:0; border-radius:8px; background:var(--md-surface-lowest); box-shadow:inset 0 0 0 1px var(--accent-ink); color:var(--t1); font:600 17px/22px inherit; font-family:inherit; outline:none; }

.hy .ih-name { align-items:flex-start; }
.hy .ih-name > span { white-space:normal; overflow:hidden; display:-webkit-box; -webkit-line-clamp:2; -webkit-box-orient:vertical; unicode-bidi:plaintext; }
.hy .who b .nm-t, .hy .sub-who b, .hy .cm .route b, .hy .cm .route small { unicode-bidi:plaintext; }

.hy .bar h1, .hy .card-h h2, .hy .gh { white-space:nowrap; }
.hy .bar > div:first-child { min-width:0; flex:0 1 auto; }

.hy .fit { display:block; min-width:0; max-width:100%; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; unicode-bidi:plaintext; }
.hy .who b { display:flex; align-items:center; gap:6px; min-width:0; }
.hy .who b .fit { flex:0 1 auto; }
.hy .ih-name .fit { flex:0 1 auto; }
.hy .cm .route b .fit { display:block; }
.hy .nav.sub .gname { flex:1; }

.hy .row.active, .hy .list:focus-within .row.active { background:linear-gradient(90deg, var(--ink-16), var(--ink-07) 55%, var(--ink-05)); }
:root[dir=rtl] .hy .row.active, :root[dir=rtl] .hy .list:focus-within .row.active { background:linear-gradient(270deg, var(--ink-16), var(--ink-07) 55%, var(--ink-05)); }
.hy .row.active::before { content:""; position:absolute; inset-block:0; inset-inline-start:0; width:3px; background:var(--accent-ink); box-shadow:0 0 12px var(--ink-55); }
.hy .row.active .who b .nm-t { color:var(--t-strong); font-weight:600; }
.hy .row.active .who small { color:var(--ink-t-soft); }
.hy .row .who small.ask { color:var(--md-error); font-weight:600; }
.hy .row.is-live[aria-selected="true"]::before { background:var(--go); box-shadow:0 0 12px var(--gr-50); }
.hy .row.is-live:not([aria-selected="true"])::before { content:""; position:absolute; inset-block:14px; inset-inline-start:0; width:3px; border-radius:0 3px 3px 0; background:var(--go); }
:root[dir=rtl] .hy .row.is-live:not([aria-selected="true"])::before { border-radius:3px 0 0 3px; }


.hy .nav-sub-wrap { position:relative; }
.hy .nav-sub-wrap .sub-glyph { color:var(--org-t); }
.hy .sub-upd { position:absolute; inset-inline-end:6px; top:50%; translate:0 -50%; width:24px; height:24px; border:0; border-radius:8px; display:grid; place-items:center; background:var(--md-surface-container); color:var(--t1); cursor:pointer; opacity:0; transition:opacity .12s; }
.hy .nav-sub-wrap:hover .sub-upd, .hy .sub-upd:focus-visible, .hy .sub-upd:disabled { opacity:1; }
.hy .sub-upd[data-popup-open] { opacity:1; }
.hy .nav-sub-wrap:has([data-popup-open]) .cnt { visibility:hidden; }
.hy .side:not(.rail) .nav-new { flex:none; height:32px; color:var(--t3); }
.hy .side:not(.rail) .nav-new:hover { color:var(--t1); }
.hy .sig { position:relative; }
.hy .sig .pick { position:absolute; inset-block:0; inset-inline-start:-18px; width:44px; height:52px; top:50%; translate:0 -50%; display:grid; place-items:center; padding-inline-start:10px; opacity:0; cursor:pointer; z-index:1; }
.hy .pick i, .hy .pick-all i { width:18px; height:18px; border-radius:5px; display:grid; place-items:center; box-shadow:inset 0 0 0 1.5px var(--t3); color:var(--on-accent); }
.hy .pick:hover i, .hy .pick-all:hover:not(:disabled) i { box-shadow:inset 0 0 0 1.5px var(--t1); }
.hy .row:hover .pick, .hy .list.picking .pick { opacity:1; }
.hy .row:hover .sig .signal, .hy .list.picking .sig .signal { opacity:0; }
.hy .row.picked .pick i, .hy .pick-all:is([aria-checked="true"], [aria-checked="mixed"]) i { background:var(--accent); box-shadow:none; }
.hy .thead.cols > span:first-child { display:flex; align-items:center; gap:8px; }
.hy .thead button.pick-all { width:18px; height:32px; padding:0; margin:0; border-radius:5px; background:none; opacity:0; justify-content:center; }
.hy .thead:hover .pick-all:not(:disabled), .hy .thead.picking .pick-all, .hy .thead .pick-all:focus-visible { opacity:1; }
.move-menu { max-width:280px; max-height:min(320px, var(--available-height)); overflow-y:auto; }
.add-dlg .add-into { display:flex; align-items:center; gap:10px; min-height:34px; font-size:13px; color:var(--t2); }
.add-dlg .add-into .picker { width:auto; min-width:150px; max-width:220px; flex:0 1 auto; }
.add-dlg .add-into input { flex:1; min-width:0; height:34px; border-radius:8px; border:0; padding:0 10px; background:var(--fg-06); box-shadow:inset 0 0 0 1px var(--line); color:var(--t1); font:13px var(--ui); outline:none; }
.add-dlg .add-into input:focus { box-shadow:inset 0 0 0 1px var(--t3); }
.hy .sub-upd:hover:not(:disabled) { background:var(--upd-hover); }
.hy .sub-upd:disabled { cursor:default; color:var(--t2); }
.hy .nav-sub-wrap:hover .cnt, .hy .nav-sub-wrap:has(.sub-upd:disabled) .cnt { visibility:hidden; }

.hy .bar > div:first-child .sub, .hy .bar > div:first-child p { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .bar .search { flex:0 1 240px; min-width:150px; }
.hy .bar .btn { flex:none; white-space:nowrap; }
.hy .ih-name > .fit { display:block; white-space:nowrap; -webkit-line-clamp:unset; }
.hy .card-h h2 { min-width:0; overflow:hidden; text-overflow:ellipsis; }
.hy .card-h .btn.link { flex:none; white-space:nowrap; }
@media (max-width:1180px) { .hy .bar .btn.upd .lbl { display:none; } .hy .bar .btn.upd { padding:0 10px; } }

:root[dir=rtl] .hy .nav.sub .gname, :root[dir=rtl] .hy .cm .route b .fit, :root[dir=rtl] .hy .cm .route small, :root[dir=rtl] .hy .sub-who .fit { text-align:right; }

.hy .bar > div:first-child { flex:0 0.15 auto; }
.hy .kv span:first-child { white-space:nowrap; }


.hy .brand img { width:26px; height:26px; flex:none; display:block; }

:root { --display:"TunRay Flags","Manrope Variable","Segoe UI Variable Display","Segoe UI",system-ui,sans-serif; }
:root[dir=rtl] { --display:"TunRay Flags","Manrope Variable","Vazirmatn Variable","Segoe UI Variable Display","Segoe UI",system-ui,sans-serif; }
.hy .brand { gap:10px; padding:2px 8px 14px; }
.hy .brand img { width:30px; height:30px; filter:drop-shadow(0 2px 6px var(--sh-45)); }
.hy .brand .wm { font-family:var(--display); font-size:17px; line-height:20px; font-weight:800; letter-spacing:-.02em; color:var(--wm); }
.hy .bar h1, .hy .set-sec h2, .hy .hero-title, .hy .cm-title, .hy .bignums b, .hy .ih h2, .hy-dlg [data-slot=dialog-title] { font-family:var(--display); letter-spacing:-.015em; }
.hy .bar h1 { font-weight:750; }
.hy .bignums b { font-weight:700; }
.hy .cm-btn.go, .hy .cta, .hy .btn.primary, .hy .row-btn:not(.live), .hy-dlg .btn.primary { background:var(--accent); }
.hy .cm-btn.go:hover:not(:disabled), .hy .btn.primary:hover:not(:disabled), .hy .row-btn:not(.live):hover:not(:disabled) { background:var(--accent-hover); }
.hy .about-link { all:unset; cursor:pointer; color:var(--t1); font-weight:600; }
.hy .about-link:hover { text-decoration:underline; }
.hy .about-link:focus-visible { outline:2px solid var(--t2); outline-offset:2px; border-radius:3px; }
.hy .about-heart { color:var(--heart); fill:var(--heart); flex:none; }
:root[dir=rtl] .hy .bar h1, :root[dir=rtl] .hy .set-sec h2, :root[dir=rtl] .hy .hero-title, :root[dir=rtl] .hy .cm-title, :root[dir=rtl] .hy .ih h2, :root[dir=rtl] .hy :is(.set-side h1, .set-top h2, .mode-h b, .srow.engine b), :root[dir=rtl] .warp-setup h3, :root[dir=rtl] .hy-dlg [data-slot=dialog-title] { font-family:"TunRay Flags","Vazirmatn Variable",var(--display); letter-spacing:0; }

:root[dir=rtl] .hy-dlg [data-slot=dialog-close] { right:auto; left:16px; }
:root[dir=rtl] .hy-dlg [data-slot=dialog-header], :root[dir=rtl] .hy-dlg [data-slot=dialog-title] { padding-left:28px; }
.hy-dlg textarea { direction:ltr; text-align:left; }
.hy-dlg .apps-who small { unicode-bidi:plaintext; }

.hy .btn.test { width:auto; min-width:112px; justify-content:center; position:relative; overflow:hidden; }
.hy .bar h1 { overflow:hidden; text-overflow:ellipsis; }
@media (max-width:1180px) { .hy .btn.test.busy { min-width:88px; } .hy .btn.test.also { min-width:0; padding:0 10px; } .hy .btn.test.also .lbl { display:none; } }
.hy .btn.test.busy { background:var(--ink-12); color:var(--ink-t-strong); }
.hy .btn.test.busy:hover { background:var(--ink-18); }
.hy .btn.test .num { font-variant-numeric:tabular-nums; }
.hy .btn.test .track { position:absolute; inset-inline:0; bottom:0; width:auto; height:2px; border-radius:0; background:var(--fg-06); }
.hy .btn.test .track i { border-radius:0; }


.hy-menu { min-width:240px; padding:5px !important; border-radius:12px !important; background:var(--pop) !important; box-shadow:0 18px 44px var(--sh-55), 0 0 0 1px var(--fg-09) !important; }
.hy-menu :is([data-slot=context-menu-item], [data-slot=context-menu-sub-trigger]), .hy-menu [data-slot=dropdown-menu-item] { height:32px; gap:10px; padding:0 10px; border-radius:8px; font-size:13px; color:var(--menu-t); cursor:default; }
.hy-menu :is([data-slot=context-menu-item], [data-slot=context-menu-sub-trigger]) svg, .hy-menu [data-slot=dropdown-menu-item] svg { width:15px; height:15px; color:var(--menu-t2); flex:none; }
.hy-menu :is([data-slot=context-menu-item], [data-slot=context-menu-sub-trigger])[data-highlighted], .hy-menu [data-slot=dropdown-menu-item][data-highlighted] { background:var(--fg-08); color:var(--t-strong); }
.hy-menu :is([data-slot=context-menu-item], [data-slot=context-menu-sub-trigger])[data-highlighted] svg { color:var(--menu-t); }
.hy-menu [data-slot=context-menu-item][data-disabled] { opacity:.45; }
.hy-menu [data-slot=context-menu-separator], .hy-menu [data-slot=dropdown-menu-separator] { margin:5px 6px; height:1px; background:var(--fg-08); }
.hy-menu .mi-primary { color:var(--t-strong); font-weight:600; }
.hy-menu .mi-primary svg { color:var(--accent-ink) !important; }
.hy-menu .mi-danger, .hy-menu .mi-danger svg { color:var(--md-error) !important; }
.hy-menu .mi-danger[data-highlighted] { background:var(--err2-14) !important; }
.hy-menu .mi-key { margin-inline-start:auto; padding-inline-start:16px; font-size:12px; color:var(--menu-t2); font-family:var(--ui); letter-spacing:.02em; }
.hy-menu .mi-head { display:flex; align-items:center; gap:10px; padding:8px 10px 9px; }
.hy-menu .mi-head .sigtile { width:30px; height:30px; border-radius:8px; display:grid; place-items:center; background:var(--fg-06); flex:none; }
.hy-menu .mi-head b { display:block; font-weight:600; font-size:13px; color:var(--t-strong); max-width:200px; }
.hy-menu .mi-head small { display:block; font-size:12px; color:var(--menu-t2); }
.hy-menu .mi-head small .ok { color:var(--go-t); }
.hy-menu .mi-head small .slow { color:var(--amb-t); }
.hy-menu .mi-head small .bad { color:var(--md-error); }

/* Timers repaint on their own, not with the page around them. */
.hy time.cm-time, .hy time.hero-time { contain:layout paint style; will-change:transform; }

.hy .who b .live { flex:none; white-space:nowrap; }

.hy .sub-usage { display:flex; align-items:center; gap:8px; font-size:12px; color:var(--t2); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .sub-usage.near-limit { color:var(--md-warning); }
.hy .sub-meter { width:64px; height:4px; border-radius:2px; background:var(--fg-10); overflow:hidden; flex:none; }
.hy .sub-meter i { display:block; height:100%; background:var(--accent-ink); border-radius:2px; }
.hy .sub-usage.near-limit .sub-meter i { background:var(--md-warning); }
.hy-dlg.add-dlg { width:min(720px, calc(100% - 32px)) !important; max-width:none !important; padding:0 !important; gap:0 !important; overflow:hidden; }
.add-dlg .add-head { padding:20px 22px 14px; display:flex; flex-direction:column; gap:4px; border-bottom:1px solid var(--fg-07); }
.add-dlg .add-body { display:grid; grid-template-columns:212px minmax(0,1fr); min-height:340px; }
.add-dlg .add-rail { display:flex; flex-direction:column; gap:2px; padding:10px; background:var(--rail); border-inline-end:1px solid var(--fg-07); }
.add-dlg .add-src { display:flex; align-items:flex-start; gap:10px; padding:9px 10px; border:0; border-radius:8px; background:none; color:var(--t-soft); text-align:start; font:inherit; cursor:pointer; transition:background-color .15s, color .15s; }
.add-dlg .add-src > svg { margin-top:2px; flex:none; color:var(--t3); transition:color .15s; }
.add-dlg .add-src:hover { background:var(--fg-05); color:var(--t1); }
.add-dlg .add-src[aria-selected=true] { background:var(--ink-12); color:var(--t1); box-shadow:inset 2px 0 0 var(--accent-ink); }
:root[dir=rtl] .add-dlg .add-src[aria-selected=true] { box-shadow:inset -2px 0 0 var(--accent-ink); }
.add-dlg .add-src[aria-selected=true] > svg { color:var(--accent-ink); }
.add-dlg .add-src-t { display:flex; flex-direction:column; gap:2px; min-width:0; }
.add-dlg .add-src-t b { font-weight:600; display:flex; align-items:center; gap:6px; }
.add-dlg .add-src-t small { font-size:12px; line-height:15px; color:var(--t3); }
.add-dlg .add-badge { font-size:12px; font-weight:600; min-width:18px; height:18px; padding:0 5px; border-radius:9px; display:inline-grid; place-items:center; background:var(--ink-18); color:var(--ink-t); }
.add-dlg .add-panel { padding:16px 20px 18px; display:flex; flex-direction:column; gap:12px; min-width:0; max-height:calc(100dvh - 112px); overflow-y:auto; }
.add-dlg .add-panel textarea { flex:1; min-height:200px; resize:none; }
.add-dlg .add-foot { display:flex; align-items:center; gap:12px; }
.add-dlg .add-seen { flex:1; min-width:0; font-size:12px; line-height:16px; color:var(--t3); }
.add-dlg .add-seen.ok { color:var(--ink-t); }
.add-dlg .add-seen.no { color:var(--md-warning); }
.add-dlg .add-drop { flex:1; display:flex; flex-direction:column; align-items:center; justify-content:center; gap:8px; text-align:center; padding:24px; border-radius:12px; border:1.5px dashed var(--fg-16); background:var(--fg-02); transition:border-color .15s, background-color .15s; }
.add-dlg .add-drop > svg { color:var(--ink-t); margin-bottom:4px; }
.add-dlg .add-drop b { font-size:14px; font-weight:600; }
.add-dlg .add-drop span { color:var(--t2); max-width:34ch; }
.add-dlg .add-drop .btn { margin-top:6px; }
.add-dlg .add-drop small { margin-top:6px; font-size:12px; color:var(--t3); }
.hy-dlg.add-dlg.dropping .add-drop { border-style:solid; border-color:var(--accent-ink); background:var(--ink-10); transform:scale(1.01); transition:transform .15s, border-color .15s, background-color .15s; }
.hy-dlg.add-dlg.dropping .add-drop svg { color:var(--accent-ink); }
.add-dlg .add-apps { display:flex; flex-direction:column; gap:10px; flex:1; }
.add-dlg .add-apps .apps-list li { min-height:52px; }
.add-dlg .add-none { flex:1; display:flex; flex-direction:column; align-items:center; justify-content:center; gap:6px; text-align:center; color:var(--t2); }
.add-dlg .add-none > svg { color:var(--t3); margin-bottom:4px; }
.add-dlg .add-none b { color:var(--t1); font-weight:500; max-width:36ch; }
.add-dlg .add-note { margin:0; font-size:12px; color:var(--t3); }
.add-dlg .add-phone ol { margin:0; padding:0; list-style:none; counter-reset:step; display:flex; flex-direction:column; gap:14px; }
.add-dlg .add-phone li { counter-increment:step; display:grid; grid-template-columns:26px 1fr; column-gap:10px; row-gap:2px; }
.add-dlg .add-phone li::before { content:counter(step); grid-row:span 2; width:24px; height:24px; border-radius:50%; display:grid; place-items:center; font-size:12px; font-weight:600; background:var(--ink-14); color:var(--ink-t); }
.add-dlg .add-phone li b { font-weight:600; }
.add-dlg .add-phone li span { color:var(--t2); font-size:12.5px; line-height:18px; }
.add-dlg .add-phone-act { margin-top:auto; display:flex; gap:8px; }
.add-dlg .add-head { padding:20px 24px 16px; }
.add-dlg .add-body { grid-template-columns:228px minmax(0,1fr); min-height:360px; }
.add-dlg .add-rail { gap:4px; padding:12px; background:var(--rail2); }
.add-dlg .add-src { align-items:center; gap:12px; padding:8px 10px 8px 8px; border-radius:12px; transition:background-color .15s, color .15s; }
.add-dlg .add-src[aria-selected=true], :root[dir=rtl] .add-dlg .add-src[aria-selected=true] { background:var(--fg-07); box-shadow:none; }
.add-dlg .add-src:focus-visible { outline:2px solid var(--t2); outline-offset:-2px; }
.add-dlg .add-src-ico { width:34px; height:34px; flex:none; border-radius:10px; display:grid; place-items:center; background:var(--fg-05); color:var(--t2); transition:background-color .15s, color .15s; }
.add-dlg .add-src[aria-selected=true] .add-src-ico { background:var(--md-primary-container); color:var(--md-on-primary-container); }
.add-dlg .add-src-t b { font-size:13px; }
.add-dlg .add-src[aria-selected=true] small { color:var(--t2); }
.add-dlg .add-panel { padding:18px 22px 20px; gap:14px; }
.add-dlg .add-editor { position:relative; flex:1; display:flex; min-height:220px; border-radius:12px; background:var(--fg-035); box-shadow:inset 0 0 0 1px var(--line); transition:box-shadow .15s; }
.add-dlg .add-editor:focus-within { box-shadow:inset 0 0 0 1px var(--t3); }
.add-dlg .add-editor textarea { flex:1; min-height:0; margin:0; padding:14px 16px; background:none !important; box-shadow:none !important; border-radius:12px; font:12.5px/20px "Cascadia Mono",Consolas,ui-monospace,Menlo,monospace; }
.add-dlg .add-editor:not(.filled) textarea { caret-color:transparent; }
.add-dlg .add-editor textarea:focus, .add-dlg .add-editor textarea:focus-visible { outline:none; box-shadow:none !important; }
.add-dlg .add-editor.filled textarea { white-space:pre; overflow:auto; }
.add-dlg .add-phone { flex:1; display:flex; flex-direction:column; gap:16px; }
.add-dlg .add-empty { position:absolute; inset:0; display:flex; flex-direction:column; align-items:center; justify-content:center; gap:10px; padding:20px; text-align:center; cursor:text; }
.add-dlg .add-empty-ico { width:44px; height:44px; border-radius:14px; display:grid; place-items:center; background:var(--md-primary-container); color:var(--md-on-primary-container); margin-bottom:2px; }
.add-dlg .add-empty b { font-size:14px; font-weight:600; }
.add-dlg .add-formats { display:flex; flex-wrap:wrap; justify-content:center; gap:6px; max-width:400px; }
.add-dlg .add-formats code { font:12px/20px "Cascadia Mono",Consolas,ui-monospace,Menlo,monospace; padding:0 8px; border-radius:6px; background:var(--fg-06); color:var(--t-soft); }
.add-dlg .add-empty .btn { margin-top:4px; cursor:pointer; }
.add-dlg .add-empty small { font-size:12px; color:var(--t3); }
.hy-dlg .btn.tonal { background:var(--md-primary-container); color:var(--md-on-primary-container); }
.hy-dlg .btn.tonal:hover { background:color-mix(in srgb, var(--md-primary-container) 82%, var(--mix-hi)); }
.add-dlg .add-foot { gap:10px; }
.add-dlg .add-seen { display:inline-flex; align-items:center; gap:7px; font-size:12.5px; }
.add-dlg .add-seen svg { flex:none; }
.add-dlg .add-phone ol { gap:16px; }
.add-dlg .add-phone li span { font-size:12.5px; line-height:18px; max-width:56ch; }
.add-dlg .add-apps .apps-list li > svg { width:34px; height:34px; padding:8px; border-radius:10px; background:var(--fg-05); }
@media (max-width:620px) {
  .add-dlg .add-body { grid-template-columns:1fr; grid-template-rows:auto 1fr; }
  .add-dlg .add-rail { flex-direction:row; align-items:center; overflow-x:auto; border-inline-end:0; border-bottom:1px solid var(--fg-07); }
  .add-dlg .add-src { flex:none; align-items:center; }
  .add-dlg .add-src[aria-selected=true], :root[dir=rtl] .add-dlg .add-src[aria-selected=true] { box-shadow:inset 0 -2px 0 var(--accent-ink); }
  .add-dlg .add-src-t small { display:none; }
}
.hy .search .search-n { font-size:12px; color:var(--t3); font-variant-numeric:tabular-nums; }

.hy .field input { color:var(--md-on-surface); caret-color:var(--md-primary); }
.hy input[type=number]::-webkit-inner-spin-button, .hy input[type=number]::-webkit-outer-spin-button { -webkit-appearance:none; margin:0; }
.hy .auto-hours { display:flex; align-items:center; gap:12px; flex-wrap:wrap; justify-content:flex-end; }
.hy .field.hours { display:inline-flex; align-items:center; gap:6px; height:40px; padding:0 12px; width:auto; }
.hy .field.hours input { width:46px; background:none; border:0; outline:none; font:inherit; font-size:14px; font-variant-numeric:tabular-nums; text-align:end; }
.hy .field.hours span { color:var(--md-on-surface-variant); font-size:12px; }

.hy .search { background:var(--md-surface-high) !important; border-radius:999px !important; box-shadow:none !important; padding:0 14px !important; transition:background-color .15s var(--md-ease) !important; }
.hy .search:hover { background:color-mix(in srgb, var(--md-surface-high), var(--md-on-surface) 8%) !important; }
.hy .search:focus-within { background:var(--md-surface-highest) !important; box-shadow:inset 0 0 0 1.5px var(--t2) !important; }



.hy [data-sonner-toaster] { --width:380px; }
.hy .tt { display:flex; align-items:center; gap:12px; width:var(--width); min-height:48px; padding:12px 16px; border-radius:8px; color:var(--md-inverse-on-surface); font:14px/20px "TunRay Flags",var(--ui); background:var(--md-inverse-surface); box-shadow:0 3px 6px var(--sh-30), 0 6px 18px var(--sh-25); }
.hy .tt-icon { flex:none; width:20px; height:20px; margin:0; display:grid; place-items:center; color:var(--md-inverse-on-surface); }
.hy .tt[data-type=error] .tt-icon { color:var(--tt-err); }
.hy .tt[data-type=success] .tt-icon, .hy .tt[data-type=info] .tt-icon, .hy .tt[data-type=loading] .tt-icon { color:var(--md-inverse-primary); }
.hy .tt[data-type=warning] .tt-icon { color:var(--tt-warn); }
.hy .tt-body { flex:1; min-width:0; display:flex; flex-direction:column; gap:2px; }
.hy .tt-title { font-weight:500; }
.hy .tt-desc { color:color-mix(in srgb, var(--md-inverse-on-surface) 78%, transparent); font-size:13px; line-height:18px; overflow-wrap:anywhere; }
.hy .tt-act { flex:none; height:36px; padding:0 12px; margin-inline-end:-8px; border:0; border-radius:999px; background:transparent; color:var(--md-inverse-primary); font:inherit; font-weight:600; font-size:14px; cursor:pointer; transition:background-color .15s var(--md-ease); }
.hy .tt-act:hover { background:color-mix(in srgb, transparent, var(--md-inverse-primary) 10%); }
.hy .tt-close { position:static; flex:none; width:32px; height:32px; margin-inline-end:-8px; border:0; border-radius:999px; background:transparent; color:var(--md-inverse-on-surface); display:grid; place-items:center; cursor:pointer; opacity:.8; transform:none; transition:background-color .15s var(--md-ease); order:3; }
.hy .tt-close:hover { background:color-mix(in srgb, transparent, var(--md-inverse-on-surface) 10%); opacity:1; }
.hy .tt-close svg { width:14px; height:14px; }


/* Sonner's own rules otherwise win over the snackbar's description and close button. */
.hy [data-sonner-toast].tt [data-description], .hy [data-sonner-toast].tt .tt-desc { color:color-mix(in srgb, var(--md-inverse-on-surface) 78%, transparent) !important; }
.hy [data-sonner-toast].tt [data-title] { color:var(--md-inverse-on-surface) !important; }
.hy [data-sonner-toast].tt [data-close-button] { position:static !important; transform:none !important; width:32px !important; height:32px !important; border:0 !important; border-radius:999px !important; background:transparent !important; color:var(--md-inverse-on-surface) !important; order:3; }
.hy [data-sonner-toast].tt [data-close-button]:hover { background:color-mix(in srgb, transparent, var(--md-inverse-on-surface) 10%) !important; }

.hy [data-sonner-toaster] { --width:420px !important; }
.hy .tt { min-height:44px !important; padding:10px 8px 10px 16px !important; font-size:13.5px !important; line-height:19px !important; gap:10px !important; border-radius:10px !important; }
.hy .tt { align-items:flex-start !important; }
.hy .tt-body { flex-direction:column !important; row-gap:2px !important; }
.hy [data-sonner-toast].tt [data-close-button] { margin-block:-6px !important; }
.hy .tt-desc { font-size:13px !important; white-space:pre-line; }
.hy .tt-desc:not(:has(.tt-more)) { max-height:108px; overflow-y:auto; }
.hy .tt-more { display:flex; flex-direction:column; gap:6px; }
.hy .tt-tech { display:-webkit-box; -webkit-box-orient:vertical; -webkit-line-clamp:3; overflow:hidden; padding:0 8px; border-block:6px solid transparent; border-radius:6px; background:color-mix(in srgb, transparent, var(--md-inverse-on-surface) 8%); font:12px/17px "Cascadia Mono",Consolas,ui-monospace,monospace; white-space:pre-wrap; overflow-wrap:anywhere; text-align:left; user-select:text; }
.hy .tt-tech[data-open] { display:block; max-height:40vh; overflow-y:auto; }
.hy .tt-links { display:flex; flex-wrap:wrap; gap:2px; margin-inline-start:-8px; }
.hy .tt-links button { height:28px; padding:0 8px; border:0; border-radius:999px; background:transparent; color:var(--md-inverse-primary); font:inherit; font-size:13px; font-weight:600; cursor:pointer; transition:background-color .15s var(--md-ease); }
.hy .tt-links button.tt-first { background:color-mix(in srgb, transparent, var(--md-inverse-primary) 14%); margin-inline:8px 2px; padding:0 12px; }
.hy .tt-links button:hover { background:color-mix(in srgb, transparent, var(--md-inverse-primary) 20%); }
.hy .tt-links button:focus-visible { outline:2px solid var(--md-inverse-primary); outline-offset:1px; }
.hy .tt-title::after { content:""; }
.hy .tt-icon svg { width:18px; height:18px; }
/* Toast motion. Sonner stacks toasts with transforms, so they stay absolutely positioned. */
.hy [data-sonner-toaster] [data-sonner-toast].tt { position:absolute; transition-property:transform, opacity, height, box-shadow; transition-duration:300ms; transition-timing-function:var(--md-ease-emph); }
.hy [data-sonner-toaster] [data-sonner-toast].tt > * { transition:opacity 200ms var(--md-ease); }
/* A px height in every state lets a toast resize smoothly when it moves to or from the front. */
.hy [data-sonner-toaster] [data-sonner-toast].tt[data-mounted=true][data-front=true][data-expanded=false] { height:var(--initial-height); }
/* Sonner hides the content of toasts behind the front one only for its own styled toasts. */
.hy [data-sonner-toaster] [data-sonner-toast].tt[data-expanded=false][data-front=false] { overflow:hidden; }
.hy [data-sonner-toaster] [data-sonner-toast].tt[data-expanded=false][data-front=false] > * { opacity:0; }
/* Sonner unmounts a closed toast after 200ms, so the exit has to finish sooner. */
.hy [data-sonner-toaster] [data-sonner-toast].tt[data-removed=true][data-swipe-out=false] { transition-duration:180ms; transition-timing-function:var(--md-ease); }


.hy .row.active, .hy .list:focus-within .row.active, :root[dir=rtl] .hy .row.active, :root[dir=rtl] .hy .list:focus-within .row.active { background:color-mix(in srgb, transparent, var(--md-secondary-container) 70%) !important; }
.hy .row.active::before { box-shadow:none !important; background:var(--md-primary) !important; border-radius:0 3px 3px 0; }

/* The confirmation is a popover, so nothing below moves. */
.hy .clean-btn { margin-inline-start:auto; display:inline-flex; align-items:center; gap:7px; height:30px; padding:0 12px; border:0; border-radius:8px; background:none; color:var(--clean-t); font:inherit; font-size:12.5px; font-weight:500; cursor:pointer; transition:background-color .15s, color .15s; }
.hy .clean-btn:hover, .hy .clean-btn[data-popup-open] { background:var(--err-10); color:var(--clean-t-hover); }
.hy .clean-btn:focus-visible { outline:2px solid var(--t2); outline-offset:2px; }
.hy .clean-btn[aria-disabled=true] { opacity:.5; pointer-events:none; }
.hy .speed-all { margin-inline-start:auto; min-width:0; flex:0 1 auto; display:inline-flex; align-items:center; gap:7px; height:30px; padding:0 12px; border:0; border-radius:8px; background:none; color:var(--t2); font:inherit; font-size:12.5px; font-weight:500; cursor:pointer; white-space:nowrap; transition:background-color .15s, color .15s; }
.hy .speed-all svg, .hy .speed-all .n { flex:none; }
.hy .speed-all .lbl { min-width:0; overflow:hidden; text-overflow:ellipsis; }
.hy .speed-all .n { margin-inline-start:-1px; font-size:12px; color:var(--t3); font-variant-numeric:tabular-nums; }
.hy .speed-all:hover { background:var(--fg-08); color:var(--t1); }
.hy .speed-all[aria-disabled=true] { opacity:.5; pointer-events:none; }
.hy .speed-all ~ .clean-btn { margin-inline-start:0; flex:none; white-space:nowrap; }
.hy-dlg.clean-pop { width:340px !important; padding:16px !important; gap:10px !important; border-radius:14px !important; }
.clean-pop .clean-pop-t { font-size:14px; line-height:19px; font-weight:600; }
.clean-pop .clean-pop-list { list-style:none; margin:0; padding:4px 0; display:flex; flex-direction:column; border-radius:10px; background:var(--fg-04); box-shadow:inset 0 0 0 1px var(--line); }
.clean-pop .clean-pop-list li { display:flex; align-items:center; gap:9px; min-height:32px; padding:0 12px; }
.clean-pop .clean-pop-list li + li { border-top:1px solid var(--fg-05); }
.clean-pop .clean-dot { width:6px; height:6px; flex:none; border-radius:50%; background:var(--err-dot); }
.clean-pop .clean-name { flex:1; min-width:0; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; unicode-bidi:plaintext; }
.clean-pop .clean-pop-list small { flex:none; max-width:40%; font-size:12px; color:var(--t3); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.clean-pop .clean-more { color:var(--t2); font-size:12px; }
.clean-pop .clean-pop-note { font-size:12px; line-height:17px; color:var(--t2); }
.hy-dlg .btn.danger-solid { background:var(--danger); color:var(--on-accent); font-weight:600; }
.hy-dlg .btn.danger-solid:hover { background:var(--danger-hover); }
.hy .btn.danger-solid { height:30px; background:var(--danger); color:var(--on-accent); font-weight:600; }
.hy .btn.danger-solid:hover { background:var(--danger-hover); }
@keyframes hy-pop { from { opacity:0; transform:scale(.97); } to { opacity:1; transform:none; } }

.hy .row.is-target .bgh { background:linear-gradient(90deg, transparent, var(--ink-16), transparent) !important; background-size:200% 100% !important; animation:hy-sweep 1.1s linear infinite; opacity:1 !important; }
.hy .row.is-target .row-btn { opacity:1; transform:none; }
.hy .row-btn.going .off-text { display:none; }
.hy .row-btn.going:hover .on-text { display:none; } .hy .row-btn.going:hover .off-text { display:inline; }
.hy .row-btn.going { display:inline-flex; align-items:center; justify-content:center; gap:6px; background:var(--ink-16); color:var(--ink-t); box-shadow:inset 0 0 0 1px var(--ink-40); }
@keyframes hy-sweep { from { background-position:100% 0; } to { background-position:-100% 0; } }

.hy .tags i.via { background:var(--amb-14); color:var(--md-warning); box-shadow:inset 0 0 0 1px var(--amb-30); }

.hy .via-note { margin:2px 0 0; font-size:12px; line-height:17px; color:var(--md-warning); }

.hy .row.picked .bgh { background:var(--ink-10) !important; opacity:1 !important; box-shadow:inset 3px 0 0 var(--md-primary); }
:root[dir=rtl] .hy .row.picked .bgh { box-shadow:inset -3px 0 0 var(--md-primary); }
.hy .listwrap { position:relative; container-type:inline-size; }
/* In a narrow list the selection bar keeps its icons and drops the labels, so it never spills over the sides. */
@container (max-width: 600px) {
  .hy .bulk .bl { display:none; }
  .hy .bulk .btn:not(.armed) { padding:0 9px; }
}
.hy .bulk:has(.armed) .bl { display:none; }
@container (max-width: 480px) {
  .hy .bulk { width:calc(100% - 16px); flex-wrap:wrap; justify-content:center; }
}
.hy .bulk .btn.icon { padding:0 9px; }
.hy .bulk { position:absolute; left:50%; bottom:14px; transform:translateX(-50%); display:flex; align-items:center; gap:6px; padding:6px 6px 6px 14px; border-radius:16px; background:var(--md-surface-high); box-shadow:0 4px 12px var(--sh-35), inset 0 0 0 1px var(--fg-08); z-index:5; white-space:nowrap; animation:hy-rise .2s ease-out; }
.hy .list.has-bulk { padding-bottom:72px; }
.hy .bulk b { white-space:nowrap; font-size:12.5px; margin-inline-end:6px; font-variant-numeric:tabular-nums; }
.hy .bulk .btn { height:30px; }
.hy .bulk .btn.danger { color:var(--md-error); }
.hy .bulk .btn.danger.armed { background:var(--danger); color:var(--on-accent); }
@keyframes hy-rise { from { opacity:0; transform:translate(-50%, 8px); } to { opacity:1; transform:translate(-50%, 0); } }
/* Server names keep their own direction (Persian or English), isolated from the text around them. */
.hy .who b, .hy .ih-name, .hy-menu .mi-head b, .hy .cm-server, .hy .nm-t { unicode-bidi:isolate; }
.auth-dlg { max-width:420px !important; }
.auth-dlg [data-slot=dialog-title] { display:flex; align-items:center; gap:8px; padding-inline-end:28px; overflow-wrap:anywhere; }
.auth-dlg [data-slot=dialog-header] { gap:6px; }
.auth-form { display:flex; flex-direction:column; gap:12px; }
.auth-form label, .auth-field { display:flex; flex-direction:column; gap:6px; font-size:12px; color:var(--t2); }
.auth-form input { height:34px; border-radius:8px; border:0; padding:0 10px; background:var(--fg-06); box-shadow:inset 0 0 0 1px var(--line); color:var(--t1); font:13px var(--ui); outline:none; }
.picker { display:flex; align-items:center; justify-content:space-between; gap:8px; width:100%; height:34px !important; padding:0 10px; border:0; border-radius:8px; background:var(--fg-06); box-shadow:inset 0 0 0 1px var(--line); color:var(--t1); font:13px var(--ui); cursor:pointer; text-align:start; transition:background-color .12s var(--md-ease); }
.picker:hover { background:var(--fg-09); }
.picker:focus-visible { outline:2px solid var(--t2); outline-offset:1px; }
.picker[data-popup-open] { background:var(--fg-09); }
.picker [data-slot=select-value] { min-width:0; text-align:start; }
.picker-cur { min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; unicode-bidi:isolate; }
.picker > svg { flex:none; color:var(--t2); transition:transform .15s var(--md-ease); }
.picker[data-popup-open] > svg { transform:rotate(180deg); }
.hy-menu.picker-list { min-width:var(--anchor-width); width:max-content; max-width:min(360px, calc(100vw - 24px)); max-height:min(264px, var(--available-height)); }
.picker-list [data-slot=select-item] { min-height:32px; gap:12px; padding:6px 10px; padding-inline-end:34px; border-radius:8px; font-size:13px; line-height:18px; color:var(--menu-t); cursor:pointer; }
.picker-list [data-slot=select-item][data-highlighted] { background:var(--fg-08); color:var(--t-strong); }
.picker-list [data-slot=select-item][data-selected] { color:var(--t-strong); font-weight:600; }
.picker-list [data-slot=select-item] > :first-child { min-width:0; flex:1; align-items:center; gap:16px; }
.picker-list [data-slot=select-item] > span:last-child:not(:first-child) { right:auto; inset-inline-end:10px; color:var(--accent-ink); }
.picker-txt { display:flex; flex-direction:column; min-width:0; flex:1; }
.picker-txt > * { overflow:hidden; text-overflow:ellipsis; unicode-bidi:isolate; }
.picker-txt small { font-size:12px; line-height:16px; font-weight:400; color:var(--t2); }
.picker-meta { flex:none; font-weight:400; font-variant-numeric:tabular-nums; color:var(--t2); }
.picker-meta i { font-style:normal; color:var(--md-error); }
.warp-setup { flex:1; display:flex; flex-direction:column; gap:16px; min-width:0; }
.warp-setup > header { display:flex; gap:14px; align-items:flex-start; min-height:83px; }
.warp-setup h3 { margin:0 0 4px; font-family:var(--display); font-size:17px; line-height:22px; font-weight:600; letter-spacing:-.01em; color:var(--t1); }
.warp-setup header p { margin:0; font-size:13px; line-height:19px; color:var(--t2); max-width:54ch; }
.warp-mark { flex:none; width:38px; height:38px; border-radius:12px; display:grid; place-items:center; background:var(--md-primary-container); color:var(--md-on-primary-container); }
.warp-setup[data-state=failed] .warp-mark { background:var(--amb-14); color:var(--amb-t); }
.warp-setup[data-state=done] .warp-mark { background:var(--gr-16); color:var(--go-t); }
.warp-found { list-style:none; margin:0; padding:0; border-radius:12px; background:var(--fg-035); box-shadow:inset 0 0 0 1px var(--line); }
.warp-found li + li { border-top:1px solid var(--line); }
.warp-paths { position:relative; height:152px; border-radius:12px; background:var(--fg-035); box-shadow:inset 0 0 0 1px var(--line); overflow:hidden; }
.warp-paths > svg { position:absolute; inset:4px 0 auto; display:block; fill:none; stroke-linecap:round; }
.wp-wall { stroke:var(--fg-30); stroke-width:2; stroke-dasharray:.1 6; }
.wp-way { stroke:var(--fg-10); stroke-width:1.5; }
.wp-miss { fill:var(--fg-36); animation:wp-in .25s ease-out; }
.wp-hit { stroke:var(--accent-ink); stroke-width:1.75; stroke-opacity:.6; stroke-dasharray:1 1; animation:wp-draw .55s cubic-bezier(.22,1,.36,1); transition:stroke-opacity .3s; }
.wp-run { stroke:var(--t2); stroke-width:2; stroke-dasharray:.07 1.1; stroke-dashoffset:.07; animation:wp-run 1.5s cubic-bezier(.4,0,.6,1) infinite; }
.wp-keys, .wp-data { stroke:var(--accent-ink); }
.wp-data { stroke-width:3; animation-duration:1.2s; }
[data-stage=upload] .wp-data { animation-duration:.8s; }
:is([data-stage=confirm], [data-stage=upload]) .wp-hit { stroke-opacity:.3; }
:is([data-stage=confirm], [data-stage=upload]) .wp-miss { opacity:.4; }
[data-stage=done] .wp-hit { stroke-width:2.5; stroke-opacity:1; }
[data-stage=done] .wp-way { opacity:0; }
.warp-paths[data-stage=done] { height:84px; }
[data-stage=done] .wp-end { top:24px; }
[data-stage=done] .wp-names { display:none; }
.wp-end { position:absolute; top:48px; inset-inline-start:10px; width:36px; height:36px; border-radius:12px; display:grid; place-items:center; background:var(--md-surface-highest); color:var(--t1); }
.wp-far { inset-inline:auto 10px; transition:background-color .3s, color .3s; }
.wp-far.lit { background:var(--md-primary-container); color:var(--md-on-primary-container); }
[data-stage=done] .wp-far { background:var(--gr-16); color:var(--go-t); }
.wp-names { position:absolute; inset:auto 10px 8px; display:flex; justify-content:space-between; font-size:12px; line-height:16px; color:var(--t2); }
.wp-names small { font-size:inherit; }
.wp-names small:nth-child(2) { position:absolute; transform:translateX(calc(-50% - 10px)); }
:root[dir=rtl] .wp-names small:nth-child(2) { transform:translateX(calc(50% + 10px)); }
@keyframes wp-in { from { opacity:0; } }
@keyframes wp-draw { from { stroke-dashoffset:1; } to { stroke-dashoffset:0; } }
@keyframes wp-run { from { stroke-dashoffset:.07; } to { stroke-dashoffset:-1.02; } }
.warp-kinds { list-style:none; margin:0; padding:0; display:grid; grid-template-columns:repeat(3, minmax(0,1fr)); gap:12px; }
.warp-kinds li { display:flex; flex-direction:column; min-width:0; }
.warp-kinds b { font-size:13px; line-height:18px; font-weight:600; color:var(--t1); }
.warp-kinds :is(small, span) { font-size:12px; line-height:16px; color:var(--t2); font-variant-numeric:tabular-nums; }
.warp-kinds .hit span { color:var(--ink-t); font-weight:500; }
.warp-found li { display:flex; align-items:center; gap:12px; min-height:60px; padding:8px 14px; }
.wf-ico { flex:none; width:24px; height:24px; border-radius:50%; display:grid; place-items:center; background:var(--gr-16); color:var(--go-t); }
.wf-who { flex:1; min-width:0; display:flex; flex-direction:column; gap:2px; }
.wf-who b { font-size:13px; font-weight:600; color:var(--t1); overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.wf-nums { flex:none; display:flex; flex-direction:column; gap:2px; text-align:end; }
.wf-nums b { font-size:13px; font-weight:600; color:var(--t1); font-variant-numeric:tabular-nums; }
.warp-found small { font-size:12px; line-height:16px; color:var(--t2); font-variant-numeric:tabular-nums; }
.warp-setup > footer { margin-top:auto; display:flex; align-items:center; justify-content:space-between; gap:12px; }
.warp-setup .btn { height:36px; white-space:nowrap; }
.warp-setup .btn.primary { padding:0 18px; }
.warp-setup > footer > [data-main] { margin-inline-start:auto; }
.warp-dlg .warp-setup { min-height:301px; }
.warp-acts { display:inline-flex; gap:8px; min-width:0; max-width:100%; margin-inline-start:auto; }
.warp-acts .btn.ghost { flex:none; }
.warp-acts .btn.primary { min-width:0; }
.warp-acts .btn.primary span { overflow:hidden; text-overflow:ellipsis; }
.warp-time { font-size:12px; color:var(--t2); font-variant-numeric:tabular-nums; }
.warp-note { margin:0; font-size:12px; line-height:17px; color:var(--t2); }
.hy-dlg .btn.link { background:none; color:var(--accent-ink); padding:0; }
.hy-dlg .btn.link:hover { text-decoration:underline; }
.hy-dlg .btn[aria-disabled=true] { opacity:.45; cursor:default; }
.warp-back { align-self:flex-start; margin:-6px 0 -2px; }
.warp-form { gap:10px; }
.warp-row { display:flex; align-items:center; justify-content:space-between; gap:16px; min-height:36px; font-size:13px; line-height:18px; color:var(--t1); }
.warp-row > :first-child { min-width:0; }
.warp-row small { display:block; font-size:12px; line-height:16px; color:var(--t2); }
.auth-form .warp-row label { display:block; font-size:13px; color:var(--t1); }
.warp-row :is(input, .picker) { flex:none; width:196px; }
.auth-form input:focus { outline:none; box-shadow:inset 0 0 0 1.5px var(--t2); }
.warp-row [aria-invalid] { box-shadow:inset 0 0 0 1px var(--md-warning); }
.warp-row [aria-invalid]:focus { box-shadow:inset 0 0 0 2px var(--md-warning); }
.add-dlg .warp-form { flex:1; }
.add-dlg .warp-form .add-foot { margin-top:auto; }
.warp-dlg { max-width:500px !important; }
.warp-dlg [data-slot=dialog-title] { overflow-wrap:anywhere; padding-inline-end:28px; }
.warp-tip { display:flex; align-items:center; gap:12px; padding:10px 10px 10px 14px; border-radius:12px; background:var(--ink-08); color:var(--t1); font-size:13px; line-height:18px; margin-bottom:4px; }
.warp-tip > svg { flex:none; color:var(--accent-ink); }
.warp-tip > span { flex:1; }
@media (max-width:620px) {
  .warp-setup[data-state=running] > header { min-height:105px; }
  .warp-setup > footer { flex-wrap:wrap; }
  .warp-acts .btn.primary { flex:none; }
  .warp-row { flex-wrap:wrap; row-gap:6px; }
}
/* In a short window the fields scroll and Save stays in reach. */
.sub-form, .sub-fields { min-height:0; }
.auth-dlg:has(.sub-form) { max-height:calc(100dvh - 32px); grid-template-rows:auto minmax(0,1fr); }
.sub-fields { display:flex; flex-direction:column; gap:inherit; overflow:hidden auto; margin:-4px; padding:4px; }
.auth-form .add-foot { justify-content:flex-end; display:flex; gap:10px; }
.auth-err { color:var(--md-error); font-size:12px; margin:0; }
.frag-form { display:flex; flex-wrap:wrap; align-items:flex-end; gap:8px; }
.frag-form .field { width:132px; }
.trust-label { font-size:12px; color:var(--t2); }
.trust-sha { display:flex; flex-direction:column; gap:2px; padding:10px 12px; border-radius:8px; background:var(--fg-06); box-shadow:inset 0 0 0 1px var(--line); color:var(--t1); font:12px/1.5 "Cascadia Mono",Consolas,ui-monospace,Menlo,monospace; direction:ltr; text-align:left; overflow-wrap:anywhere; user-select:all; }
.trust-note { display:flex; align-items:center; gap:8px; font-size:12px; line-height:1.5; color:var(--t2); margin:0; }
.clean-list { display:flex; flex-direction:column; border-radius:8px; box-shadow:inset 0 0 0 1px var(--line); overflow:hidden; }
.clean-row { display:flex; align-items:center; gap:12px; min-height:40px; padding-block:4px; padding-inline:12px 6px; font-size:13px; color:var(--t1); }
.clean-row + .clean-row { border-top:1px solid var(--line); }
.clean-ip { flex:1; font:12.5px/1.4 "Cascadia Mono",Consolas,ui-monospace,Menlo,monospace; text-align:start; }
.clean-ms { color:var(--t2); font-variant-numeric:tabular-nums; }
.qr-box { display:flex; flex-direction:column; align-items:center; gap:10px; }
.qr-name { max-width:100%; font-size:13px; font-weight:600; color:var(--t1); overflow:hidden; text-overflow:ellipsis; white-space:nowrap; unicode-bidi:isolate; }
.qr-img { width:min(260px, 100%); height:auto; aspect-ratio:1; image-rendering:pixelated; border-radius:8px; }
.qr-pager { display:flex; align-items:center; gap:12px; font-size:12px; color:var(--t2); font-variant-numeric:tabular-nums; }
.hy-dlg .qr-pager .btn { width:32px; padding:0; justify-content:center; }
.hy-dlg .qr-pager .btn:disabled { opacity:.38; cursor:default; }
:root[dir=rtl] .qr-pager svg { transform:scaleX(-1); }
.qr-dlg .add-foot { flex-wrap:wrap; }
.link-edit { width:100%; min-height:96px; resize:vertical; border-radius:8px; border:0; padding:8px 10px; background:var(--fg-06); box-shadow:inset 0 0 0 1px var(--line); color:var(--t1); font:12px/1.5 "Cascadia Mono",Consolas,ui-monospace,Menlo,monospace; direction:ltr; text-align:left; overflow-wrap:anywhere; outline:none; }
.link-edit:focus { box-shadow:inset 0 0 0 1.5px var(--t2); }
.hy .plan { display:flex; align-items:center; gap:10px; padding:0 20px 6px; }
.hy-dlg .auth-form label.sub-device { display:flex; flex-direction:row; align-items:center; justify-content:space-between; }
.link-seen { font-size:12px; line-height:16px; color:var(--t3); margin:0; }
.link-seen.no { color:var(--md-warning); }
.hy .only-note { margin:6px 0 0; font-size:12px; line-height:17px; color:var(--t2); }
.add-dlg .add-file-note { font-size:12px; line-height:17px; color:var(--t2); max-width:420px; }
.hy .only-note.warn { color:var(--md-warning); }

/* Navigation rail below 1200px (Material 3, medium and expanded windows). */
.hy .side.rail { width:88px; padding:12px 6px; align-items:stretch; }
.hy .side.rail .brand { justify-content:center; padding:4px 0 12px; }
.hy .side.rail .brand .wm, .hy .side.rail .brand .demo { display:none; }
.hy .side.rail .upd-pill { position:absolute; top:6px; inset-inline-end:6px; width:22px; height:22px; padding:0; font-size:0; gap:0; justify-content:center; }
.hy .side.rail .brand { position:relative; }
.hy .side.rail .cmdk-btn { justify-content:center; padding:0; }
@media (max-height: 700px) {
  .hy .side.rail { padding-block:8px; }
  .hy .side.rail .brand { padding:2px 0 8px; }
  .hy .side.rail .cmdk-btn { margin-bottom:6px; }
  .hy .side.rail nav .nav { height:48px; gap:2px; padding-block:3px; }
  .hy .side.rail nav { gap:2px !important; min-height:298px; }
  .hy .side.rail .cm.rail { margin-top:4px; padding-top:8px; gap:6px; }
  .hy .side.rail .cm.rail .cm-btn { height:44px; }
  .hy .side.rail .cm-where { display:none; }
}
.hy .side.rail .cmdk-btn span { display:none; }
.hy .side.rail .nav-sub-wrap { display:none; }
.hy .side.rail .nav { position:relative; flex-direction:column; justify-content:center; gap:4px; height:56px; padding:4px 2px; font-size:12px; line-height:16px; text-align:center; border-radius:16px; }
.hy .side.rail .nav svg { width:20px; height:20px; }
.hy .side.rail .nav .cnt { color:var(--t1); position:absolute; top:2px; inset-inline-start:calc(50% + 9px); margin:0; min-width:18px; height:18px; padding:0 4px; font-size:12px; line-height:18px; border-radius:8px; }
.hy .side.rail .nav .cnt svg { width:12px; height:12px; }
.hy .side.rail nav { gap:4px; }
.hy .cm.rail { display:flex; flex-direction:column; align-items:center; gap:10px; padding:12px 4px 4px; text-align:center; }
.hy .cm.rail .cm-head { flex-direction:column; gap:6px; }
.hy .cm.rail .cm-title { font-size:12px; line-height:16px; white-space:normal; }
.hy .cm.rail .cm-btn { width:56px; height:56px; border-radius:16px; padding:0; }
.hy .cm.rail .cm-where { max-width:100%; margin-top:-6px; font-size:12px; line-height:16px; color:var(--t2); overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
.hy .cm.rail > * { flex:none; }
.hy .cm.rail .cm-lift { width:100%; min-height:28px; padding:4px 0; border:0; border-radius:8px; background:none; color:var(--t2); font-size:12px; line-height:16px; font-weight:500; cursor:pointer; white-space:nowrap; }
.hy .cm.rail .cm-lift:hover { background:var(--fg-08); color:var(--t1); }
.hy .cm.rail .cm-warn { width:32px; height:24px; border:0; border-radius:8px; background:none; color:var(--md-warning); display:grid; place-items:center; cursor:pointer; }
.hy .cm.rail .cm-warn:hover { background:var(--amb-12); }
.hy .cm-mode { height:26px; padding:0 8px; border:0; border-radius:8px; background:var(--fg-06); color:var(--t2); display:inline-flex; align-items:center; gap:4px; cursor:pointer; transition:background-color .12s var(--md-ease), color .12s var(--md-ease); }
.hy .cm-mode:hover:not(:disabled), .hy .cm-mode[data-popup-open] { background:var(--fg-10); color:var(--t1); }
.hy .cm-mode:disabled { opacity:.5; cursor:default; }
.hy :is(.cm-mode, .cm-warn, .cw-more):focus-visible { outline:2px solid var(--t2); outline-offset:1px; }
.hy-menu [data-slot=dropdown-menu-radio-item] { height:32px; gap:10px; padding:0 34px 0 10px; border-radius:8px; font-size:13px; color:var(--menu-t); }
:root[dir=rtl] .hy-menu [data-slot=dropdown-menu-radio-item] { padding:0 10px 0 34px; }
:root[dir=rtl] .hy-menu [data-slot=dropdown-menu-radio-item-indicator] { right:auto; left:10px; }
.hy-menu [data-slot=dropdown-menu-radio-item] svg { width:15px; height:15px; color:var(--menu-t2); flex:none; }
.hy-menu [data-slot=dropdown-menu-radio-item][data-highlighted] { background:var(--fg-08); color:var(--t-strong); }
.hy-menu [data-slot=dropdown-menu-radio-item][data-checked] { color:var(--t-strong); font-weight:600; }
.hy-menu [data-slot=dropdown-menu-radio-item-indicator] svg { color:var(--accent-ink); }
.hy .picker.group-pick { width:auto; height:32px; max-width:220px; padding-inline-start:12px; background:var(--md-surface-high); box-shadow:none; font:inherit; }
.hy .picker.group-pick:hover { background:var(--md-surface-highest, var(--md-surface-high)); }
@media (max-width:1099px) {
}
/* Shape scale (Material 3): 4 extra small, 8 small (buttons, fields, menus, rows), 12 medium (tiles, cards), 16 large (panels). Dialogs keep their own look. */
.hy-menu { border-radius:10px !important; }
/* Elevation by tone: menus get a lighter container and only a small shadow. */
.hy-menu { background:var(--pop) !important; box-shadow:0 4px 12px var(--sh-35), 0 0 0 1px var(--fg-08) !important; }
/* Type scale: body text 14/20 like Windows 11 and M3 body-medium. 12/16 stays for real labels. */
.hy { font-size:14px; line-height:20px; }
.hy .bar > div:first-child .sub { white-space:normal; display:-webkit-box; -webkit-line-clamp:2; -webkit-box-orient:vertical; }
.hy .skip { position:fixed; top:8px; inset-inline-start:8px; z-index:100; height:36px; padding:0 14px; border:0; border-radius:8px; background:var(--md-primary); color:var(--md-on-primary); font-weight:600; cursor:pointer; transform:translateY(-200%); }
.hy .skip:focus-visible { transform:none; outline:2px solid var(--md-on-surface); outline-offset:2px; }

/* The mode's name under its icon in the rail. */
.hy .side.rail .cm-mode { width:76px; height:44px; padding:0 2px; flex-direction:column; justify-content:center; gap:3px; font-size:12px; line-height:16px; }
.hy .cm-mode > span { max-width:100%; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
@media (max-height: 700px) {
  .hy .side.rail .cm-warn ~ .cm-head .cm-time { display:none; }
  /* Pages scroll in a very short window, so the main button stays in reach. */
  .hy .side.rail nav { flex:1 1 0; min-height:0; height:auto; overflow-y:auto; scrollbar-width:none; }
  .hy .side.rail nav > * { flex:none; }
  .hy .side.rail .cm.rail { flex:none; }
}


/* Charts: the scale's top value sits on its line, the window's length under it. */
.hy .spark-max { position:absolute; top:0; inset-inline-start:0; font-size:12px; line-height:14px; color:var(--t2); font-variant-numeric:tabular-nums; pointer-events:none; }
.hy .spark-x { display:flex; justify-content:space-between; margin-top:4px; font-size:12px; line-height:16px; color:var(--t2); }
.hy .stats span > .swatch { display:inline-block; width:10px; height:3px; border-radius:2px; margin-inline-end:6px; vertical-align:middle; }

/* A window this narrow only happens with a large display scale. The details go under the list. */
@media (max-width:760px) {
  .hy .side.rail { width:76px; padding-inline:4px; }
  .hy .side.rail .cm-mode { width:68px; }
  .hy .bar { height:auto; flex-wrap:wrap; gap:8px; padding:14px 14px 10px; }
  .hy .bar > div:first-child { flex:1 0 100%; }
  .hy .bar .search { flex:1 1 140px; width:auto; min-width:0; }
  .hy .body { flex-direction:column; }
  .hy .body > .listwrap { min-height:0; }
  .hy .body > .insp { width:auto; flex:0 1 46%; min-height:0; border-inline:0; border-top:1px solid var(--line); padding:14px; }
  .hy .cols, .hy .cols.with-speed { grid-template-columns:92px minmax(0,1fr); }
  .hy .row > :is(.tags, .act, .spdc), .hy .thead.cols > :nth-child(n+3) { display:none !important; }
  .hy .bar > [style*="flex"] { display:none; }
  .hy .row2 { height:auto; flex-wrap:wrap; row-gap:0; padding-bottom:6px; }
  .hy .row2 > .tabs { flex:1 0 100%; }
  .hy .row2 .speed-all .lbl { display:none; }
  .hy .acols { grid-template-columns:minmax(0,1fr) auto auto; }
  .hy .acols > :is(:nth-child(3), :nth-child(4), :nth-child(5)) { display:none; }
  .hy .tabs { overflow-x:auto; scrollbar-width:none; }
  .hy .tabs > * { flex:none; }
  .hy .ov { grid-template-columns:minmax(0,1fr); }
  .hy .ov > * { grid-column:1 / -1 !important; }
  .hy .ov-side { grid-row:auto; }
  .hy .hero-top { flex-wrap:wrap; }
  .hy .card-h { flex-wrap:wrap; }
  .hy .pg > .stack, .hy .pg > .ov, .hy .set-col { padding-inline:14px; }
  .hy .thead .resort { display:none; }
  .hy .bar .sub, .hy .acols .th { min-width:0; }
}
@media (max-width:600px) { :root[dir=rtl] [data-sonner-toaster] { width:auto; } }

/* One set of controls, shared with the Android app: joined buttons that round off when picked, segmented lists, one switch, one field. */
[data-slot=dialog-overlay] { background:var(--scrim) !important; }
:is(.hy, .hy-dlg) .choice { display:inline-grid; grid-auto-flow:column; grid-auto-columns:minmax(0,auto); gap:2px; }
:is(.hy, .hy-dlg) .choice.full { display:grid; grid-auto-columns:minmax(0,1fr); }
:is(.hy, .hy-dlg) .choice button { height:36px; min-width:52px; padding:0 14px; border:0; border-radius:6px; background:var(--seg); color:var(--t1); font-size:13px; font-weight:500; white-space:nowrap; cursor:pointer; transition:background-color .15s, color .15s, border-radius .22s var(--md-ease-emph); }
:is(.hy, .hy-dlg) .choice button:first-child { border-start-start-radius:18px; border-end-start-radius:18px; padding-inline-start:16px; }
:is(.hy, .hy-dlg) .choice button:last-child { border-start-end-radius:18px; border-end-end-radius:18px; padding-inline-end:16px; }
:is(.hy, .hy-dlg) .choice button:hover:not(:disabled) { background:var(--seg-h); }
:is(.hy, .hy-dlg) .choice button[aria-checked="true"], :is(.hy, .hy-dlg) .choice button[aria-checked="true"]:hover { border-radius:18px; background:var(--pick); color:var(--on-pick); font-weight:600; }
:is(.hy, .hy-dlg) .choice .lab { display:block; overflow:hidden; text-overflow:ellipsis; }
:is(.hy, .hy-dlg) .choice[aria-disabled] { opacity:.5; }
:is(.hy, .hy-dlg) .choice button:disabled { cursor:default; }
:is(.hy, .hy-dlg) .choice button:focus-visible { outline:2px solid var(--t1); outline-offset:-2px; }
:is(.hy, .hy-dlg) [data-slot=switch] { width:46px !important; height:26px !important; flex:none; border:0 !important; border-radius:999px !important; background:var(--sw-off) !important; box-shadow:inset 0 0 0 1.5px var(--sw-edge) !important; cursor:pointer; transition:background-color .18s var(--md-ease), box-shadow .18s !important; }
:is(.hy, .hy-dlg) [data-slot=switch][data-checked] { background:var(--sw-on) !important; box-shadow:none !important; }
:is(.hy, .hy-dlg) [data-slot=switch][data-disabled] { opacity:.4; cursor:default; }
:is(.hy, .hy-dlg) [data-slot=switch-thumb] { display:grid !important; place-items:center; width:20px !important; height:20px !important; background:var(--sw-rest) !important; box-shadow:none !important; scale:.7; translate:3px 0 !important; transition:translate .24s var(--md-ease-emph), scale .2s var(--md-ease-emph), background-color .15s !important; }
:is(.hy, .hy-dlg) [data-slot=switch-thumb]::after { content:""; width:5px; height:9px; margin-top:-3px; border:solid var(--sw-on); border-width:0 2px 2px 0; rotate:42deg; opacity:0; transition:opacity .12s; }
:is(.hy, .hy-dlg) [data-slot=switch][data-checked] [data-slot=switch-thumb] { scale:1; translate:23px 0 !important; background:var(--sw-knob) !important; }
:is(.hy, .hy-dlg) [data-slot=switch][data-checked] [data-slot=switch-thumb]::after { opacity:1; }
:is(.hy, .hy-dlg) [data-slot=switch]:active:not([data-disabled], [data-checked]) [data-slot=switch-thumb] { scale:.85; }
:root[dir=rtl] :is(.hy, .hy-dlg) [data-slot=switch-thumb] { translate:-3px 0 !important; }
:root[dir=rtl] :is(.hy, .hy-dlg) [data-slot=switch][data-checked] [data-slot=switch-thumb] { translate:-23px 0 !important; }
:is(.hy, .hy-dlg) [data-slot=switch]:focus-visible { outline:2px solid var(--t1); outline-offset:2px; }
.hy .ra [data-slot=switch] { margin:0 6px; }
:is(.hy, .hy-dlg) .btn { height:36px; padding:0 16px; border-radius:18px; }
:is(.hy, .hy-dlg) .btn.ghost { background:var(--seg); }
:is(.hy, .hy-dlg) .btn.ghost:hover, .hy .btn.ghost[aria-disabled="true"]:hover { background:var(--seg-h); }
:is(.hy, .hy-dlg) .btn.link { height:28px; padding:0 4px; }
.hy .btn.link.inline { height:auto; padding:0; }
:is(.hy, .hy-dlg) .btn.small, .hy .bulk .btn { height:30px; padding:0 12px; border-radius:15px; }
.hy .btn.danger { background:none; }
.hy .btn.wrap { height:auto; min-height:36px; }
.hy .cm-btn, .hy .cta { border-radius:20px; }
.hy .cmdk-btn { height:36px; border-radius:18px; padding-inline:14px; background:var(--seg); box-shadow:none; }
.hy .cmdk-btn:hover { background:var(--seg-h); }
.hy .nav { border-radius:12px; }
.hy .nav[aria-current], .hy .nav[aria-current]:hover { background:var(--seg); }
.hy .search { background:var(--seg) !important; }
.hy .search:hover { background:var(--seg-h) !important; }
.hy .field { height:36px; padding:0 14px; border-radius:12px; background:var(--seg); box-shadow:none; transition:background-color .15s, box-shadow .15s; }
.hy .field:hover { background:var(--seg-h); box-shadow:none; }
.hy .field:focus-within { background:var(--seg); box-shadow:inset 0 0 0 2px var(--t1); }
.hy .field:has(input[aria-invalid]) { box-shadow:inset 0 0 0 2px var(--md-error); }
.hy .field.labeled { height:52px; padding:6px 14px 4px; }
.picker { height:36px !important; padding:0 12px 0 14px; border-radius:18px; background:var(--seg); box-shadow:none; }
:root[dir=rtl] .picker { padding:0 14px 0 12px; }
.picker:hover, .picker[data-popup-open] { background:var(--seg-h); }
.hy-dlg textarea { background:var(--seg) !important; box-shadow:none !important; border-radius:12px !important; caret-color:var(--md-primary); }
.hy-dlg textarea:focus { box-shadow:inset 0 0 0 2px var(--t1) !important; }
.hy .slider { display:flex; align-items:center; gap:16px; flex:none; }
.hy .slider input { width:240px; height:28px; border-radius:6px; }
.hy .slider input::-webkit-slider-runnable-track { height:14px; border-radius:7px; background:linear-gradient(to right, var(--sw-on) calc(var(--at) - 6px), transparent calc(var(--at) - 6px) calc(var(--at) + 6px), var(--seg) calc(var(--at) + 6px)); }
:root[dir=rtl] .hy .slider input::-webkit-slider-runnable-track { background:linear-gradient(to left, var(--sw-on) calc(var(--at) - 6px), transparent calc(var(--at) - 6px) calc(var(--at) + 6px), var(--seg) calc(var(--at) + 6px)); }
.hy .slider input::-webkit-slider-thumb { width:4px; height:28px; margin-top:-7px; border-radius:2px; background:var(--t1) !important; box-shadow:none; transition:none; }
.hy .slider input:active::-webkit-slider-thumb { transform:none; }
.hy .slider input:focus-visible { outline-offset:4px; }
.hy .slider output { min-width:44px; font-family:var(--display); font-size:17px; font-weight:700; }

/* Settings: every section on one page, and a list that shows where you are and what each one is set to. */
.hy .set-body { flex:1; min-height:0; display:flex; }
.hy .set-side { width:236px; flex:none; display:flex; flex-direction:column; min-height:0; }
.hy .set-side h1 { margin:0; padding:20px 24px 14px; font-family:var(--display); font-size:22px; line-height:28px; font-weight:700; letter-spacing:-.015em; }
.hy .set-nav { position:relative; flex:1; min-height:0; overflow:auto; padding:0 0 16px 12px; display:flex; flex-direction:column; gap:2px; scrollbar-width:none; }
:root[dir=rtl] .hy .set-nav { padding:0 12px 16px 0; }
.hy .set-nav button { position:relative; flex:none; display:flex; align-items:center; gap:14px; height:48px; padding:0 14px; border:0; border-radius:16px; background:none; color:var(--t1); text-align:start; cursor:pointer; }
.hy .set-nav button::before { content:""; position:absolute; inset:0; border-radius:16px; background:var(--cell); opacity:0; transition:opacity .15s; }
.hy .set-nav button:hover::before { opacity:1; }
.hy .set-nav .at { position:absolute; inset:0; border-radius:16px; background:var(--seg); }
.hy .set-nav svg { position:relative; flex:none; color:var(--t2); transition:color .15s; }
.hy .set-nav .nt { position:relative; min-width:0; display:flex; flex-direction:column; }
.hy .set-nav .nt > * { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; transition:color .15s; }
.hy .set-nav b { font-size:13px; line-height:18px; font-weight:600; }
.hy .set-nav small { font-size:12px; line-height:16px; color:var(--t2); font-variant-numeric:tabular-nums; unicode-bidi:plaintext; text-align:start; }
.hy .set-nav .nt-two { display:flex; gap:12px; }
.hy .set-nav button[aria-current] :is(svg, small) { color:var(--accent-ink); }
.hy .set-scroll { flex:1; min-width:0; overflow:auto; scrollbar-gutter:stable; overflow-anchor:none; }
.hy .set-col { max-width:760px; margin:0 auto; padding:20px 28px 64px; }
.hy .set-sec + .set-sec { margin-top:60px; }
.hy .set-top { margin-bottom:18px; padding-inline-start:2px; }
.hy .set-top h2 { margin:0; font-family:var(--display); font-size:26px; line-height:32px; font-weight:700; letter-spacing:-.02em; }
.hy .set-top p { margin:4px 0 0; max-width:62ch; color:var(--t2); text-wrap:pretty; }
.hy .set-group + .set-group, .hy .set-sec > div:not(:first-child) + .set-group { margin-top:24px; }
.hy .set-group > header { display:flex; align-items:center; justify-content:space-between; gap:12px; min-height:24px; margin-bottom:8px; padding-inline-start:2px; }
.hy .set-group h3 { margin:0; font-size:13px; line-height:18px; font-weight:600; color:var(--t2); }
.hy .group-p { margin:-4px 2px 10px; font-size:13px; line-height:18px; color:var(--t2); text-wrap:pretty; }
.hy .set-note { margin:10px 2px 0; font-size:12.5px; line-height:18px; color:var(--t2); text-wrap:pretty; }
.hy .set-note + .srows { margin-top:14px; }
.hy .srows, .hy .subs-list { margin:0; padding:0; list-style:none; display:flex; flex-direction:column; gap:2px; }
.hy .srow, .hy .subs-list li { position:relative; border-radius:6px; background:var(--cell); }
:is(.srows, .subs-list) > :first-child { border-start-start-radius:18px !important; border-start-end-radius:18px !important; }
:is(.srows, .subs-list) > :last-child { border-end-start-radius:18px !important; border-end-end-radius:18px !important; }
.hy .srow { display:flex; align-items:center; flex-wrap:wrap; gap:10px 24px; min-height:64px; padding:12px 18px; transition:background-color .15s; }
.hy .srow.flip { cursor:pointer; }
.hy .srow.flip:hover { background:var(--cell-h); }
.hy .srow > .srow-t { flex:1 1 240px; display:flex; flex-direction:column; gap:1px; min-width:0; }
.hy .srow b { font-size:14px; line-height:20px; font-weight:600; }
.hy .srow small { font-size:12.5px; line-height:18px; color:var(--t2); text-wrap:pretty; }
.hy .srow-n { display:flex; align-items:center; gap:4px; min-height:20px; }
.hy .srow > .choice, .hy .srow > .auto-hours { flex:0 1 auto; max-width:100%; }
.hy .auto-hours { flex-direction:column; align-items:flex-end; gap:8px; }
.hy .srow.nested { padding-inline-start:36px; }
.hy .srow[aria-disabled="true"] > .srow-t { opacity:.55; }
.hy .srow.col { flex-direction:column; align-items:stretch; flex-wrap:nowrap; gap:12px; padding-block:14px 18px; }
.hy .srow.col > .srow-t { flex:none; }
.hy .srow small.hk-err { color:var(--md-error); margin-top:4px; }
.hy .srow .frag-note { flex-basis:100%; order:9; color:var(--md-error); }
.hy .srow > .choice + .sw-chips { flex-basis:100%; }
.hy .srow-v { color:var(--t2); }
.hy .found { position:relative; }
.hy .found::after { content:""; position:absolute; inset:0; border-radius:inherit; background:var(--ink-18); pointer-events:none; animation:set-found 1.6s var(--md-ease) both; }
@keyframes set-found { 40% { opacity:1; } to { opacity:0; } }
:root[data-reduce-motion] .hy .found::after { animation:none; }
.hy .help-btn { position:relative; width:24px; height:24px; margin-block:-2px; padding:0; flex:none; display:grid; place-items:center; border:0; border-radius:50%; background:none; color:var(--t3); cursor:pointer; transition:background-color .15s, color .15s; }
.hy .help-btn:hover, .hy .help-btn[data-popup-open] { background:var(--seg); color:var(--t1); }
.hy-dlg.help-pop { width:320px; padding:14px 16px !important; border-radius:16px !important; background:var(--pop) !important; box-shadow:0 12px 32px var(--sh-50), 0 0 0 1px var(--fg-09) !important; }
.help-pop p { margin:0; font-size:13px; line-height:19px; color:var(--t1); text-wrap:pretty; }

/* Big options side by side. The picked one fills and rounds off. */
.hy .tiles { display:grid; grid-auto-flow:column; grid-auto-columns:minmax(0,1fr); gap:2px; }
.hy .tile { position:relative; min-width:0; display:flex; flex-direction:column; border:0; border-radius:6px; background:var(--cell); color:var(--t1); text-align:start; cursor:pointer; transition:background-color .15s, color .15s, border-radius .22s var(--md-ease-emph); }
.hy .tile:first-child { border-start-start-radius:18px; border-end-start-radius:18px; }
.hy .tile:last-child { border-start-end-radius:18px; border-end-end-radius:18px; }
.hy .srow .tile { background:var(--seg); }
.hy .tile:hover:not(:disabled) { background:var(--cell-h); }
.hy .srow .tile:hover:not(:disabled) { background:var(--seg-h); }
.hy .tile[aria-checked=true], .hy .srow .tile[aria-checked=true], .hy .tile[aria-checked=true]:hover:not(:disabled) { border-radius:18px; background:var(--pick); color:var(--on-pick); }
.hy .tile:disabled { cursor:default; opacity:.55; }
.hy .tile:focus-visible { outline:2px solid var(--t1); outline-offset:-2px; }
.hy .mode-opt { gap:14px; padding:18px; }
.hy .mode-h { display:flex; align-items:center; gap:10px; }
.hy .mode-h b { font-family:var(--display); font-size:17px; line-height:24px; font-weight:700; letter-spacing:-.01em; }
.hy .mode-h svg { flex:none; color:var(--accent-ink); }
.hy .mode-reach { display:flex; flex-direction:column; gap:7px; font-size:12.5px; line-height:18px; }
.hy .mode-reach > span { display:flex; gap:8px; }
.hy .mode-reach svg { flex:none; margin-top:2px; color:var(--accent-ink); }
.hy .mode-reach .no, .hy .mode-reach .no svg { color:var(--t3); }
.hy .mode-opt[aria-checked=true] :is(svg, .no, .no svg) { color:inherit; }
.hy .mode-opt[aria-checked=true] .no { opacity:.72; }
.hy .themes { max-width:none; }
.hy .theme-opt { gap:10px; padding:10px 10px 12px; font-size:13px; font-weight:600; text-align:center; }
.tp { position:relative; display:block; height:92px; border-radius:10px; overflow:hidden; }
.tp-win { position:absolute; inset:0; display:flex; gap:6px; padding:8px; direction:ltr; }
.tp-win.light { background:var(--pv-l-side); }
.tp-win.dark { background:var(--pv-d-bg); }
.theme-opt.system .tp-win.dark { clip-path:polygon(58% 0, 100% 0, 100% 100%, 42% 100%); }
.tp-side { width:28%; border-radius:6px; }
.tp-main { flex:1; display:flex; flex-direction:column; gap:7px; padding:10px 9px; border-radius:6px; }
.tp-win.light :is(.tp-side, .tp-main) { background:var(--pv-l-bg); }
.tp-win.dark :is(.tp-side, .tp-main) { background:var(--pv-d-side); }
.tp-main i { height:6px; border-radius:3px; }
.tp-win.light .tp-main i { background:var(--pv-l-line); }
.tp-win.dark .tp-main i { background:var(--pv-d-line); }
.tp-main i:first-child { width:45%; }
.tp-main i:nth-child(2) { width:80%; }
.tp-main i:last-child { width:36%; height:14px; margin-top:auto; border-radius:7px; }
.tp-win .tp-main i:last-child { background:var(--pv-ink); }
.hy .port-tile { gap:2px; padding:16px 18px; cursor:text; }
.hy .port-tile > b { font-size:14px; line-height:20px; font-weight:600; }
.hy .port-tile > small { order:3; font-size:12.5px; line-height:18px; color:var(--t2); text-wrap:pretty; }
.hy .port-tile .num-field { align-items:stretch; order:2; margin:8px 0 6px; }
.hy .port-tile .field { width:100%; height:48px; padding:0 14px; border-radius:14px; gap:0; font-family:var(--display); font-size:22px; line-height:28px; font-weight:700; letter-spacing:-.01em; font-variant-numeric:tabular-nums; direction:ltr; }
.hy .port-tile .field .pre { color:var(--t3); font-weight:500; }
.hy .port-tile .field input { font-weight:700; letter-spacing:inherit; text-align:left; font-family:inherit; }
.hy .probe-custom { display:flex; flex-wrap:wrap; gap:8px; }
.hy .probe-custom .field { flex:1 1 220px; }
.hy .srow.engine { gap:16px; flex-wrap:nowrap; }
.hy .srow.engine .glyph { flex:none; }
.hy .srow.engine b { font-family:var(--display); font-size:17px; line-height:24px; font-weight:700; }
.hy .bypass { width:100%; min-height:60px; resize:none; field-sizing:content; border:0; border-radius:12px; padding:10px 14px; background:var(--seg); color:var(--t1); font:12.5px/20px "Cascadia Mono",Consolas,ui-monospace,Menlo,monospace; outline:none; direction:ltr; transition:background-color .15s; }
.hy .bypass:hover { background:var(--seg-h); }
.hy .bypass:focus { background:var(--seg); box-shadow:inset 0 0 0 2px var(--t1); }
.hy .subs-list li { display:flex; align-items:center; gap:12px; min-height:72px; padding:12px 10px 12px 18px; }
:root[dir=rtl] .hy .subs-list li { padding:12px 18px 12px 10px; }
.hy .sub-who b { font-size:14px; line-height:20px; font-weight:600; }
.hy .sub-meter { width:88px; height:6px; border-radius:3px; background:var(--seg); }
.hy .subs-empty { border-radius:18px; background:var(--cell); box-shadow:none; padding:16px 18px; }
.hy .sub-ic { width:40px; height:40px; border-radius:12px; display:grid; place-items:center; background:var(--org-12); color:var(--org-t); flex:none; }
.hy .sw-chip { height:36px; padding-inline:10px 6px; border-radius:18px; background:var(--seg); box-shadow:none; font-weight:500; }
.hy .sw-chip button { border-radius:50%; }
.hy .hk-field { height:36px; border-radius:12px; background:var(--seg); box-shadow:none; }
.hy .hk-field:hover { background:var(--seg-h); }
.hy .hk-field.rec { box-shadow:inset 0 0 0 2px var(--t1); }
.hy .hk-keys kbd { min-width:26px; height:24px; display:inline-grid; place-items:center; padding:0 7px; border-radius:7px; font-size:12px; font-weight:500; color:var(--t1); background:var(--seg); box-shadow:none; }
.hy .hk-field .hk-keys kbd { background:var(--cell); }
.hy .about-mark { display:flex; align-items:center; gap:18px; margin-bottom:20px; }
.hy .about-mark span { display:flex; flex-direction:column; }
.hy .about-mark b { font-family:var(--display); font-size:26px; line-height:32px; font-weight:800; letter-spacing:-.02em; }
.hy .about-mark small { font-size:13px; line-height:18px; color:var(--t2); }
.hy .upd-card { gap:14px; padding:18px; border-radius:18px; background:var(--cell); box-shadow:none; }
.hy .upd-card .upd-auto { min-height:0; margin:0 -18px -18px; padding:14px 18px; border-top:2px solid var(--panel); }
.hy .donate { position:relative; display:flex; align-items:center; gap:16px; margin:20px 0; padding:18px; border-radius:18px; background:var(--cell); }
.hy .donate-t { flex:1; min-width:0; display:flex; flex-direction:column; gap:2px; }
.hy .donate-t b { font-size:15px; line-height:20px; font-weight:700; }
.hy .donate-t small { font-size:13px; line-height:18px; color:var(--t2); text-wrap:pretty; }
.hy .bmc { flex:none; padding:0; border:0; border-radius:10px; background:none; overflow:hidden; cursor:pointer; transition:transform .15s var(--md-ease), opacity .15s; }
.hy .bmc img { display:block; width:196px; height:55px; }
.hy .bmc:hover { opacity:.88; }
.hy .bmc:active { transform:scale(.97); }
.hy .bmc:focus-visible { outline:2px solid var(--t1); outline-offset:3px; }
.hy .about-love { display:flex; align-items:center; gap:5px; margin:16px 2px 0; font-size:12.5px; color:var(--t2); }
.hy .sw-flag.none, .sw-flag.none { display:grid; place-items:center; color:var(--t2); }

/* The command window stays put while its list changes. */
.hy-dlg.hy-cmd { top:max(48px, 12vh) !important; translate:-50% 0 !important; padding:0 !important; gap:0 !important; overflow:hidden; border-radius:14px !important; background:var(--pop) !important; box-shadow:0 24px 64px var(--sh-55), 0 0 0 1px var(--fg-09) !important; }
.hy-cmd .cmd-search { display:flex; align-items:center; gap:12px; height:56px; padding:0 18px; color:var(--t2); border-bottom:1px solid var(--fg-08); }
.hy-cmd [cmdk-input] { flex:1; min-width:0; height:100%; border:0; background:none; color:var(--t1); font:inherit; font-size:16px; outline:none; caret-color:var(--md-primary); }
.hy-cmd [cmdk-input]::placeholder { color:var(--t2); }
.hy-cmd [cmdk-list] { height:min(432px, 62vh); overflow:auto; padding:6px 8px 8px; scroll-padding-block:32px 8px; overscroll-behavior:contain; }
.hy-cmd [cmdk-group-heading] { padding:12px 10px 6px; font-size:12px; line-height:16px; font-weight:500; color:var(--t2); }
.hy-cmd [cmdk-item] { display:flex; align-items:center; gap:12px; min-height:40px; padding:0 10px; border-radius:8px; color:var(--t1); font-size:14px; cursor:pointer; user-select:none; content-visibility:auto; contain-intrinsic-size:auto 40px; }
.hy-cmd [cmdk-item] > svg { width:18px; height:18px; stroke-width:1.75; color:var(--t2); flex:none; }
.hy-cmd [cmdk-item] > .sw-flag { width:18px; height:18px; }
.hy-cmd [cmdk-item][data-selected=true] { background:var(--fg-09); }
.hy-cmd [cmdk-item][data-selected=true] > svg { color:var(--t1); }
.hy-cmd [cmdk-item][data-disabled=true] { color:var(--t2); cursor:default; }
.hy-cmd .cmd-name { min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; unicode-bidi:plaintext; }
.hy-cmd .cmd-in { flex:none; font-size:13px; color:var(--t2); }
.hy-cmd .cmd-meta, .hy-cmd .cmd-key { margin-inline-start:auto; display:flex; align-items:center; gap:8px; padding:0; font:inherit; font-size:12.5px; color:var(--t2); white-space:nowrap; box-shadow:none; opacity:1; font-variant-numeric:tabular-nums; }
:root[dir=rtl] .hy-cmd .cmd-key { margin-left:0; margin-right:auto; }
.hy-cmd .cmd-meta svg { color:var(--accent-ink); }
.hy-cmd [cmdk-empty] { display:flex; flex-direction:column; align-items:center; gap:4px; padding:72px 24px; text-align:center; color:var(--t2); }
.hy-cmd [cmdk-empty] b { font-weight:500; color:var(--t1); }

@media (max-width:1060px) {
  .hy .slider input { width:170px; }
}

@media (max-width:1099px) {
  .hy .set-body { flex-direction:column; }
  .hy .set-side { width:auto; }
  .hy .set-side h1 { padding:14px 16px 8px; }
  .hy .set-nav, :root[dir=rtl] .hy .set-nav { flex:none; flex-direction:row; gap:2px; padding:0 12px 10px; overflow-x:auto; overflow-y:hidden; }
  .hy .set-nav button { gap:8px; height:36px; border-radius:18px; }
  .hy .set-nav :is(button::before, .at) { border-radius:18px; }
  .hy .set-nav small { display:none; }
  .hy .set-col { width:100%; padding-top:12px; }
  .hy .set-nav[data-after]:not([data-before]) { mask-image:linear-gradient(to right, var(--t1) calc(100% - 48px), transparent); }
  .hy .set-nav[data-before]:not([data-after]) { mask-image:linear-gradient(to left, var(--t1) calc(100% - 48px), transparent); }
  .hy .set-nav[data-before][data-after] { mask-image:linear-gradient(to right, transparent, var(--t1) 48px calc(100% - 48px), transparent); }
  :root[dir=rtl] .hy .set-nav[data-after]:not([data-before]) { mask-image:linear-gradient(to left, var(--t1) calc(100% - 48px), transparent); }
  :root[dir=rtl] .hy .set-nav[data-before]:not([data-after]) { mask-image:linear-gradient(to right, var(--t1) calc(100% - 48px), transparent); }
}
@media (max-width:640px) {
  .hy .set-col { padding:10px 14px 40px; }
  .hy .srow { padding-inline:14px; }
  .hy .tiles:not(.themes) { grid-auto-flow:row; grid-auto-columns:auto; }
  .hy .tiles:not(.themes) .tile { border-radius:6px; }
  .hy .tiles:not(.themes) .tile:first-child { border-radius:18px 18px 6px 6px; }
  .hy .tiles:not(.themes) .tile:last-child { border-radius:6px 6px 18px 18px; }
  .hy .tiles .tile[aria-checked=true] { border-radius:18px !important; }
  .hy .donate { flex-wrap:wrap; }
  .hy .donate-t { flex-basis:60%; }
  .hy .sub-usage { flex-wrap:wrap; white-space:normal; gap:4px 8px; }
  .hy .srow > .choice { width:100%; grid-auto-columns:minmax(0,1fr); }
  .hy .srow > .choice button { min-width:0; padding-inline:6px; }
}

/* Windows contrast themes drop backgrounds and shadows, which draw most states here. */
@media (forced-colors: active) {
  :is(.hy, .hy-dlg) :is(button, input, textarea, .field, .search, .picker) { border:1px solid ButtonBorder; }
  :is(.hy, .hy-dlg) :is(.field, .search) input { border:0; }
  :is(.hy, .hy-dlg) .choice { border:1px solid ButtonBorder; }
  :is(.hy, .hy-dlg) :is(.choice, .tabs) button[aria-checked="true"], :is(.hy, .hy-dlg) :is(.tile, .add-src)[aria-checked=true], .add-dlg .add-src[aria-selected=true], .hy .nav[aria-current], .hy .set-nav button[aria-current] {
    forced-color-adjust:none; background:Highlight !important; color:HighlightText !important; }
  :is(.hy, .hy-dlg) :is(.choice, .tabs) button[aria-checked="true"] *, :is(.hy, .hy-dlg) .mode-opt[aria-checked=true] *, .hy .nav[aria-current] *, .add-dlg .add-src[aria-selected=true] * { background:none !important; color:HighlightText !important; }
  :is(.hy, .hy-dlg) [data-slot=switch] { forced-color-adjust:none; border:2px solid ButtonText !important; background:ButtonFace !important; }
  :is(.hy, .hy-dlg) [data-slot=switch] [data-slot=switch-thumb] { background:ButtonText !important; }
  :is(.hy, .hy-dlg) [data-slot=switch][data-checked] { background:Highlight !important; }
  :is(.hy, .hy-dlg) [data-slot=switch][data-checked] [data-slot=switch-thumb] { background:HighlightText !important; }
  .hy .row:is(.active, .picked) { outline:2px solid Highlight; outline-offset:-2px; }
  .hy .list:focus-visible .row.active { outline:4px double ButtonText; outline-offset:-4px; }
  .hy-cmd [cmdk-item][data-selected=true] { forced-color-adjust:none; background:Highlight !important; }
  .hy-cmd [cmdk-item][data-selected=true], .hy-cmd [cmdk-item][data-selected=true] * { color:HighlightText !important; }
  .hy-dlg { border:1px solid CanvasText; }
  .hy :is(.swatch, .meter, .sub-meter), .hy :is(.meter, .sub-meter) i, .hy :is(.route, .hroute) li::before, .hy :is(.route, .hroute) li::after { forced-color-adjust:none; }
  .nw-list button[aria-selected=true] { forced-color-adjust:none; background:Highlight; color:HighlightText; }
  .nw-run i, .nw-lane, .nw-stops span::after { background:CanvasText; forced-color-adjust:none; }
  .hy .btn:disabled, .hy .cm-btn:disabled { color:GrayText; border-color:GrayText; }
}

/* Who uses the connection. */
.hy .cm-who { width:100%; min-height:58px; padding:9px 12px; border:0; border-radius:16px; background:var(--cell); color:var(--t1); display:flex; align-items:center; gap:10px; text-align:start; cursor:pointer; transition:background-color .15s; }
.hy .cm-who:hover:not(:disabled), .hy .cm-who[data-popup-open] { background:var(--cell-h); }
.hy .cm-who:focus-visible { outline:2px solid var(--t1); outline-offset:-2px; }
.hy .cm-who:disabled { cursor:default; opacity:.6; }
.hy .cm-who > svg { flex:none; color:var(--t2); }
.hy .cm-who > .go { color:var(--t3); }
.hy .cm-who > span, .who-menu [role=menuitemradio] > span:has(b) { flex:1; min-width:0; }
.hy .cm-who b, .who-menu b { display:block; font-size:14px; line-height:20px; font-weight:600; }
.hy .cm-who small, .who-menu small { display:block; font-size:12px; line-height:17px; font-weight:400; color:var(--t2); }
.hy-menu.who-menu { width:300px; padding:6px !important; border-radius:20px !important; }
.who-menu [role=group] { display:grid; gap:2px; }
.hy-menu.who-menu [role=menuitemradio] { height:auto; min-height:62px; padding:10px 14px; border-radius:4px; background:var(--cell); display:flex; gap:14px; align-items:center; white-space:normal; }
.hy-menu.who-menu [role=menuitemradio]:first-child { border-start-start-radius:14px; border-start-end-radius:14px; }
.hy-menu.who-menu [role=menuitemradio]:last-child { border-end-start-radius:14px; border-end-end-radius:14px; }
.hy-menu.who-menu [role=menuitemradio][data-highlighted] { background:var(--cell-h); }
.hy-menu.who-menu [role=menuitemradio][aria-checked=true] { background:var(--pick); color:var(--on-pick); border-radius:14px; }
.who-menu [role=menuitemradio] svg { flex:none; width:20px; height:20px; color:var(--t2); }
.who-menu [role=menuitemradio][aria-checked=true] :is(svg, small) { color:inherit; }
.who-menu [data-slot=dropdown-menu-radio-item-indicator] { display:none; }
:root[dir=rtl] .hy .cm-who small { font-size:11.5px; white-space:nowrap; }
@media (max-height: 700px) { .hy .cm-who { min-height:50px; padding-block:6px; } }

/* Servers, until there is one. */
.hy .fr { flex:1; min-height:0; container-type:inline-size; border-top:1px solid var(--line); }
.hy .fr-in { height:100%; display:grid; grid-template-columns:minmax(0,1fr) minmax(0,1fr); }
.hy .fr-side { min-height:0; overflow:auto; display:flex; flex-direction:column; justify-content:safe center; padding:24px 32px; }
.hy .fr-col { width:100%; max-width:460px; margin-inline:auto; }
.hy .fr h2 { margin:0; font-family:var(--display); font-size:32px; line-height:38px; font-weight:700; letter-spacing:-.028em; text-wrap:balance; }
:root[dir=rtl] .hy .fr h2 { font-family:"TunRay Flags","Vazirmatn Variable",var(--display); letter-spacing:0; line-height:46px; }
.hy .fr-col > p { margin:8px 0 0; font-size:14px; line-height:21px; color:var(--t2); }
.hy .fr-field { margin-top:24px; min-height:56px; padding:6px; padding-inline-start:20px; border-radius:28px; background:var(--seg); display:flex; align-items:center; gap:10px; transition:background-color .15s; cursor:text; }
.hy .fr-field:hover, .hy .fr-field:focus-within { background:var(--seg-h); }
.hy .fr-field textarea { flex:1; min-width:0; field-sizing:content; max-height:66px; padding:0; border:0; outline:0; background:none; color:var(--t1); font:inherit; font-size:14px; line-height:22px; white-space:pre; resize:none; overflow:auto; scrollbar-width:none; }
.hy .fr-field.filled textarea { font-size:13px; }
.hy .fr-field textarea::placeholder { color:var(--ph); opacity:1; }
.hy .fr-field .btn { flex:none; height:44px; padding:0 20px; border-radius:22px; font-weight:600; }
.hy .fr-seen { min-height:20px; margin-top:10px; padding-inline-start:20px; display:flex; flex-wrap:wrap; column-gap:7px; font-size:12.5px; line-height:20px; color:var(--t2); }
.hy .fr-seen span + span { margin-inline-start:7px; color:var(--t2); }
.hy .search[hidden] { display:none; }
.hy .bar:has(.search[hidden]) > div:first-child { flex:1 1 0; }
.hy .fr-seen svg { flex:none; margin-top:3px; }
.hy .fr-seen.ok { color:var(--accent-ink); }
.hy .fr-seen.no { color:var(--amb-t); }
.hy .fr-ways { margin-top:28px; display:grid; gap:2px; }
.hy .fr-way { min-height:68px; padding:12px 18px; border:0; border-radius:4px; background:var(--cell); display:flex; align-items:center; gap:16px; text-align:start; cursor:pointer; transition:background-color .15s; }
.hy .fr-way:first-child { border-start-start-radius:18px; border-start-end-radius:18px; }
.hy .fr-way:last-child { border-end-start-radius:18px; border-end-end-radius:18px; }
.hy .fr-way:hover:not(:disabled) { background:var(--cell-h); }
.hy .fr-way:focus-visible { outline:2px solid var(--t1); outline-offset:-2px; }
.hy .fr-way > svg { flex:none; color:var(--t2); }
.hy .fr-way > span { flex:1; min-width:0; }
.hy .fr-way b { display:block; font-size:14px; line-height:20px; font-weight:600; }
.hy .fr-way small { display:block; font-size:12.5px; line-height:18px; color:var(--t2); }
.hy .fr-way .go { color:var(--t3); transition:transform .2s var(--md-ease-emph); }
.hy .fr-way:hover .go { transform:translateX(3px); }
:root[dir=rtl] .hy .fr-way .go { transform:scaleX(-1); }
:root[dir=rtl] .hy .fr-way:hover .go { transform:translateX(-3px) scaleX(-1); }
:is(.hy, .hy-dlg) .wmap { position:relative; min-height:0; margin:12px; margin-inline-start:0; border-radius:16px; overflow:hidden; background:var(--map-sea); }
:is(.hy, .hy-dlg) .wmap canvas { position:absolute; inset:0; width:100%; height:100%; }
:is(.hy, .hy-dlg) .wmap::after { content:""; position:absolute; inset:0; border-radius:inherit; box-shadow:inset 0 0 0 1px var(--line); }
:is(.hy, .hy-dlg) .wmap-pins > * { position:absolute; animation:wmap-in .3s .55s both; }
:is(.hy, .hy-dlg) .wmap-dot { width:10px; height:10px; margin:-5px; border-radius:50%; background:var(--t-strong); box-shadow:0 0 0 2.5px var(--map-pin); }
:is(.hy, .hy-dlg) .wmap-pins .sw-flag { width:24px; height:24px; border-radius:50%; overflow:hidden; box-shadow:none; }
:is(.hy, .hy-dlg) .wmap-pins .sw-flag img { width:100%; height:100%; border-radius:50%; object-fit:cover; }
:is(.hy, .hy-dlg) .wmap-pill { height:32px; padding:0 4px; padding-inline-end:12px; border-radius:16px; background:var(--map-pin); box-shadow:inset 0 0 0 1px var(--map-edge), 0 3px 10px var(--map-shade); color:var(--t1); display:flex; align-items:center; gap:8px; font-size:13px; font-weight:700; font-variant-numeric:tabular-nums; }
:is(.hy, .hy-dlg) .wmap-pill:has(.sw-flag:only-child):not(.many) { padding:4px; }
:is(.hy, .hy-dlg) .wmap-home { width:52px; height:62px; margin:-60px 0 0 -26px; animation:none; filter:drop-shadow(0 4px 8px var(--map-shade)); }
:is(.hy, .hy-dlg) .wmap-home path { fill:var(--map-pin); stroke:var(--map-edge); stroke-width:1; }
:is(.hy, .hy-dlg) .wmap-pins .wmap-home .sw-flag { position:absolute; left:7px; top:9px; width:38px; height:38px; }
@keyframes wmap-in { from { opacity:0; } }
@container (max-width: 720px) {
  .hy .fr-in { grid-template-columns:minmax(0,1fr); grid-template-rows:clamp(120px, 30%, 240px) minmax(0,1fr); }
  :is(.hy, .hy-dlg) .wmap { order:-1; margin:12px 12px 0; }
  .hy .fr-side { padding:20px 24px; }
}
@container (max-width: 520px) {
  .hy .fr h2 { font-size:26px; line-height:32px; }
  .hy .fr-side { padding-inline:16px; }
}

/* A new rule: what it is about, then where that goes. */
.hy .addrule { display:grid; gap:10px; padding:16px 0; }
.hy .add-field { min-height:56px; padding:6px; padding-inline-start:20px; border-radius:28px; background:var(--seg); display:flex; align-items:center; gap:6px; transition:background-color .15s; }
.hy .add-field:hover, .hy .add-field:focus-within { background:var(--seg-h); }
.hy .add-field input { flex:1; min-width:0; border:0; outline:0; background:none; color:var(--t1); font:inherit; font-size:14px; text-overflow:ellipsis; }
.hy .add-field input::placeholder { color:var(--ph); opacity:1; }
.hy .add-field .add-wrap { display:inline-flex; }
.hy .add-field .btn { height:44px; padding:0 18px; border-radius:22px; font-weight:600; }
.hy .add-field .btn.ghost { background:none; }
.hy .add-field .btn.ghost:hover:not(:disabled), .hy .add-field .btn.ghost[data-popup-open] { background:var(--fg-08); }
.hy .way-opt { flex-direction:row; align-items:center; gap:14px; min-height:64px; padding:11px 18px; }
.hy .way-opt > svg { flex:none; color:var(--t2); }
.hy .way-opt > span { min-width:0; }
.hy .way-opt b { display:block; font-size:14px; line-height:20px; font-weight:600; }
.hy .way-opt small { display:block; font-size:12.5px; line-height:18px; color:var(--t2); }
.hy .way-opt[aria-checked=true] :is(svg, small), .hy .way-opt[aria-checked=true] > svg { color:inherit; }


.hy .hk-field.unset { display:inline-flex; flex-direction:row; align-items:center; min-width:0; padding:0 16px 0 14px; border-radius:18px; gap:8px; font-weight:600; font-size:13px; }
.hy .hk-field.unset svg { flex:none; width:16px; height:16px; color:var(--t2); }
.hy .hk-field:not(.unset) { min-width:0; padding:0; background:none; }
.hy .hk-field:not(.unset):hover kbd { background:var(--seg-h); }
.hy .hk-field.rec { min-width:148px; padding:0 14px; border-radius:18px; background:var(--seg); }
.hy .hk-field .hk-keys kbd { min-width:36px; height:36px; padding:0 11px; border-radius:10px; font-size:13px; font-weight:600; background:var(--seg); box-shadow:inset 0 -2px 0 var(--fg-10); }
.hy .hk-field.rec .hk-keys kbd { height:26px; min-width:28px; border-radius:8px; background:var(--cell); }


.hy .picker.set-pick.home { height:56px !important; min-width:230px; padding:0 14px 0 10px; border-radius:28px; gap:14px; }
:root[dir=rtl] .hy .picker.set-pick.home { padding:0 10px 0 14px; }
.hy .home .sw-cur { gap:12px; flex:1; }
.hy .home .sw-flag { width:36px; height:36px; }
.hy .home .picker-cur { text-align:start; }
.hy .home :is(b, small) { display:block; }

/* TunRay, its version and its updates are one block. */
.hy .about-mark { margin-bottom:2px; padding:20px 18px; border-radius:18px 18px 6px 6px; background:var(--cell); }
.hy .about-mark:has(+ #set-update:empty) { border-radius:18px; }
.hy #set-update .upd-card { border-radius:6px 6px 18px 18px; }
.hy .about-link { display:inline-flex; align-items:center; gap:7px; }
.hy .about-link svg { color:var(--t3); }
.hy .about-link:hover { text-decoration:none; }
.hy .about-link:hover svg { color:var(--t1); }
@media (max-width: 760px) {
  .hy .add-field { flex-wrap:wrap; padding:6px; }
  .hy .add-field input { flex:1 0 100%; height:40px; padding-inline:14px; }
  .hy .add-field .btn.ghost { margin-inline-end:auto; }
}
.hy .probe-field { padding-inline-end:4px; }
.hy .probe-field input { direction:ltr; }
:root[dir=rtl] .hy .probe-field input { text-align:right; }
.hy-dlg.sent-dlg { max-width:560px !important; max-height:calc(100dvh - 48px); grid-template-rows:auto minmax(0,1fr); }
.sent { overflow-y:auto; padding-inline-end:12px; outline:none; }
.sent h3 { margin:18px 0 6px; font-size:14px; line-height:20px; font-weight:600; }
.sent section:first-child h3 { margin-top:4px; }
.sent p { margin:0 0 8px; font-size:13.5px; line-height:21px; color:var(--t2); text-wrap:pretty; }
/* Backup */
.hy .bk { display:grid; grid-template-columns:minmax(0,1fr) minmax(0,1fr); gap:2px; }
.hy .about-mark > .btn { margin-inline-start:auto; }
.hy .bk-stage { display:grid; min-height:216px; padding:26px 26px 0; border-radius:6px; border-start-start-radius:18px; background:var(--map-sea); overflow:hidden; }
.hy .bk-paper { --cut:22px; margin:0 auto; width:min(100%, 320px); padding:16px 18px 14px; border-radius:12px 0 0 0; background:linear-gradient(225deg, transparent calc(var(--cut) * .7071), var(--map-pin) 0); position:relative; }
.hy .bk-paper::before { content:""; position:absolute; top:0; right:0; width:var(--cut); height:var(--cut); border-end-start-radius:6px; background:linear-gradient(225deg, transparent 50%, var(--map-edge) 0); }
.hy .bk-paper > div { display:flex; align-items:center; gap:12px; min-height:38px; }
.hy .bk-paper .bk-name { min-height:26px; padding-bottom:6px; padding-inline-end:16px; font-weight:600; }
:root[dir=rtl] .hy .bk-paper .bk-name { justify-content:flex-end; }
.hy .bk-paper dt { color:var(--t2); }
.hy .bk-paper dd { margin:0; margin-inline-start:auto; display:flex; align-items:center; gap:10px; font-weight:600; font-variant-numeric:tabular-nums; }
.hy .bk-flags { display:flex; gap:4px; }
.hy .bk-flags .sw-flag { width:22px; height:22px; border-radius:50%; overflow:hidden; box-shadow:none; }
.hy .bk-flags .sw-flag img { width:100%; height:100%; object-fit:cover; border-radius:50%; }
.hy .bk-save { display:flex; flex-direction:column; justify-content:space-between; align-items:flex-start; gap:20px; padding:18px 20px 20px; border-radius:6px; border-start-end-radius:18px; background:var(--cell); }
.hy .bk-save p { margin:0; font-size:13.5px; line-height:21px; color:var(--t2); text-wrap:pretty; }
.hy .bk-drop { margin-top:2px; display:flex; align-items:center; justify-content:space-between; gap:12px 24px; padding:14px 20px; border-radius:6px 6px 18px 18px; background:var(--cell); color:var(--t2); font-size:13.5px; line-height:20px; transition:background-color .15s; }
.hy .bk-all.over .bk-drop { background:var(--pick); color:var(--on-pick); }
.hy .bk-drop .btn { flex:none; color:var(--t1); }
.hy-dlg.bk-dlg { max-width:460px !important; }
.bk-file { margin:0; display:flex; flex-direction:column; gap:2px; color:var(--t2); overflow-wrap:anywhere; }
.bk-file bdi { color:var(--t1); font-weight:500; }
.bk-table { width:100%; border-collapse:collapse; font-variant-numeric:tabular-nums; }
.bk-table :is(th, td) { height:38px; padding:0; font-weight:400; text-align:end; }
.bk-table th:first-child { text-align:start; }
.bk-table thead :is(th, td) { height:28px; font-size:12px; color:var(--t2); }
.bk-table tbody :is(th, td) { border-top:1px solid var(--hair); }
.bk-table tbody td { font-size:15px; font-weight:600; }
.bk-table tbody td:last-child { color:var(--t2); font-weight:400; }
.bk-table :is(td, th):not(:first-child) { width:34%; }
.bk-how { margin:0; min-height:36px; color:var(--t2); line-height:18px; }
.bk-dlg .srow { display:flex; align-items:center; gap:20px; padding:14px 0; border-top:1px solid var(--hair); }
.bk-dlg .srow-t { flex:1; min-width:0; display:flex; flex-direction:column; gap:2px; }
.bk-dlg .srow-t b { font-weight:500; }
.bk-dlg .srow-t small { font-size:12px; line-height:17px; color:var(--t2); }
.bk-foot { display:flex; justify-content:flex-end; gap:8px; }
/* What an update changed */
.hy-dlg.nw-dlg { max-width:min(900px, calc(100vw - 32px)) !important; padding:0 !important; gap:0 !important; border-radius:22px; overflow:hidden; grid-template-columns:272px minmax(0,1fr); height:min(520px, calc(100dvh - 32px)); }
.nw-side { display:flex; flex-direction:column; min-height:0; padding:26px 14px 20px; }
.hy-dlg .nw-side [data-slot=dialog-title] { padding:0 12px 22px; font-family:var(--display); font-size:24px; line-height:30px; font-weight:700; letter-spacing:-.3px; }
:root[dir=rtl] .hy-dlg .nw-side [data-slot=dialog-title] { font-family:inherit; letter-spacing:0; }
.nw-list { display:flex; flex-direction:column; gap:2px; }
.nw-list button { min-height:46px; padding:10px 14px; border:0; border-radius:14px; background:none; color:var(--t2); font:inherit; font-size:14px; line-height:20px; font-weight:500; text-align:start; cursor:pointer; transition:background-color .15s, color .15s; }
.nw-list button:hover { color:var(--t1); }
.nw-list button[aria-selected=true] { background:var(--seg); color:var(--t1); font-weight:600; }
.nw-all { margin-top:auto; align-self:flex-start; display:inline-flex; align-items:center; gap:7px; padding:6px 14px; border:0; background:none; color:var(--t2); font:inherit; cursor:pointer; }
.nw-all:hover { color:var(--t1); }
.nw-part { display:flex; flex-direction:column; min-width:0; min-height:0; }
.nw-stage { flex:1; min-height:0; display:grid; background:var(--map-sea); overflow:hidden; }
.nw-stage .wmap { margin:0; border-radius:0; background:none; }
.nw-stage .wmap::after { display:none; }
.nw-say { flex:none; display:flex; align-items:center; gap:24px; padding:20px 24px; min-height:104px; }
.nw-say p { flex:1; margin:0; font-size:14px; line-height:21px; text-wrap:pretty; }
.nw-say .btn { flex:none; }
.hy-dlg.nw-dlg [data-slot=dialog-close] { background:var(--panel); border-radius:50%; }
.nw-times { align-self:center; padding:0 44px; display:flex; flex-direction:column; gap:30px; }
.nw-run { --share:1; --took:1s; display:grid; grid-template-columns:1fr auto; gap:10px; align-items:baseline; font-size:14px; line-height:20px; color:var(--t2); }
.nw-run b { font-family:var(--display); font-size:22px; line-height:28px; font-weight:700; color:var(--t1); }
:root[dir=rtl] .nw-run b { font-family:inherit; }
.nw-run i { grid-column:1 / -1; height:16px; width:calc(var(--share) * 100%); border-radius:8px; background:var(--map-side); overflow:hidden; clip-path:inset(0 0 0 0 round 8px); animation:nw-run var(--took) .35s linear both; }
.nw-run.now i { background:var(--map-there); }
:root[dir=rtl] .nw-run i { animation-name:nw-run-rtl; }
.nw-times p { margin:0; color:var(--t2); }
@keyframes nw-run { from { clip-path:inset(0 100% 0 0 round 8px); } }
@keyframes nw-run-rtl { from { clip-path:inset(0 0 0 100% round 8px); } }
.nw-decoy { --way:1; container-type:inline-size; position:relative; align-self:center; margin:0 40px; height:230px; }
:root[dir=rtl] .nw-decoy { --way:-1; }
.nw-stops { position:absolute; inset:0; display:flex; justify-content:space-between; }
.nw-stops span { position:relative; width:112px; padding-top:0; text-align:center; font-size:14px; line-height:20px; font-weight:600; }
.nw-stops span::after { content:""; position:absolute; top:34px; bottom:0; inset-inline-start:calc(50% - 1px); width:2px; border-radius:1px; background:var(--map-coast); }
.nw-stops span:nth-child(2)::after { width:10px; inset-inline-start:calc(50% - 5px); border-radius:5px; }
.nw-lane { position:absolute; inset-inline:56px; height:2px; background:var(--map-coast); }
.nw-lane.first { top:86px; inset-inline-end:50%; }
.nw-lane.second { top:172px; }
.nw-lane b { position:absolute; top:-17px; inset-inline-start:0; height:36px; padding:0 14px; border-radius:18px; display:flex; align-items:center; white-space:nowrap; font-size:13px; font-weight:600; background:var(--map-pin); box-shadow:inset 0 0 0 1px var(--map-edge); }
.nw-lane.first b { inset-inline:auto 14px; animation:nw-first 1s .5s var(--md-ease) both; }
.nw-lane.second b { inset-inline:auto 10px; background:var(--pick); color:var(--on-pick); box-shadow:none; animation:nw-second 1.6s 1.5s var(--md-ease) both; }
@keyframes nw-first { from { opacity:0; transform:translateX(calc(var(--way) * -16cqw)); } }
@keyframes nw-second { from { opacity:0; transform:translateX(calc(var(--way) * -56cqw)); } 15% { opacity:1; } }
:root[data-reduce-motion] :is(.nw-run i, .nw-lane b) { animation:none; }
@media (max-width: 760px) {
  .hy .bk { grid-template-columns:minmax(0,1fr); }
  .hy .bk-stage { border-start-end-radius:18px; }
  .hy .bk-save { border-start-end-radius:6px; }
  .hy .bk-drop { flex-wrap:wrap; }
  .hy-dlg.nw-dlg { grid-template-columns:minmax(0,1fr); grid-template-rows:max-content minmax(420px,1fr); height:min(680px, calc(100dvh - 32px)); overflow-y:auto; }
  .nw-side { padding:20px 10px 12px; }
  .hy-dlg .nw-side [data-slot=dialog-title] { padding-bottom:12px; }
  .nw-list button { min-height:38px; padding-block:7px; }
  .nw-all { margin-top:6px; }
  .nw-say { flex-wrap:wrap; }
  .nw-say p { flex-basis:100%; }
  .nw-decoy { margin:0 16px; }
  .nw-times { padding:0 24px; }
}
/* Glass. Only what floats over the page is glass: menus, windows, the bar over the list and the sidebar. Lists stay solid,
   and nothing on glass is glass again. It blurs only what lies right behind it, never the whole window. */
.hy .side { position:relative; background:var(--rail); box-shadow:none; border-radius:20px; }
.hy .main { border-radius:20px; box-shadow:none; }
.hy .side::before, .hy .bulk::before, .hy-menu::before, .hy-dlg::before { content:""; position:absolute; inset:0; z-index:1; border-radius:inherit; padding:1px; pointer-events:none; opacity:var(--rim-on);
  background:linear-gradient(155deg, var(--rim), var(--rim-low) 32%, transparent 50%, var(--rim-low) 70%, var(--rim)); mask:linear-gradient(var(--t-strong) 0 0) content-box exclude, linear-gradient(var(--t-strong) 0 0); }
.hy .side::before { opacity:calc(var(--rim-on) * .4); }
.hy-menu { border-radius:18px !important; background:var(--glass) !important; box-shadow:var(--float) !important; -webkit-backdrop-filter:blur(18px) saturate(1.6); backdrop-filter:blur(18px) saturate(1.6); }
.hy-menu.picker-list, .hy-menu.move-menu { background:var(--glass-thick) !important; }
.hy-menu :is([role=menuitem], [role=option], [role=menuitemradio]) { border-radius:13px; }
.hy-dlg { border-radius:26px !important; background:var(--glass-thick) !important; box-shadow:var(--float) !important; -webkit-backdrop-filter:blur(22px) saturate(1.6); backdrop-filter:blur(22px) saturate(1.6); }
.hy .bulk { border-radius:24px; padding:6px 6px 6px 18px; background:var(--glass); box-shadow:var(--float); -webkit-backdrop-filter:blur(12px) saturate(1.6); backdrop-filter:blur(12px) saturate(1.6); }
.hy .bulk .btn { height:36px; border-radius:18px; }
.hy .bulk .btn.ghost { background:var(--groove); }
.hy .bulk .btn.ghost:hover { background:var(--fg-12); }
.hy :is(.cm-btn.go, .cta:not(.cta2), .btn.primary, .row-btn:not(.live)), .hy-dlg .btn.primary { background:var(--main); box-shadow:var(--main-sh); }
.hy :is(.cm-btn.go, .btn.primary, .row-btn:not(.live)):hover:not(:disabled), .hy-dlg .btn.primary:hover:not(:disabled) { background:var(--main-h); }
.hy-dlg.hy-cmd { border-radius:26px !important; background:var(--glass-thick) !important; box-shadow:var(--float) !important; }
.hy-cmd [cmdk-item] { border-radius:14px; }

/* The capsule of options, with a raised part that slides. */
:is(.hy, .hy-dlg) .choice, .hy .segs { gap:0; padding:3px; border-radius:21px; background:var(--groove); }
:is(.hy, .hy-dlg) .choice button, :is(.hy, .hy-dlg) .choice button:is(:first-child, :last-child), :is(.hy, .hy-dlg) .choice button:hover:not(:disabled), :is(.hy, .hy-dlg) .choice button[aria-checked="true"], :is(.hy, .hy-dlg) .choice button[aria-checked="true"]:hover {
  position:relative; height:34px; padding:0 15px; border-radius:17px; background:none; color:var(--t1); font-weight:550; transition:color .15s; }
:is(.hy, .hy-dlg) .choice button:not([aria-checked="true"]) { color:var(--t2); }
:is(.hy, .hy-dlg) .choice button:not([aria-checked="true"]):hover:not(:disabled) { color:var(--t1); }
.thumb { position:absolute; inset:0; border-radius:17px; background:var(--raise); box-shadow:var(--raise-sh); }
:is(.choice, .segs) .lab { position:relative; }
.hy .segs { display:grid; grid-auto-flow:column; grid-auto-columns:minmax(0,1fr); padding:4px; border-radius:26px; }
.hy .segs button { position:relative; min-width:0; height:44px; padding:0 12px; border:0; border-radius:22px; background:none; display:flex; align-items:center; justify-content:center; gap:9px; color:var(--t2); font-size:14px; font-weight:600; cursor:pointer; transition:color .15s; }
.hy .segs button:is(:hover:not(:disabled), [aria-checked=true]) { color:var(--t1); }
.hy .segs button:disabled { cursor:default; opacity:.45; }
.hy .segs button:focus-visible { outline:2px solid var(--t1); outline-offset:-2px; }
.hy .segs .thumb { border-radius:22px; }
.hy .segs svg { position:relative; flex:none; }
.hy .segs [aria-checked=true] svg { color:var(--accent-ink); }
.hy .segs .lab { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }

/* The three modes, and how far each one reaches. */
.hy .modebox { padding:14px; border-radius:26px; background:var(--cell); }
.hy .reach { position:relative; display:grid; grid-template-columns:repeat(3, minmax(0,1fr)); margin:16px 4px 2px; padding-top:18px; }
.hy .reach::before, .hy .reach::after { content:""; position:absolute; top:0; inset-inline-start:0; height:6px; border-radius:3px; }
.hy .reach::before { width:100%; background:var(--groove); }
.hy .reach::after { width:33.333%; background:var(--accent-ink); transition:width .35s var(--md-ease-emph); }
.hy .reach[data-n="2"]::after { width:66.666%; }
.hy .reach[data-n="3"]::after { width:100%; }
.hy .reach > span { padding:0 8px; text-align:center; font-size:12.5px; line-height:18px; color:var(--t2); transition:color .2s; }
.hy .reach > span.in { color:var(--t1); font-weight:550; }
:root[data-reduce-motion] .hy .reach::after { transition:none; }

/* The sections of Settings. */
.hy .set-nav { gap:1px; }
.hy .set-nav button, .hy .set-nav :is(button::before, .at) { border-radius:14px; }
.hy .set-nav button { gap:12px; height:40px; padding:0 8px; }
.hy .set-nav button.part { margin-top:14px; }
.hy .set-nav .at { background:var(--raise); box-shadow:var(--raise-sh); }
.hy .set-nav b { position:relative; min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; font-size:14px; line-height:20px; font-weight:500; }
.hy .set-nav button[aria-current] b { font-weight:600; }
.nav-ico { --a:var(--ic-a); --b:var(--ic-b); position:relative; flex:none; width:26px; height:26px; border-radius:8px; display:grid; place-items:center; background:linear-gradient(var(--a), var(--b)); box-shadow:var(--ic-sh); }
.hy .set-nav .nav-ico svg, .hy .set-nav button[aria-current] .nav-ico svg { color:var(--on-accent); stroke-width:2.1; }
.nav-ico[data-of=connection] { --a:var(--ic-conn-a); --b:var(--ic-conn-b); }
.nav-ico[data-of=ports] { --a:var(--ic-port-a); --b:var(--ic-port-b); }
.nav-ico[data-of=switching] { --a:var(--ic-swit-a); --b:var(--ic-swit-b); }
.nav-ico[data-of=subscriptions] { --a:var(--ic-subs-a); --b:var(--ic-subs-b); }
.nav-ico[data-of=testing] { --a:var(--ic-test-a); --b:var(--ic-test-b); }
.nav-ico[data-of=censorship] { --a:var(--ic-cens-a); --b:var(--ic-cens-b); }
.nav-ico[data-of=privacy] { --a:var(--ic-priv-a); --b:var(--ic-priv-b); }
.nav-ico:is([data-of=engine], [data-of=keyboard]) { --a:var(--ic-engi-a); --b:var(--ic-engi-b); }

/* A menu of modes or actions. */
.hy-menu.who-menu { width:276px; padding:6px !important; border-radius:22px !important; }
.hy-menu.who-menu [role=menuitemradio], .hy-menu.who-menu [role=menuitemradio]:is(:first-child, :last-child) { min-height:52px; padding:7px 12px; border-radius:16px; background:none; gap:12px; }
.hy-menu.who-menu [role=menuitemradio][aria-checked=true] { background:none; color:var(--t1); }
.hy-menu.who-menu [role=menuitemradio][data-highlighted] { background:var(--fg-08); }
.who-menu [role=menuitemradio][aria-checked=true] small { color:var(--t2); }
.who-menu [role=menuitemradio][aria-checked=true] svg { color:var(--accent-ink); }

/* Rules. */
.hy .way { display:grid; gap:8px; }
.hy .way p { margin:0; min-height:18px; text-align:center; font-size:12.5px; color:var(--t2); }
.hy .rules li { grid-template-columns:28px minmax(0,1fr) auto auto; gap:8px; min-height:58px; border-radius:16px; background:var(--panel); }
.hy .rules li.off .rule-way { opacity:.5; }
.hy .rules .grip { width:28px; height:40px; padding:0; border:0; border-radius:10px; background:none; display:grid; place-items:center; color:var(--t3); cursor:grab; touch-action:none; }
.hy .rules .grip:hover { color:var(--t1); }
.hy .rules .grip:active { cursor:grabbing; }
.hy .rule-way { height:34px; padding:0 10px 0 12px; border:0; border-radius:17px; display:inline-flex; align-items:center; gap:7px; background:var(--groove); color:var(--t1); font-size:13px; font-weight:550; white-space:nowrap; cursor:pointer; transition:background-color .15s; }
.hy .rule-way:hover, .hy .rule-way[data-popup-open] { background:var(--fg-12); }
.hy .rule-way > svg:last-child { color:var(--t3); }
.hy .rule-way[data-way=proxy] > svg:first-child { color:var(--accent-ink); }
.hy .rule-way[data-way=direct] > svg:first-child { color:var(--ok); }
.hy .rule-way[data-way=block] > svg:first-child { color:var(--md-error); }

.hy .rules li { transition:background-color .15s, box-shadow .15s; }
.hy .rules li.lift { z-index:2; background:var(--lift); box-shadow:var(--lift-sh); }
.hy .rules li.lift, .hy .rules li.lift + li { border-top-color:transparent; }

/* Backup. */
.hy .bk { display:block; border-radius:26px 26px 6px 6px; background:var(--cell); }
.hy .bk-sum { display:grid; grid-auto-flow:column; grid-auto-columns:minmax(0,1fr); margin:0; padding:24px 24px 20px; }
.hy .bk-sum > div { min-width:0; padding-inline-start:20px; border-inline-start:1px solid var(--line); }
.hy .bk-sum > div:first-child { padding-inline-start:0; border:0; }
.hy .bk-sum dd { margin:0; min-height:36px; display:flex; align-items:center; font-size:28px; line-height:36px; font-weight:650; letter-spacing:-.5px; font-variant-numeric:tabular-nums; }
.hy .bk-sum > div:last-child dd { font-size:17px; letter-spacing:0; }
.hy .bk-sum dt { font-size:12.5px; line-height:18px; color:var(--t2); }
.hy .bk-act, .hy .bk-drop { display:flex; align-items:center; justify-content:space-between; gap:16px 28px; padding:16px 24px 18px; }
.hy .bk-act { border-top:1px solid var(--line); }
.hy .bk-act p { margin:0; max-width:52ch; font-size:12.5px; line-height:18px; color:var(--t2); text-wrap:pretty; }
.hy .bk-act .btn, .hy .bk-drop .btn { flex:none; }
.hy .bk-drop { border-radius:6px 6px 26px 26px; }
.hy .bk-drop b, .hy .bk-drop small { display:block; }
.hy .bk-drop b { font-size:14px; line-height:20px; font-weight:600; color:var(--t1); }
.hy .bk-drop small { font-size:12.5px; line-height:18px; }
.hy .bk-all.over .bk-drop :is(b, small) { color:inherit; }

/* The version in use. */
.hy .upd-card { padding:20px; border-radius:26px; }
.hy .upd-card .upd-auto { margin:0 -20px -20px; padding:16px 20px; border-top:1px solid var(--line); }
.hy .upd-status { gap:18px; }
.hy #set-update .upd-card, .hy .about-mark { border-radius:26px; }
.hy #set-update .upd-auto { background:none; border-radius:0; }
.hy .upd-app { flex:none; }
.hy .upd-app img, .hy .about-mark img { display:block; border-radius:16px; }
.hy .upd-status-txt { gap:1px; }
.hy .upd-status-txt b { font-family:var(--display); font-size:22px; line-height:28px; font-weight:700; letter-spacing:-.01em; }
.hy .upd-state { display:inline-flex; align-items:center; gap:6px; font-size:13.5px; line-height:20px; font-weight:550; }
.hy .upd-state svg { flex:none; color:var(--t2); }
.hy .upd-status.ok .upd-state svg { color:var(--ok); }
.hy .upd-status.accent .upd-state svg { color:var(--accent-ink); }
.hy .upd-status.warn .upd-state svg { color:var(--amb-t); }
.hy .upd-actions { display:flex; flex-wrap:wrap; justify-content:flex-end; gap:8px; }

@media (max-width: 760px) {
  .hy .segs button { gap:6px; padding:0 6px; font-size:13px; }
  .hy .set-nav button.part { margin-top:0; }
  .hy .set-nav button { height:38px; }
  .hy .bk-sum { grid-auto-flow:row; grid-template-columns:repeat(2, minmax(0,1fr)); gap:16px 0; }
  .hy .bk-sum > div:nth-child(odd) { padding-inline-start:0; border:0; }
  .hy .bk-act, .hy .bk-drop { flex-wrap:wrap; }
}
@media (forced-colors: active) {
  .thumb { background:Highlight; }
  .hy-menu, .hy-dlg, .hy .bulk { -webkit-backdrop-filter:none; backdrop-filter:none; background:Canvas !important; }
}
/* The picked section and option, strong enough to find at a glance. */
.hy .set-nav .at { background:var(--at); box-shadow:var(--at-sh); }
/* Without blur, text behind would show through, so the glass turns solid. */
@supports not ((backdrop-filter:blur(1px)) or (-webkit-backdrop-filter:blur(1px))) {
  .hy, .hy-dlg, .hy-menu, :root[data-theme=light] :is(.hy, .hy-dlg, .hy-menu) { --glass:var(--glass-off); --glass-thick:var(--glass-thick-off); }
}
`
