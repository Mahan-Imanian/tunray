(function () {
  "use strict";
  var root = document.documentElement, P = window.Particles, stages = [];
  function still() { return root.dataset.motion === "off"; }
  function all(q, el) { return Array.prototype.slice.call((el || document).querySelectorAll(q)); }
  function open(id, setup) {
    var c = document.getElementById(id), s = c && P.stage(c);
    if (!s) { if (c) c.hidden = true; return null; }
    s.paused = still(); setup(s); s.start(); stages.push(s); return s;
  }
  addEventListener("motionchange", function (e) { stages.forEach(function (s) { s.setPaused(e.detail); }); });

  var small = innerWidth < 760;

  open("hero-stage", function (s) {
    var tube = s.add(P.tunnel(small ? 7000 : 15000), { sway: [0.05, 0.14], size: 2.2, alpha: 0.8 });
    var flow = s.add(P.stream(small ? 1300 : 2600), { sway: [0.05, 0.14], mode: [1, 2.1, 0, 0], size: 3, alpha: 1 });
    var world = s.add(P.globe(small ? 2200 : 4200), { rot: [0.35, 0, 0.2], sway: [0, 0], spin: 0.16, size: 2.1, alpha: 1 });
    var rack = s.add(P.solid("rack", small ? 1300 : 2400, 0.22), { rot: [0.2, -0.45, 0.1], sway: [0.06, 0.35], size: 2, alpha: 0.9 });
    var lock = s.add(P.solid("lock", 1900, 0.2), { rot: [0.1, 0.45, -0.14], sway: [0.06, 0.35], size: 2, alpha: 0.9 });
    var land = s.add(P.ground(small ? 9000 : 26000), { rot: [0.24, 0, 0], sway: [0, 0], mode: [0, 0, 1, 0], size: 1.5, alpha: 0.75 });
    s.layout = function () {
      var a = s.aspect, wide = a > 1.05;
      var k = wide ? Math.min(1, a / 1.6) : Math.min(0.62, a * 0.92);
      var cx = wide ? a * 0.41 : -0.05, cy = wide ? -0.08 : -0.47, lean = wide ? 0.6 : 0.5, turn = 0.5, grow = 0.54 * k;
      tube.at = flow.at = [cx, cy, 0]; tube.scale = flow.scale = grow;
      tube.rot = flow.rot = [0, turn, lean];
      var reach = 1.75 * grow * Math.cos(turn);
      world.at = [cx + Math.cos(lean) * reach, cy + Math.sin(lean) * reach, -0.1]; world.scale = 0.25 * k;
      rack.hidden = !wide; rack.at = [a * 0.34, 0.6, -0.3]; rack.scale = 0.16 * k;
      lock.at = wide ? [a * 0.82, -0.36, -0.2] : [a * 0.62, -0.78, -0.2]; lock.scale = 0.16 * k;
      land.at = [0, wide ? -0.62 : -0.9, 0]; land.scale = wide ? a / 1.7 : 0.8;
      s.ramp = wide ? [0.88, 0.4, 0] : [0.35, 0.5, 0.65];
    };
  });

  open("end-stage", function (s) {
    var land = s.add(P.ground(small ? 10000 : 30000), { rot: [0.34, 0, 0], sway: [0, 0], mode: [0, 0, 1, 0], size: 1.8, alpha: 1.3 });
    s.layout = function () { land.at = [0, -0.68, 0]; land.scale = Math.max(1, s.aspect / 1.7); s.ramp = [0.5, 0, 0.5]; };
  });

  /* Tabs, used by the needs list, the screenshots, the install panel and the modes. */
  function tabs(list, onPick) {
    var btns = all('[role="tab"]', list), panels = btns.map(function (b) { return document.getElementById(b.getAttribute("aria-controls")); });
    function pick(i, focus) {
      btns.forEach(function (b, k) { b.setAttribute("aria-selected", k === i); b.tabIndex = k === i ? 0 : -1; });
      panels.forEach(function (p, k) { p.hidden = k !== i; });
      var b = btns[i];
      if (focus) b.focus({ preventScroll: true });
      if (list.scrollWidth > list.clientWidth + 2) list.scrollTo({ left: b.offsetLeft - 20, behavior: still() ? "auto" : "smooth" });
      if (onPick) onPick(b, i);
    }
    btns.forEach(function (b, i) {
      b.addEventListener("click", function () { pick(i); });
      b.addEventListener("keydown", function (e) {
        var n = btns.length, to = { ArrowDown: i + 1, ArrowRight: i + 1, ArrowUp: i - 1 + n, ArrowLeft: i - 1 + n, Home: 0, End: n - 1 }[e.key];
        if (to !== undefined) { e.preventDefault(); pick(to % n, true); }
      });
    });
    list.closest(".js-tabs").classList.add("ready");
    pick(0);
  }

  var needs = document.getElementById("needs-tabs"), first = needs.querySelector('[role="tab"]');
  var count = small ? 5000 : 9000, made = {}, object, needStage;
  function shape(name) { return made[name] || (made[name] = P.solid(name, count, 0.2)); }
  function tint(b) { return b.dataset.colors.split(" "); }
  needStage = open("need-stage", function (s) {
    s.colors = tint(first); s.ramp = [0.5, -0.45, 0.5]; s.recolor(tint(first));
    object = s.add(shape(first.dataset.shape), { rot: [0.1, -0.35, 0], sway: [0.07, 0.42], size: 2, scale: 0.72 });
  });
  var shown = first.dataset.shape;
  tabs(needs, function (b) {
    if (!needStage || b.dataset.shape === shown) return;
    shown = b.dataset.shape; needStage.recolor(tint(b)); needStage.morph(object, shape(shown));
  });
  all(".js-tabs [role=tablist]").forEach(function (l) { if (l !== needs) tabs(l); });

  /* The race replays each client's fastest run at real speed. */
  var lanes = all("#race .lane"), replay = document.getElementById("replay");
  function set(lane, f) {
    var time = lane.querySelector(".time"), ms = +time.dataset.ms;
    lane.querySelector(".fill").style.setProperty("--p", f.toFixed(4));
    time.firstChild.nodeValue = Math.round(f * ms).toLocaleString("en-US");
  }
  function run() {
    if (still()) { lanes.forEach(function (l) { set(l, 1); }); return; }
    var t0 = performance.now(); replay.disabled = true;
    (function frame(now) {
      var done = 0;
      lanes.forEach(function (l) { var f = Math.min(Math.max(0, now - t0) / +l.querySelector(".time").dataset.ms, 1); set(l, f); if (f === 1) done++; });
      if (done < lanes.length) requestAnimationFrame(frame); else replay.disabled = false;
    })(t0);
  }
  replay.hidden = false;
  if (!still()) {
    lanes.forEach(function (l) { set(l, 0); });
    var io = new IntersectionObserver(function (e) { if (e[0].isIntersecting) { io.disconnect(); setTimeout(run, 250); } }, { threshold: 0.5 });
    io.observe(document.getElementById("race"));
  }
  replay.addEventListener("click", run);

  all(".copy").forEach(function (b) {
    b.hidden = false;
    b.addEventListener("click", function () {
      var text = document.getElementById(b.dataset.copy).textContent.trim();
      function say(t) { b.textContent = t; clearTimeout(b.t); b.t = setTimeout(function () { b.textContent = "Copy"; }, 1800); }
      navigator.clipboard.writeText(text).then(function () { say("Copied"); }, function () { say("Press Ctrl C"); getSelection().selectAllChildren(document.getElementById(b.dataset.copy)); });
    });
  });
})();
