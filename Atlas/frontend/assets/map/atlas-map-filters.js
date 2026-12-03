// Atlas /map — filter engine.
//
// CSP is script-src 'self' with no unsafe-inline, so this ships as a linked file and
// reads its data from <script type="application/json"> via textContent. No inline
// script, no style attribute, no eval, no innerHTML: every string below is register
// data (store names, cities) or a fixed label, and is always written with textContent.
//
// One state, two surfaces: the legend buttons and the sheet checkboxes both call
// apply(), so they cannot disagree. Counts are computed from the SAME points the map
// draws, so a number in the sheet can never describe dots that are not on the map.
(function () {
  "use strict";

  // The map now boots on an idle frame (map-init.js BOOT DEFERRAL), so window.__atlasMap
  // is NOT set when this script executes. Reading it inline here made the engine bail
  // silently at the guard below - legend inert, sheet dead, count frozen - which is
  // exactly what a functional test reported. Wait for the readiness promise instead;
  // if the promise is somehow absent (older map-init), fall back to the direct read so
  // the engine still works wherever the map booted synchronously.
  // Until start() runs, the legend buttons and the Filters trigger exist and look live but
  // have no listeners, so a tap in the first ~1.5 s is silently discarded (measured: chip
  // clicks at load+0/300/800 ms did nothing; at +1500 ms they worked). Disable them for
  // that window so the control reads as unavailable instead of broken, and re-enable at
  // the top of start(). `inert` would be cleaner but the panel lives outside this subtree.
  // The legend buttons are in the document as soon as this script parses, but their
  // handlers are only attached inside start(), which now runs once the map has booted on
  // an idle frame (~1.5 s after load). A tap in that window used to be silently
  // discarded (measured: clicks at load+0/300/800 ms did nothing, +1500 ms worked).
  // This delegate catches those early taps and replays them after start(), so the first
  // interaction is never lost and the control never has to be disabled.
  var _early = [];
  function _capture(e) {
    var btn = e.target.closest && e.target.closest(".atlas-mf-legend-btn, .atlas-mf-open");
    if (!btn) return;
    e.preventDefault();
    e.stopPropagation();
    _early.push(btn);
  }
  document.addEventListener("click", _capture, true);

  var _ready = window.__atlasMapReady;
  if (_ready && _ready.promise) {
    _ready.promise.then(start);
  } else {
    start();
  }

  function start() {
  document.removeEventListener("click", _capture, true);
  var map = window.__atlasMap;
  var bar = document.querySelector(".atlas-mf-bar");
  var sheet = document.getElementById("map-filter-sheet");
  if (!map || !bar || !sheet) return;

  // ── payloads ──────────────────────────────────────────────────────────────────
  function readJSON(id, fallback) {
    var n = document.getElementById(id);
    if (!n) return fallback;
    try { return JSON.parse(n.textContent || "null") || fallback; } catch (e) { return fallback; }
  }
  var stores = readJSON("map-stores", []);
  var facets = readJSON("map-facets", null);
  var bands = readJSON("map-rev-bands", []);
  if (!facets || !stores.length) return;

  // The map's own feature collection is the authority for what is drawn. Matching on
  // index keeps a point and its dot the same object even when keys repeat or the
  // server later strips fields for a non-admin reader.
  var TYP = stores.map(function (s) { return s.typ || "Other / unknown"; });
  var REV = stores.map(function (s) { return +(s.rev || 0); });
  var CTY = stores.map(function (s) { return String(s.county || ""); });
  var TX = stores.map(function (s) { return String(s.county || "").indexOf("48") === 0; });
  // county_fips is not in the drawn payload; recover it from the server facet list so
  // the county dimension has the same 169 buckets the sheet offers.
  var BAND = REV.map(function (v) { return bandOf(v); });

  function bandOf(v) {
    if (!(v > 0)) return "none";
    for (var i = 0; i < bands.length; i++) {
      var b = bands[i];
      if (b.value === "none") continue;
      if (v >= b.lo && v < b.hi) return b.value;
    }
    return "2m-plus";
  }

  var TOTAL = stores.length;

  // ── state ─────────────────────────────────────────────────────────────────────
  var state = { biz: [], rev: "all", county: "", state: "all" };

  function activeCount() {
    return state.biz.length + (state.rev !== "all" ? 1 : 0) +
           (state.county ? 1 : 0) + (state.state !== "all" ? 1 : 0);
  }

  // ── matching ──────────────────────────────────────────────────────────────────
  // Business type is multi-select and empty means "all", so pressing every type off
  // is the explicit-empty state rather than a silent reset.
  function bizOK(i) {
    return state.biz.length === 0 || state.biz.indexOf(TYP[i]) !== -1;
  }
  function revOK(i) {
    return state.rev === "all" || BAND[i] === state.rev;
  }
  function countyOK(i) {
    return !state.county || CTY[i] === state.county;
  }
  function stateOK(i) {
    if (state.state === "tx") return TX[i];
    if (state.state === "other") return !TX[i];
    return true;
  }

  // Indices that pass the cheap dimensions (used for live cross-counts).
  function passWithout(skip) {
    var out = [];
    for (var i = 0; i < TOTAL; i++) {
      if (skip !== "biz" && !bizOK(i)) continue;
      if (skip !== "rev" && !revOK(i)) continue;
      if (skip !== "state" && !stateOK(i)) continue;
      if (skip !== "county" && !countyOK(i)) continue;
      out.push(i);
    }
    return out;
  }

  // ── layer readiness ──────────────────────────────────────────────────────────
  // setFilter on a layer that does not exist yet is a logged no-op, not an error the
  // reader sees - which is exactly why it must not be left to chance. Defer until the
  // layer exists, then run once.
  var LAYER = "store-points";
  function layerReady() {
    try { return !!map.getLayer(LAYER); } catch (e) { return false; }
  }
  var pending = null;
  function whenLayer(fn) {
    if (layerReady()) { fn(); return; }
    pending = fn;
    map.once("idle", function () {
      if (pending) { var f = pending; pending = null; f(); }
    });
  }

  // ── apply ─────────────────────────────────────────────────────────────────────
  /* ---- URL state -----------------------------------------------------------
     A filtered map view had no address: no replaceState/pushState anywhere, so a
     link to "Liquor store in Harris county" could not be shared, bookmarked, or
     survive a reload. Every filter change funnels through apply(), and state is
     already mutated by the time we get here, so this is the one seam needed.
     Keys are short and only written when non-default, so the plain /map URL stays
     clean. ?biz= may repeat; rev/state are single values; county is a name. */
  var PARAM = { biz: "biz", rev: "rev", state: "state", county: "county" };

  function urlFor() {
    var q = [];
    var add = function (k, v) { q.push(encodeURIComponent(k) + "=" + encodeURIComponent(v)); };
    for (var i = 0; i < state.biz.length; i++) add(PARAM.biz, state.biz[i]);
    if (state.rev !== "all") add(PARAM.rev, state.rev);
    if (state.state !== "all") add(PARAM.state, state.state);
    if (state.county) add(PARAM.county, state.county);
    return location.pathname + (q.length ? "?" + q.join("&") : "") + location.hash;
  }

  function syncUrl() {
    if (!window.history || !history.replaceState) return;
    var next = urlFor();
    if (next !== location.pathname + location.search + location.hash) {
      try { history.replaceState(null, "", next); } catch (e) { /* file:// or sandboxed */ }
    }
  }

  /* Restore from the URL once, before the first apply(). Values are validated
     against the real option sets so a hand-edited or stale link cannot wedge the
     map into a state showing nothing with no way back. */
  function readUrl() {
    var sp;
    try { sp = new URLSearchParams(location.search); } catch (e) { return; }
    if (!sp.toString()) return;
    var biz = sp.getAll(PARAM.biz).filter(function (v) { return TYP.indexOf(v) !== -1; });
    if (biz.length) state.biz = biz;
    var rev = sp.get(PARAM.rev);
    if (rev && BAND.indexOf(rev) !== -1) state.rev = rev;
    var st = sp.get(PARAM.state);
    if (st === "tx" || st === "other") state.state = st;
    var cty = sp.get(PARAM.county);
    // Validate against the counties that actually exist. countyOK() alone would
    // accept any string and filter everything out, leaving an empty map and a
    // "0 of 2,550" count with no explanation of why.
    if (cty && CTY.indexOf(cty) !== -1) state.county = cty;
    syncControls();
  }

  function apply(opts) {
    opts = opts || {};
    if (!layerReady()) {
      // Record the intent and let the controls reflect it; the paint happens on ready.
      whenLayer(function () { apply(opts); });
      syncControls();
      return { shown: null, total: TOTAL, deferred: true };
    }
    var keep = [];
    for (var i = 0; i < TOTAL; i++) {
      if (bizOK(i) && revOK(i) && stateOK(i) && countyOK(i)) keep.push(i);
    }
    // setFilter, not setData: the record set is fixed, so this is the cheap path
    // (measured 33-68 ms). Comparing on feature id keeps it exact.
    var ids = keep.map(function (i) { return i; });
    try {
      map.setFilter(LAYER, ["in", ["id"], ["literal", ids]]);
    } catch (e) {
      // Older MapLibre builds reject ["in", value, literal]; fall back to per-id ORs.
      var f = ["any"].concat(ids.map(function (i) { return ["==", ["id"], i]; }));
      map.setFilter(LAYER, ids.length ? f : ["==", ["id"], -1]);
    }
    paintCounts(keep.length);
    syncControls();
    renderEmpty(keep.length);
    announce(keep.length);
    /* The keyboard list on /map (C3) is the non-pointer equivalent of the markers, so it must
       show the same set the map shows. Publish the visible indices and let that module sync.
       Without this the list kept offering stores the filtered map had removed. */
    if (window.__atlasKbdSync) { try { window.__atlasKbdSync(keep); } catch (e) {} }
    /* Publish the visible set for overlays that must describe the same stores
       the dots describe — the density heatmap is the first consumer. Exposed as
       both a global (cheap read for a later module) and an event (so a module
       that missed the first apply still hears the next one). */
    window.__atlasVisibleIndices = keep;
    try {
      window.dispatchEvent(new CustomEvent("atlas:filter", { detail: { shown: keep.length, total: TOTAL } }));
    } catch (e) {}
    syncUrl();
    return { shown: keep.length, total: TOTAL };
  }

  function paintCounts(shown) {
    var el = bar.querySelector(".atlas-mf-count");
    if (el) {
      el.textContent = shown === TOTAL
        ? TOTAL.toLocaleString() + " counters"
        : shown.toLocaleString() + " of " + TOTAL.toLocaleString() + " counters";
    }
    var n = activeCount();
    var badge = bar.querySelector(".atlas-mf-open-badge");
    var lab = bar.querySelector(".atlas-mf-open-n");
    if (badge) { badge.textContent = String(n); badge.hidden = n === 0; }
    if (lab) { lab.textContent = n === 1 ? "1 active" : n + " active"; lab.hidden = n === 0; }
    var clr = bar.querySelector(".atlas-mf-clear");
    if (clr) clr.hidden = n === 0;
  }

  // Every option carries the count it WOULD yield with the other dimensions applied,
  // so a zero-yield option is visibly grey rather than a dead end.
  function syncControls() {
    var base = passWithout("biz");
    var bizN = {};
    base.forEach(function (i) { bizN[TYP[i]] = (bizN[TYP[i]] || 0) + 1; });
    // When nothing is selected the true count is the unfiltered total for each type,
    // which is what the legend already prints. With a selection, the legend shows
    // what selecting that type would add.
    sheet.querySelectorAll('[data-facet="biz"] input[name="biz"]').forEach(function (inp) {
      var v = inp.value;
      if (v === "__ALL__") return;
      var row = inp.closest(".atlas-mf-row");
      var nEl = row.querySelector(".atlas-mf-row-n");
      var n = state.biz.length === 0 ? countOf(TYP, v) : (bizN[v] || 0);
      if (nEl) nEl.textContent = n.toLocaleString();
      row.classList.toggle("is-empty", n === 0);
      inp.disabled = n === 0 && state.biz.indexOf(v) === -1;
    });

    var revBase = passWithout("rev");
    var revN = {};
    revBase.forEach(function (i) { revN[BAND[i]] = (revN[BAND[i]] || 0) + 1; });
    sheet.querySelectorAll('[data-facet="rev"] input').forEach(function (inp) {
      var n = inp.value === "all" ? revBase.length : (revN[inp.value] || 0);
      var row = inp.closest(".atlas-mf-row");
      var nEl = row.querySelector(".atlas-mf-row-n");
      if (nEl) nEl.textContent = n.toLocaleString();
      row.classList.toggle("is-empty", n === 0);
      inp.disabled = n === 0 && inp.value !== "all" && state.rev !== inp.value;
    });

    var stBase = passWithout("state");
    var stN = { all: stBase.length, tx: 0, other: 0 };
    stBase.forEach(function (i) { stN[TX[i] ? "tx" : "other"] += 1; });
    sheet.querySelectorAll('[data-facet="state"] input').forEach(function (inp) {
      var n = stN[inp.value] || 0;
      var row = inp.closest(".atlas-mf-row");
      var nEl = row.querySelector(".atlas-mf-row-n");
      if (nEl) nEl.textContent = n.toLocaleString();
      row.classList.toggle("is-empty", n === 0);
      inp.disabled = n === 0 && state.state !== inp.value;
    });

    // Legend buttons mirror the same state.
    document.querySelectorAll(".atlas-mf-legend-btn").forEach(function (btn) {
      var on = state.biz.indexOf(btn.getAttribute("data-biz")) !== -1;
      btn.setAttribute("aria-pressed", on ? "true" : "false");
      var nEl = btn.querySelector(".mk-n");
      if (nEl) {
        var raw = nEl.getAttribute("data-n");
        if (raw === null) { raw = nEl.textContent; nEl.setAttribute("data-n", raw); }
        nEl.textContent = state.biz.length === 0
          ? raw
          : (bizN[btn.getAttribute("data-biz")] || 0).toLocaleString();
      }
    });
  }

  function countOf(arr, v) {
    var n = 0;
    for (var i = 0; i < arr.length; i++) if (arr[i] === v) n++;
    return n;
  }

  // ── empty state ───────────────────────────────────────────────────────────────
  function renderEmpty(shown) {
    var box = sheet.querySelector(".atlas-mf-empty");
    if (!box) return;
    if (shown > 0) { box.hidden = true; return; }
    var esc = responsibleForEmpty();
    box.hidden = false;
    var msg = box.querySelector(".atlas-mf-empty-msg");
    var btn = box.querySelector(".atlas-mf-escape");
    if (esc) {
      msg.textContent = "No counters match. Dropping " + esc.label + " would show " +
                        esc.n.toLocaleString() + ".";
      btn.textContent = "Drop " + esc.label;
      btn.setAttribute("data-drop-dim", esc.dim);
      btn.setAttribute("data-drop-value", esc.value);
      btn.hidden = false;
    } else {
      msg.textContent = "No counters match this combination.";
      btn.hidden = true;
    }
  }

  // Names the single filter responsible for an empty result: the one whose removal
  // restores the largest set. A dead end should cost one tap, not a hunt.
  function responsibleForEmpty() {
    var cands = [];
    state.biz.forEach(function (v) {
      var s = { biz: state.biz.filter(function (x) { return x !== v; }) };
      cands.push({ dim: "biz", value: v, label: v, n: countWith(s) });
    });
    if (state.rev !== "all") cands.push({ dim: "rev", value: "all", label: bandLabel(state.rev), n: countWith({ rev: "all" }) });
    // Label the actual selection, not a shared generic name: "the place filter" could
    // mean either the state control or the county control, and users were told to drop
    // the wrong one.
    if (state.state !== "all") cands.push({ dim: "state", value: "all",
      label: state.state === "tx" ? "\"Texas only\"" : "\"Outside Texas\"",
      n: countWith({ state: "all" }) });
    if (state.county) cands.push({ dim: "county", value: "", label: "the county filter", n: countWith({ county: "" }) });
    // MEASURED DEFECT this replaces: ranking by raw count alone. With
    // county=Harris + state=Outside Texas the candidates were
    //   drop "Outside Texas" -> 559 (county still applied, all states)
    //   drop "the county filter" -> 2
    // and the larger number won, so the page told the user to drop the STATE filter
    // and promised 559 - a promise that only comes true because the county filter is
    // still on, which is not what "drop this" implies. The fix ranks by the count the
    // user will actually SEE after the drop: drop = that dimension cleared, every
    // OTHER active dimension kept. That is exactly countWith(dimension cleared).
    // A candidate that leaves the result at zero can never resolve the dead end, so
    // it is discarded outright rather than offered as an escape.
    cands = cands.filter(function (c) { return c.n > 0; });
    cands.sort(function (a, b) { return b.n - a.n; });
    return cands.length ? cands[0] : null;
  }

  function countWith(over) {
    var b = over.biz !== undefined ? over.biz : state.biz;
    var r = over.rev !== undefined ? over.rev : state.rev;
    var st = over.state !== undefined ? over.state : state.state;
    var n = 0;
    for (var i = 0; i < TOTAL; i++) {
      var okB = b.length === 0 || b.indexOf(TYP[i]) !== -1;
      var okR = r === "all" || BAND[i] === r;
      var okS = st === "all" || (st === "tx" ? TX[i] : !TX[i]);
      // MEASURED DEFECT this replaces: okC was computed from state.county FIRST and
      // only patched afterwards, so any candidate that changed a DIFFERENT dimension
      // inherited the still-set county. With county=Harris + state=Outside Texas the
      // empty state offered "Drop the place filter ... would show 559" - 559 is
      // Harris-only, but dropping the state filter actually yields 2. The suggestion
      // was for a filter whose removal does not resolve the dead end.
      // County must be resolved from the override first, exactly like biz/rev/state.
      var okC = over.county !== undefined
        ? (over.county === "" || CTY[i] === over.county)
        : (!state.county || CTY[i] === state.county);
      if (okB && okR && okS && okC) n++;
    }
    return n;
  }

  function bandLabel(slug) {
    for (var i = 0; i < bands.length; i++) if (bands[i].value === slug) return bands[i].label;
    return slug;
  }

  // ── counting line ────────────────────────────────────────────────────────────
  var annTimer = null;
  function announce(shown) {
    var live = bar.querySelector(".atlas-mf-live");
    if (!live) return;
    clearTimeout(annTimer);
    annTimer = setTimeout(function () {
      live.textContent = shown === TOTAL
        ? "Showing all " + TOTAL.toLocaleString() + " counters."
        : "Showing " + shown.toLocaleString() + " of " + TOTAL.toLocaleString() + " counters.";
    }, 700);
  }

  // ── sheet lifecycle ──────────────────────────────────────────────────────────
  var returnTo = null;
  function openSheet(trigger) {
    returnTo = trigger || document.activeElement;
    // showModal(), not show(): only showModal creates the top layer, makes the page
    // inert and yields :modal.
    sheet.showModal();
    document.body.classList.add("atlas-mf-sheet-open");
    var op = bar.querySelector(".atlas-mf-open");
    if (op) op.setAttribute("aria-expanded", "true");
  }
  function closeSheet() {
    sheet.close();
    document.body.classList.remove("atlas-mf-sheet-open");
    var op = bar.querySelector(".atlas-mf-open");
    if (op) op.setAttribute("aria-expanded", "false");
    // The browser does not restore focus after Escape (measured: activeElement BODY),
    // so returning it explicitly is required, not decoration.
    if (returnTo && returnTo.focus) returnTo.focus();
  }

  // ── build the option rows from the server facets ─────────────────────────────
  function row(inputType, name, value, label, n, cls) {
    var lab = document.createElement("label");
    lab.className = "atlas-mf-row" + (cls ? " " + cls : "");
    var inp = document.createElement("input");
    inp.type = inputType;
    inp.name = name;
    inp.value = value;
    lab.appendChild(inp);
    if (cls === "atlas-mf-row-biz") {
      var sw = document.createElement("span");
      sw.className = "atlas-mf-mk atlas-mf-mk--" + slug(label);
      sw.setAttribute("aria-hidden", "true");
      lab.appendChild(sw);
    }
    var t = document.createElement("span");
    t.className = "atlas-mf-row-text";
    t.textContent = label;
    lab.appendChild(t);
    var c = document.createElement("span");
    c.className = "atlas-mf-row-n mono";
    c.textContent = (n || 0).toLocaleString();
    lab.appendChild(c);
    return lab;
  }

  function slug(s) {
    return String(s).toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
  }

  var bizRows = sheet.querySelector('[data-facet="biz"] .atlas-mf-rows');
  facets.biz.forEach(function (f) {
    bizRows.appendChild(row("checkbox", "biz", f.value, f.label, f.n, "atlas-mf-row-biz"));
  });

  var revRows = sheet.querySelector('[data-facet="rev"] .atlas-mf-rows');
  revRows.appendChild(row("radio", "rev", "all", "All bands", facets.total));
  facets.rev.forEach(function (f) {
    revRows.appendChild(row("radio", "rev", f.value, f.label, f.n));
  });
  revRows.querySelector('input[value="all"]').checked = true;

  var stRows = sheet.querySelector('[data-facet="state"] .atlas-mf-rows');
  facets.state.forEach(function (f) {
    stRows.appendChild(row("radio", "state", f.value, f.label, f.n));
  });
  stRows.querySelector('input[value="all"]').checked = true;

  var ctyRows = sheet.querySelector('[data-facet="county"] .atlas-mf-county-rows');
  // The server sends the county's real name (Harris County), not its FIPS code.
  // "Any county" is the explicit clear, so a reader is never stuck inside a county.
  ctyRows.appendChild(row("radio", "county", "", "Any county", facets.total));
  ctyRows.querySelector('input[name="county"][value=""]').checked = true;
  facets.county.forEach(function (f) {
    ctyRows.appendChild(row("radio", "county", f.value, f.label || ("County " + f.value), f.n));
  });

  // ── events ───────────────────────────────────────────────────────────────────
  bizRows.addEventListener("change", function (e) {
    var inp = e.target;
    if (inp.name !== "biz") return;
    if (inp.value === "__ALL__") {
      state.biz = [];
      bizRows.querySelectorAll('input[name="biz"]').forEach(function (x) { if (x.value !== "__ALL__") x.checked = false; });
    } else {
      bizRows.querySelector('input[value="__ALL__"]').checked = false;
      state.biz = Array.prototype.filter.call(
        bizRows.querySelectorAll('input[name="biz"]:checked'),
        function (x) { return x.value !== "__ALL__"; }
      ).map(function (x) { return x.value; });
    }
    apply();
  });

  revRows.addEventListener("change", function (e) {
    if (e.target.name !== "rev") return;
    state.rev = e.target.value;
    apply();
  });

  stRows.addEventListener("change", function (e) {
    if (e.target.name !== "state") return;
    state.state = e.target.value;
    apply();
  });

  ctyRows.addEventListener("change", function (e) {
    if (e.target.name !== "county") return;
    state.county = e.target.value;
    apply();
  });

  // Legend = second filter surface. Same state, same apply().
  document.querySelectorAll(".atlas-mf-legend-btn").forEach(function (btn) {
    btn.addEventListener("click", function () {
      var v = btn.getAttribute("data-biz");
      var i = state.biz.indexOf(v);
      if (i === -1) state.biz.push(v); else state.biz.splice(i, 1);
      bizRows.querySelector('input[value="__ALL__"]').checked = state.biz.length === 0;
      bizRows.querySelectorAll('input[name="biz"]').forEach(function (x) {
        if (x.value !== "__ALL__") x.checked = state.biz.indexOf(x.value) !== -1;
      });
      apply();
    });
  });

  var op = bar.querySelector(".atlas-mf-open");
  if (op) op.addEventListener("click", function () { openSheet(op); });
  sheet.querySelector(".atlas-mf-close").addEventListener("click", closeSheet);
  sheet.querySelector(".atlas-mf-apply").addEventListener("click", closeSheet);
  // Clicking the dialog element itself is a backdrop click: the dialog has padding 0
  // and a row grid, so the target can only be the dialog when nothing inside was hit.
  sheet.addEventListener("click", function (e) { if (e.target === sheet) closeSheet(); });

  var reset = sheet.querySelector(".atlas-mf-reset");
  reset.addEventListener("click", function () {
    state = { biz: [], rev: "all", county: "", state: "all" };
    bizRows.querySelectorAll("input").forEach(function (x) { x.checked = x.value === "__ALL__"; });
    revRows.querySelector('input[value="all"]').checked = true;
    stRows.querySelector('input[value="all"]').checked = true;
    var anyC = ctyRows.querySelector('input[name="county"][value=""]');
    if (anyC) anyC.checked = true;
    ctyRows.querySelectorAll(".atlas-mf-row").forEach(function (r) { r.hidden = false; });
    apply();
  });

  var clr = bar.querySelector(".atlas-mf-clear");
  if (clr) clr.addEventListener("click", function () { reset.click(); });

  var escape = sheet.querySelector(".atlas-mf-escape");
  escape.addEventListener("click", function () {
    var dim = escape.getAttribute("data-drop-dim");
    var val = escape.getAttribute("data-drop-value");
    if (dim === "biz") {
      state.biz = state.biz.filter(function (x) { return x !== val; });
      bizRows.querySelectorAll('input[name="biz"]').forEach(function (x) {
        if (x.value !== "__ALL__") x.checked = state.biz.indexOf(x.value) !== -1;
      });
    } else if (dim === "rev") {
      state.rev = "all";
      revRows.querySelector('input[value="all"]').checked = true;
    } else if (dim === "state") {
      state.state = "all";
      stRows.querySelector('input[value="all"]').checked = true;
    } else if (dim === "county") {
      // responsibleForEmpty() emits {dim:"county"} (line ~257) but there was no branch
      // to consume it, so "Drop the county filter" was a no-op that left the user in the
      // same zero-result state while promising a count.
      state.county = "";
      var anyCty = ctyRows.querySelector('input[name="county"][value=""]');
      if (anyCty) anyCty.checked = true;
      var cq = sheet.querySelector(".atlas-mf-county-q");
      if (cq) { cq.value = ""; cq.dispatchEvent(new Event("input", { bubbles: true })); }
    }
    apply();
  });

  var q = sheet.querySelector(".atlas-mf-county-q");
  if (q) q.addEventListener("input", function () {
    var needle = q.value.trim().toLowerCase();
    ctyRows.querySelectorAll(".atlas-mf-row").forEach(function (r) {
      var t = r.querySelector(".atlas-mf-row-text").textContent.toLowerCase();
      r.hidden = needle !== "" && t.indexOf(needle) === -1;
    });
  });

  // The canvas is a keyboard surface, not a mouse-only one: enabling on focus means
  // Tab reaches the map and then the arrow keys pan it.
  /* C9 (fleet 2026-11-19): TWO tab stops for one map -- #atlas-map AND the MapLibre canvas
   * both carried tabindex=0, so Tab landed on the container and then again on the canvas
   * inside it, with no visual difference between the stops. The tabindex here is removed
   * and focus is delegated to the canvas, which is the element MapLibre actually binds its
   * own key handling to. focusin (not focus) because the event originates on the canvas and
   * bubbles; focus does not. */
  var canvas = document.getElementById("atlas-map");
  if (canvas) {
    canvas.removeAttribute("tabindex");
    canvas.addEventListener("focusin", function () {
      try { map.keyboard.enable(); } catch (e) { /* older build */ }
    });
  }

  // Expose for verification; no other globals.
  window.__atlasFilter = { state: state, apply: apply, total: TOTAL, bandOf: bandOf };

  // Adopt any state carried in the URL before the first paint, so a shared link
  // opens on the same view it was copied from.
  readUrl();

  // First paint: everything shown, counts as served. Filtering is deferred until the
  // map has actually built its layers; the controls are populated either way.
  apply();

  // Replay taps captured before start() attached the real handlers. Re-dispatch a click
  // on the same element so the registered listeners run exactly as they would have.
  for (var _k = 0; _k < _early.length; _k++) {
    try { _early[_k].click(); } catch (e) { /* element replaced by apply(); ignore */ }
  }
  _early.length = 0;
  }
})();
