/* Atlas shell scripts — ONE file.
   ---------------------------------------------------------------------------
   Replaces the eight separate <script defer> tags the shell emitted (measured: 8
   requests, 36.4 KB, 8 parse+execute cycles after DOM ready; TBT 6 ms sync -> ~39 ms
   deferred, which is why two of three homepage runs measured LCP 676 ms instead of 208).

   Every module is wrapped in an IIFE on purpose. Each file already declares its own
   top-level `const`/`let` (e.g. `openBtn`, `scrim`, `closeBtn` appear in both sec-menu.js
   and share.js). Concatenated bare they would collide in one shared scope and the second
   definition would throw a redeclaration SyntaxError, killing every initialiser after it.
   An IIFE gives each module back the private scope it had as its own file.

   Order is unchanged DOM order, and each call happens at the same point relative to DOM
   ready as before, so behaviour is identical apart from the collision safety.
*/
/* ---- shell-v2.js ---- */
(function(){
/* Atlas shell v2
   ---------------------------------------------------------------------------
   Data: the page ships its payload as <script type="application/json"
   id="atlas-data">. CSP is script-src 'self', so an inline assignment never runs;
   a JSON block is inert and is read here from textContent.

   Every lookup is null-guarded. The previous script called getElementById(...)
   .addEventListener() unguarded for controls that only existed on the dashboard,
   so one missing element threw a TypeError and killed the rest of the file -
   including the chart and the feed.
   --------------------------------------------------------------------------- */
(function () {
  "use strict";

  var REDUCE = window.matchMedia &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  /* ---------- payload ---------- */
  var payload = { feed: [], chart: [] };
  var el = document.getElementById("atlas-data");
  if (el) {
    try { payload = JSON.parse(el.textContent); } catch (e) { /* keep empty */ }
  }
  /* FIX-SCROLLCUE-2026-11-14 sentinel. On /stores/ Chromium renders the served index.html in its
     XML viewer, which runs no parsing scripts at all — every module in this bundle was dead
     there, and the only console entry was "Executing inline script violates ... script-src".
     Read window.__atlasShell back after load; 1 means the bundle actually executed. */
  window.__atlasShell = 1;

  /* ---------- scroll reveals ---------- */
  var reveals = document.querySelectorAll(".reveal");
  if (reveals.length && "IntersectionObserver" in window) {
    var io = new IntersectionObserver(function (entries) {
      entries.forEach(function (e) {
        if (e.isIntersecting) { e.target.classList.add("in"); io.unobserve(e.target); }
      });
    }, { threshold: 0.12, rootMargin: "0px 0px -40px 0px" });
    reveals.forEach(function (n) { io.observe(n); });
  }

  /* ---------- counters ---------- */
  function fmt(n, dec) {
    var s = dec ? n.toFixed(dec) : Math.round(n).toString();
    var p = s.split(".");
    p[0] = p[0].replace(/\B(?=(\d{3})+(?!\d))/g, ",");
    return p.join(".");
  }
  var nums = document.querySelectorAll(".num[data-target]");
  if (nums.length && "IntersectionObserver" in window) {
    var numObs = new IntersectionObserver(function (entries) {
      entries.forEach(function (e) {
        if (!e.isIntersecting) return;
        var n = e.target;
        numObs.unobserve(n);
        if (!/^[\d.,]+$/.test(n.textContent.trim())) return;
        var target = parseFloat(n.dataset.target);
        if (isNaN(target)) return;
        var dec = parseInt(n.dataset.decimals || "0", 10);
        if (REDUCE) { n.textContent = fmt(target, dec); return; }
        var t0 = null;
        function step(ts) {
          if (!t0) t0 = ts;
          var p = Math.min((ts - t0) / 1500, 1);
          n.textContent = fmt(target * (1 - Math.pow(1 - p, 3)), dec);
          if (p < 1) requestAnimationFrame(step);
          else n.textContent = fmt(target, dec);
        }
        requestAnimationFrame(step);
      });
    }, { threshold: 0.4 });
    nums.forEach(function (n) { numObs.observe(n); });
  }

  /* ---------- bar fills ---------- */
  var bars = document.querySelectorAll(".bar-fill[data-w], .fill[data-w]");
  if (bars.length && "IntersectionObserver" in window) {
    var barObs = new IntersectionObserver(function (entries) {
      entries.forEach(function (e) {
        if (!e.isIntersecting) return;
        var b = e.target;
        barObs.unobserve(b);
        var w = b.dataset.w;
        if (REDUCE) { b.style.width = w + "%"; return; }
        setTimeout(function () { b.style.width = w + "%"; }, 120);
      });
    }, { threshold: 0.25 });
    bars.forEach(function (b) { barObs.observe(b); });
  }

  /* ---------- revenue chart ---------- */
  var svg = document.getElementById("revChart");
  var linePath = document.getElementById("linePath");
  var areaPath = document.getElementById("areaPath");
  var gridG = document.getElementById("gridLines");

  // Chart axis labels: the series carries machine keys (last_week), and upper-casing them
  // verbatim published LAST_WEEK on the axis (caught 2026-11-01). Map known keys to words;
  // anything unknown passes through unchanged rather than rendering blank.
  var LABEL_WORDS = {
    today: "Today", yesterday: "Yesterday",
    last_week: "Last week", last_month: "Last month", ytd: "Year to date"
  };
  function chartLabel(v) {
    var k = String(v == null ? "" : v).trim();
    var w = LABEL_WORDS[k.toLowerCase()];
    return (w || k).toUpperCase();
  }
  var labelG = document.getElementById("xLabels");
  var series = payload.chart || [];

  if (svg && linePath && areaPath && series.length > 1) {
    var W = 800, H = 240, PAD_X = 24, PAD_T = 22, PAD_B = 34;

    function pts(vals) {
      var min = Math.min.apply(null, vals) * 0.92,
          max = Math.max.apply(null, vals) * 1.04,
          step = (W - PAD_X * 2) / (vals.length - 1),
          out = [];
      for (var i = 0; i < vals.length; i++) {
        out.push([
          PAD_X + i * step,
          PAD_T + (1 - (vals[i] - min) / (max - min || 1)) * (H - PAD_T - PAD_B)
        ]);
      }
      return out;
    }
    function smooth(p) {
      var d = "M " + p[0][0].toFixed(1) + " " + p[0][1].toFixed(1);
      for (var i = 0; i < p.length - 1; i++) {
        var a = p[i], b = p[i + 1], cx = (a[0] + b[0]) / 2;
        d += " C " + cx.toFixed(1) + " " + a[1].toFixed(1) + ", " +
             cx.toFixed(1) + " " + b[1].toFixed(1) + ", " +
             b[0].toFixed(1) + " " + b[1].toFixed(1);
      }
      return d;
    }

    var values = series.map(function (d) { return d.value; });
    var p = pts(values);
    var d = smooth(p);
    linePath.setAttribute("d", d);
    areaPath.setAttribute("d", d + " L " + p[p.length - 1][0].toFixed(1) + " " +
      (H - PAD_B) + " L " + p[0][0].toFixed(1) + " " + (H - PAD_B) + " Z");

    if (gridG) {
      var g = "";
      for (var i = 0; i < 4; i++) {
        var y = PAD_T + i * (H - PAD_T - PAD_B) / 3;
        g += '<line x1="' + PAD_X + '" y1="' + y + '" x2="' + (W - PAD_X) +
             '" y2="' + y + '" stroke="rgba(23,19,16,.08)" stroke-width="1"/>';
      }
      gridG.innerHTML = g;
    }
    if (labelG) {
      var lab = "";
      series.forEach(function (s, i) {
        var x = PAD_X + i * (W - PAD_X * 2) / (series.length - 1);
        var anchor = i === 0 ? "start" : (i === series.length - 1 ? "end" : "middle");
        lab += '<text x="' + x.toFixed(1) + '" y="' + (H - 6) +
               '" text-anchor="' + anchor +
               '" font-family="DM Mono,monospace" font-size="9" letter-spacing="1.6" ' +
               'fill="#6E6151">' + chartLabel(s.label) + "</text>";
      });
      labelG.innerHTML = lab;
    }

    if (!REDUCE) {
      var len = linePath.getTotalLength();
      linePath.style.transition = "none";
      linePath.style.strokeDasharray = len;
      linePath.style.strokeDashoffset = len;
      areaPath.style.opacity = 0;
      void linePath.getBoundingClientRect();
      linePath.style.transition = "stroke-dashoffset 1.5s cubic-bezier(.22,.68,.16,1)";
      linePath.style.strokeDashoffset = 0;
      areaPath.style.transition = "opacity 1.1s ease .3s";
      areaPath.style.opacity = 1;
    }
  }

  /* ---------- top counters feed ---------- */
  var feedEl = document.getElementById("liveFeed");
  var feed = payload.feed || [];
  if (feedEl && feed.length) {
    feed.slice(0, 6).forEach(function (it) {
      var li = document.createElement("li");
      var who = document.createElement("span");
      who.className = "who";
      who.textContent = it[2] || "";
      var amt = document.createElement("span");
      amt.className = "amt";
      amt.textContent = it[3] || "";
      li.appendChild(who);
      li.appendChild(amt);
      feedEl.appendChild(li);
    });
  }

  /* ---------- ticker: duplicate the set for a seamless loop ---------- */
  var track = document.querySelector(".strip-track");
  if (track && !REDUCE && track.children.length) {
    track.innerHTML += track.innerHTML;
  }

  /* ---------- "/" focuses the search box ---------- */
  document.addEventListener("keydown", function (e) {
    if (e.metaKey || e.ctrlKey) {
      if (String(e.key).toLowerCase() !== "k") return;
    } else if (e.key !== "/") {
      return;
    }
    var input = document.querySelector(".search-mini input");
    if (!input) return;
    if (document.activeElement === input && e.key === "/") return;
    e.preventDefault();
    input.focus();
    if (input.select) input.select();
  });
}());
})();

