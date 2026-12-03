/* Atlas map — density heatmap overlay controller.
 *
 * Owns the on/off state, the weighting choice, the toggle UI and the wiring to
 * MapLibre. The aggregation and the layer specs live in atlas-layers.js; this
 * file is only about behaviour and responsiveness.
 *
 * Device adaptivity is not a CSS afterthought here — three things actually change:
 *
 *   1. Touch vs mouse — the toggle is 44px tall on coarse pointers, 34px on
 *      fine ones, matching the other controls in that bar.
 *   2. The weighting switch is only rendered when the bar has room (>=620px).
 *      Below that the toggle stays a single compact pill and the stored
 *      weighting is still honoured, it just cannot be changed from there.
 *   3. The heat radius is scaled down on narrow viewports, because a 40px blob
 *      on a 352px-wide canvas is a smear rather than a pattern.
 *
 * Re-evaluated on resize and orientation change, so rotating a phone needs no
 * reload.
 *
 * MAP READINESS: this file must NOT read window.__atlasMap at parse time. Boot
 * was moved to an idle frame (see the BOOT DEFERRAL note in map-init.js), so the
 * map does not exist yet when later scripts run — atlas-map-filters.js bailed on
 * exactly this and left the whole page inert with no error. Use __atlasMapReady.
 */
