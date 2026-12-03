# Extending the Atlas map with new layers

The map overlay system is designed so a new visual layer is a new object in a
registry — not an edit to the map, the filter engine, or the page.

Three files, one contract:

| File | Responsibility |
| --- | --- |
| `assets/map/atlas-layers.js` | The registry, the aggregation, and the layer specs. **Data + rendering.** |
| `assets/map/atlas-heat.js` | Toggle, weighting, persistence, adaptivity. **Behaviour only.** |
| `assets/map/atlas-heat.css` | Control styling, palette, pointer/size adaptivity. |

---

## The layer contract

A layer is a plain object pushed onto `window.ATLAS_LAYERS`:

```js
{
  id:       "density",              // unique; used for toggle + storage keys
  label:    "Sales density",        // shown on the toggle
  sourceId: "atlas-density",        // the MapLibre source it owns
  weight:   "revenue",              // default key into DENSITY_WEIGHTS

  buildSource: function (stores, weightKey) { ... },  // -> GeoJSON FeatureCollection
  layers:      function () { ... },                   // -> array of MapLibre layer specs
  maxWeight:   function (fc) { ... }                  // -> number, for dynamic scaling
}
```

`layers()` is called with `this._fc` set to the most recently built
FeatureCollection, so a spec can scale itself to the live maximum.

---

## Worked example: a margin layer

Say a future data source adds `margin` per store. Three small edits:

**1. Add the weight** (in `atlas-layers.js`, `DENSITY_WEIGHTS`):

```js
margin: {
  label: "Margin",
  value: function (s) {
    var m = Number(s && s.margin);
    return isFinite(m) && m > 0 ? m : 0;
  }
}
```

The weighting switch in the UI is built from these keys, so a new one appears
automatically once the toggle renders it (see "wiring" below).

**2. Register the layer:**

```js
ATLAS_LAYERS.push({
  id: "margin",
  label: "Margin density",
  sourceId: "atlas-margin",
  weight: "margin",
  buildSource: heatmapLayer.buildSource,   // reuse the same aggregation
  layers: heatmapLayer.layers,             // reuse the same specs
  maxWeight: heatmapLayer.maxWeight
});
```

Because aggregation is separate from rendering, a layer that measures something
else over the same stores needs no new aggregation code at all.

**3. Add markup + a toggle** — `atlas-heat.js` currently drives one layer
explicitly. To serve N layers, generalise its `host.innerHTML` block to loop
`window.AtlasLayers.list` and give each a toggle keyed by `layer.id`.

---

## Adding a genuinely different layer type

The density layer is points + heatmap. A different layer (county polygons,
route lines, a bubble layer) differs only in `layers()` and `buildSource()`:

```js
ATLAS_LAYERS.push({
  id: "county-shade",
  label: "County revenue",
  sourceId: "atlas-county",
  buildSource: function (stores) {
    // aggregate stores into county polygons keyed by county_fips, join to a
    // GeoJSON of Texas counties, emit one Feature per county with a `value`.
  },
  layers: function () {
    return [{
      id: "atlas-county-fill",
      type: "fill",
      source: this.sourceId,
      paint: { "fill-color": ["interpolate", ["linear"], ["get", "value"], 0, "#F2EBE1", "max", "#AC4126"] }
    }];
  },
  maxWeight: function (fc) { /* max county value */ }
});
```

---

## Rules that will bite you

These are all measured failures from building the density layer, not theory.

**1. `heatmap-color` must interpolate on `["heatmap-density"]`.**
Interpolating on a feature property (`["get","weight"]`) is accepted by
`addLayer()` with **no exception**, and the layer is then silently dropped —
`getLayer()` returns `null` and nothing draws. This cost an hour. `heatmap-weight`
*is* allowed to use feature expressions; `heatmap-color` is not.

**2. `addLayer()` appends on top.** A plain `addLayer` put the overlay at
style index 76 while `store-points` sat at 72, burying the counters and
competing with their hit-testing. Insert before the first store layer:
`map.addLayer(spec, firstStoreLayer())`. Order should be
`bed -> overlay -> store points -> selection/hover`.

**3. Wait for the style, not just the Map instance.** `__atlasMapReady.promise`
resolves when the `Map` object exists; `addSource`/`addLayer` before the style
loads throws `Style is not done loading`. Check `isStyleLoaded()` or listen for
`load`. Also: a throw inside your `.then()` gets reported as a map failure — keep
your own errors isolated so an overlay bug never claims "the map could not start".

**4. Follow the filtered set.** The filter engine publishes
`window.__atlasVisibleIndices` and fires an `atlas:filter` event. Rebuild from
those indices, or the heat will claim density where the filter removed stores.
Measured: unfiltered 1,188 cells → 40 cells for the 41 liquor stores.

**5. Tear down completely.** `unmount()` must remove every layer then the source.
Verified: after toggling off, zero `atlas-density*` layers and no source remain.

**6. Rebuild with `setData`, not teardown.** Tearing down on every filter click
flickers. One `setData` call plus a `heatmap-weight` rescale is enough.

---

## Data pipeline

`/map` is rendered **per request**: `app.py` builds the store list from
`dashboard.json` via `facts()`, and `rev` is ex-lottery revenue per store. There
is no build step or cron for map data — **when the register updates, the next
page load reflects it.** The overlay consumes `window.__atlasStores`, which
`map-init.js` publishes from the same records the dots are drawn from, so the
two can never disagree.

If the register is unreachable the page falls back to a dated snapshot and says
so; the overlay inherits that honesty because it uses the same records.

---

## Verifying a change

Test against the live page by intercepting only your files — never deploy to
check:

```python
await ctx.route("**/assets/map/*", handler)   # fulfil your modified JS/CSS
```

Then assert **presence**, not absence of errors. The silent-drop failure above
had `addLayer()` succeed with a clean console; only `getLayer(id)` revealed it.

Checklist for a new layer:
- [ ] layer present in `getStyle().layers` after mount
- [ ] z-order below store points
- [ ] toggling off leaves no layers and no source
- [ ] filtered view rebuilds the source
- [ ] toggle round trip measured in-page (`performance.now()`), not over RPC
- [ ] `aria-pressed` reflects state; reload restores it
- [ ] a screenshot actually shows the overlay
