/* Point-cloud objects drawn with plain WebGL. Shapes are sampled from geometry or from a 2D drawing. */
(function () {
  "use strict";

  var VERT = [
    "attribute vec3 aPos; attribute vec3 aNext; attribute vec2 aSeed;",
    "uniform vec2 uRes; uniform vec2 uPointer; uniform vec3 uOffset; uniform vec3 uRot; uniform vec4 uMode;",
    "uniform float uTime, uScale, uMix, uForm, uSize, uAlpha;",
    "varying float vAlpha; varying vec2 vAt;",
    "vec3 turn(vec3 p, vec3 r) {",
    "  float c = cos(r.y), s = sin(r.y); p = vec3(c*p.x + s*p.z, p.y, c*p.z - s*p.x);",
    "  c = cos(r.x); s = sin(r.x); p = vec3(p.x, c*p.y - s*p.z, s*p.y + c*p.z);",
    "  c = cos(r.z); s = sin(r.z); return vec3(c*p.x - s*p.y, s*p.x + c*p.y, p.z);",
    "}",
    "void main() {",
    "  float hold = clamp(uMix * 1.5 - aSeed.x * 0.5, 0.0, 1.0); hold = hold * hold * (3.0 - 2.0 * hold);",
    "  vec3 p = mix(aPos, aNext, hold);",
    "  p += sin(hold * 3.1416) * 0.35 * (vec3(aSeed.x, aSeed.y, fract(aSeed.x * 7.3)) - 0.5);",
    "  float fade = 1.0;",
    "  if (uMode.x > 0.5) {", /* a stream running along x, with uMode.y as half its length */
    "    float L = uMode.y; p.x = mod(p.x + L + uTime * (0.35 + aSeed.y * 0.5), 2.0 * L) - L;",
    "    fade = smoothstep(L, L * 0.8, abs(p.x));",
    "  }",
    "  if (uMode.z > 0.5) {", /* rolling ground */
    "    float h = 0.17 * sin(p.x * 1.5 + uTime * 0.3 + p.z * 0.6) + 0.1 * sin(p.z * 2.6 - uTime * 0.25 + p.x * 1.1);",
    "    p.y += h; fade = (0.18 + 0.82 * smoothstep(-0.1, 0.24, h)) * smoothstep(-3.4, -0.8, -abs(p.x)) * smoothstep(2.0, 0.4, p.z);",
    "  }",
    "  if (uMode.z < 0.5) p += 0.006 * sin(uTime * 1.3 + aSeed.x * 40.0 + vec3(0.0, 2.0, 4.0));",
    "  float form = clamp(uForm * 1.6 - aSeed.y * 0.6, 0.0, 1.0); form = 1.0 - pow(1.0 - form, 3.0);",
    "  p = turn(p, uRot);",
    "  vec3 loose = (vec3(aSeed.x, aSeed.y, fract(aSeed.y * 9.1)) - 0.5) * 3.2;",
    "  p = mix(loose, p, form) * uScale + uOffset;",
    "  float k = 3.2 / (3.2 - p.z);",
    "  vec2 at = p.xy * k;",
    "  vec2 away = at - uPointer; float d = length(away);",
    "  at += away / max(d, 0.001) * 0.07 * smoothstep(0.3, 0.0, d);",
    "  float aspect = uRes.x / uRes.y;",
    "  vAt = vec2(at.x / aspect, at.y);",
    "  gl_Position = vec4(vAt, 0.0, 1.0);",
    "  gl_PointSize = max(1.0, uSize * k * (uMode.z > 0.5 ? 1.0 : 0.65 + 0.7 * aSeed.x));",
    "  float depth = uMode.z > 0.5 ? 1.0 : clamp(0.66 + (p.z - uOffset.z) / uScale * 0.5, 0.22, 1.1);",
    "  vAlpha = uAlpha * fade * form * depth * (0.62 + 0.38 * sin(uTime * (0.6 + aSeed.y) + aSeed.x * 30.0));",
    "}"
  ].join("\n");

  var FRAG = [
    "precision mediump float;",
    "uniform vec3 uA, uB, uC; uniform vec3 uRamp;",
    "varying float vAlpha; varying vec2 vAt;",
    "void main() {",
    "  float r = length(gl_PointCoord - 0.5);",
    "  float t = clamp(dot(vAt, uRamp.xy) + uRamp.z, 0.0, 1.0);",
    "  vec3 c = t < 0.5 ? mix(uA, uB, t * 2.0) : mix(uB, uC, t * 2.0 - 1.0);",
    "  gl_FragColor = vec4(c * vAlpha * smoothstep(0.5, 0.32, r), 1.0);",
    "}"
  ].join("\n");

  var TAU = Math.PI * 2, rnd = Math.random;
  function rgb(hex) { return [1, 3, 5].map(function (i) { return parseInt(hex.slice(i, i + 2), 16) / 255; }); }
  function build(n, fn) {
    var a = new Float32Array(n * 3);
    for (var i = 0; i < n; i++) { var p = fn(i, n); a[i * 3] = p[0]; a[i * 3 + 1] = p[1]; a[i * 3 + 2] = p[2]; }
    return a;
  }

  /* A ribbed tube along x that flares at both ends. */
  function tunnel(n) {
    var L = 1.25, ribs = 7;
    function radius(x) { var e = Math.abs(x) / L; return 0.33 + 0.17 * Math.pow(e, 5); }
    return build(n, function (i) {
      var a = rnd() * TAU, x, r;
      if (i % 20 < 11) {
        x = -L + (Math.floor(rnd() * ribs) / (ribs - 1)) * 2 * L;
        var b = rnd() * TAU, thick = Math.abs(x) > L - 0.01 ? 0.055 : 0.024;
        r = radius(x) + 0.02 + Math.cos(b) * thick; x += Math.sin(b) * thick;
      } else if (i % 20 < 18) {
        a = Math.round(a / TAU * 16) / 16 * TAU + (rnd() - 0.5) * 0.02;
        x = (rnd() * 2 - 1) * L; r = radius(x);
      } else { x = (rnd() * 2 - 1) * L; r = radius(x); }
      return [x, Math.cos(a) * r, Math.sin(a) * r];
    });
  }
  function stream(n) {
    var paths = 16;
    return build(n, function (i) {
      var k = i % paths, a = k * 2.4, r = 0.2 * Math.sqrt((k + 0.5) / paths);
      return [(rnd() * 2 - 1) * 2.1, Math.cos(a) * r + (rnd() - 0.5) * 0.008, Math.sin(a) * r + (rnd() - 0.5) * 0.008];
    });
  }
  function globe(n) {
    return build(n, function (i) {
      var u, v;
      if (i % 10 < 4) { v = (Math.floor(rnd() * 7) + 1) / 8 * Math.PI; u = rnd() * TAU; }
      else if (i % 10 < 8) { u = Math.floor(rnd() * 12) / 12 * TAU; v = Math.acos(2 * rnd() - 1); }
      else { u = rnd() * TAU; v = Math.acos(2 * rnd() - 1); }
      return [Math.sin(v) * Math.cos(u), Math.cos(v), Math.sin(v) * Math.sin(u)];
    });
  }
  function ground(n) {
    var cols = Math.round(Math.sqrt(n * 2.2)), rows = Math.floor(n / cols);
    return build(cols * rows, function (i) {
      return [((i % cols) / cols - 0.5) * 7, 0, (Math.floor(i / cols) / rows) * 4.2 - 2];
    });
  }

  /* Turns a flat drawing on a 100 by 100 board into a solid: outline points run through the depth, the rest sit on the two faces. */
  function solid(n, depth, draw) {
    var S = 200, c = document.createElement("canvas"); c.width = c.height = S;
    var g = c.getContext("2d", { willReadFrequently: true });
    g.scale(S / 100, S / 100); g.fillStyle = g.strokeStyle = "#fff"; g.lineCap = g.lineJoin = "round";
    draw(g);
    var px = g.getImageData(0, 0, S, S).data, edge = [], face = [];
    function on(x, y) { return x >= 0 && y >= 0 && x < S && y < S && px[(y * S + x) * 4 + 3] > 128; }
    for (var y = 0; y < S; y++) for (var x = 0; x < S; x++) if (on(x, y)) {
      (on(x - 1, y) && on(x + 1, y) && on(x, y - 1) && on(x, y + 1) ? face : edge).push([x, y]);
    }
    return build(n, function (i) {
      var side = i % 5 < 3 || !face.length, list = side ? edge : face, p = list[Math.floor(rnd() * list.length)];
      var z = side ? (rnd() < 0.55 ? (rnd() < 0.5 ? -1 : 1) : rnd() * 2 - 1) : (rnd() < 0.5 ? -1 : 1);
      return [(p[0] + rnd()) / S * 2 - 1, 1 - (p[1] + rnd()) / S * 2, z * depth];
    });
  }

  function shieldPath(g) {
    g.beginPath(); g.moveTo(50, 8); g.bezierCurveTo(62, 18, 74, 22, 86, 22);
    g.bezierCurveTo(88, 56, 76, 80, 50, 93); g.bezierCurveTo(24, 80, 12, 56, 14, 22);
    g.bezierCurveTo(26, 22, 38, 18, 50, 8); g.closePath();
  }
  function cut(g, fn) { g.globalCompositeOperation = "destination-out"; fn(); g.globalCompositeOperation = "source-over"; }
  function box(g, x, y, w, h, r) { g.beginPath(); g.roundRect ? g.roundRect(x, y, w, h, r) : g.rect(x, y, w, h); g.fill(); }

  var drawings = {
    bars: function (g) { [[12, 26], [32, 44], [52, 62], [72, 82]].forEach(function (b) { box(g, b[0], 92 - b[1], 15, b[1], 5); }); },
    swap: function (g) {
      g.lineWidth = 11;
      [[1, 34], [-1, 66]].forEach(function (a) {
        var d = a[0], y = a[1];
        g.beginPath(); g.moveTo(50 - 36 * d, y); g.lineTo(50 + 34 * d, y); g.stroke();
        g.beginPath(); g.moveTo(50 + 17 * d, y - 17); g.lineTo(50 + 36 * d, y); g.lineTo(50 + 17 * d, y + 17); g.stroke();
      });
    },
    wall: function (g) {
      for (var r = 0; r < 6; r++) for (var c = -1; c < 5; c++) {
        var x = 6 + c * 24 + (r % 2 ? 12 : 0), l = Math.max(6, x), e = Math.min(94, x + 19);
        if (e - l > 3) box(g, l, 8 + r * 14.5, e - l, 9.5, 1.5);
      }
      cut(g, function () { g.beginPath(); g.arc(50, 50, 21, 0, TAU); g.fill(); });
      g.lineWidth = 3; g.beginPath(); g.arc(50, 50, 19, 0, TAU); g.stroke();
    },
    bank: function (g) {
      g.beginPath(); g.moveTo(50, 8); g.lineTo(92, 32); g.lineTo(92, 39); g.lineTo(8, 39); g.lineTo(8, 32); g.closePath(); g.fill();
      cut(g, function () { g.beginPath(); g.arc(50, 27, 5, 0, TAU); g.fill(); });
      [17, 38, 59, 80].forEach(function (x) { box(g, x - 5.5, 44, 12, 30, 1); });
      box(g, 11, 78, 78, 6, 1); box(g, 6, 86, 88, 7, 1);
    },
    code: function (g) {
      [[8, 8], [62, 8], [8, 62]].forEach(function (p) {
        box(g, p[0], p[1], 30, 30, 5);
        cut(g, function () { box(g, p[0] + 6, p[1] + 6, 18, 18, 2); });
        box(g, p[0] + 10, p[1] + 10, 10, 10, 1);
      });
      "46,8 46,20 52,26 46,34 8,46 20,46 30,52 46,46 54,54 62,46 74,46 84,52 46,64 46,76 54,84 62,62 74,62 84,68 68,74 78,80 62,84 84,84"
        .split(" ").forEach(function (s) { var p = s.split(",").map(Number); box(g, p[0], p[1], 8, 8, 1); });
    },
    shield: function (g) {
      shieldPath(g); g.fill();
      cut(g, function () { g.lineWidth = 10; g.beginPath(); g.moveTo(33, 49); g.lineTo(46, 62); g.lineTo(68, 37); g.stroke(); });
    },
    lock: function (g) {
      g.lineWidth = 9; g.beginPath(); g.moveTo(30, 48); g.lineTo(30, 32); g.arc(50, 32, 20, Math.PI, 0); g.lineTo(70, 48); g.stroke();
      box(g, 18, 46, 64, 46, 8);
      cut(g, function () { g.beginPath(); g.arc(50, 65, 6, 0, TAU); g.fill(); g.fillRect(47, 66, 6, 14); });
    },
    rack: function (g) {
      [12, 39, 66].forEach(function (y) {
        box(g, 10, y, 80, 22, 5);
        cut(g, function () { [22, 32].forEach(function (x) { g.beginPath(); g.arc(x, y + 11, 3, 0, TAU); g.fill(); }); g.fillRect(54, y + 9, 26, 4); });
      });
    }
  };

  function Stage(canvas) {
    var gl = canvas.getContext("webgl", { alpha: false, antialias: false, powerPreference: "low-power" });
    if (!gl) return null;
    var self = this, prog = gl.createProgram();
    [[gl.VERTEX_SHADER, VERT], [gl.FRAGMENT_SHADER, FRAG]].forEach(function (s) {
      var sh = gl.createShader(s[0]); gl.shaderSource(sh, s[1]); gl.compileShader(sh);
      if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) console.error(gl.getShaderInfoLog(sh));
      gl.attachShader(prog, sh);
    });
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return null;
    gl.useProgram(prog);
    gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE); gl.clearColor(0, 0, 0, 1);
    var U = {}, A = {};
    "uRes uPointer uOffset uRot uMode uTime uScale uMix uForm uSize uAlpha uA uB uC uRamp".split(" ").forEach(function (k) { U[k] = gl.getUniformLocation(prog, k); });
    ["aPos", "aNext", "aSeed"].forEach(function (k) { A[k] = gl.getAttribLocation(prog, k); gl.enableVertexAttribArray(A[k]); });

    self.items = []; self.colors = ["#3ec9be", "#6fb7ff", "#ffd27a"]; self.ramp = [0.5, 0.35, 0.4];
    self.layout = null; self.aspect = 1; self.paused = false;
    var dpr = 1, time = 0, last = 0, raf = 0, visible = false, pointer = [9, 9], aim = [9, 9], tilt = [0, 0], ready = false;

    function buffer(data) { var b = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW); return b; }
    self.add = function (points, opt) {
      var n = points.length / 3, seed = new Float32Array(n * 2);
      for (var i = 0; i < seed.length; i++) seed[i] = rnd();
      var it = { n: n, a: buffer(points), seed: buffer(seed), mix: 0, form: 0, at: [0, 0, 0], scale: 1, rot: [0, 0, 0], sway: [0, 0.3], spin: 0, mode: [0, 0, 0, 0], size: 2, alpha: 0.85 };
      it.b = it.a;
      for (var k in opt) it[k] = opt[k];
      self.items.push(it); return it;
    };
    /* Starts the change from what is on screen, so quick clicks never leave it half way. */
    self.morph = function (it, points) {
      if (it.mix > 0.5) it.a = it.b;
      it.b = buffer(points); it.mix = 0.0001;
      if (self.paused) it.mix = 1;
      wake();
    };
    self.recolor = function (list) { self.want = list.map(rgb); if (self.paused || !self.now) self.now = self.want; wake(); };

    function size() {
      var w = canvas.clientWidth, h = canvas.clientHeight; if (!w || !h) return;
      dpr = Math.min(window.devicePixelRatio || 1, 2);
      canvas.width = Math.round(w * dpr); canvas.height = Math.round(h * dpr);
      self.aspect = w / h; self.height = h; self.width = w; ready = true;
      if (self.layout) self.layout(self);
      frame(performance.now(), true);
    }
    function bind(name, buf, n) { gl.bindBuffer(gl.ARRAY_BUFFER, buf); gl.vertexAttribPointer(A[name], n, gl.FLOAT, false, 0, 0); }
    function frame(t, still) {
      if (!ready) return;
      var real = still ? 0 : Math.min(t - last, 400) / 1000, dt = Math.min(real, 0.05); last = t; time += dt;
      for (var j = 0; j < 2; j++) {
        pointer[j] += (aim[j] - pointer[j]) * 0.14;
        tilt[j] += ((Math.abs(aim[j]) > 5 ? 0 : aim[j]) * 0.12 - tilt[j]) * 0.05;
      }
      if (self.want && self.now !== self.want) self.now = self.now.map(function (c, i) { return c.map(function (v, q) { return v + (self.want[i][q] - v) * 0.09; }); });
      var col = self.now || self.colors.map(rgb);
      gl.viewport(0, 0, canvas.width, canvas.height); gl.clear(gl.COLOR_BUFFER_BIT);
      gl.uniform2f(U.uRes, canvas.width, canvas.height); gl.uniform2fv(U.uPointer, pointer); gl.uniform1f(U.uTime, time + 8);
      gl.uniform3fv(U.uA, col[0]); gl.uniform3fv(U.uB, col[1]); gl.uniform3fv(U.uC, col[2]); gl.uniform3fv(U.uRamp, self.ramp);
      self.items.forEach(function (it) {
        if (it.hidden) return;
        it.form = self.paused ? 1 : Math.min(1, it.form + real / 1.5);
        if (it.mix > 0 && it.mix < 1) it.mix = Math.min(1, it.mix + real / 0.8);
        gl.uniform3fv(U.uOffset, it.at); gl.uniform1f(U.uScale, it.scale);
        gl.uniform3f(U.uRot, it.rot[0] + Math.sin(time * 0.5) * it.sway[0] - tilt[1], it.rot[1] + Math.sin(time * 0.4) * it.sway[1] + time * it.spin + tilt[0], it.rot[2]);
        gl.uniform4fv(U.uMode, it.mode); gl.uniform1f(U.uMix, it.mix); gl.uniform1f(U.uForm, it.form);
        gl.uniform1f(U.uSize, it.size * dpr); gl.uniform1f(U.uAlpha, it.alpha);
        bind("aPos", it.a, 3); bind("aNext", it.b, 3); bind("aSeed", it.seed, 2);
        gl.drawArrays(gl.POINTS, 0, it.n);
      });
    }
    function loop(t) { frame(t, false); raf = visible && !self.paused && !document.hidden ? requestAnimationFrame(loop) : 0; }
    function wake() {
      if (raf) return;
      if (self.paused) frame(performance.now(), true);
      else if (visible && !document.hidden) { last = performance.now(); raf = requestAnimationFrame(loop); }
    }
    self.setPaused = function (p) { self.paused = p; if (p && self.want) self.now = self.want; if (p) self.items.forEach(function (i) { if (i.mix) i.mix = 1; }); wake(); };
    self.start = function () {
      new ResizeObserver(size).observe(canvas);
      new IntersectionObserver(function (e) { visible = e[e.length - 1].isIntersecting; wake(); }, { rootMargin: "80px" }).observe(canvas);
      document.addEventListener("visibilitychange", wake);
      if (matchMedia("(hover: hover)").matches) {
        addEventListener("pointermove", function (e) {
          var r = canvas.getBoundingClientRect(), x = (e.clientX - r.left) / r.width, y = (e.clientY - r.top) / r.height;
          var inside = x >= 0 && x <= 1 && y >= 0 && y <= 1;
          var to = inside ? [(x * 2 - 1) * self.aspect, 1 - y * 2] : [9, 9];
          if (inside && Math.abs(pointer[0]) > 5) pointer = to.slice();
          aim = to;
        }, { passive: true });
      }
      return self;
    };
    self.ok = true;
  }

  window.Particles = {
    stage: function (canvas) { var s = new Stage(canvas); return s.ok ? s : null; },
    tunnel: tunnel, stream: stream, globe: globe, ground: ground,
    solid: function (name, n, depth) { return solid(n, depth || 0.16, drawings[name]); }
  };
})();