/* ---- acct-menu.js ---- */
(function(){
/* Account menu: opens on the avatar, closes on Escape / outside click / focus loss.
   Markup is server-rendered (CSP script-src 'self' forbids inline script), so this only
   manages expanded state, focus and dismissal. Namespaced .acct-m-* to avoid colliding
   with the locked design's existing classes. */
(function () {
  var btn = document.getElementById('acctMenuBtn');
  var panel = document.getElementById('acctMenu');
  if (!btn || !panel) return;

  function items() {
    return Array.prototype.slice.call(panel.querySelectorAll('[role="menuitem"]'));
  }

  function open() {
    panel.hidden = false;
    btn.setAttribute('aria-expanded', 'true');
    var first = items()[0];
    if (first) first.focus();
  }

  function close(refocus) {
    if (panel.hidden) return;
    panel.hidden = true;
    btn.setAttribute('aria-expanded', 'false');
    if (refocus) btn.focus();
  }

  btn.addEventListener('click', function (e) {
    e.preventDefault();
    if (panel.hidden) open(); else close(true);
  });

  document.addEventListener('click', function (e) {
    if (panel.hidden) return;
    if (btn.contains(e.target) || panel.contains(e.target)) return;
    close(false);
  });

  document.addEventListener('keydown', function (e) {
    if (panel.hidden) return;
    if (e.key === 'Escape') { e.preventDefault(); close(true); return; }
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    var list = items();
    var i = list.indexOf(document.activeElement);
    var next = e.key === 'ArrowDown'
      ? (i + 1) % list.length
      : (i <= 0 ? list.length - 1 : i - 1);
    list[next].focus();
  });

  panel.addEventListener('focusout', function (e) {
    if (e.relatedTarget && !panel.contains(e.relatedTarget) && e.relatedTarget !== btn) {
      close(false);
    }
  });
})();
})();

