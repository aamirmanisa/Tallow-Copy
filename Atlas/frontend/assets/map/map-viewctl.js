/* Atlas — Map display-size controls (full screen / minimize).
 *
 * Owner decisions this implements (2026-11-10):
 *   - overlay buttons on the canvas, token-styled, no new visual component
 *   - resize the card in place: full = fills the viewport BELOW the sticky
 *     masthead; minimize = short fixed height
 *   - the masthead stays visible so nav remains reachable
 *
 * THE ONE NON-OBVIOUS REQUIREMENT. MapLibre sizes its drawing buffer to the
 * container at construction and does NOT observe the container afterwards.
 * Resizing the CSS box alone leaves the canvas at its old buffer size, so the
 * map paints clipped (or not at all) after a state change. Every state change
 * and every window resize that alters the container MUST be followed by
 * map.resize(). That call is why this file exists at all.
 *
 * It also republishes --mast-h from the MASTHEAD'S MEASURED HEIGHT on boot and
 * on resize, because the sticky masthead is 65px on phone/tablet and 71px on
 * desktop (measured live). A hardcoded offset puts the full-screen card under
 * the header at one breakpoint or leaves a gap at the other.
 *
 * The map handle is read from window.__atlasMapReady.promise, never from
 * window.__atlasMap at parse time: map-init.js defers boot to an idle frame, and
 * reading the global early returns undefined (the filters module hit exactly
 * that bug and went silently inert).
 */
