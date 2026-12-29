/* Shared by every page: the floating header, the menu and the motion switch. */
(function () {
  "use strict";
  var root = document.documentElement, header = document.querySelector(".top");
  var toned = Array.prototype.slice.call(document.querySelectorAll("[data-tone]"));
  var links = Array.prototype.slice.call(document.querySelectorAll('.nav a[href^="#"]'));
  var targets = links.map(function (a) { return document.querySelector(a.getAttribute("href")); });

  function place() {
    var tone = "dark", at = -1, mid = innerHeight * 0.4;
    toned.forEach(function (s) { if (s.getBoundingClientRect().top <= 44) tone = s.dataset.tone; });
    targets.forEach(function (s, i) { var r = s && s.getBoundingClientRect(); if (r && r.top <= mid && r.bottom > mid) at = i; });
    header.classList.toggle("float", scrollY > 24);
    header.classList.toggle("light", tone === "light");
    links.forEach(function (a, i) { if (i === at) a.setAttribute("aria-current", "true"); else a.removeAttribute("aria-current"); });
  }
  var queued = false;
  function queue() { if (!queued) { queued = true; requestAnimationFrame(function () { queued = false; place(); }); } }
  addEventListener("scroll", queue, { passive: true });
  addEventListener("resize", queue);
  place();

  var button = document.getElementById("menu-button"), menu = document.getElementById("menu");
  function toggle(open, refocus) {
    button.setAttribute("aria-expanded", open);
    button.setAttribute("aria-label", open ? "Close menu" : "Open menu");
    menu.hidden = !open;
    if (!open && refocus) button.focus();
  }
  button.addEventListener("click", function () { toggle(menu.hidden); });
  menu.addEventListener("click", function (e) { if (e.target.closest("a")) toggle(false); });
  document.addEventListener("click", function (e) { if (!menu.hidden && !header.contains(e.target)) toggle(false); });
  document.addEventListener("keydown", function (e) { if (e.key === "Escape" && !menu.hidden) toggle(false, true); });
  header.addEventListener("focusout", function (e) { if (!menu.hidden && e.relatedTarget && !header.contains(e.relatedTarget)) toggle(false); });

  var motion = document.getElementById("motion");
  function show() { motion.textContent = root.dataset.motion === "off" ? "Play motion" : "Pause motion"; }
  motion.hidden = false;
  show();
  motion.addEventListener("click", function () {
    var off = root.dataset.motion !== "off";
    if (off) root.dataset.motion = "off"; else delete root.dataset.motion;
    try { if (off) localStorage.setItem("motion", "off"); else localStorage.removeItem("motion"); } catch (e) {}
    show();
    dispatchEvent(new CustomEvent("motionchange", { detail: off }));
  });
})();