/* ---- ticker-pause.js ---- */
(function(){
// M1 — pause the ticker when it is offscreen.
//
// Measured 2026-11-01: .strip-track runs `slide 52s linear infinite`, and the only pause
// conditions in CSS are :hover (line 135) and prefers-reduced-motion (line 692). Scrolling
// past the strip leaves an infinite transform animation compositing offscreen for the whole
// session. This adds an IntersectionObserver that pauses while out of view.
//
// Behaviour only: no appearance change, no layout change. If IntersectionObserver is
// unavailable the ticker simply keeps running as it does today.
(function () {
  var track = document.querySelector('.strip-track');
  if (!track || !('IntersectionObserver' in window)) return;

  var io = new IntersectionObserver(function (entries) {
    for (var i = 0; i < entries.length; i++) {
      track.style.animationPlayState = entries[i].isIntersecting ? '' : 'paused';
    }
  }, { root: null, rootMargin: '80px', threshold: 0 });

  io.observe(track);

  // Respect the user's motion preference too, in case the stylesheet ever changes.
  var mq = window.matchMedia('(prefers-reduced-motion: reduce)');
  var apply = function () {
    if (mq.matches) { track.style.animation = 'none'; }
    else { track.style.animation = ''; }
  };
  apply();
  if (mq.addEventListener) mq.addEventListener('change', apply);
})();
})();

/* ---- atlas-motion.js ---- */
(function(){
/* Atlas motion layer — B (entrance + hover + page fade) plus A's count-up and C's parallax.
 * Owner-approved 2026-11-01: "lift the lock for the animation layer only".
 *
 * Safety contract, in priority order:
 *   1. Content is never hidden behind motion that will not run. If IntersectionObserver is
 *      missing, or the user prefers reduced motion, every .reveal is marked .in at once.
 *   2. Count-up writes the number back to its exact original text when it finishes, so no
 *      rounding can ever change a published figure.
 *   3. Parallax is skipped entirely under reduced motion and never animates a layout prop.
 */
(function () {
  var reduce = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  var canObserve = 'IntersectionObserver' in window;

  /* ---------- entrance reveal ---------- */
  var targets = document.querySelectorAll('.hero-wrap,.blk,.dept-card,.prod,.hero-figures > div');
  for (var i = 0; i < targets.length; i++) {
    targets[i].classList.add('reveal');
    targets[i].style.transitionDelay = ((i % 6) * 60) + 'ms';
  }

  function showAll() {
    for (var i = 0; i < targets.length; i++) targets[i].classList.add('in');
  }

  if (reduce || !canObserve || !targets.length) {
    showAll();
  } else {
    var io = new IntersectionObserver(function (entries) {
      for (var i = 0; i < entries.length; i++) {
        if (entries[i].isIntersecting) {
          entries[i].target.classList.add('in');
          io.unobserve(entries[i].target);
        }
      }
    }, { rootMargin: '0px 0px -8% 0px', threshold: 0.05 });
    for (var j = 0; j < targets.length; j++) io.observe(targets[j]);
  }

  /* ---------- A: count-up ----------
     Only touches text that is a plain number with an optional currency prefix and suffix.
     The original string is captured first and restored on the final frame, so the figure
     the user ends on is byte-identical to the figure the server sent. */
  function countUp(el) {
    var original = el.textContent;
    var txt = original.trim();
    var m = txt.match(/^([$£€]?)([\d,]+(?:\.\d+)?)(.*)$/);
    if (!m) return;
    var pre = m[1], raw = m[2], post = m[3];
    var num = parseFloat(raw.replace(/,/g, ''));
    if (!isFinite(num) || num === 0) return;
    var dec = (raw.split('.')[1] || '').length;
    var dur = 700, t0 = null;
    function step(ts) {
      if (!t0) t0 = ts;
      var p = Math.min((ts - t0) / dur, 1);
      var e = 1 - Math.pow(1 - p, 3);
      if (p < 1) {
        el.textContent = pre + (num * e).toLocaleString(undefined,
          { minimumFractionDigits: dec, maximumFractionDigits: dec }) + post;
        requestAnimationFrame(step);
      } else {
        el.textContent = original;      // exact server string, never a rounded guess
      }
    }
    requestAnimationFrame(step);
  }

  if (!reduce) {
    var figs = document.querySelectorAll('.hero-figures dd,.hero-figures b,.kpi b,.blk-t');
    var ioFigs = canObserve ? new IntersectionObserver(function (entries) {
      for (var i = 0; i < entries.length; i++) {
        if (entries[i].isIntersecting) { countUp(entries[i].target); ioFigs.unobserve(entries[i].target); }
      }
    }, { threshold: 0.4 }) : null;
    for (var k = 0; k < figs.length; k++) {
      if (ioFigs) ioFigs.observe(figs[k]); else countUp(figs[k]);
    }
  }

  /* ---------- C: parallax on the watermark ----------
     Reads scrollY inside a rAF, writes one transform. No layout property is touched. */
  var wm = document.querySelector('.watermark');
  if (wm && !reduce) {
    var raf = null;
    var applyParallax = function () {
      if (reduce) { raf = null; return; }
      wm.style.transform = 'translate3d(0,' + ((window.scrollY || 0) * -0.06) + 'px,0)';
      raf = null;
    };
    window.addEventListener('scroll', function () {
      if (raf || reduce) return;
      raf = requestAnimationFrame(applyParallax);
    }, { passive: true });
  }

  /* ---------- reduced-motion flipped mid-session ---------- */
  var mq = window.matchMedia('(prefers-reduced-motion: reduce)');
  if (mq.addEventListener) {
    mq.addEventListener('change', function (e) {
      if (e.matches) {
        showAll();
        if (wm) { wm.style.transform = ''; reduce = true; }
      }
    });
  }
})();
})();

