(function () {
  var WORDS = {"fr": {"another": "Une autre couleur", "pause": "Pause", "play": "Lecture", "copy": "Copier la commande d'installation", "select": "Sélectionnée : faites Ctrl+C", "copied": "Commande copiée"}, "en": {"another": "Another colour", "pause": "Pause", "play": "Play", "copy": "Copy the install command", "select": "Selected: press Ctrl+C", "copied": "Command copied"}}[document.documentElement.lang === "fr" ? "fr" : "en"];
  var OFFERED = ["#c81e1e", "#d9480f", "#c2a100", "#2f9e44", "#0c8599", "#1c7ed6", "#6741d9", "#c2255c"];
  var USUAL = OFFERED[0];
  var KEPT = "melyxar-site.accent";
  var root = document.documentElement;
  var current = USUAL;

  function channels(hex) { return [1, 3, 5].map(function (at) { return parseInt(hex.slice(at, at + 2), 16) / 255; }); }
  function hslOf(hex) {
    var c = channels(hex), r = c[0], g = c[1], b = c[2];
    var max = Math.max(r, g, b), min = Math.min(r, g, b), light = (max + min) / 2, hue = 0, sat = 0;
    if (max !== min) {
      var d = max - min;
      sat = light > 0.5 ? d / (2 - max - min) : d / (max + min);
      hue = max === r ? ((g - b) / d + (g < b ? 6 : 0)) : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
      hue *= 60;
    }
    return { hue: hue, sat: sat };
  }
  function fromHsl(hue, sat, light) {
    var a = sat * Math.min(light, 1 - light);
    function f(n) { var k = (n + hue / 30) % 12; return light - a * Math.max(-1, Math.min(k - 3, 9 - k, 1)); }
    return "#" + [f(0), f(8), f(4)].map(function (v) { return Math.round(v * 255).toString(16).padStart(2, "0"); }).join("");
  }
  function vividOf(hex) { var h = hslOf(hex); return fromHsl(h.hue, Math.min(1, h.sat * 1.35), 0.45); }
  function readableOn(hex) {
    var lin = channels(hex).map(function (v) { return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); });
    return 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2] > 0.36 ? "#14161b" : "#ffffff";
  }

  var tick = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>';
  var groups = Array.prototype.slice.call(document.querySelectorAll("[data-swatches]"));

  function draw() {
    groups.forEach(function (group) {
      group.innerHTML = "";
      OFFERED.forEach(function (colour) {
        var b = document.createElement("button");
        b.type = "button"; b.className = "swatch"; b.setAttribute("role", "radio");
        b.setAttribute("aria-label", colour); b.setAttribute("aria-checked", String(colour === current));
        b.style.setProperty("--swatch", colour);
        if (colour === current) { b.innerHTML = tick; }
        b.addEventListener("click", function () { wear(colour); });
        group.appendChild(b);
      });
      var own = document.createElement("label");
      var isOwn = OFFERED.indexOf(current) < 0;
      own.className = "swatch own"; own.title = WORDS.another;
      own.setAttribute("aria-checked", String(isOwn));
      if (isOwn) { own.style.setProperty("--swatch", current); }
      var input = document.createElement("input");
      input.type = "color"; input.value = current; input.setAttribute("aria-label", WORDS.another);
      input.addEventListener("input", function () { wear(input.value, true); });
      input.addEventListener("change", function () { draw(); });
      own.appendChild(input);
      group.appendChild(own);
    });
  }

  function wear(colour, live) {
    current = colour.toLowerCase();
    root.style.setProperty("--accent", current);
    root.style.setProperty("--accent-contrast", readableOn(current));
    root.style.setProperty("--mark-colour", current === USUAL ? "#e50000" : vividOf(current));
    if (current === USUAL) { delete root.dataset.accent; } else { root.dataset.accent = "chosen"; }
    try { localStorage.setItem(KEPT, current); } catch (e) {}
    if (!live) { draw(); }
  }

  var kept = null;
  try { kept = localStorage.getItem(KEPT); } catch (e) {}
  wear(kept && /^#[0-9a-f]{6}$/i.test(kept) ? kept : USUAL);

  var paint = document.getElementById("paint");
  var picker = document.getElementById("picker");
  function openPicker(open) { picker.hidden = !open; paint.setAttribute("aria-expanded", String(open)); }
  paint.addEventListener("click", function (e) { e.stopPropagation(); openPicker(picker.hidden); });
  document.getElementById("picker-close").addEventListener("click", function () { openPicker(false); paint.focus(); });
  document.addEventListener("click", function (e) { if (!picker.hidden && !picker.contains(e.target)) { openPicker(false); } });
  document.addEventListener("keydown", function (e) { if (e.key === "Escape" && !picker.hidden) { openPicker(false); paint.focus(); } });

  var tabs = Array.prototype.slice.call(document.querySelectorAll(".band [role=tab]"));
  function choose(tab, focus) {
    tabs.forEach(function (t) {
      var on = t === tab;
      t.setAttribute("aria-selected", String(on));
      t.tabIndex = on ? 0 : -1;
      document.getElementById(t.getAttribute("aria-controls")).hidden = !on;
    });
    if (focus) { tab.focus(); }
  }
  tabs.forEach(function (tab, at) {
    tab.addEventListener("click", function () { choose(tab); });
    tab.addEventListener("keydown", function (e) {
      var step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
      if (step) { e.preventDefault(); choose(tabs[(at + step + tabs.length) % tabs.length], true); }
    });
  });

  var bar = document.querySelector(".bar");
  var shown = true, turnedAt = window.scrollY, asked = 0, jumping = false, settles = 0;
  /* A jump to a section from a link keeps the bar out: the page moving down on its own is not somebody reading on. */
  document.addEventListener("click", function (event) {
    if (!event.target.closest('a[href^="#"]')) { return; }
    jumping = true;
    clearTimeout(settles);
    settles = setTimeout(function () { jumping = false; turnedAt = window.scrollY; }, 400);
  });
  function headroom() {
    asked = 0;
    var y = window.scrollY, top = bar.offsetHeight;
    if (jumping) {
      shown = true; turnedAt = y;
      clearTimeout(settles);
      settles = setTimeout(function () { jumping = false; turnedAt = window.scrollY; }, 200);
    }
    else if (y <= top) { shown = true; turnedAt = y; }
    else if (shown) { if (y > turnedAt + 12) { shown = false; turnedAt = y; } else { turnedAt = Math.min(turnedAt, y); } }
    else if (y < turnedAt - 4) { shown = true; turnedAt = y; }
    else { turnedAt = Math.max(turnedAt, y); }
    bar.classList.toggle("away", !shown);
  }
  window.addEventListener("scroll", function () { if (!asked) { asked = requestAnimationFrame(headroom); } }, { passive: true });

  var track = document.querySelector(".scrollbar"), mark = track.firstElementChild, page = document.documentElement;
  var drawnLong = -1, following = null, leaves = 0, asking = 0;
  function runningDown(reach) { return [{ transform: "translateY(0)" }, { transform: "translateY(" + reach + "px)" }]; }
  function drawBar() {
    asking = 0;
    var view = page.clientHeight, over = page.scrollHeight - view;
    track.classList.toggle("long", over > 1);
    if (over <= 1) { return; }
    var room = track.clientHeight, long = Math.max(38, view / page.scrollHeight * room);
    if (long !== drawnLong) { drawnLong = long; mark.style.height = long + "px"; }
    if (!following) { mark.style.transform = "translateY(" + (page.scrollTop / over * (room - long)) + "px)"; }
    else if (following.reach !== room - long) { following.reach = room - long; following.effect.setKeyframes(runningDown(following.reach)); }
  }
  if (typeof ScrollTimeline === "function") {
    var effect = new KeyframeEffect(mark, runningDown(0), { fill: "both" });
    new Animation(effect, new ScrollTimeline({ source: page })).play();
    following = { effect: effect, reach: 0 };
  }
  new ResizeObserver(drawBar).observe(document.body);
  window.addEventListener("resize", drawBar);
  window.addEventListener("scroll", function () {
    if (!following && !asking) { asking = requestAnimationFrame(drawBar); }
    if (!track.hasAttribute("data-active")) { track.setAttribute("data-active", ""); }
    clearTimeout(leaves);
    leaves = setTimeout(function () { track.removeAttribute("data-active"); }, 350);
  }, { passive: true });
  mark.addEventListener("pointerdown", function (event) {
    event.preventDefault();
    var held = event.clientY - mark.getBoundingClientRect().top;
    function follow(moved) {
      var room = track.clientHeight - mark.offsetHeight;
      if (room <= 0) { return; }
      var down = moved.clientY - track.getBoundingClientRect().top - held;
      window.scrollTo({ top: Math.min(Math.max(down, 0), room) / room * (page.scrollHeight - page.clientHeight), behavior: "instant" });
    }
    function letGo() {
      window.removeEventListener("pointermove", follow);
      window.removeEventListener("pointerup", letGo);
      window.removeEventListener("pointercancel", letGo);
    }
    window.addEventListener("pointermove", follow);
    window.addEventListener("pointerup", letGo);
    window.addEventListener("pointercancel", letGo);
  });
  track.addEventListener("pointerdown", function (event) {
    if (event.target !== track) { return; }
    window.scrollBy({ top: event.clientY < mark.getBoundingClientRect().top ? -page.clientHeight : page.clientHeight, behavior: "smooth" });
  });

  var links = Array.prototype.slice.call(document.querySelectorAll(".links a"));
  if ("IntersectionObserver" in window) {
    function lit(href) { links.forEach(function (link) { link.classList.toggle("on", link.getAttribute("href") === href); }); }
    /* The section a link leads to is the one lit, whatever the page passes on its way there. */
    links.forEach(function (link) { link.addEventListener("click", function () { lit(link.getAttribute("href")); }); });
    var seen = new IntersectionObserver(function (entries) {
      if (jumping) { return; }
      entries.forEach(function (entry) {
        if (entry.isIntersecting) { lit("#" + entry.target.id); }
      });
    }, { rootMargin: "-45% 0px -50% 0px" });
    links.forEach(function (link) { var target = document.querySelector(link.getAttribute("href")); if (target) { seen.observe(target); } });
  }

  var LENGTH = 188, at = 79, playing = true;
  var play = document.getElementById("play"), played = document.getElementById("played");
  var clockIn = document.getElementById("clock-in"), clockLeft = document.getElementById("clock-left");
  var PAUSE = play.innerHTML;
  var PLAY = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7.9 6.1 17.3 12 7.9 17.9Z" fill="currentColor"/></svg>';
  function clock(seconds) { return Math.floor(seconds / 60) + ":" + String(seconds % 60).padStart(2, "0"); }
  function show() {
    played.style.width = (at / LENGTH * 100) + "%";
    clockIn.textContent = clock(at);
    clockLeft.textContent = "-" + clock(LENGTH - at);
  }
  play.addEventListener("click", function () {
    playing = !playing;
    play.innerHTML = playing ? PAUSE : PLAY;
    play.setAttribute("aria-label", playing ? WORDS.pause : WORDS.play);
  });
  setInterval(function () { if (playing) { at = (at + 1) % LENGTH; show(); } }, 1000);
  show();

  var copy = document.getElementById("copy");
  var label = copy.querySelector("span");
  function said(words) { label.textContent = words; setTimeout(function () { label.textContent = WORDS.copy; }, 2000); }
  copy.addEventListener("click", function () {
    var text = document.getElementById("cmd").textContent.replace(/^#\s*/, "");
    function select() {
      var range = document.createRange(); range.selectNodeContents(document.getElementById("cmd"));
      var chosen = window.getSelection(); chosen.removeAllRanges(); chosen.addRange(range);
      said(WORDS.select);
    }
    try { navigator.clipboard.writeText(text).then(function () { said(WORDS.copied); }, select); } catch (e) { select(); }
  });
})();
(function () {
  // A visitor who picks a language here is not sent to the other one by the browser's own language afterwards.
  var links = document.querySelectorAll("a[data-lang]");
  for (var i = 0; i < links.length; i++) {
    links[i].addEventListener("click", function (e) {
      try { localStorage.setItem("melyxar-site.lang", e.currentTarget.getAttribute("data-lang")); } catch (err) {}
    });
  }
})();

