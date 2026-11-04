/* Atlas store page — sales calendar + day breakdown modal.
   Loaded as a separate same-origin file because the site CSP is
   script-src 'self' (no inline scripts). Data arrives as
   <script type="application/json"> and is read via textContent. */
(function () {
  "use strict";

  var grid = document.getElementById("cal-grid");
  var titleEl = document.getElementById("cal-title");
  if (!grid || !titleEl) return;

  var dataEl = document.getElementById("cal-data");
  var keyEl = document.getElementById("cal-key");
  var payload = { available: false, days: [] };
  var key = { cc: "" };

  try { payload = JSON.parse(dataEl.textContent || "{}"); } catch (e) { payload = { available: false, days: [] }; }
  try { key = JSON.parse(keyEl.textContent || "{}"); } catch (e) { key = { cc: "" }; }

  var days = (payload.days || []);
  if (!days.length) {
    grid.innerHTML = '<p class="cal-empty note">No daily data has been extracted for this store yet.</p>';
    titleEl.textContent = "No data";
    return;
  }

  // When the ledger read fails, the server serves the last good day-list rather than a
  // blank grid. Say so: old figures passed off as current would be worse than the outage.
  if (payload.stale) {
    var existing = document.getElementById("cal-stale");
    if (existing && existing.parentNode) existing.parentNode.removeChild(existing);
    var warn = document.createElement("p");
    warn.id = "cal-stale";
    warn.className = "cal-stale note";
    warn.setAttribute("role", "status");
    warn.textContent = "Showing the last figures fetched before the ledger became "
      + "unreadable" + (payload.stale_age_s ? " (" + Math.round(payload.stale_age_s / 60)
      + " min ago)" : "") + ".";
    grid.parentNode.insertBefore(warn, grid);
  }

  // index: "YYYY-MM-DD" -> day record
  var byDate = {};
  days.forEach(function (d) { byDate[d.date] = d; });

  var dates = days.map(function (d) { return d.date; }).sort();
  var minMonth = dates[0].slice(0, 7);
  var maxMonth = dates[dates.length - 1].slice(0, 7);

  // Open on the newest month that actually carries money. The newest date can be a partial
  // day with fuel but no till reading, and landing the reader on a month of dashes reads as
  // "the data is gone" when 304 of 305 days are populated (caught 2026-11-01).
  var withMoney = days.filter(function (d) { return d.gross !== null && d.gross !== undefined; });
  var cursor = (withMoney.length
    ? withMoney.map(function (d) { return d.date; }).sort().pop()
    : dates[dates.length - 1]).slice(0, 7);

  var MONTHS = ["January","February","March","April","May","June",
                "July","August","September","October","November","December"];

  function money(v) {
    if (v === null || v === undefined) return "—";
    return "$" + Number(v).toLocaleString("en-US", { maximumFractionDigits: 0 });
  }
  function money2(v) {
    if (v === null || v === undefined) return "—";
    return "$" + Number(v).toLocaleString("en-US",
      { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  }
  function gal(v) {
    if (v === null || v === undefined) return null;
    return Number(v).toLocaleString("en-US", { maximumFractionDigits: 0 }) + " gal";
  }

  function shiftMonth(m, delta) {
    var y = parseInt(m.slice(0, 4), 10);
    var mo = parseInt(m.slice(5, 7), 10) - 1 + delta;
    y += Math.floor(mo / 12);
    mo = ((mo % 12) + 12) % 12;
    return y + "-" + String(mo + 1).padStart(2, "0");
  }

  function render() {
    var y = parseInt(cursor.slice(0, 4), 10);
    var mo = parseInt(cursor.slice(5, 7), 10);
    titleEl.textContent = MONTHS[mo - 1] + " " + y;

    var first = new Date(Date.UTC(y, mo - 1, 1));
    var startDow = (first.getUTCDay() + 6) % 7;          // Monday = 0
    var daysInMonth = new Date(Date.UTC(y, mo, 0)).getUTCDate();

    var html = "";
    for (var i = 0; i < startDow; i++) html += '<span class="cal-cell cal-pad"></span>';

    for (var d = 1; d <= daysInMonth; d++) {
      var iso = cursor + "-" + String(d).padStart(2, "0");
      // dates are strings from SQLite; compare directly, never via Date parsing
      var rec = byDate[iso] || null;
      if (rec) {
        var cls = "cal-cell cal-on";
        // Fuel is deliberately absent from the cell: the pump feed does not cover every day the
        // till does, so a per-cell gallon figure mixed measured days with unmeasured ones. The
        // forecourt section below lists only days that were actually read.
        var label = iso + ", gross ex-lottery " + money(rec.gross);
        html += '<button type="button" class="' + cls + '" data-date="' + iso + '"' +
                  ' aria-label="' + esc(label) + '" title="' + esc(label) + '">' +
                  '<span class="cal-d">' + d + "</span>" +
                  '<span class="cal-v">' + money(rec.gross) + "</span>" +
                "</button>";
      } else {
        html += '<span class="cal-cell cal-off"><span class="cal-d">' + d +
                '</span><span class="cal-v">—</span></span>';
      }
    }
    grid.innerHTML = html;

    document.getElementById("cal-prev").disabled = (cursor <= minMonth);
    document.getElementById("cal-next").disabled = (cursor >= maxMonth);
  }

  document.getElementById("cal-prev").addEventListener("click", function () {
    cursor = shiftMonth(cursor, -1); render();
  });
  document.getElementById("cal-next").addEventListener("click", function () {
    cursor = shiftMonth(cursor, 1); render();
  });

  // ---- modal -------------------------------------------------------------
  var modal = document.getElementById("day-modal");
  var dmTitle = document.getElementById("dm-title");
  var dmBody = document.getElementById("dm-body");
  var lastFocus = null;

  function closeModal() {
    modal.hidden = true;
    document.body.classList.remove("dm-open");
    if (lastFocus) lastFocus.focus();
  }

  function esc(s) {
    return String(s === null || s === undefined ? "" : s)
      .replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function pct(v) {
    if (v === null || v === undefined) return "—";
    return (Number(v) * (Math.abs(Number(v)) <= 1.5 ? 100 : 1)).toFixed(1) + "%";
  }

  function drawDay(rec, label) {
    dmTitle.textContent = label;

    var hasFuel = rec.gallons !== null && rec.gallons !== undefined;
    var rows = (rec.departments || []).map(function (d) {
      return "<tr" + (d.lottery ? ' class="dm-lot"' : "") + ">" +
        "<td>" + esc(d.name) + (d.lottery ? ' <span class="dm-tag">lottery</span>' : "") + "</td>" +
        "<td class=\"num\">" + money2(d.sales) + "</td>" +
        "<td class=\"num\">" + money2(d.gp) + "</td>" +
        "<td class=\"num\">" + pct(d.gp_pct) + "</td>" +
        "<td class=\"num\">" + (d.units === null || d.units === undefined ? "—" : Number(d.units).toLocaleString("en-US")) + "</td>" +
        "</tr>";
    }).join("");

    var html =
      '<div class="dm-stats">' +
        '<div class="dm-stat"><span class="dm-k">Gross ex-lottery</span><span class="dm-v">' + money2(rec.gross_ex_lottery) + "</span></div>" +
        '<div class="dm-stat"><span class="dm-k">Gross profit</span><span class="dm-v">' + money2(rec.gp_ex_lottery) + "</span></div>" +
        '<div class="dm-stat"><span class="dm-k">Lottery &amp; scratch</span><span class="dm-v">' + money2(rec.lottery_sales) + "</span></div>" +
        '<div class="dm-stat"><span class="dm-k">Reported total</span><span class="dm-v">' + money2(rec.gross_total) + "</span></div>" +
        // A measured reading (including a real 0) shows its number. No reading is stated
        // plainly as not collected - never a 0, which would read as "the pumps took nothing".
        (hasFuel
          ? '<div class="dm-stat"><span class="dm-k">Fuel volume</span><span class="dm-v">' + gal(rec.gallons) + "</span></div>" +
            '<div class="dm-stat"><span class="dm-k">Fuel revenue</span><span class="dm-v">' +
              (rec.fuel_revenue === null || rec.fuel_revenue === undefined ? "—" : money2(rec.fuel_revenue)) + "</span></div>"
          : '<div class="dm-stat dm-stat-off"><span class="dm-k">Fuel volume</span><span class="dm-v">not collected</span></div>' +
            '<div class="dm-stat dm-stat-off"><span class="dm-k">Fuel revenue</span><span class="dm-v">not collected</span></div>') +
      "</div>";

    html += '<h4 class="dm-h">Departments</h4><div class="dm-tw"><table class="dm-table">' +
            "<thead><tr><th scope=\"col\">Department</th><th scope=\"col\" class=\"num\">Sales</th>" +
            "<th scope=\"col\" class=\"num\">GP</th><th scope=\"col\" class=\"num\">GP %</th>" +
            "<th scope=\"col\" class=\"num\">Units</th></tr></thead><tbody>" +
            (rows || '<tr><td colspan="5">No department detail for this day.</td></tr>') +
            "</tbody></table></div>";

    html += '<p class="note">Lottery is listed as its own department and is excluded from the ' +
            "gross ex-lottery figure above. Department names are the operator's own, kept verbatim.</p>";

    dmBody.innerHTML = html;
  }

  function openDay(iso) {
    var rec = byDate[iso];
    if (!rec) return;
    lastFocus = document.activeElement;
    modal.hidden = false;
    document.body.classList.add("dm-open");
    dmTitle.textContent = iso;
    dmBody.innerHTML = '<p class="note">Loading…</p>';
    modal.querySelector(".dm-close").focus();

    fetch("/store-day/" + encodeURIComponent(key.cc) + "/" +
          encodeURIComponent(key.sid) + "/" + encodeURIComponent(iso),
          { headers: { "Accept": "application/json" } })
      .then(function (r) { return r.ok ? r.json() : Promise.reject(r.status); })
      .then(function (full) { drawDay(full, iso); })
      .catch(function () {
        // fall back to the data already embedded in the page
        drawDay({ gross_ex_lottery: rec.gross, gp_ex_lottery: rec.gp,
                  lottery_sales: rec.lottery, gross_total: rec.total,
                  gallons: rec.gallons, fuel_revenue: rec.fuel_rev, departments: [] }, iso);
      });
  }

  grid.addEventListener("click", function (ev) {
    var btn = ev.target.closest(".cal-on");
    if (btn && btn.dataset.date) openDay(btn.dataset.date);
  });

  modal.addEventListener("click", function (ev) {
    if (ev.target.hasAttribute("data-close")) closeModal();
  });

  document.addEventListener("keydown", function (ev) {
    if (ev.key === "Escape" && !modal.hidden) closeModal();
    if (modal.hidden) return;
    // keep focus inside the dialog
    if (ev.key === "Tab") {
      var f = modal.querySelectorAll("button, [href], input, select, textarea, [tabindex]:not([tabindex='-1'])");
      if (!f.length) return;
      var first = f[0], last = f[f.length - 1];
      if (ev.shiftKey && document.activeElement === first) { ev.preventDefault(); last.focus(); }
      else if (!ev.shiftKey && document.activeElement === last) { ev.preventDefault(); first.focus(); }
    }
  });

  render();
  // ---- Forecourt ---------------------------------------------------------
  // Fuel left the calendar because the pump feed is collected in batches: only the days it
  // actually answered for exist in the payload. This table lists exactly those days, so the
  // reader can see both the figures and the coverage instead of inferring either from a
  // calendar cell that may hold a measured number or a blank.
  (function () {
    var el = document.getElementById("fx-data");
    var body = document.getElementById("fx-body");
    if (!el || !body) return;
    var d;
    try { d = JSON.parse(el.textContent); } catch (e) { return; }
    var rows = (d && d.rows) || [];
    var tot = document.getElementById("fx-totals");
    var cov = document.getElementById("fx-cov");
    var note = document.getElementById("fx-note");

    if (!rows.length) {
      // No reading at all is a different statement from "the pumps sold nothing".
      body.innerHTML = '<tr><td colspan="5" class="fx-empty">No pump readings have been ' +
        "collected for this store.</td></tr>";
      if (tot) tot.textContent = "No readings";
      if (note) note.textContent = "";
      return;
    }

    function gallons(v) {
      if (v === null || v === undefined) return "\u2014";
      return Number(v).toLocaleString("en-US", { maximumFractionDigits: 0 }) + " gal";
    }
    function cash(v) {
      if (v === null || v === undefined) return "\u2014";
      return "$" + Number(v).toLocaleString("en-US",
        { minimumFractionDigits: 2, maximumFractionDigits: 2 });
    }
    function ppg(v) {
      if (v === null || v === undefined) return "\u2014";
      return "$" + Number(v).toFixed(3);
    }
    function hour(v) {
      if (v === null || v === undefined) return "\u2014";
      var h = Number(v), suffix = h < 12 ? "am" : "pm", h12 = h % 12;
      if (h12 === 0) h12 = 12;
      return h12 + ":00 " + suffix;
    }
    function dateLabel(iso) {
      // Build from parts: new Date("2026-11-03") is parsed as UTC midnight and can
      // display as the previous day west of Greenwich.
      var p = iso.split("-");
      var dd = new Date(Date.UTC(+p[0], +p[1] - 1, +p[2]));
      return dd.toLocaleDateString("en-GB",
        { weekday: "short", day: "2-digit", month: "short", year: "numeric", timeZone: "UTC" });
    }

    body.innerHTML = rows.map(function (r) {
      var zero = r.gallons === 0;
      return "<tr" + (r.partial ? ' class="fx-partial"' : "") + ">" +
        '<td class="fx-d">' + esc(dateLabel(r.date)) +
          (r.partial ? ' <span class="fx-now">part day</span>' : "") + "</td>" +
        '<td class="num' + (zero ? " fx-zero" : "") + '">' + gallons(r.gallons) + "</td>" +
        '<td class="num">' + cash(r.revenue) + "</td>" +
        '<td class="num">' + ppg(r.ppg) + "</td>" +
        '<td class="num">' + hour(r.peak_hour) + "</td>" +
        "</tr>";
    }).join("");

    if (tot) {
      tot.innerHTML =
        '<div class="fx-stat"><span class="fx-k">Gallons measured</span>' +
          '<span class="fx-v">' + gallons(d.total_gallons) + "</span></div>" +
        '<div class="fx-stat"><span class="fx-k">Fuel revenue</span>' +
          '<span class="fx-v">' + cash(d.total_revenue) + "</span></div>" +
        '<div class="fx-stat"><span class="fx-k">Days measured</span>' +
          '<span class="fx-v">' + d.measured_days + "</span></div>";
    }
    if (cov) {
      var span = d.first === d.last ? dateLabel(d.first)
                                   : dateLabel(d.first) + " \u2013 " + dateLabel(d.last);
      cov.textContent = "Covers " + span + "." + (rows.some(function (r) { return r.partial; })
        ? " Today is a part day; its volume is not a full day's." : "");
    }
    if (note) {
      note.textContent = "Totals are over the " + d.measured_days +
        " days actually read, not an estimate of the full month. The pump feed is collected " +
        "in batches, so days outside this window have no measurement \u2014 that is not a zero, " +
        "and no figure here is extrapolated to stand in for them.";
    }
  })();

/* ---------------------------------------------------------------- caption height (audit 20261104)
   The Periods caption is a table-caption sized by the intrinsically wide table (699px) instead of
   the scroll window (339px at 375px viewport), so its right half was unreachable. CSS takes it out
   of flow and pins it to the .tw edges; that leaves the need to reserve its height so the header row
   does not slide under it. Height is measured rather than guessed because it changes with width
   (one line at 1024px, two at 320px) and with font loading. ResizeObserver keeps it correct when a
   phone rotates or the URL bar collapses and changes the viewport. */
(function () {
  function syncCaptions() {
    var wraps = document.querySelectorAll('.tw');
    for (var i = 0; i < wraps.length; i++) {
      var w = wraps[i];
      var cap = w.querySelector(':scope > table > caption');
      if (!cap) { w.style.removeProperty('--cap-h'); continue; }
      var h = Math.ceil(cap.getBoundingClientRect().height);
      if (h > 0) w.style.setProperty('--cap-h', h + 'px');
    }
  }
  function start() {
    syncCaptions();
    if (typeof ResizeObserver === 'function') {
      var ro = new ResizeObserver(function () { syncCaptions(); });
      var caps = document.querySelectorAll('.tw > table > caption');
      for (var i = 0; i < caps.length; i++) ro.observe(caps[i]);
    }
    if (document.fonts && document.fonts.ready) document.fonts.ready.then(syncCaptions).catch(function () {});
    window.addEventListener('resize', syncCaptions);
    window.addEventListener('orientationchange', syncCaptions);
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start);
  else start();
})();

/* ---------------------------------------------------------------- street view + back control
   CSP is style-src 'self'/script-src 'self', so this is an external file and the elements carry
   data-* hooks only — an inline onclick would be silently dropped by the browser. */
(function () {
  var tile = document.getElementById('sv-tile');

  function setFull(on) {
    if (!tile) return;
    tile.classList.toggle('sv-fs-on', on);
    document.body.classList.toggle('sv-locked', on);
    var btn = tile.querySelector('[data-sv-fullscreen]');
    if (btn) {
      btn.setAttribute('aria-label', on ? 'Exit full screen street view' : 'Show street view full screen');
      var t = btn.querySelector('.sv-fs-t');
      if (t) t.textContent = on ? 'Close' : 'Full screen';
    }
  }

  if (tile) {
    tile.addEventListener('click', function (ev) {
      var btn = ev.target.closest('[data-sv-fullscreen]');
      if (btn) { ev.preventDefault(); setFull(!tile.classList.contains('sv-fs-on')); return; }
      var min = ev.target.closest('[data-sv-minimise]');
      if (min) { ev.preventDefault(); setFull(false); return; }
      // clicking the dark placeholder while full screen exits, and so does the backdrop
      if (tile.classList.contains('sv-fs-on') && ev.target.classList.contains('sv-ph')) setFull(false);
    });
    document.addEventListener('keydown', function (ev) {
      if (ev.key === 'Escape' && tile.classList.contains('sv-fs-on')) { setFull(false); }
    });
  }

  var back = document.querySelector('[data-back]');
  if (back) {
    back.addEventListener('click', function () {
      // The owner asked for history.back(): return to wherever the user came from. A store page
      // opened directly (no history entry) would leave the site, so fall back to the register.
      if (window.history.length > 1 && document.referrer !== '') {
        window.history.back();
      } else {
        window.location.href = '/stores/';
      }
    });
  }
})();

/* ---------------------------------------------------------------- Google Street View panorama
   Loaded from assets/ (script-src 'self'), never inline, so the CSP needs no unsafe-inline.
   The Maps API is pulled in on demand and only when the page actually carries coordinates,
   so a store with no geocode — or a deployment with no key — costs nothing and renders the
   existing placeholder. */
(function () {
  var ph = document.getElementById('sv-ph');
  if (!ph) return;
  var lat = ph.getAttribute('data-sv-lat'), lon = ph.getAttribute('data-sv-lon');
  if (!lat || !lon) return;
  var panoEl = document.getElementById('sv-pano');
  if (!panoEl) return;

  var key = document.documentElement.getAttribute('data-gmaps-key') || '';
  if (!key) return;                       /* server had no key: keep placeholder */

  var panorama = null, loading = false;

  function resize() {
    if (panorama && google.maps.event) google.maps.event.trigger(panorama, 'resize');
  }

  /* Bearing from the panorama camera position to the store, so the view faces the building
     rather than true north. Returns null when the two points coincide: the store was
     geocoded from the pano itself, so there is no independent direction to derive and 0
     (the API default) is as honest as any answer. */
  function bearingToStore(panoLatLng) {
    if (!panoLatLng) return null;
    var plat = panoLatLng.lat(), plng = panoLatLng.lng();
    var slat = parseFloat(lat), slng = parseFloat(lon);
    if (!isFinite(plat) || !isFinite(plng) || !isFinite(slat) || !isFinite(slng)) return null;
    /* ~0.1 m: below this the bearing is float noise, not a direction. */
    if (Math.abs(plat - slat) < 1e-6 && Math.abs(plng - slng) < 1e-6) return null;
    var rad = Math.PI / 180;
    var dLng = (slng - plng) * rad;
    var y = Math.sin(dLng) * Math.cos(slat * rad);
    var x = Math.cos(plat * rad) * Math.sin(slat * rad) -
            Math.sin(plat * rad) * Math.cos(slat * rad) * Math.cos(dLng);
    var deg = Math.atan2(y, x) / rad;
    return (deg + 360) % 360;
  }

  /* The caption is the only place the page states whether imagery is present, so
     every state goes through one function. The server renders a neutral value; this
     replaces it the moment the API tells us something definite. */
  function setNote(text) {
    var el = document.querySelector('.sv-tile .sv-n');
    if (el && el.textContent !== text) el.textContent = text;
  }

  function boot() {
    var startHeading = 0;
    panorama = new google.maps.StreetViewPanorama(panoEl, {
      position: { lat: parseFloat(lat), lng: parseFloat(lon) },
      pov: { heading: startHeading, pitch: 0 },
      zoom: 1,
      addressControl: false,
      fullscreenControl: false,
      motionTracking: false,
      showRoadLabels: true,
      imageDateControl: false,
      panControl: true,
      zoomControl: true,
      linksControl: true
    });
    /* Aim at the store once the pano's own camera position is known. Done with a separate
       getPanorama call because StreetViewPanorama does not expose the camera location of
       the pano it settled on. Failure here is non-fatal: the view stays at heading 0. */
    if (google.maps.StreetViewService) {
      new google.maps.StreetViewService().getPanorama(
        { location: { lat: parseFloat(lat), lng: parseFloat(lon) }, radius: 50 }, 
        function (data, status) {
          if (status !== 'OK' || !data || !data.location || !data.location.latLng) return;
          var h = bearingToStore(data.location.latLng);
          if (h === null) return;
          try { panorama.setPov({ heading: h, pitch: 0 }); } catch (e) {}
        });
    }

    ph.classList.add('sv-has-pano');
    setNote('Live panorama');
    panorama.addListener('status_changed', function () {
      /* ZERO_RESULTS means no published imagery at this point — fall back visibly rather than
         showing an empty dark box that looks like a failed load. The caption must fall back
         with it: leaving "Live panorama" above a static placeholder tells the reader the
         opposite of the truth, which is worse than an empty box because it is confident. */
      if (panorama.getStatus() === 'ZERO_RESULTS') {
        ph.classList.remove('sv-has-pano');
        setNote('No imagery here');
      }
    });
    /* The tile changes size when it enters full screen; the pano is a separate canvas and does
       not inherit that automatically. */
    if (window.ResizeObserver) new ResizeObserver(resize).observe(ph);
    window.addEventListener('sv-fullscreen-change', function () { setTimeout(resize, 60); });
  }

  function load() {
    if (panorama || loading) return;
    loading = true;
    var s = document.createElement('script');
    s.src = 'https://maps.googleapis.com/maps/api/js?key=' + encodeURIComponent(key) +
            '&v=weekly&loading=async&callback=__atlasSvBoot';
    s.async = true;
    s.onerror = function () { loading = false; };
    window.__atlasSvBoot = function () { loading = false; boot(); };
    document.head.appendChild(s);
  }

  /* Owner chose "load immediately". Everything is still guarded so a failure leaves the
     placeholder intact instead of a blank tile. */
  if ('requestIdleCallback' in window) requestIdleCallback(load, { timeout: 1500 });
  else setTimeout(load, 300);

})();
})();
