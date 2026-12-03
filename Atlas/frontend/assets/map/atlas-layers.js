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

  /* Build a heatmap source: a FeatureCollection of one Point per non-empty grid
   * cell, carrying the summed weight and the store count behind it. Separating
   * aggregation from rendering is what lets the same source feed the heat layer,
   * a future tooltip, or an exported CSV. */
  function buildDensity(stores, weightKey) {
    var w = DENSITY_WEIGHTS[weightKey] || DENSITY_WEIGHTS.revenue;
    var cells = Object.create(null);
    var i, s, lat, lon, key, cell, v;

    for (i = 0; i < stores.length; i++) {
      s = stores[i];
      lat = Number(s.lat);
      lon = Number(s.lon);
      if (!isFinite(lat) || !isFinite(lon)) continue;
      key = Math.floor(lat / CELL_DEG) + ":" + Math.floor(lon / CELL_DEG);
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

    buildSource: function (stores, weightKey) {
      return buildDensity(stores, weightKey);
    },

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
    colorStops: function () {
      return [
        "interpolate",
        ["linear"],
        ["heatmap-density"],
        0, "rgba(172,65,38,0)",
        0.08, "rgba(172,65,38,0.35)",
        0.28, "rgba(217,164,65,0.55)",
        0.62, "rgba(217,244,92,0.72)",
        1, "rgba(217,244,92,0.92)"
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

    layers: function () {
      var fc = this._fc;
      var max = this.maxWeight(fc);
      var heatId = "atlas-density-heat";
      var edgeId = "atlas-density-edge";

      return [
        {
          id: edgeId,
          type: "circle",
          source: this.sourceId,
          filter: ["<", ["get", "weight"], max * 0.62],
          paint: {
            "circle-radius": [
              "interpolate", ["linear"], ["get", "stores"],
              1, 9,
              40, 26,
              160, 46
            ],
            "circle-color": "rgba(172,65,38,0.10)",
            "circle-stroke-color": "rgba(172,65,38,0.55)",
            "circle-stroke-width": 1.2,
            "circle-stroke-opacity": 0.75
          }
        },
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
              max, 1
            ],
            "heatmap-intensity": 1.1,
            "heatmap-radius": [
              "interpolate", ["linear"], ["zoom"],
              4, 16,
              6, 26,
              8, 40,
              10, 54
            ],
            "heatmap-color": this.colorStops(),
            "heatmap-opacity": 0.78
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
    CELL_DEG: CELL_DEG
  };
})();