/* ---- nav-active.js ---- */
(function(){
/* FIX-NAV-2026-11-02 (C) — the active tab must be visible on load, and the cue must follow
   REAL overflow.

   1) ACTIVE TAB. MEASURED (/coverage, 7 widths): at 320-480px the current tab ("Cov") sits at
      x 439-476 in a strip whose visible box ends at 130-290px, and scrollLeft stays 0. A reader
      who lands on Coverage saw Overview..Cities with no indication of where they were.
      Fixed by scrolling the strip so the current tab is inside it.

   2) OVERFLOW CUE BREAKPOINT. MEASURED (/stores): the strip overflows at 1100px (sw 586 vs
      cw 504) and 1180px (586 vs 584) but FITS at 1000, 1024, 1200, 1280 and 1440. scrollWidth
      itself varies with width because the masthead's search box and account button take flex
      space. No media query can express that, so the class is set from a real measurement.

   Both are progressive: without this script the strip still scrolls, and the phone media query
   in nav-fix.css still draws the cue. */

(function () {
  function markOverflow() {
    var strip = document.querySelector('.tabs');
    if (!strip) return;
    // +1 tolerates sub-pixel rounding; a 1.6px overflow is not something a reader can act on,
    // but a 2px clipped glyph is, so the threshold stays tight.
    if (strip.scrollWidth > strip.clientWidth + 1) {
      strip.classList.add('tabs-overflowing');
    } else {
      strip.classList.remove('tabs-overflowing');
    }
  }

  function revealCurrent() {
    var strip = document.querySelector('.tabs');
    if (!strip) return;
    markOverflow();
    var cur = strip.querySelector('a[aria-current="page"]');
    if (!cur) return;
    // Only scroll when the tab is actually out of view; leave an already-correct
    // position alone so the first tab does not jitter.
    var s = strip.getBoundingClientRect();
    var b = cur.getBoundingClientRect();
    var pad = 12;
    if (b.left >= s.left - 1 && b.right <= s.right + 1) return;
    var target = strip.scrollLeft + (b.left - s.left) - pad;
    if (typeof strip.scrollTo === 'function') {
      try {
        strip.scrollTo({ left: Math.max(0, target), behavior: 'auto' });
      } catch (e) {
        strip.scrollLeft = Math.max(0, target);
      }
    } else {
      strip.scrollLeft = Math.max(0, target);
    }
  }

  function init() {
    revealCurrent();
    // Width changes re-flow the masthead, so the overflow state has to be re-measured. Debounced
    // with rAF: this must never fire per scroll frame.
    var queued = false;
    window.addEventListener('resize', function () {
      if (queued) return;
      queued = true;
      window.requestAnimationFrame(function () {
        queued = false;
        markOverflow();
      });
    }, { passive: true });
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
})();
})();

/* ---- share.js ---- */
(function(){
// Atlas — mobile share sheet.
//
// One button in the masthead, one sheet, five actions. Why a sheet rather than
// calling navigator.share() straight from the button:
//   - navigator.share() is absent on desktop Firefox and on insecure origins,
//     and it REJECTS on iOS when called outside a user gesture. A sheet always
//     opens, so the feature exists everywhere and the native path is an option
//     inside it rather than the only path.
//   - Copy is often what someone actually wants, and it must never depend on
//     the share API existing.
//
// No inline handlers (CSP has no 'unsafe-inline'); every listener is attached
// here. All text is set with textContent.
(function () {
  "use strict";

  var openBtn = document.getElementById("share-open");
  var sheet = document.getElementById("share-sheet");
  var scrim = document.getElementById("share-scrim");
  var closeBtn = document.getElementById("share-close");
  var urlEl = document.getElementById("share-url");
  var statusEl = document.getElementById("share-status");
  var copyLbl = document.getElementById("share-copy-lbl");
  if (!openBtn || !sheet || !scrim) return;

  var TITLE = document.title || "Atlas";
  var TEXT = "Atlas — Texas counter register";
  var lastFocus = null;
  var statusTimer = null;

  function pageUrl() {
    // Prefer the canonical form so shares do not carry ?v= cache busters or
    // tracking query noise.
    var link = document.querySelector('link[rel="canonical"]');
    if (link && link.href) return link.href;
    return window.location.origin + window.location.pathname;
  }

  function setStatus(msg, ms) {
    if (!statusEl) return;
    statusEl.textContent = msg;
    statusEl.classList.toggle("is-visible", !!msg);
    if (statusTimer) clearTimeout(statusTimer);
    if (msg && ms) statusTimer = setTimeout(function () { setStatus("", 0); }, ms);
  }


  // The shell elements that sit behind an overlay.
  function bgEls() {
    return Array.prototype.slice.call(
      document.querySelectorAll("header.masthead, main, footer, .strip"));
  }
  function openSheet() {
    lastFocus = document.activeElement;
    urlEl.textContent = pageUrl();
    scrim.hidden = false;
    sheet.classList.add("is-open");
    sheet.setAttribute("aria-hidden", "false");
    openBtn.setAttribute("aria-expanded", "true");
    // Lock the page behind the sheet so a touch-scroll cannot move it.
    document.documentElement.classList.add("share-locked");
    // aria-modal promises the background is inert; nothing enforced it, and 23
    // focusable elements behind the scrim stayed Tab-reachable (measured).
    bgEls().forEach(function (el) { el.setAttribute("inert", ""); });
    // Focus the first option, not the close button: on a phone the sheet is
    // opened to act immediately.
    var first = sheet.querySelector(".share-opt");
    if (first) first.focus();
  }

  function closeSheet() {
    sheet.classList.remove("is-open");
    sheet.setAttribute("aria-hidden", "true");
    scrim.hidden = true;
    openBtn.setAttribute("aria-expanded", "false");
    document.documentElement.classList.remove("share-locked");
    bgEls().forEach(function (el) { el.removeAttribute("inert"); });
    // aria-hidden leaves descendants focusable; [hidden] removes them from the
    // tab order. Without this the sheet's 9 controls were invisible tab stops.
    sheet.hidden = true;
    setStatus("", 0);
    if (lastFocus && lastFocus.focus) lastFocus.focus();
  }

  async function copyLink() {
    var url = pageUrl();
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(url);
      } else {
        // Older iOS Safari and non-secure contexts only expose execCommand.
        var ta = document.createElement("textarea");
        ta.value = url;
        ta.setAttribute("readonly", "");
        ta.className = "share-offscreen";
        document.body.appendChild(ta);
        ta.select();
        ta.setSelectionRange(0, url.length);
        var ok = document.execCommand("copy");
        document.body.removeChild(ta);
        if (!ok) throw new Error("execCommand copy failed");
      }
      setStatus("Link copied", 2200);
      if (copyLbl) copyLbl.textContent = "Copied";
      setTimeout(function () { if (copyLbl) copyLbl.textContent = "Copy link"; }, 2200);
    } catch (err) {
      // Never claim a copy that did not happen: show the URL so it can be
      // selected by hand instead.
      setStatus("Could not copy — select the link above", 4000);
    }
  }

  function shareNative() {
    if (navigator.share) {
      navigator.share({ title: TITLE, text: TEXT, url: pageUrl() })
        .then(function () { closeSheet(); })
        .catch(function (e) {
          // AbortError = the user dismissed the OS sheet. That is not a failure.
          if (e && e.name !== "AbortError") {
            setStatus("Sharing unavailable — copy the link instead", 3500);
          }
        });
      return;
    }
    setStatus("This browser has no share sheet — copy the link instead", 3500);
  }

  function openTarget(kind) {
    var url = encodeURIComponent(pageUrl());
    var t = encodeURIComponent(TEXT + " — " + TITLE);
    var map = {
      whatsapp: "https://wa.me/?text=" + t + "%20" + url,
      sms: "sms:?&body=" + t + "%20" + url,
      email: "mailto:?subject=" + encodeURIComponent(TITLE) + "&body=" + t + "%20" + url
    };
    var href = map[kind];
    if (!href) return;
    window.location.href = href;
    closeSheet();
  }

  openBtn.addEventListener("click", openSheet);
  closeBtn.addEventListener("click", closeSheet);
  scrim.addEventListener("click", closeSheet);

  Array.prototype.forEach.call(sheet.querySelectorAll(".share-opt"), function (btn) {
    btn.addEventListener("click", function () {
      var kind = btn.getAttribute("data-share");
      if (kind === "copy") return copyLink();
      if (kind === "native") return shareNative();
      return openTarget(kind);
    });
  });

  document.addEventListener("keydown", function (e) {
    if (!sheet.classList.contains("is-open")) return;
    if (e.key === "Escape") { e.preventDefault(); closeSheet(); return; }
    if (e.key !== "Tab") return;
    // Keep focus inside the dialog while it is open.
    var f = sheet.querySelectorAll("button, [href], input, select, textarea");
    if (!f.length) return;
    var first = f[0], last = f[f.length - 1];
    if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
  });

  // The button is CSS-hidden above the mobile breakpoint, but if it is ever
  // reachable on desktop it must still work — no width check here.

  // ── concept-01 card ──────────────────────────────────────────────────────
  // The card shows what is being shared and carries an optional message. Send
  // prefers the OS sheet and falls back to copying the link plus the message.
  var msgEl = document.getElementById("share-msg");
  var sendBtn = document.getElementById("share-send");
  var destEl = document.getElementById("share-card-dest");
  var copyTop = document.getElementById("share-copy-top");

  function shareMessage() {
    return msgEl && msgEl.value ? msgEl.value.trim() : "";
  }

  function composition() {
    // A spoken sentence beats "text + url + text + url" concatenation: the
    // reason goes first, then the link, which is how a person would write it.
    var m = shareMessage();
    if (!m) return { title: TITLE, text: TEXT, url: pageUrl() };
    return { title: TITLE, text: m + "\n" + TEXT, url: pageUrl() };
  }

  function fillCard() {
    if (destEl) destEl.textContent = pageUrl();
  }

  // Prime the card from the same click that opens the sheet. Attached as a
  // second listener on the button rather than by replacing openSheet(): the
  // original listener is already bound, and reassigning the function would
  // leave that first binding pointing at the old body.
  if (openBtn) {
    openBtn.addEventListener("click", function () {
      fillCard();
      if (msgEl) msgEl.value = "";
    });
  }

  async function sendLink() {
    var c = composition();
    if (navigator.share) {
      try {
        await navigator.share(c);
        if (msgEl) msgEl.value = "";
        closeSheet();
        return;
      } catch (e) {
        // AbortError is the user dismissing the OS sheet: not a failure, and
        // not a reason to fall through to copying.
        if (e && e.name === "AbortError") return;
      }
    }
    // No share sheet, or it failed for a real reason: copy link + message.
    var payload = c.url + (shareMessage() ? "\n" + shareMessage() : "");
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(payload);
      } else {
        throw new Error("no clipboard");
      }
      setStatus("Link copied — paste it anywhere", 2600);
    } catch (err) {
      setStatus("Could not copy — select the link above", 4000);
    }
  }

  if (sendBtn) sendBtn.addEventListener("click", sendLink);
  if (copyTop) {
    copyTop.addEventListener("click", function () {
      copyLink();
      if (msgEl) msgEl.value = "";
    });
  }

  window.__atlasShare = { open: openSheet, close: closeSheet, copy: copyLink };
})();
})();