(function () {
  "use strict";

  var card = document.querySelector(".map-card");
  var stage = card && card.querySelector(".map-stage");
  var group = stage && stage.querySelector(".map-viewctl");
  if (!card || !stage || !group) return;

  var btns = group.querySelectorAll("[data-map-view]");
  if (!btns.length) return;

  var map = null;            // resolved asynchronously
  var state = "normal";      // "normal" | "full"
  var mastEl = null;
  var resizeTimer = null;
  var savedScroll = null;    // scroll position to restore when leaving full screen

  /* --- masthead height ---------------------------------------------------- */

  function masthead() {
    if (!mastEl) {
      mastEl = document.querySelector(".masthead") ||
               document.querySelector(".masthead-in") ||
               document.querySelector("header");
    }
    return mastEl;
  }

  function publishMastHeight() {
    var el = masthead();
    var h = el ? Math.round(el.getBoundingClientRect().height) : 0;
    // 0 means the masthead is absent or not laid out yet; fall back to the
    // measured phone/tablet value rather than collapsing the card under the top.
    if (!h) h = window.innerWidth > 1100 ? 71 : 65;
    document.documentElement.style.setProperty("--mast-h", h + "px");
    return h;
  }

  /* --- map re-measure ----------------------------------------------------- */

  /* A resize the map has not yet noticed is a broken map, so retry once on the
   * next frame if the container and the canvas disagree. The fallback is
   * harmless: if map is null there is nothing to resize and boot will measure
   * the container itself at construction. */
  function remeasure(reason) {
    if (!map || typeof map.resize !== "function") return;
    try {
      map.resize();
    } catch (e) {
      // Never let a resize throw leave the UI in a state the user cannot exit.
      if (window.console && console.warn) console.warn("[map-view] resize failed:", reason, e);
    }
    // Second pass on the next frame: the CSS transition and the flex relayout
    // from .map-card--full settle after the class lands.
    window.requestAnimationFrame(function () {
      try { map.resize(); } catch (e) { /* already reported above */ }
      refit();
    });
  }

  /* Re-fit the Texas bounds after the canvas changes size.
   *
   * MEASURED DEFECT: entering full screen grew the canvas from 500px to 760px
   * (over: 0 -- it fit the viewport perfectly) but the ZOOM DID NOT CHANGE, so
   * the state kept the framing it was given for the small canvas and occupied
   * only 411px of 760 -- 54% fill, 349px of empty basemap split top and bottom.
   * A bigger canvas showing the same thing is a wasted canvas.
   *
   * fitBounds is the right call rather than nudging the zoom: it re-solves the
   * framing for the new aspect ratio in both dimensions.
   *
   * This only runs on a display-size change (and its resize second pass), never
   * on user pan or zoom, so it cannot fight a gesture. Guarded so a missing
   * bounds definition degrades to "canvas resized, view unchanged". */
  function refit() {
    if (!map || typeof map.fitBounds !== "function") return;
    try {
      // Fall back to the same literal map-init.js uses, so a load-order race
      // cannot silently disable the refit.
      var b = window.__atlasTxBounds || [[-106.65, 25.84], [-93.51, 36.50]];
      map.fitBounds(b, { padding: { top: 36, bottom: 36, left: 36, right: 36 }, maxZoom: 6, duration: 0 });
    } catch (e) {
      if (window.console && console.warn) console.warn("[map-view] refit failed:", e);
    }
  }

  /* --- state -------------------------------------------------------------- */

  function setState(next) {
    var wasFull = state === "full";
    // Only two states exist. A caller still asking for "min" (an older page,
    // a stale test) collapses to normal rather than leaving the card in a
    // state with no control able to leave it.
    if (next !== "full") next = "normal";
    state = next;
    card.classList.toggle("map-card--full", next === "full");
    stage.classList.toggle("is-full", next === "full");

    /* Lock the document while full screen is on. Both the root element and body
     * are locked: body alone leaves documentElement scrollable and the page
     * still slides behind the fixed card (measured 230px at 1920x1080).
     * The scroll position is captured BEFORE the lock, because applying
     * overflow:hidden clamps the current scroll to 0 immediately - reading it
     * afterwards always yields 0 and the reader is dumped at the top on exit. */
    if (next === "full" && !wasFull) {
      /* Read the offset from ALL sources and take the largest. Measured: by the
       * time setState runs, the layout has often already clamped the document
       * (pageYOffset 0, max scroll 0 while the fixed card is in place), so a
       * capture that trusted pageYOffset alone stored 0 and the "restore" then
       * put the reader at the top. The click handler also captures earlier,
       * before any class change; this is the fallback for programmatic use
       * (window.__atlasMapView.set), and Math.max keeps whichever is larger. */
      savedScroll = Math.max(savedScroll === null ? 0 : savedScroll,
                             window.pageYOffset || 0,
                             document.documentElement.scrollTop || 0,
                             document.body.scrollTop || 0);
      document.body.classList.add("map-view-full");
      document.documentElement.classList.add("map-view-full");
    } else if (wasFull && next !== "full") {
      document.body.classList.remove("map-view-full");
      document.documentElement.classList.remove("map-view-full");
      if (savedScroll !== null) {
        var restoreTo = savedScroll;
        savedScroll = null;
        /* Retry across a few frames rather than trusting one. Measured: the
         * document's scroll height regrows only after the lock class is removed
         * and the footer returns, and any MapLibre resize in the same tick can
         * reset it. The loop stops as soon as the offset sticks, and gives up
         * after ~200ms rather than fighting the reader's own scrolling. */
        var tries = 0;
        (function restore() {
          var max = Math.max(0, document.documentElement.scrollHeight - window.innerHeight);
          var want = Math.min(restoreTo, max);
          window.scrollTo(0, want);
          if (Math.abs((window.pageYOffset || 0) - want) <= 1 || ++tries > 10) return;
          window.requestAnimationFrame(restore);
        })();
      }
    }
    // aria-pressed is the accessible statement of whether the map is full
    // screen. Pressing the active control returns to normal.
    btns.forEach(function (b) {
      var on = b.getAttribute("data-map-view") === "full" && next === "full";
      b.setAttribute("aria-pressed", on ? "true" : "false");
    });

    if (next === "full") publishMastHeight();
    remeasure("state:" + next);
    /* Third pass, full screen only. Entering full screen hides the .map-head
       block (display:none), and that removal changes the stage's available
       height one layout pass AFTER the class lands. Measured: the canvas kept
       the pre-hide height for a frame, so MapLibre drew a buffer ~96px shorter
       than its container and the bottom strip of the map stayed blank. */
    if (next === "full") {
      window.requestAnimationFrame(function () {
        window.requestAnimationFrame(function () { remeasure("state:full-settled"); });
      });
    }
  }

  btns.forEach(function (b) {
    b.addEventListener("click", function () {
      var want = b.getAttribute("data-map-view");
      /* Capture the reader's position HERE, before setState runs. Measured:
       * capturing inside setState read 0, because by then the class change and
       * the resulting layout had already clamped the document (max scroll 0
       * while the fixed card was in place), so "restore" faithfully restored
       * the top of the page. */
      if (want === "full" && state !== "full") {
        savedScroll = Math.max(window.pageYOffset || 0,
                               document.documentElement.scrollTop || 0,
                               document.body.scrollTop || 0);
      }
      // Pressing the control that is already active collapses back to normal,
      // so a reader who expanded by mistake can undo it with the same button.
      setState(state === want ? "normal" : want);
    });
  });

  /* Escape leaves full screen. Full screen is the one state that covers the
   * page's own content, so it needs a keyboard way out that is not a mouse.
   * The filter sheet is a <dialog> and handles its own Escape; this listener
   * therefore stands down when a dialog is open, so closing the sheet does not
   * also collapse the map. */
  document.addEventListener("keydown", function (e) {
    if (e.key !== "Escape" && e.key !== "Esc") return;
    if (document.querySelector("dialog[open]")) return;
    if (state === "full") setState("normal");
  });

  /* --- window resize -----------------------------------------------------
   * Both states depend on viewport dimensions (full screen fills it, minimize
   * is sized from vh, and the masthead changes height at 1100px). On resize the
   * offset is republished FIRST, then the map is re-measured, so the canvas is
   * never measured against a stale --mast-h.
   *
   * Debounced: a drag-resize fires tens of times a second and each map.resize()
   * reallocates the drawing buffer. */
  window.addEventListener("resize", function () {
    publishMastHeight();
    if (!map) return;
    window.clearTimeout(resizeTimer);
    resizeTimer = window.setTimeout(function () { remeasure("window-resize"); }, 120);
  });

  window.addEventListener("orientationchange", function () {
    window.setTimeout(function () { publishMastHeight(); remeasure("orientation"); }, 250);
  });

  /* --- boot --------------------------------------------------------------- */

  publishMastHeight();

  var ready = window.__atlasMapReady && window.__atlasMapReady.promise;
  if (ready && typeof ready.then === "function") {
    ready.then(function (m) {
      map = m;
      // Re-measure once the map exists, in case the page was resized while it
      // was still booting and the container no longer matches the buffer.
      remeasure("boot");
    }, function () { /* map boot failed; the page renders its own error state */ });
  } else if (window.__atlasMap) {
    // Path for an older map-init.js that resolves synchronously.
    map = window.__atlasMap;
    remeasure("boot-sync");
  }

  // Expose a read-only handle so the QA suite can assert state without
  // reaching into CSS classes.
  window.__atlasMapView = {
    get state() { return state; },
    set: setState,
    mastHeight: function () { return getComputedStyle(document.documentElement).getPropertyValue("--mast-h").trim(); }
  };
})();
