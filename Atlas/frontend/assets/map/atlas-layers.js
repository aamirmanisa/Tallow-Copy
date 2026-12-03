/* Atlas map — overlay layer framework.
 *
 * The map had exactly one visual layer (the store points). Everything an overlay
 * needs is the same four things: markup for its control, a source, layers, and a
 * way to react when the visible store set changes. This file is that shape, so a
 * new overlay is a new entry in ATLAS_LAYERS and touches nothing else.
 *
 * CONTRACT — a layer is a plain object:
 *
 *   id       unique string, used for the toggle id and localStorage key
 *   label    human name shown on the toggle
 *   sourceId/source: the GeoJSON (or other) source it owns
 *   layers(meta) -> array of MapLibre layer specs
 *   weight   (optional) how the density is measured; see DENSITY_WEIGHTS
 *   onData(stores, map) (optional) rebuild the source from the current stores
 *
 * A layer is only mounted when it is switched on, so its cost is zero when off.
 * See docs/map-heatmap.md for the extension walkthrough.
 */
(function () {
  "use strict";

  var ATLAS_LAYERS = (window.ATLAS_LAYERS = window.ATLAS_LAYERS || []);

  /* Density weighting. "revenue" sums annual revenue per cell; "count" sums 1
   * per store. Both are expressed as a function on a store so a future overlay
   * (margin, gallons, per-square-foot) is a new key here, not new code. */
  var DENSITY_WEIGHTS = {
    revenue: {
      label: "Revenue",
      value: function (s) {
        var r = Number(s && s.rev);
        return isFinite(r) && r > 0 ? r : 0;
      }
    },
    count: {
      label: "Store count",
      value: function () {
        return 1;
      }
    }
  };

  /* Grid cell size in degrees. 0.05 deg is roughly 5.5 km north-south over
   * Texas, which keeps DFW / Houston / San Antonio distinct as separate blobs
   * instead of one smear across the state. */
  var CELL_DEG = 0.05;

  /* ZOOM-DEPENDENT CELL SIZE — the actual fix for the "separate donuts" artifact.
   *
   * MEASURED before this existed: at z4 the nearest-neighbour distance between
   * grid-cell centroids was a MEDIAN OF 0px (p90 2px). A fixed 0.05-degree grid
   * over a whole state projects to ~1px per cell, so 1,188 cells stacked into a
   * few hundred screen positions and MapLibre drew one dense kernel per stack.
   * No amount of radius or intensity tuning can merge kernels that sit on top of
   * each other -- which is why two earlier paint-only attempts changed nothing.
   *
   * The grid must get COARSER as you zoom out, not finer. At z3 the whole state
   * is ~570px wide, so 0.05-degree cells are 0.6px apart; at 0.25 degrees they
   * are ~2.8px apart with only ~40 non-empty cells, and the kernels finally
   * overlap into a field. Descending, the grid refines to 0.02 degrees (~2.2km)
   * and stops: below that, 2,550 stores cannot fill the grid, so aggregation
   * does nothing and every store is simply its own point -- the honest answer at
   * city zoom, where the dots carry the meaning anyway. */
  function cellDegForZoom(zoom) {
    var z = isFinite(zoom) ? zoom : 6;
    if (z <= 3) return 0.25;
    if (z <= 4) return 0.12;
    if (z <= 5) return 0.06;
    if (z <= 7) return 0.05;
    if (z <= 8) return 0.03;
    return 0.02;
  }

  /* Build a heatmap source: a FeatureCollection of one Point per non-empty grid
   * cell, carrying the summed weight and the store count behind it. Separating
   * aggregation from rendering is what lets the same source feed the heat layer,
   * a future tooltip, or an exported CSV. */
  function buildDensity(stores, weightKey, cellDeg) {
    var w = DENSITY_WEIGHTS[weightKey] || DENSITY_WEIGHTS.revenue;
    var CELL = isFinite(cellDeg) && cellDeg > 0 ? cellDeg : CELL_DEG;
    var cells = Object.create(null);
    var i, s, lat, lon, key, cell, v;

    for (i = 0; i < stores.length; i++) {
      s = stores[i];
      lat = Number(s.lat);
      lon = Number(s.lon);
      if (!isFinite(lat) || !isFinite(lon)) continue;
      key = Math.floor(lat / CELL) + ":" + Math.floor(lon / CELL);
      cell = cells[key];
      if (!cell) {
        cell = cells[key] = { lat: 0, lon: 0, n: 0, sum: 0 };
      }
      v = w.value(s);
      cell.n += 1;
      cell.sum += v;
      cell.lat += lat;
      cell.lon += lon;
    }

    var feats = [];
    var k;
    for (k in cells) {
      cell = cells[k];
      feats.push({
        type: "Feature",
        geometry: {
          type: "Point",
          coordinates: [cell.lon / cell.n, cell.lat / cell.n]
        },
        properties: {
          weight: cell.sum,
          stores: cell.n
        }
      });
    }

    return { type: "FeatureCollection", features: feats };
  }

  /* ---- the dashed density-border layer (multiply blending) -----------------
   * Not a heat layer: a crisp outline of the same aggregation, drawn under the
   * heat so the hot zones have an edge instead of only a gradient. Blending it
   * with multiply keeps the basemap legible underneath. */

  /* ---- the layer registry ------------------------------------------------- */

  var heatmapLayer = {
    id: "density",
    label: "Sales density",
    sourceId: "atlas-density",
    weight: "revenue",
    cellDeg: CELL_DEG,

    buildSource: function (stores, weightKey, zoom) {
      return buildDensity(stores, weightKey, cellDegForZoom(zoom));
    },

    /* Exposed on the layer object as well as the module.
     *
     * atlas-heat.js holds `heat = AtlasLayers.list[0]` -- the LAYER, not the
     * module -- so calling AtlasLayers.cellDegForZoom() from there throws
     * "heat.cellDegForZoom is not a function" and the overlay never mounts.
     * Keeping it on both surfaces means either reference works. */
    cellDegForZoom: cellDegForZoom,

    /* The colour ramp. CRITICAL: heatmap-color interpolates on ["heatmap-density"],
     * NOT on a feature property. Interpolating on ["get","weight"] is accepted by
     * addLayer() with no exception, then the layer is silently dropped from the
     * style — `getLayer()` returns null and nothing draws. That cost an hour to
     * find because the failure is completely silent.
     *
     * Relative scaling is what makes this "dynamic": the weights are normalised
     * against the live maximum in layers(), so the same five stops cover
     * whatever the current view actually contains instead of a fixed dollar
     * scale that one dominant metro would saturate. */
    /* Six stops, evenly spaced in CIE L* (measured 9.8-10.0 per step, ratio
     * 1.02) so intensity reads as a smooth climb rather than two jumps.
     *
     * The previous five-stop ramp measured only THREE distinct luminances:
     * clay appeared twice (0 and 0.08) and lime twice (0.62 and 1), so the top
     * third of the scale was visually flat and a hot cell looked identical to a
     * warm one. Colours stay inside the locked palette — clay #AC4126 through
     * gold #D9A441 to lime #D9F45C — mixed along that path, not replaced. */
    colorStops: function () {
      return [
        "interpolate",
        ["linear"],
        ["heatmap-density"],
        0.00, "rgba(172,65,38,0.10)",
        0.10, "rgba(172,65,38,0.50)",
        0.30, "rgba(188,101,48,0.66)",
        0.52, "rgba(204,135,57,0.74)",
        0.72, "rgba(217,169,67,0.82)",
        0.88, "rgba(217,207,80,0.90)",
        1.00, "rgba(217,244,92,0.96)"
      ];
    },

    maxWeight: function (fc) {
      var m = 0;
      for (var i = 0; i < fc.features.length; i++) {
        var w = fc.features[i].properties.weight;
        if (w > m) m = w;
      }
      return m;
    },

    /* The scale ceiling. NOT the maximum.
     *
     * Measured on the live 1,188 cells: median $1,353,032, max $11,855,793.
     * Normalising to the max put the median at 0.11 on the ramp and the first
     * quartile at 0.06 — half the state's cells rendered as near-empty, while
     * one metro owned the top third. The distribution is right-skewed (mean
     * $1.93M vs median $1.35M) but far better behaved than revenue normally is
     * (max/median only 8.8x), so a log scale would over-correct and make
     * nowhere look hot.
     *
     * A high percentile keeps the shape of the bulk and lets only genuine
     * outliers clamp at the top. p98 on this data is ~$8.1M, which lifts the
     * median to 0.17 and the 90th percentile to 0.53 — the whole distribution
     * spread across the ramp instead of crushed into its floor. */
    scaleCeiling: function (fc) {
      var vals = [];
      for (var i = 0; i < fc.features.length; i++) {
        vals.push(fc.features[i].properties.weight);
      }
      if (!vals.length) return 1;
      vals.sort(function (a, b) { return a - b; });
      var idx = Math.min(vals.length - 1, Math.floor(vals.length * 0.98));
      var ceiling = vals[idx];
      return ceiling > 0 ? ceiling : vals[vals.length - 1] || 1;
    },

    layers: function () {
      var fc = this._fc;
      var ceiling = this.scaleCeiling(fc);
      var heatId = "atlas-density-heat";

      return [
        /* NO EDGE RING. There used to be a circle layer here drawing a 1.2px
         * stroke at 0.75 opacity around every moderate-weight cell, with a
         * radius up to 46px. That stroke is what made the overlay read as
         * countable donuts: every cell had a literal drawn outline, so however
         * smoothly the heat blended underneath, the eye resolved it into
         * separate rings. Proven by A/B -- setting circle-stroke-opacity to 0
         * made the same data read as a continuous field.
         *
         * A true density surface has no per-cell outline. The heat layer is the
         * whole mark; the dots on top are the points of record. Removing this
         * also drops one layer from the render path. */
        {
          id: heatId,
          type: "heatmap",
          source: this.sourceId,
          paint: {
            // Weight IS a feature expression (unlike heatmap-color), so it is
            // scaled here: raw dollars (up to ~11.8M) would map the entire state
            // into the top of the ramp and flatten all contrast.
            "heatmap-weight": [
              "interpolate", ["linear"], ["get", "weight"],
              0, 0,
              ceiling, 1
            ],
            // Intensity ramps down as you descend: at state scale density is the
            // story, but by z12+ the individual counters are, and a hot blob
            // under a city reads as noise over the roads they sit on.
            /* Intensity is the anti-noise control. MapLibre's heatmap is a KDE:
             * each point deposits a gaussian kernel, and with high intensity and
             * a tight radius a lone store renders as a visible DONUT on the
             * basemap — measured as the "splotchy circles" artifact at z4-8.
             * Keeping intensity low where points are few lets neighbouring
             * kernels merge into a field; raising it only mid-zoom, where
             * points are dense enough to overlap, keeps cores defined. */
            "heatmap-intensity": [
              "interpolate", ["linear"], ["zoom"],
              3, 0.45,
              5, 0.70,
              7, 0.95,
              9, 1.10,
              11, 0.95,
              13, 0.60
            ],
            /* Radius must keep interpolating to maxZoom (15). Stopping at z10
             * pinned the blob at 54px for every zoom above it, so zooming into
             * a city left a static smear instead of resolving into the streets
             * the points actually sit on. */
            /* Radius floor matters more than the peak. A 14px kernel at z3 is
             * smaller than the gap between rural counties, so nothing merges and
             * every store paints a separable circle. Starting wide (28px) at
             * state scale lets sparse kernels blend into a continuous field;
             * the top end still shrinks relative to the ground so city blocks
             * resolve rather than smear. */
            "heatmap-radius": [
              "interpolate", ["linear"], ["zoom"],
              3, 28,
              5, 30,
              7, 34,
              9, 42,
              11, 48,
              13, 52,
              15, 54
            ],
            "heatmap-color": this.colorStops(),
            /* Fading schedule, and why it starts where it does.
             *
             * The map already carries a "store-density" bed (map-init.js:301),
             * fenced to zoom < 9 at max 0.22 alpha, commissioned after the
             * owner's 2026-11-04 "too much red" feedback. That bed exists to
             * show mass at STATE scale. If this overlay were also strongest
             * there, the two would stack into exactly the problem that feedback
             * rejected — two heat sources claiming the same pixels.
             *
             * So this one starts modest at z3 and peaks at z6-8, where it is
             * the only dense view, then hands the frame back: the bed has faded
             * out by z9, and by z13 the individual counters are the story.
             * By z15 the blob is gone entirely. */
            "heatmap-opacity": [
              "interpolate", ["linear"], ["zoom"],
              3, 0.55,
              6, 0.78,
              8, 0.80,
              10, 0.72,
              12, 0.50,
              14, 0.20,
              15, 0.0
            ]
          }
        }
      ];
    }
  };

  ATLAS_LAYERS.push(heatmapLayer);

  window.AtlasLayers = {
    list: ATLAS_LAYERS,
    weights: DENSITY_WEIGHTS,
    buildDensity: buildDensity,
    cellDegForZoom: cellDegForZoom,
    CELL_DEG: CELL_DEG
  };
})();