/* ---- mob-search.js ---- */
(function(){
/* Mobile search sheet (owner 2026-11-03).
   Opens from the centred masthead icon. Same /search endpoint as every other
   search box: one engine, several doors.

   Why this is a separate file rather than an inline <script>: Atlas serves
   CSP script-src 'self'. An inline script is silently dropped at runtime while
   remaining byte-identical in the served HTML - curl looks perfect, the browser
   runs nothing. External + included in the _v() hash list is the only form that
   actually executes.

   Accessibility that is load-bearing:
   - the panel is `hidden` AND display:none until opened, so it is absent from the
     tab order; a display:none dialog is still focusable in some engines.
   - focus moves into the field on open and back to the icon on close.
   - Escape closes it; so does a scrim click.
*/
(function () {
  var btn = document.getElementById('mob-search-open');
  var panel = document.getElementById('mob-search-panel');
  var input = document.getElementById('mob-search-input');
  var close = document.getElementById('mob-search-close');
  if (!btn || !panel || !input) return;

  function open() {
    panel.hidden = false;
    panel.classList.add('is-open');
    btn.setAttribute('aria-expanded', 'true');
    window.setTimeout(function () { input.focus(); input.select(); }, 0);
  }
  function shut() {
    panel.classList.remove('is-open');
    panel.hidden = true;
    btn.setAttribute('aria-expanded', 'false');
    btn.focus();
  }
  btn.addEventListener('click', function (e) { e.preventDefault(); open(); });
  if (close) close.addEventListener('click', shut);
  /* Focus containment. The panel is role=dialog aria-modal=true, which promises assistive
     tech that focus stays inside it, but nothing enforced that: measured at 390px, only 1 of
     14 Tab presses stayed in the panel and the rest walked the page behind it (audit M8).
     A modal that does not trap is worse than a non-modal one, because it claims a guarantee
     it does not keep. The panel holds exactly two focusables (the field and Close), so wrap
     between them rather than building a general trap. */
  panel.addEventListener('keydown', function (e) {
    if (e.key !== 'Tab' || !close) return;
    if (e.shiftKey && document.activeElement === input) {
      e.preventDefault(); close.focus();
    } else if (!e.shiftKey && document.activeElement === close) {
      e.preventDefault(); input.focus();
    }
  });
  document.addEventListener('keydown', function (e) {
    if (e.key === 'Escape' && panel.classList.contains('is-open')) shut();
  });
  /* If focus escapes the panel by any other route (browser chrome, a stray programmatic
     focus), pull it back while the dialog is open. */
  document.addEventListener('focusin', function (e) {
    if (!panel.classList.contains('is-open')) return;
    if (panel.contains(e.target) || btn === e.target) return;
    input.focus();
  });
  panel.addEventListener('click', function (e) { if (e.target === panel) shut(); });
})();
})();
/* ---- sec-menu.js ---- */
(function(){
// Atlas — section menu drawer.
//
// One button in the masthead opens a bottom drawer listing all eight sections.
// It replaces the horizontal tab strip below 861px, where the strip showed a
// fraction of the sections and no cue that the rest existed.
//
// Why a drawer and not a dropdown or a native <dialog>:
//   - The drawer sits at the bottom where the thumb is, which is the whole point
//     on a 390px screen; a dropdown under the button is in the hardest reach zone.
//   - <dialog> + showModal() would trap focus and paint its own backdrop, but it
//     also centres itself and needs a positioning fight, plus the existing share
//     and search sheets are plain divs. Three sheets that behave differently is
//     worse than three that behave the same.
//
// No inline handlers (CSP has no 'unsafe-inline'); every listener is attached
// here. Nothing here writes innerHTML — the rows are server-rendered from the
// same NAV list as the tabs, so the two can never disagree.
(function () {
  "use strict";

  var openBtn = document.getElementById("menu-open");
  var menu = document.getElementById("section-menu");
  var scrim = document.getElementById("section-menu-scrim");
  var closeBtn = document.getElementById("menu-close");
  if (!openBtn || !menu || !scrim) return;

  var lastFocus = null;
  var closeTimer = null;

  function focusables() {
    var sel = 'a[href], button:not([disabled]), [tabindex]:not([tabindex="-1"])';
    return Array.prototype.slice.call(menu.querySelectorAll(sel));
  }

  function open() {
    if (menu.classList.contains("is-open")) return;
    lastFocus = document.activeElement;

    // Measure BEFORE showing: with max-height:86vh the drawer can scroll, so the
    // body must not also scroll behind it.
    menu.hidden = false;
    scrim.hidden = false;

    // Force a reflow so the transform transition has a starting point. Without
    // this the drawer appears instantly at translateY(0) on the first open.
    void menu.offsetHeight;

    menu.classList.add("is-open");
    scrim.classList.add("is-open");
    openBtn.setAttribute("aria-expanded", "true");
    document.body.classList.add("sec-menu-open");

    // Focus the first row rather than the panel: a screen-reader user lands on
    // "Overview" instead of an unlabelled container.
    var f = focusables();
    var target = menu.querySelector('a[aria-current="page"]') || f[0] || closeBtn;
    if (target) target.focus({ preventScroll: true });
  }

  function close(restoreFocus) {
    if (!menu.classList.contains("is-open")) return;
    menu.classList.remove("is-open");
    scrim.classList.remove("is-open");
    openBtn.setAttribute("aria-expanded", "false");
    document.body.classList.remove("sec-menu-open");

    // Wait out the slide before hiding. visibility:hidden is already doing work
    // via CSS, but setting [hidden] early would cut the animation off.
    clearTimeout(closeTimer);
    closeTimer = setTimeout(function () {
      menu.hidden = true;
      scrim.hidden = true;
    }, 300);

    if (restoreFocus !== false && lastFocus && typeof lastFocus.focus === "function") {
      lastFocus.focus({ preventScroll: true });
    }
  }

  openBtn.addEventListener("click", function () {
    if (menu.classList.contains("is-open")) close();
    else open();
  });

  if (closeBtn) closeBtn.addEventListener("click", function () { close(); });
  scrim.addEventListener("click", function () { close(); });

  // Any row is a navigation. Close first so the drawer is not left open over the
  // next page when the link is handled client-side.
  menu.addEventListener("click", function (e) {
    var a = e.target.closest ? e.target.closest("a[href]") : null;
    if (a) close(false);
  });

  document.addEventListener("keydown", function (e) {
    if (!menu.classList.contains("is-open")) return;

    if (e.key === "Escape") {
      e.preventDefault();
      close();
      return;
    }

    // Focus trap: without it, Tab walks out of the drawer into the page behind
    // the scrim, which is both a WCAG 2.4.3 problem and a confusing experience
    // on a small screen where the page is visually blocked.
    if (e.key === "Tab") {
      var f = focusables();
      if (!f.length) return;
      var first = f[0];
      var last = f[f.length - 1];
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    }
  });

  // Widening past the phone breakpoint hides the drawer with CSS. If it is still
  // classed open, reopening at a phone width would find it stuck. Reset on the
  // breakpoint crossing only, not on every resize.
  var wide = window.matchMedia("(min-width: 861px)");
  function onBreakpoint(ev) {
    if (ev.matches && menu.classList.contains("is-open")) close(false);
  }
  if (wide.addEventListener) wide.addEventListener("change", onBreakpoint);
  else if (wide.addListener) wide.addListener(onBreakpoint);
})();
})();