(function () {
  "use strict";

  var STORE_KEY = "atlas.heat.on";
  var WEIGHT_KEY = "atlas.heat.weight";
  var WIDE = 620; // px — below this the weighting switch is not rendered

  var host = document.querySelector("[data-heat-controls]");
  if (!host || !window.AtlasLayers) return;

  var heat = window.AtlasLayers.list.filter(function (l) {
    return l.id === "density";
  })[0];
  if (!heat) return;

  var map = null;

  // ---- state ------------------------------------------------------------
  // localStorage throws in private mode / blocked-cookie contexts. A display
  // preference failing to persist must never break the map, so both sides are
  // wrapped and fall back to the defaults (off, revenue).
  function read(key, fallback) {
    try {
      var v = window.localStorage.getItem(key);
      return v === null ? fallback : v;
    } catch (e) {
      return fallback;
    }
  }
  function write(key, value) {
    try {
      window.localStorage.setItem(key, value);
    } catch (e) {
      /* non-fatal: the choice just does not survive the reload */
    }
  }

  var state = {
    on: read(STORE_KEY, "0") === "1",
    weight: read(WEIGHT_KEY, "revenue") === "count" ? "count" : "revenue",
    mounted: false,
    // Indices of stores currently visible after filtering, or null for "all".
    visible: null,
    // The grid cell size currently baked into the source. The source is only
    // rebuilt when cellDegForZoom() returns something different from this.
    lastCellDeg: null
  };

  // ---- markup -----------------------------------------------------------
  // Built here rather than in the template because the weighting switch is
  // conditional on viewport width, which the server does not know.
  host.innerHTML =
    '<button type="button" class="atlas-heat-toggle" aria-pressed="false">' +
    '<span class="atlas-heat-dot" aria-hidden="true"></span>' +
    "<span>Density</span>" +
    "</button>" +
    '<div class="atlas-heat-weight" hidden role="group" aria-label="Density weighting">' +
    '<button type="button" data-w="revenue" aria-pressed="true">Revenue</button>' +
    '<button type="button" data-w="count" aria-pressed="false">Stores</button>' +
    "</div>";

  var toggle = host.querySelector(".atlas-heat-toggle");
  var weightBox = host.querySelector(".atlas-heat-weight");
  var weightBtns = Array.prototype.slice.call(host.querySelectorAll("[data-w]"));

  function allStores() {
    return window.__atlasStores || [];
  }

  // The heat must describe the same stores the dots do; a filtered map with an
  // unfiltered heat would claim density in places the filter removed.
  function currentStores() {
    var all = allStores();
    if (!state.visible) return all;
    return state.visible.map(function (i) {
      return all[i];
    }).filter(Boolean);
  }

  // ---- layer lifecycle -----------------------------------------------------------
  /* Radius lives in the layer spec (atlas-layers.js), not here.
   *
   * This module used to build its own radius expression and apply it twice --
   * at mount and on every filter click -- which made the spec's radius dead
   * code. Measured proof: the live layer reported [4,16, 6,26, 8,40, 10,54] --
   * the hardcoded values -- while heatmap-intensity from the same spec applied
   * correctly. A paint property must have exactly ONE owner. */

  /* The id of the lowest layer that draws a store, used as the insertion
   * point so the overlay never covers the dots. Returns null if the map has no
   * store layers yet, in which case appending is the only option. */
  function firstStoreLayer() {
    try {
      var layers = map.getStyle().layers || [];
      for (var i = 0; i < layers.length; i++) {
        if (layers[i].id.indexOf("store-") === 0) return layers[i].id;
      }
    } catch (e) {
      /* style not ready: fall through to append */
    }
    return null;
  }

  function mount() {
    var stores = currentStores();
    var fc = heat.buildSource(stores, state.weight, map.getZoom());
    heat._fc = fc;
    state.lastCellDeg = heat.cellDegForZoom(map.getZoom());

    map.addSource(heat.sourceId, { type: "geojson", data: fc });

    /* Z-ORDER MATTERS AND addLayer() PUTS IT ON TOP. MapLibre appends, so a plain
     * addLayer drew the overlay above store-points (measured: heat at index 76,
     * dots at 72), burying the counters and competing with their hit-testing.
     * Insert both layers before the first store layer so the order becomes
     * store-density bed -> density overlay -> store points -> selection/hover.
     * The overlay is a context layer; the dots stay the top layer of meaning. */
    var beforeId = firstStoreLayer();
    heat.layers().forEach(function (spec) {
      /* No radius override: the layer spec owns radius (see note above). */
      if (beforeId) map.addLayer(spec, beforeId);
      else map.addLayer(spec);
    });
    state.mounted = true;
  }

  function unmount() {
    heat.layers().forEach(function (spec) {
      if (map.getLayer(spec.id)) map.removeLayer(spec.id);
    });
    if (map.getSource(heat.sourceId)) map.removeSource(heat.sourceId);
    state.mounted = false;
  }

  function refreshData() {
    // Rebuilding the source in place is one setData call; tearing the layer
    // down would make the heat flicker on every filter click.
    if (!state.mounted) return;
    var zoom = map.getZoom();
    var cellDeg = heat.cellDegForZoom(zoom);
    state.lastCellDeg = cellDeg;

    var fc = heat.buildSource(currentStores(), state.weight, zoom);
    heat._fc = fc;
    var src = map.getSource(heat.sourceId);
    if (src) src.setData(fc);

    /* Rescale the WEIGHT to the new CEILING, not the new maximum.
     *
     * This function previously divided by maxWeight(), which silently undid the
     * percentile scale on every filter click: the layer mounted with a p98
     * ceiling and then the first filter interaction reverted it to /max,
     * crushing the median cell back to ~0.11 of the ramp. Both the ceiling and
     * the outlier filter must come from the same scale or the ramp disagrees
     * with itself.
     *
     * heatmap-color is density-relative already, so it does not need rewriting. */
    var ceiling = heat.scaleCeiling(fc) || 1;
    var max = heat.maxWeight(fc) || 1;
    if (map.getLayer("atlas-density-heat")) {
      map.setPaintProperty("atlas-density-heat", "heatmap-weight",
        ["interpolate", ["linear"], ["get", "weight"], 0, 0, ceiling, 1]);
    }
    /* The edge ring layer was removed (see atlas-layers.js): its per-cell
     * stroke was the source of the donut artifact. Nothing to filter now. */
  }

  /* Rebuild the grid when the zoom band changes.
   *
   * The cell size is a step function of zoom, so the source only needs rebuilding
   * when cellDegForZoom() actually returns a different value -- not on every
   * zoom frame. At ~1.2k features a rebuild is a millisecond of work, but doing
   * it on every frame during a pinch would still stutter. */
  function onZoomEnd() {
    if (!state.mounted) return;
    var next = heat.cellDegForZoom(map.getZoom());
    if (next === state.lastCellDeg) return;
    refreshData();
  }

  function sync() {
    if (!map) {
      // Map not up yet: reflect the stored state on the control, paint later.
      toggle.setAttribute("aria-pressed", state.on ? "true" : "false");
      toggle.classList.toggle("is-on", state.on);
      weightBox.hidden = !state.on || window.innerWidth < WIDE;
      return;
    }
    if (state.on && !state.mounted) mount();
    else if (!state.on && state.mounted) unmount();

    toggle.setAttribute("aria-pressed", state.on ? "true" : "false");
    toggle.classList.toggle("is-on", state.on);
    weightBox.hidden = !state.on || window.innerWidth < WIDE;
    weightBtns.forEach(function (b) {
      b.setAttribute("aria-pressed", b.dataset.w === state.weight ? "true" : "false");
    });

    // The legend only means something while the overlay is drawn.
    var legend = document.querySelector(".atlas-heat-legend");
    if (legend) legend.hidden = !state.on;
  }

  function commit() {
    write(STORE_KEY, state.on ? "1" : "0");
    write(WEIGHT_KEY, state.weight);
  }

  // ---- events -----------------------------------------------------------
  toggle.addEventListener("click", function () {
    state.on = !state.on;
    commit();
    sync();
  });

  weightBtns.forEach(function (b) {
    b.addEventListener("click", function () {
      if (state.weight === b.dataset.w) return;
      state.weight = b.dataset.w;
      commit();
      sync();
      refreshData();
    });
  });

  // A resize can cross the 620px boundary either way; re-run sync so the
  // switch appears/disappears without a reload. rAF-coalesced because resize
  // fires on every frame while a window edge is dragged.
  var pending = false;
  function onResize() {
    if (pending) return;
    pending = true;
    window.requestAnimationFrame(function () {
      pending = false;
      sync();
      if (state.mounted) refreshData();
    });
  }
  window.addEventListener("resize", onResize);
  window.addEventListener("orientationchange", onResize);

  /* The filter engine publishes the visible index list on every apply(). Hooking
   * it here rather than inside the filter code keeps the two modules decoupled:
   * filters stay unaware that a heatmap exists. */
  window.addEventListener("atlas:filter", function () {
    var keeper = document.querySelector(".atlas-mf-count");
    // Counts are already painted before this fires, so read the index list the
    // filter module parks for the keyboard list — same set, no recomputation.
    if (window.__atlasVisibleIndices) state.visible = window.__atlasVisibleIndices;
    void keeper;
    if (state.mounted) refreshData();
  });

  window.AtlasHeat = {
    sync: sync,
    refresh: refreshData,
    state: state,
    setVisible: function (idx) {
      state.visible = idx || null;
      if (state.mounted) refreshData();
    }
  };

  // ---- boot -------------------------------------------------------------
  /* __atlasMapReady is NOT a promise: it is a plain object holding .promise,
   * .resolve and .reject. map-init.js resolves it from inside its idle-frame
   * boot, so awaiting it is the only correct way to get the map — reading
   * window.__atlasMap at parse time returns undefined (that exact mistake once
   * left atlas-map-filters.js inert with no error). A .then() guard here
   * silently fell through to the fallback below and left `map` null forever,
   * so the toggle flipped but nothing was ever drawn. */
  /* The style must be loaded before addLayer/addSource; calling them earlier
   * throws "Style is not done loading". __atlasMapReady resolves as soon as the
   * Map instance exists, which is NOT the same thing — so the first sync waits
   * for `styledata`/`load` rather than assuming. */
  var styleReady = false;
  function whenStyled(fn) {
    if (styleReady) return fn();
    try {
      if (map.isStyleLoaded()) {
        styleReady = true;
        return fn();
      }
    } catch (e) {
      /* fall through to the event */
    }
    map.once("load", function () {
      styleReady = true;
      fn();
    });
  }

  function boot(m) {
    map = m;
    // Rebuild the aggregation when the zoom band changes. zoomend is the right
    // event: it fires once when a gesture settles, so a pinch does not rebuild
    // the source on every frame. Registered outside whenStyled() so the listener
    // survives style reloads.
    try {
      map.on("zoomend", onZoomEnd);
    } catch (e) {
      /* listener is an optimisation; the overlay still works without it */
    }
    // Never let an overlay error look like a map failure: this runs inside the
    // shared readiness promise's resolution path, and a throw here would be
    // reported as "the map could not start" while the map is in fact fine.
    whenStyled(function () {
      try {
        sync();
      } catch (e) {
        toggle.disabled = true;
        toggle.setAttribute("title", "The density overlay could not start");
      }
    });
  }

  var ready = window.__atlasMapReady;
  if (ready && ready.promise && ready.promise.then) {
    ready.promise.then(boot).catch(function () {
      // The framework really did fail to build a map (e.g. no WebGL), so there
      // is nothing to overlay. Say that, and leave the control inert.
      toggle.disabled = true;
      toggle.setAttribute("title", "The map could not start in this browser");
      sync();
    });
  } else if (window.__atlasMap) {
    boot(window.__atlasMap);
  } else {
    // Reflect the stored preference on the control while the map comes up.
    sync();
  }
})();
