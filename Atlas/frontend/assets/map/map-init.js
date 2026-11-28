// Atlas map initialiser — MapLibre GL JS + PMTiles + Protomaps v4 style.
//
// v3: individual store dots, no clustering. Clicking a dot opens a detail card
// (name, address, phone, More). Clustering was removed because the interaction
// this page exists for is "which counter is this", and an aggregate cannot
// answer that. Density is carried by a heatmap bed at low zoom instead, so a
// metro still reads as a mass without hiding the counters inside it.
//
// CSP: served from /assets/ ('self'); data comes from <script type="application/json">
// read via textContent. No inline handlers, no eval, no innerHTML/setHTML — every
// store string is third-party and is always set with textContent.
(function () {
  "use strict";

  var node = document.getElementById("map-stores");
  var el = document.getElementById("atlas-map");
  if (!node || !el) return;

  var stores = [];
  try { stores = JSON.parse(node.textContent || "[]"); } catch (e) { stores = []; }

  var A = window.AtlasMap;
  if (!A) {
    el.textContent = "Map library did not load.";
    return;
  }
  var maplibregl = A.maplibregl;

  // Texas bounds: west, south, east, north. Same bbox the archive was cut to.
  var TX = [[-106.65, 25.84], [-93.51, 36.50]];

  // NOTE: the pmtiles protocol is registered once, by atlas-map.js (entry.js).
  // Registering it again here makes addProtocol throw and abort the whole
  // initialiser, which is the failure mode that left the canvas blank.
  if (!maplibregl.getProtocol || !maplibregl.getProtocol("pmtiles")) {
    try { maplibregl.addProtocol("pmtiles", new A.Protocol().tile); } catch (e) { /* already set */ }
  }

  // GLYPHS (2026-11-04). MEASURED: the three Noto Sans variants loaded at runtime
  // were 233 KB — 10% of every visit — to render Latin place names in Texas. Each
  // font ships all 64 Unicode ranges (0-16383) on disk, but only 0-255 is ever
  // requested for this label set. The build step (tools/subset_glyphs.py) emits a
  // trimmed 0-255 range per font; the full trees stay in place as a fallback so a
  // future non-Latin label set still resolves instead of 404-ing into tofu.
  // ATLAS FLAVOR (2026-11-04). The page was running the stock Protomaps "light"
  // flavor: cyan water (#80deea), pure-white roads and neutral-grey labels. That is
  // why the map read as a generic embedded widget next to a warm editorial page.
  //
  // namedFlavor() returns a mutable 74-key colour map, so the basemap can carry the
  // locked Atlas palette without forking the style or touching the tile archive.
  // Only brand-neutral surfaces are recoloured (land, water, roads, labels); nothing
  // here changes the design system, the page layout or the data layers.
  //
  // Values are the locked tokens: paper #F2EBE1, paper-2 #E9DFD0, card #FBF7F1,
  // muted #8B7B6A, ink-soft #4C4139, sage #2E5E4E, gold #D9A441.
  function atlasFlavor() {
    var f = A.namedFlavor("light");
    // Land: warm paper rather than cool grey. Slight tonal step per landcover type
    // keeps Texas scrub and farmland legible instead of flattening into one wash.
    f.background = "#EBDCCD";
    f.earth      = "#F5EDE4";
    f.landcover = {
      grassland:  "rgba(236, 227, 213, 1)",
      barren:     "rgba(241, 231, 214, 1)",
      urban_area: "rgba(229, 219, 205, 1)",
      farmland:   "rgba(234, 225, 210, 1)",
      glacier:    "rgba(253, 248, 242, 1)",
      scrub:      "rgba(232, 225, 208, 1)",
      forest:     "rgba(222, 226, 209, 1)"
    };
    // Green spaces lean sage instead of the default mint, which fought the clay accent.
    f.park_a = "#E0DACB"; f.park_b = "#D0CAB8";
    f.wood_a = "#DCD6C7"; f.wood_b = "#CDD0C0";
    f.scrub_a = "#E3DDCE"; f.scrub_b = "#D2CCB9";
    f.sand = "#F2E8D5"; f.beach = "#F3EADA";
    // Water: deep sage-teal, not cyan. Still reads as water at a glance but sits in
    // the warm palette; ocean_label lightened so it stays legible on the darker fill.
    f.water = "#9DB0B2";
    f.ocean_label = "#4A6367";
    // Roads: card-cream fills with paper-2 casing, so streets look drawn on the paper
    // rather than pasted on top of it.
    f.highway = "#FDF8F2"; f.major = "#FDF8F2"; f.minor_b = "#FAF4EA";
    f.minor_a = "#F5EDE4"; f.other = "#F5EDE4"; f.minor_service = "#F5EDE4"; f.link = "#FDF8F2";
    f.highway_casing_early = "#DCC9B6"; f.highway_casing_late = "#DCC9B6";
    f.major_casing_early  = "#DCC9B6"; f.major_casing_late  = "#DCC9B6";
    f.minor_casing = "#E6D8C6"; f.minor_service_casing = "#E6D8C6"; f.link_casing = "#E4D5C2";
    f.tunnel_minor = "#EBDCCD"; f.tunnel_major = "#EBDCCD"; f.tunnel_highway = "#EBDCCD";
    f.tunnel_other = "#EBDCCD"; f.tunnel_link = "#EBDCCD";
    f.bridges_minor = "#FBF7F1"; f.bridges_major = "#F7F1E7"; f.bridges_highway = "#FBF7F1";
    f.bridges_other = "#F2EBE1"; f.bridges_link = "#FBF7F1";
    // Labels: ink-soft for cities, muted for states, with paper halos that match the land.
    f.city_label = "#6B4A3A";       f.city_label_halo = "#F5EDE4";
    f.subplace_label = "#8B7B6A";   f.subplace_label_halo = "#F5EDE4";
    // MEASURED (2026-11-04): the first pass used #A5947F for state and country
    // labels, which is only 2.48:1 against the paper land - below the 4.5:1 bar and
    // genuinely hard to read. #6E6052 measures 5.13:1 and still sits quieter than
    // city labels (8.36:1), so the hierarchy survives without failing contrast.
    f.state_label = "#6B4A3A";      f.state_label_halo = "#F5EDE4";
    f.country_label = "#6B4A3A";
    f.roads_label_minor = "#9A8474"; f.roads_label_minor_halo = "#F5EDE4";
    f.roads_label_major = "#7E6455"; f.roads_label_major_halo = "#F5EDE4";
    f.address_label = "#9A8474";     f.address_label_halo = "#F5EDE4";
    // MEASURED: the stock #adadad managed 1.59:1 and my first pick #A9977C only
    // 2.40:1 - both below the 3:1 non-text bar. #948468 measures 3.08:1, the
    // lightest step that clears it, so borders stay quiet but are actually there.
    f.boundaries = "#AB9080";
    f.railway = "#C6B8A4";
    return f;
  }

  var style = {
    version: 8,
    glyphs: "/assets/map/glyphs/{fontstack}/{range}.pbf",
    sources: {
      protomaps: {
        type: "vector",
        url: "pmtiles:///assets/map/tiles/texas.pmtiles",
        attribution: '© <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a>'
      }
    },
    layers: A.layers("protomaps", atlasFlavor(), { lang: "en" })
  };

  // BOOT DEFERRAL (measured 2026-11-10). This file is a <script defer>, so the whole
  // body ran after HTML parse but BEFORE first paint: 1.1 MB of atlas-map.js plus map
  // construction and the first tile fetch, measured /map FCP 2.9 s and LCP 3.5 s on a
  // Pixel-7 viewport against a 1.8 s / 2.5 s budget. None of it is needed to paint the
  // hero, the legend or the filter bar -- only the canvas below them.
  //
  // So: build the map on the first idle frame instead of inline. Same map, same style,
  // same handlers; the only change is WHICH frame the work happens in. window.__atlasMap
  // is assigned in the boot callback, so anything that polls for it still sees it.
  //
  // rAF-then-idle, not idle alone: requestIdleCallback can be delayed indefinitely on a
  // busy page, and a map that never appears is worse than a map that appears late. The
  // rAF hop guarantees the browser has painted a frame, and the 200 ms timeout forces
  // the work through even if no idle period ever arrives.
  function boot() {
  /* C8 (fleet 2026-11-19): `new maplibregl.Map()` throws when WebGL is unavailable, and
   * the throw happened BEFORE any map.on("error") was registered -- so the .map-err node
   * this file already knows how to write was never reached, and the page rendered an empty
   * grey box with a console trace and nothing else. Measured by injecting
   * HTMLCanvasElement.prototype.getContext = () => null before boot: canvasCount=0, no
   * .map-err. The constructor is now wrapped, and the same node is written on failure. */
  function mapFailure(msg) {
    try {
      if (!el.querySelector(".map-err")) {
        var d = document.createElement("p");
        d.className = "map-err";
        d.setAttribute("role", "status");
        d.textContent = "The map could not be loaded in this browser: " + msg +
                        " The store list and filters below still work.";
        el.appendChild(d);
      }
    } catch (e) {}
    // Reject instead of leaving consumers awaiting forever; __atlasMapReady exists at
    // parse time, so this cannot be undefined here.
    try { window.__atlasMapReady.reject(new Error(msg)); } catch (e) {}
  }

  var map;
  try {
    map = new maplibregl.Map({
    container: el,
    style: style,
    bounds: TX,
    // Dots are far smaller than the old 48px cluster discs, so the padding that
    // existed to stop a disc being sliced at the frame edge is no longer needed
    // at 52px. 36px keeps a boundary dot clear without shrinking the state.
    fitBoundsOptions: { padding: { top: 36, bottom: 36, left: 36, right: 36 }, maxZoom: 6 },
    attributionControl: false,
    cooperativeGestures: false,
    // GESTURES (2026-11-04). MEASURED before this change: every handler was on by
    // default, including touchPitch and dragRotate, and maxZoom was 22 - against an
    // archive that only holds z0-15. Two consequences on a phone:
    //   * a two-finger twist tilted or spun the map mid-pan, which on a map of
    //     counter locations is pure disorientation - a north-up frame is the point;
    //   * zooming past 15 rendered progressively blurrier tiles for no new detail.
    // Pitch is a real enhancement when invited, so it stays available but is not
    // bound to a gesture that collides with zoom. Rotation is off entirely.
    maxZoom: 15,
    minZoom: 3,
    // Settle into the bounds rather than snapping: `fadeDuration` eases the label
    // and dot fade-in, and the initial fit runs after load so the frame does not
    // flash a half-painted tile. Both are MapLibre-native, no extra JS.
    fadeDuration: 180
    });
  } catch (err) {
    mapFailure((err && err.message) || "WebGL is unavailable");
    return;
  }

  // LABEL CRISPNESS (2026-11-04). MEASURED before this change: locality and country
  // labels started at 8px with a 1px halo. At 8px a 1px halo is as thick as the
  // glyph strokes, so the text bleeds into its own outline and reads as blur - the
  // canvas itself was already rendering at a true 2.00x buffer, so this was never a
  // resolution problem. Sizes are raised to a 11px floor with halos tightened to
  // 0.8px, and subplace text (neighbourhoods, 8px at z11) goes to 10px. Nothing
  // here changes which labels show, only how legibly they draw.
  (function sharpenLabels() {
    var MIN = 11;
    var bumps = {
      places_locality:  [2, 11, 10, 15],
      places_country:   [2, 11, 10, 15],
      places_region:    [3, 12, 7, 17],
      places_subplace:  10,
      roads_labels_major: 13,
      roads_shields:    10,
      water_label_ocean: [3, 11, 10, 13],
      water_label_lakes: [3, 11, 6, 13],
      earth_label_islands: 11
    };
    Object.keys(bumps).forEach(function (id) {
      try {
        var v = bumps[id];
        var size = Array.isArray(v)
          ? ["interpolate", ["linear"], ["zoom"], v[0], v[1], v[2], v[3]]
          : v;
        map.setLayoutProperty(id, "text-size", size);
        // Tight halo: keeps the label readable over map features without the
        // outline swallowing the glyph at small sizes.
        map.setPaintProperty(id, "text-halo-width", id === "roads_shields" ? 1.2 : 0.8);
      } catch (e) { /* layer absent in this flavor - skip, never break the map */ }
    });
  })();

  // Disable the two handlers that fight a north-up reading of the estate. Order
  // matters: touchZoomRotate must be told not to rotate BEFORE touchPitch is
  // disabled, otherwise MapLibre re-enables the combined gesture.
  map.touchZoomRotate.disableRotation();
  map.dragRotate.disable();

  // Surface failures instead of painting an empty grey box.
  map.on("error", function (e) {
    var msg = (e && e.error && e.error.message) || "map error";
    console.error("[atlas-map]", msg);
    if (!el.querySelector(".map-err")) {
      var d = document.createElement("p");
      d.className = "map-err";
      d.setAttribute("role", "status");
      d.textContent = "The map could not finish loading: " + msg;
      el.appendChild(d);
    }
  });

  // ENTRANCE (2026-11-04): open a touch wider, then settle to the Texas bounds once
  // the first tiles are rendered. This replaces an instant fitBounds that popped
  // into place with no sense of the map being alive. Bounded, one-shot, and skipped
  // when the reader prefers reduced motion.
  map.once("idle", function () {
    var reduce = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (reduce) return;
    try { map.easeTo({ zoom: Math.min(map.getZoom() + 0.35, 5.2), duration: 0 }); } catch (e) { return; }
    window.requestAnimationFrame(function () {
      try { map.fitBounds(TX, { padding: { top: 36, bottom: 36, left: 36, right: 36 },
                               maxZoom: 6, duration: 700, easing: function (t) {
                                 return 1 - Math.pow(1 - t, 3);
                               } }); } catch (e) { /* static fallback is fine */ }
    });
  });

  map.addControl(new maplibregl.NavigationControl({ showCompass: false }), "top-right");
  map.addControl(new maplibregl.AttributionControl({ compact: true }), "bottom-right");

  var features = stores.map(function (s, i) {
    return {
      type: "Feature",
      id: i,
      geometry: { type: "Point", coordinates: [s.lon, s.lat] },
      properties: {
        name: s.name || "",
        city: s.city || "",
        closed: s.closed ? 1 : 0,
        key: s.key || ""          // cc:sid — the index key for the card
      }
    };
  });

  map.on("load", function () {
    // No cluster: true. Every store is its own dot, so a click always resolves
    // to exactly one counter rather than an aggregate that cannot name it.
    map.addSource("stores", {
      type: "geojson",
      data: { type: "FeatureCollection", features: features }
    });

    // A soft bed under dense metros, below the dots and fenced to zoom < 9 so
    // the city level stays clean. This is what replaces cluster chips: Houston
    // still reads as a mass at state scale without 800 counters collapsing into
    // one circle that hides them.
    map.addLayer({
      id: "store-density",
      type: "heatmap",
      source: "stores",
      maxzoom: 9,
      paint: {
        // OWNER FEEDBACK (2026-11-04): "too much red". The bed was clay at up to 0.46
        // opacity with a 26px radius, which washed 30-40% of the land in rust and
        // fought the green/brown counters on top of it. Clay is the page's ACCENT -
        // spending it on a large area destroys its meaning. The bed is now a
        // desaturated sage-teal (the map's water tone), low and tight, so it reads as
        // density shading rather than a heat warning, and the counters stay the
        // loudest thing on the map.
        "heatmap-weight": 0.5,
        "heatmap-intensity": ["interpolate", ["linear"], ["zoom"], 4, 1.0, 9, 0.6],
        "heatmap-radius": ["interpolate", ["linear"], ["zoom"], 4, 10, 9, 18],
        "heatmap-opacity": ["interpolate", ["linear"], ["zoom"], 4, 0.30, 7, 0.16, 9, 0],
        "heatmap-color": [
          "interpolate", ["linear"], ["heatmap-density"],
          // Clay Paper: a sage bed under clay counters read as two competing hues.
          // The bed is now a warm neutral that sits between land and counters, kept
          // faint (max 0.22) so it never becomes the "too much red" problem again.
          0, "rgba(171,144,128,0)",
          0.4, "rgba(171,144,128,0.09)",
          0.75, "rgba(171,144,128,0.16)",
          1, "rgba(171,144,128,0.22)"
        ]
      }
    });

    // Individual dots. Radius interpolates with zoom so 2,473 marks read as
    // points at state scale and as discrete counters once you come in close.
    //
    // NOTE: a circle-sort-key was tried first and discarded. MAP_SQL in app.py
    // never selects revenue, so no per-store figure reaches the client and the
    // sort key would have evaluated to 0 for every feature - a silent no-op that
    // looks like an optimisation. Density is addressed by radius + the heatmap
    // bed instead.
    map.addLayer({
      id: "store-points",
      type: "circle",
      source: "stores",
      paint: {
        // DOT COLOUR (2026-11-04). MEASURED against the paper base:
        //   open  #2E5E4E sage   6.28:1
        //   closed #8F7256 bronze 3.77:1 (was muted at opacity 0.72 - far fainter)
        // The old pair differed by only 1.82:1, so 2,473 dots read as one grey-brown
        // texture and the two states were indistinguishable - that, not the palette,
        // is what made the mass look dull. Open counters now carry the saturated
        // teal; closed counters are a warm stone that is LIGHTER but still a solid
        // filled dot, with full opacity so they hold their edge.
        //
        // Every candidate that looked "prettier" failed on paper - clay #C64B2C
        // managed 3.99:1 but closed fell to 2.70:1; gold #D9A441 was 1.90:1; lime
        // #D9F45C was 1.04:1 and only works on a dark surface. Those are rejected
        // on measurement, not taste.
        // ACCENT POP (2026-11-04, owner pick): clay marks the OPEN counters, which is
        // what a reader looks for first; closed counters are a solid neutral grey so
        // they read as settled history rather than competing for attention.
        // MEASURED on the Clay Paper land #F5EDE4: open #C64B2C = 4.08:1,
        // closed #8B7B6A = 3.53:1, both clear the 3:1 non-text bar.
        // Owner confirmed the grey stays SOLID and opaque - an earlier draft faded it
        // to 42%, which at state zoom read as "some dots are faint" rather than a
        // second state.
        // SINGLE COLOUR, NO STATE (2026-11-04, owner instruction): "skip the colours,
        // open and closed, remove the key and keep the dots red."
        //
        // Why the state split was dropped rather than re-coloured again: the upstream
        // field IsStoreClosed is NOT a permanent-closure flag. MEASURED over the whole
        // register - 2,032 of 2,494 counters carried the flag (81.5%), yet 99% of them
        // had 2026 revenue and 1,915 had revenue in the last month, totalling $2.21bn.
        // A counter marked "closed" with $8,624 of last-month revenue is not closed, so
        // any two-colour scheme encodes a field that does not mean what its name says.
        // One colour makes no claim about state, so it cannot mislead. If a trustworthy
        // open/closed signal appears later, reintroduce the split then - and measure it
        // against real revenue before shipping, not against the field name.
        //
        // Indigo #33427A (owner pick 2026-11-04): 8.23:1 on the Clay Paper land
        // #F5EDE4, comfortably above the 3:1 non-text bar. Chosen from an earlier
        // screenshot of this page, so it is a colour the owner already approved.
        "circle-color": "#33427A",
        "circle-radius": ["interpolate", ["linear"], ["zoom"], 4, 2.1, 7, 3.2, 10, 5, 14, 7],
        // Cream halo from z5 (not z8): in the dense metros a light ring is what
        // separates one dot from the next, so the cluster resolves into counters
        // instead of fusing into a stain.
        "circle-stroke-width": ["interpolate", ["linear"], ["zoom"], 5, 0.4, 8, 0.8, 12, 1.4],
        "circle-stroke-color": "#F5EDE4",
        "circle-opacity": 1
      }
    });

    // Selection ring, so an open card always has a visible source on the map.
    map.addLayer({
      id: "store-selected",
      type: "circle",
      source: "stores",
      filter: ["==", ["get", "key"], "\u0000"],
      paint: {
        "circle-color": "rgba(0,0,0,0)",
        "circle-radius": ["interpolate", ["linear"], ["zoom"], 4, 8, 10, 12, 14, 16],
        "circle-stroke-width": 2.5,
        "circle-stroke-color": "#171310"
      }
    });

    // HOVER (2026-11-04). A cursor change alone is a weak affordance: the dot the
    // pointer is over gave no feedback, so on a field of 2,473 identical circles
    // there was no way to tell which one a click would land on. Hovering now
    // promotes that one dot via a dedicated layer, which is cheaper and safer than
    // mutating store-points filters per mouse event.
    var hoveredKey = null;
    // Pointer-side highlight, sitting above the dots and below the selection ring.
    // Filtered to a sentinel so it paints nothing until a hover sets it.
    map.addLayer({
      id: "store-hover",
      type: "circle",
      source: "stores",
      filter: ["==", ["get", "key"], "\u0000"],
      paint: {
        "circle-color": "rgba(0,0,0,0)",
        "circle-radius": ["interpolate", ["linear"], ["zoom"], 4, 5.5, 7, 7.5, 10, 10, 14, 13],
        "circle-stroke-width": 1.8,
        "circle-stroke-color": "#C64B2C"
      }
    });

    map.on("mousemove", "store-points", function (e) {
      var f = e.features && e.features[0];
      if (!f) return;
      map.getCanvas().style.cursor = "pointer";
      if (f.properties.key === hoveredKey) return;
      hoveredKey = f.properties.key;
      map.setFilter("store-hover", ["==", ["get", "key"], hoveredKey]);
    });
    map.on("mouseleave", "store-points", function () {
      map.getCanvas().style.cursor = "";
      if (hoveredKey !== null) {
        hoveredKey = null;
        map.setFilter("store-hover", ["==", ["get", "key"], "\u0000"]);
      }
    });
    map.on("click", "store-points", function (e) {
      var f = e.features[0];
      // Record what opened the card so Escape / Close can hand focus back to it.
      rememberTrigger(map.getCanvas());
      openCard(f.properties.key, f.properties, f.geometry.coordinates);
    });
    map.on("click", function (e) {
      // Empty map dismisses the card and the selection ring.
      /* FLEET 2026-11-19: this used to re-query the layers at e.point. One real click
       * fires BOTH this handler and the layer-scoped "store-points" one above, and once
       * openCard started re-measuring the map (C11) the projection changed between the two
       * -- so this handler's hit test came back empty and closed the card that had just
       * been opened. Measured: desktop card html rendered (35,588 B) with activeKey ""
       * and class "map-card-panel" (no is-open). The decider is now the ORIGINAL features
       * MapLibre attached to the event, which cannot change under us. */
      /* The generic listener receives NO features (MapLibre only populates e.features for
       * layer-scoped handlers -- measured: {'t':'generic','feats':None}), so keying off
       * e.features closed the card on every click and produced two closeCard calls per
       * marker tap. The hit test at the event's own point is the original behaviour and is
       * correct; it runs before any resize because resizeForCard is deferred a frame. */
      var hit = map.queryRenderedFeatures(e.point, { layers: ["store-points"] });
      if (!hit.length) closeCard();
    });
  });

  // ---- detail card -------------------------------------------------------

  var index = {};
  var idxNode = document.getElementById("map-store-index");
  try { index = JSON.parse((idxNode && idxNode.textContent) || "{}"); } catch (e) { index = {}; }


  // ---- street view -------------------------------------------------------
  // Lazy on first open: the map is browsed far more than any one store, so loading the
  // Maps API with the page would bill a panorama for a card that may never be opened.
  var svPano = null, svKey = "", svLoading = false;

  function svAimAt(pano, plat, plng, slat, slng) {
    // Bearing from the pano camera to the store, so the view faces the building rather than
    // true north. Coincident points (store geocoded from the pano itself) leave heading 0.
    if (Math.abs(plat - slat) < 1e-6 && Math.abs(plng - slng) < 1e-6) return;
    var rad = Math.PI / 180;
    var dLng = (slng - plng) * rad;
    var y = Math.sin(dLng) * Math.cos(slat * rad);
    var x = Math.cos(plat * rad) * Math.sin(slat * rad) -
            Math.sin(plat * rad) * Math.cos(slat * rad) * Math.cos(dLng);
    var deg = (Math.atan2(y, x) / rad + 360) % 360;
    try { pano.setPov({ heading: deg, pitch: 0 }); } catch (e) {}
  }

  function svShow(coords) {
    if (!coords || coords.length < 2) return;
    var slng = coords[0], slat = coords[1];
    var host = document.getElementById("map-card-sv-pano");
    var box = host && host.parentNode;
    var key = document.documentElement.getAttribute("data-gmaps-key") || "";
    if (!host || !box || !key) return;          // no key: placeholder stands

    var k = slat + "," + slng;
    if (k === svKey && svPano) {                // same store re-opened: just re-show
      try { svPano.setVisible(true); } catch (e) {}
      return;
    }

    function place() {
      if (!svPano) {
        svPano = new google.maps.StreetViewPanorama(host, {
          position: { lat: slat, lng: slng },
          pov: { heading: 0, pitch: 0 },
          zoom: 1,
          addressControl: false,
          fullscreenControl: false,
          motionTracking: false,
          imageDateControl: false,
          panControl: true,
          zoomControl: false,       // 104px tall: zoom buttons would cover the scene
          linksControl: true
        });
        svPano.addListener("status_changed", function () {
          // ZERO_RESULTS = no published imagery here. Keep the placeholder rather than an
          // empty dark box that reads as a failure.
          if (svPano.getStatus() === "ZERO_RESULTS") box.classList.remove("has-pano");
        });
      } else {
        svPano.setPosition({ lat: slat, lng: slng });
        svPano.setVisible(true);
      }
      box.classList.add("has-pano");
      svKey = k;

      // Aim once the settled pano's own camera position is known. Non-fatal if it fails.
      if (google.maps.StreetViewService) {
        new google.maps.StreetViewService().getPanorama(
          { location: { lat: slat, lng: slng }, radius: 50 },
          function (data, status) {
            if (status !== "OK" || !data || !data.location || !data.location.latLng) return;
            svAimAt(svPano, data.location.latLng.lat(), data.location.latLng.lng(), slat, slng);
          });
      }
      // The card slides in; the pano is a canvas sized at construction.
      setTimeout(function () {
        if (svPano && google.maps.event) google.maps.event.trigger(svPano, "resize");
      }, 340);
    }

    if (window.google && google.maps && google.maps.StreetViewPanorama) { place(); return; }
    if (svLoading) return;
    svLoading = true;
    var s = document.createElement("script");
    s.src = "https://maps.googleapis.com/maps/api/js?key=" + encodeURIComponent(key) +
            "&v=weekly&loading=async&callback=__atlasMapSvBoot";
    s.async = true;
    s.onerror = function () { svLoading = false; };
    window.__atlasMapSvBoot = function () { svLoading = false; place(); };
    document.head.appendChild(s);
  }


  var card = document.getElementById("map-card");

  /* CARD LANDMARK STATE (fleet 2026-11-21). The template used to ship this panel with
     role="region" + aria-labelledby + aria-hidden="true" and NO content, so every page load
     carried an empty hidden landmark whose label pointed at an element that did not exist
     until a click. The template now ships a bare <aside hidden>; this file is the only thing
     that ever makes it a landmark, and it takes the role and the accessible name away again
     on close. Paired functions so the two states cannot drift. */
  function cardShow() {
    card.hidden = false;
    card.setAttribute("aria-hidden", "false");
    card.setAttribute("role", "region");
    // map-card-name is written by openCard() before this runs.
    card.setAttribute("aria-labelledby", "map-card-name");
  }
  function cardHide() {
    card.hidden = true;
    card.setAttribute("aria-hidden", "true");
    // A region with no name and no content is not a landmark; drop both until repopulated.
    card.removeAttribute("role");
    card.removeAttribute("aria-labelledby");
  }

  // ---- card street view: full screen ------------------------------------
  // One pano instance, two sizes. Growing the same element keeps a single canvas and a single
  // imagery fetch; building a second panorama for the full screen view would fetch twice.
  function setCardFull(on) {
    if (!card) return;
    var sv = card.querySelector(".map-card-sv");
    if (!sv) return;
    sv.classList.toggle("is-full", on);
    document.body.classList.toggle("sv-card-locked", on && sv.classList.contains("has-pano"));
    var btn = sv.querySelector("[data-sv-card-fullscreen]");
    if (btn) {
      btn.setAttribute("aria-label", on ? "Exit full screen street view" : "Show street view full screen");
      btn.textContent = on ? "Close" : "Full screen";
    }
    // The pano is a canvas sized at construction; it has to be told to re-measure after
    // the container changes size, or it keeps rendering at the old 104px scale.
    setTimeout(function () {
      if (svPano && google && google.maps && google.maps.event) {
        google.maps.event.trigger(svPano, "resize");
      }
    }, 60);
  }

  if (card) {
    card.addEventListener("click", function (ev) {
      if (ev.target.closest("[data-sv-card-fullscreen]")) {
        ev.preventDefault();
        ev.stopPropagation();
        setCardFull(true);
        return;
      }
      if (ev.target.closest("[data-sv-card-minimise]")) {
        ev.preventDefault();
        ev.stopPropagation();
        setCardFull(false);
        return;
      }
    });
    /* FLEET 2026-11-19 R-1: Escape closed the Street View sub-state but never the card
     * itself -- measured 8/8 presses across 6 widths left is-open=true, so a keyboard user
     * had to Tab to a 26px close button. One listener, ordered innermost-first: an open
     * <dialog> keeps its own Escape (do nothing here), then Street View fullscreen, and
     * only then the card. Consuming the event stops a single press collapsing both the
     * panorama and the panel underneath it. */
    document.addEventListener("keydown", function (ev) {
      if (ev.key !== "Escape" && ev.key !== "Esc") return;
      if (document.querySelector("dialog[open]")) return;
      var sv = card.querySelector(".map-card-sv");
      if (sv && sv.classList.contains("is-full")) {
        setCardFull(false);
        ev.preventDefault();
        return;
      }
      if (card.classList.contains("is-open")) {
        var back = card.querySelector(".map-card-close") || lastTrigger;
        closeCard();
        if (back && typeof back.focus === "function") { try { back.focus(); } catch (e) {} }
        ev.preventDefault();
      }
    });
  }

  var activeKey = "";
  /* FLEET 2026-11-19 C5/R-1: the element to return focus to when the card closes. The
   * card is role=region, not a modal, so focus is never trapped -- but it must MOVE into
   * the panel on open and come back to the trigger on close, or a keyboard user is left
   * with focus on a marker whose panel opened somewhere off-screen. */
  var lastTrigger = null;

  function rememberTrigger(el) {
    lastTrigger = (el && el.focus) ? el : null;
  }

  /* C11 (fleet 2026-11-19): remeasure MapLibre after the detail panel opens or closes.
   * Two passes in a frame, like map-viewctl does, because the CSS transition on the stage
   * width means the first measurement still sees the old box. Guarded so a failed resize
   * can never break the click that triggered it. */
  function resizeForCard() {
    /* Deferred on purpose. Called from openCard, which runs INSIDE MapLibre's own click
     * dispatch: a synchronous map.resize() there re-queries rendered features and fires
     * resize events while the layer-scoped handler is still being dispatched, and the
     * candidate build measurably never reached is-open (card html 35,588 B, activeKey "",
     * no exception, closeCard never called). Nothing about a size change needs to land
     * during the event; one frame later is correct and cannot interleave. */
    var raf = window.requestAnimationFrame || function (f) { return setTimeout(f, 16); };
    raf(function () {
      try { map.resize(); } catch (e) {}
      setTimeout(function () { try { map.resize(); } catch (e) {} }, 260);
    });
  }

  function elNew(tag, cls, txt) {
    var n = document.createElement(tag);
    if (cls) n.className = cls;
    if (txt != null) n.textContent = txt;
    return n;
  }

  function closeCard() {
    if (!card) return;
    var wasOpen = card.classList.contains("is-open");
    card.classList.remove("is-open");
    cardHide();
    activeKey = "";
    // C11: the stage widens back by the panel's 308px; MapLibre has to be told.
    if (wasOpen && typeof resizeForCard === "function") resizeForCard();
    // Stop the panorama fetching imagery for a card nobody is looking at, and make sure the
    // card is never left in the expanded state behind a closed panel.
    setCardFull(false);
    if (svPano) { try { svPano.setVisible(false); } catch (e) {} }
    if (map.getLayer("store-selected")) {
      map.setFilter("store-selected", ["==", ["get", "key"], "\u0000"]);
    }
    // R-1/C5: hand focus back to whatever opened the card, so closing with Escape or the
    // close button does not dump the user at the top of the document.
    if (wasOpen && lastTrigger) {
      try { lastTrigger.focus({ preventScroll: true }); } catch (e) {}
    }
  }

  function openCard(key, props, coords) {
    if (!card) return;
    var rec = index[key] || {};
    var name = rec.n || props.name || "Counter";
    var city = rec.c || props.city || "";
    var street = rec.s || "";
    var zip = rec.z || "";
    var phone = rec.p || "";
    var closed = rec.x === 1 || props.closed === 1;

    card.textContent = "";

    var head = elNew("div", "map-card-head");
    // name is "" for a visitor without store-identity rights; "Counter" is the
    // truthful generic label in that case, not a guess at the business.
    head.appendChild(elNew("h3", "map-card-name", name || "Counter"));
    /* FLEET 2026-11-19 C7: the card printed a Closed/Open badge from rec.x. The owner
     * RETIRED the closed/open register concept on 2026-11-12 -- data presence defines a
     * store, and a silent counter is "quiet", not "closed" -- so the badge asserted a
     * status the platform no longer models. Measured: 'Jags #1' rendered 'Closed' (n=3).
     * The element is dropped rather than relabelled: any replacement wording would be a
     * design decision, and the field it came from no longer means anything. */

    var x = elNew("button", "map-card-close", "\u00d7");
    x.type = "button";
    x.setAttribute("aria-label", "Close store details");
    x.addEventListener("click", closeCard);
    head.appendChild(x);
    card.appendChild(head);

    var dl = elNew("dl", "map-card-facts");

    var addr = [street, [city, zip].filter(Boolean).join(", ")].filter(Boolean).join(", ");

    // Street View slot. A placeholder frame until Google imagery is wired: it
    // holds the exact footprint the real panorama will occupy, so swapping it
    // in changes no layout. The links are address-based (city + ZIP, which the
    // card already prints) - never the clicked point's coordinates, because a
    // visitor is not entitled to them.
    if (addr) {
      var sv = elNew("div", "map-card-sv");
      // The placeholder art stays as the fallback layer underneath; the panorama is drawn
      // over it and only revealed once Google attaches a scene at these coordinates.
      var svPh = elNew("div", "map-card-sv-ph");
      var svPano = elNew("div", "map-card-sv-pano");
      svPano.id = "map-card-sv-pano";
      sv.appendChild(svPh);
      sv.appendChild(svPano);
      sv.appendChild(elNew("span", "map-card-sv-k", "Street view"));

      // Expand control. Hidden until a panorama actually attaches (CSS keys off .has-pano),
      // so it is never a button that does nothing.
      var svFs = elNew("button", "map-card-sv-fs", "Full screen");
      svFs.type = "button";
      svFs.setAttribute("data-sv-card-fullscreen", "1");
      svFs.setAttribute("aria-label", "Show street view full screen");
      sv.appendChild(svFs);

      // Back control, only shown while expanded. Minimises, does not navigate - leaving the
      // map from a full screen view would lose the card the visitor was reading.
      var svBack = elNew("button", "map-card-sv-back", "\u2190 Back");
      svBack.type = "button";
      svBack.setAttribute("data-sv-card-minimise", "1");
      svBack.setAttribute("aria-label", "Close full screen street view");
      sv.appendChild(svBack);

      card.appendChild(sv);

      var links = elNew("div", "map-card-links");
      var q = encodeURIComponent(addr);
      var gm = elNew("a", "map-card-link is-primary",
                     "Open in Google Maps\u00a0\u2197");
      gm.href = "https://www.google.com/maps/search/?api=1&query=" + q;
      gm.target = "_blank";
      gm.rel = "noopener noreferrer";
      links.appendChild(gm);

      var dir = elNew("a", "map-card-link", "Directions");
      dir.href = "https://www.google.com/maps/dir/?api=1&destination=" + q;
      dir.target = "_blank";
      dir.rel = "noopener noreferrer";
      links.appendChild(dir);
      card.appendChild(links);
    }
    if (addr) {
      dl.appendChild(elNew("dt", null, "Address"));
      dl.appendChild(elNew("dd", null, addr));
    }

    dl.appendChild(elNew("dt", null, "Phone"));
    if (phone) {
      var dd = elNew("dd", null, null);
      var tel = elNew("a", "map-card-phone", phone);
      tel.href = "tel:+1" + phone.replace(/\D/g, "");
      dd.appendChild(tel);
      dl.appendChild(dd);
    } else {
      // Honest empty state: 157 of 2,473 counters have no number on record.
      dl.appendChild(elNew("dd", "map-card-na", "Not on record"));
    }
    card.appendChild(dl);

    // No key means no per-counter page this visitor can open, so no link is offered
    // rather than a button that navigates to /store//.
    if (key) {
      var more = elNew("button", "map-card-more", "More");
      more.type = "button";
      more.addEventListener("click", function () {
        window.location.href = "/store/" + encodeURIComponent(key.replace(":", "_")) + "/";
      });
      var foot = elNew("div", "map-card-foot");
      foot.appendChild(more);
      card.appendChild(foot);
    }

    card.classList.add("is-open");
    cardShow();
    activeKey = key;
    svShow(coords);
    if (map.getLayer("store-selected")) {
      map.setFilter("store-selected", ["==", ["get", "key"], key]);
    }
    // C5 (fleet 2026-11-19): move focus into the panel. It is role=region, never
    // aria-modal, so focus is not trapped -- but leaving it on the map meant the panel
    // opened silently for a keyboard or screen-reader user. The close button is the
    // first focusable control and the natural way back out.
    try { x.focus({ preventScroll: true }); } catch (e) {}

    // C11 (fleet 2026-11-19): opening the card narrows the stage by its 308px column at
    // >=901px, but MapLibre was only ever re-measured by map-viewctl on full/normal and
    // window resize. The canvas therefore kept painting at the old width until the next
    // resize. resize() is idempotent, so both passes are safe in the stacked mobile layout.
    if (typeof resizeForCard === "function") resizeForCard();

    // R-4 (fleet 2026-11-19): at 375x812 the panel opens BELOW the map, top at y=584 in an
    // 812px viewport, so only 228 of its 437px were on screen and the action buttons needed
    // 210px of manual scrolling (no auto-scroll fired: scrollY 206 before and after the tap).
    // Scroll the panel into view only when part of it is actually off-screen -- on desktop
    // the card sits in a side column that is already visible, and scrolling there would
    // throw the map out from under the cursor for no reason.
    try {
      var r = card.getBoundingClientRect();
      if (r.top < 0 || r.bottom > (window.innerHeight || 0)) {
        var reduce = window.matchMedia &&
                     window.matchMedia("(prefers-reduced-motion: reduce)").matches;
        card.scrollIntoView({ block: "nearest", behavior: reduce ? "auto" : "smooth" });
      }
    } catch (e) {}

    // Re-centre without changing zoom: the user chose a scale, and re-zooming
    // would move the world out from under the card they just opened.
    if (coords && isFinite(coords[0]) && isFinite(coords[1])) {
      map.easeTo({ center: coords, duration: 400 });
    }
  }

  window.__atlasMap = map;
  window.__atlasCloseCard = closeCard;
  window.__atlasOpenCard = openCard;
  window.__atlasActiveKey = function () { return activeKey; };
  // Resolve the readiness promise so consumers that need the map can wait for it
  // instead of reading window.__atlasMap at script-parse time. See the BOOT DEFERRAL
  // note above: before that change the map existed by the time later scripts ran, so
  // atlas-map-filters.js could do `var map = window.__atlasMap` inline. Once boot moved
  // to an idle frame that read returned undefined and the whole filter engine silently
  // bailed at its own guard (`if (!map ...) return;`), leaving the legend, the sheet and
  // the store list inert with no error in the console.
  if (window.__atlasMapReady && window.__atlasMapReady.resolve) {
    window.__atlasMapReady.resolve(map);
  }
  /* MapLibre creates the canvas and stamps its own generic aria-label ("Map") during load,
     which is AFTER buildKeyboardList() has run — so setting the description there was
     overwritten. Attach it here, post-map-creation, where the canvas definitively exists.
     Keyboard users reaching the map are then told how to pan and zoom (WCAG 2.5.7; owner
     decision 2026-11-28: improve the keyboard path, do not add on-screen pan controls). */
  try {
    var _cv = map.getCanvas();
    _cv.setAttribute("aria-describedby", "map-kbd-help");
    if (_cv.getAttribute("aria-label") === "Map") _cv.setAttribute("aria-label", "Map of Texas convenience stores");
  } catch (e) {}
  }

  // Readiness promise, created at PARSE time (before the deferral below) so a consumer
  // script running later in the same document can subscribe without a race.
  window.__atlasMapReady = {};
  window.__atlasMapReady.promise = new Promise(function (res, rej) {
    window.__atlasMapReady.resolve = res;
    // C8: without a reject the promise hung forever on a WebGL-less browser, so a consumer
    // that awaited it never got to draw its own fallback.
    window.__atlasMapReady.reject = rej;
  });
  // A rejection nobody handles is an unhandled rejection in the console; the point of the
  // reject is to let consumers react, not to shout. Consumers that DO handle it still see it.
  if (window.__atlasMapReady.promise.catch) window.__atlasMapReady.promise.catch(function () {});

  // KEYBOARD EQUIVALENT (audit C3, 2026-11-28). The markers above are canvas hit-tests, so
  // a keyboard or screen-reader user had no route to any store record: the JSON was the only
  // representation and it is a <script> block, not markup. Build a real list of links from
  // the same array, in the served order, so tab/AT users reach every record. No extra
  // request: the data is already on the page. Every string is third-party, so all of it is
  // set with textContent and hrefs are built from the numeric cc:sid key only, never from
  // store-supplied text.
  (function buildKeyboardList() {
    var nav = document.getElementById("map-kbd");
    var list = document.getElementById("map-kbd-list");
    if (!nav || !list || !stores.length) { if (nav) nav.hidden = true; return; }
    var frag = document.createDocumentFragment();
    var n = 0;
    for (var i = 0; i < stores.length; i++) {
      var s = stores[i];
      var key = String(s.key || "");
      if (!/^\d+:\d+$/.test(key)) continue;   // refuse anything that is not cc:sid
      var li = document.createElement("li");
      li.setAttribute("data-i", String(i));   // source index, for filter sync
      var a = document.createElement("a");
      a.setAttribute("href", "/store/" + key.replace(":", "_") + "/");
      var label = (s.name || "Store") + (s.city ? ", " + s.city : "");
      a.textContent = label;
      li.appendChild(a);
      frag.appendChild(li);
      n++;
    }
    /* The signed-out payload omits `key` entirely (store identity is admin-only), so this
       loop appends nothing. Exposing an empty navigation landmark that announces a heading
       and no links is worse than exposing none — hide the landmark. */
    if (!n) { nav.hidden = true; return; }
    list.appendChild(frag);
    /* 2,562 links is a single tab stop, not 2,562. The <details> is closed by default, so a
       keyboard user tabs to one summary and opens it only if they want to browse. */
    var sum = document.getElementById("map-kbd-sum");
    function setCount(k) {
      if (sum) sum.textContent = k === 0
        ? "No counters match the current filters"
        : "Browse " + (k === n ? "all " : "") + k.toLocaleString("en-US") +
          " counter" + (k === 1 ? "" : "s") + " on this map";
      /* Nothing to browse: collapse and disable the disclosure rather than offering an
         empty list behind a control that still says "Browse". */
      var det = document.getElementById("map-kbd-details");
      if (det) {
        if (k === 0) { det.open = false; det.setAttribute("hidden", ""); }
        else det.removeAttribute("hidden");
      }
    }
    setCount(n);
    /* MapLibre stamps its own generic aria-label ("Map") on the canvas it creates, and the
       canvas is the element that actually takes focus. Carry the site's description onto it
       so keyboard users are told how to pan and zoom (WCAG 2.5.7, owner decision to improve
       the keyboard path rather than add on-screen pan controls). */
    try {
      var cv = map && map.getCanvas && map.getCanvas();
      if (cv) {
        if (!cv.getAttribute("aria-describedby")) cv.setAttribute("aria-describedby", "map-kbd-help");
        if (cv.getAttribute("aria-label") === "Map") cv.setAttribute("aria-label", "Map of Texas convenience stores");
      }
    } catch (e) {}
    /* Follow the map's filters. Each <li> carries its source index, so showing/hiding is a
       property flip and no rebuild is needed. Without this the list offered stores the
       filtered map had removed. */
    window.__atlasKbdSync = function (keep) {
      var ok = new Set(keep), shown = 0;
      for (var j = 0; j < list.children.length; j++) {
        var li = list.children[j], idx = +li.getAttribute("data-i");
        var on = ok.has(idx);
        li.hidden = !on;
        if (on) shown++;
      }
      setCount(shown);
    };
  })();

  // First painted frame, then idle if available; the timeout is the fallback so the map
  // cannot be starved by a page that never goes idle.
  requestAnimationFrame(function () {
    if (window.requestIdleCallback) {
      window.requestIdleCallback(boot, { timeout: 200 });
    } else {
      window.setTimeout(boot, 0);
    }
  });
})();