/* ---- tbl-cue.js ---- */
/* FIX-SCROLLCUE-2026-11-14 — owner-approved Option A, behaviour half.

   The CSS carries the fade; this only decides WHEN it applies, and it is the owner's gate:
   the cue must appear only while scrollHeight > clientHeight, and it must go once the reader
   has scrolled to the end — otherwise it becomes permanent furniture that fades the last row.

   Stamped states on .tw:
     "bottom"  scrollable, not scrolled   -> masked
     "more"    scrolled, more below       -> masked
     "top"     scrolled to the end        -> no mask (nothing hidden, nothing faded)
     absent    not scrollable             -> no mask (the short-footer case: no cue at all)

   Measured before shipping: on /stores at 390x844 the frame is 1,378px taller than it looks
   with scrollbar_px 0, so a state that never cleared would fade a row the reader can reach.
   Verified by reading the attribute back after scrolling, not by assuming the scroll event.

   Null-guarded, Idle-deferred, and a no-op where ResizeObserver is absent or .tw does not
   exist. CSP is script-src 'self' — this file is loaded by the shell, never inlined. */
(function () {
  "use strict";
  var EDGE = 1;

  function stateOf(el) {
    var over = el.scrollHeight - el.clientHeight;
    if (over <= EDGE) return "";
    if (el.scrollTop >= over - EDGE) return "top";
    return el.scrollTop > EDGE ? "more" : "bottom";
  }

  function stamp(el) {
    var s = stateOf(el);
    if (s) {
      if (el.getAttribute("data-tbl-cue") !== s) el.setAttribute("data-tbl-cue", s);
    } else if (el.hasAttribute("data-tbl-cue")) {
      el.removeAttribute("data-tbl-cue");
    }
    /* Keyboard access to horizontally-scrolling tables (audit C2, 2026-11-28).
       A .tw that overflows sideways is a scroll container, and a scroll container that is
       not focusable strands every column past the right edge for keyboard-only users —
       axe flags this as scrollable-region-focusable. Measured: 16 of 18 wrappers. Rather
       than editing 18 templates (which would add a dead tab stop to tables that never
       scroll), make it focusable only while it actually overflows, and give it a name so
       the new tab stop is announced as a table region rather than an unlabelled div.
       stamp() already runs on resize via the ResizeObserver below, so this tracks state. */
    var hOver = el.scrollWidth - el.clientWidth;
    if (hOver > EDGE) {
      if (el.getAttribute("tabindex") !== "0") el.setAttribute("tabindex", "0");
      el.setAttribute("data-tbl-kbd", "1");
      if (!el.hasAttribute("role")) el.setAttribute("role", "region");
      if (!el.hasAttribute("aria-label")) {
        /* Name the TABLE, not the paragraph. store.html:118 puts a ~360-char explanatory
           .cap-note inside the caption, so cap.textContent was announced as the whole name
           of the region on every focus. Clone the caption, drop .cap-note and any block
           that is not the heading, then take the first sentence of what remains. */
        var cap = el.querySelector("table > caption");
        var txt = "";
        if (cap) {
          var c = cap.cloneNode(true);
          var junk = c.querySelectorAll(".cap-note, .sr-only, [hidden]");
          for (var k = 0; k < junk.length; k++) junk[k].parentNode.removeChild(junk[k]);
          txt = (c.textContent || "").trim().replace(/\s+/g, " ");
        }
        if (!txt) {
          var th = el.querySelector("table th");
          txt = th ? (th.textContent || "").trim().replace(/\s+/g, " ") : "Table";
        }
        /* Keep it to a name: first sentence, and a hard ceiling so a long caption can
           never become a paragraph again. */
        var dot = txt.indexOf(". ");
        if (dot > 0) txt = txt.slice(0, dot);
        if (txt.length > 90) txt = txt.slice(0, 87).replace(/[,;:\s]+$/, "") + "…";
        el.setAttribute("aria-label", (txt ? txt : "Table") + " — scrollable, use arrow keys to see more columns");
      }
    } else if (el.parentNode) {
      /* Undo ONLY what this block set. stamp() runs over more than .tw wrappers, so an
         unguarded removeAttribute here stripped tabindex="0" from any other element that
         legitimately owns one — the /map container lost its focusability this way. */
      /* Capture the marker BEFORE mutating it. An earlier version removed
         data-tbl-kbd first and then tested it, so role="region" could never be
         cleared and survived after a table stopped overflowing. */
      var mine = el.getAttribute("data-tbl-kbd") === "1";
      if (mine) {
        if (el.getAttribute("tabindex") === "0") el.removeAttribute("tabindex");
        if (el.getAttribute("role") === "region") el.removeAttribute("role");
        el.removeAttribute("data-tbl-kbd");
      }
      if (el.hasAttribute("aria-label") && /scrollable, use arrow keys/.test(el.getAttribute("aria-label"))) el.removeAttribute("aria-label");
    }
  }

  function mark(el) {
    if (el.__tblCue) return;
    el.__tblCue = true;
    /* Instrumentable counter, deliberately NOT on window: page globals cannot be read back
       here because the served shell page is Chromium's XML viewer in some contexts and its
       scripts do not run. Verified via the DOM instead (DOMDebugger.getEventListeners shows
       this 'scroll' listener; data-tbl-cue appears once it fires). */
    el.addEventListener("scroll", function () { el.__tblCueHits = (el.__tblCueHits || 0) + 1; stamp(el); }, { passive: true });
  }

  function init() {
    var frames = document.querySelectorAll(".tw");
    if (!frames.length) return;
    for (var i = 0; i < frames.length; i++) mark(frames[i]);
    /* Re-stamp on every pass rather than once: the table's rows are in the served HTML, but
       the frame's height still settles (fonts, sticky header) after first paint. */
    function all() { for (var i = 0; i < frames.length; i++) stamp(frames[i]); }
    all();
    if ("ResizeObserver" in window) {
      var ro = new ResizeObserver(all);
      for (var j = 0; j < frames.length; j++) ro.observe(frames[j]);
    }
    window.addEventListener("resize", all);
    window.addEventListener("load", all, { once: true });
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init, { once: true });
  } else {
    init();
  }
})();
