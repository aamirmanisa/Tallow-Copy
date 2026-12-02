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
        // Fuel appears in the cell ONLY on days the pump feed actually answered for.
        // The pump feed is batched and does not cover every day the till does, so an
        // absent reading is rendered as absent (no node at all), never as 0 gal — the
        // same rule the forecourt table applies. A measured zero is a real reading and
        // is printed, distinguished by .cal-nofuel not applying. Mixing the two reads
        // as "the pumps sold nothing", which the data cannot support.
        var hasFuel = rec.gallons !== null && rec.gallons !== undefined;
        var fuelTxt = "";
        if (hasFuel) {
          // No "parti…" suffix in the cell: at 320px the suffix is what pushed the
          // figure past the column and ellipsised it to "0 gal parti…". The partial
          // state is not lost — it stays in the aria-label/title below, and the
          // forecourt table marks the same day with a "part day" tag.
          fuelTxt = (rec.gallons === 0 ? "0 gal" : gal(rec.gallons));
        } else {
          cls += " cal-nofuel";
        }
        var label = iso + ", gross ex-lottery " + money(rec.gross) +
                    (hasFuel ? ", fuel " + fuelTxt + (rec.partial ? " (part day)" : "")
                             : ", fuel not measured");
        html += '<button type="button" class="' + cls + '" data-date="' + iso + '"' +
                  ' aria-label="' + esc(label) + '" title="' + esc(label) + '">' +
                  '<span class="cal-d">' + d + "</span>" +
                  '<span class="cal-v">' + money(rec.gross) + "</span>" +
                  (hasFuel ? '<span class="cal-g">' + esc(fuelTxt) + "</span>" : "") +
                "</button>";
      } else {
        html += '<span class="cal-cell cal-off"><span class="cal-d">' + d +
                '</span><span class="cal-v">—</span></span>';
      }
    }
    grid.innerHTML = html;

    document.getElementById("cal-prev").disabled = (cursor <= minMonth);
    document.getElementById("cal-next").disabled = (cursor >= maxMonth);
    if (typeof syncMonthHead === "function") syncMonthHead();
    applyCap();
  }

  // ---- height cap + "More" ------------------------------------------------
  // NOT applied to the calendar. A month grid is 7 columns x at most 6 rows (a 31-day
  // month starting on the last weekday), so it measures ~426-614px and can never reach
  // a 14-row cap — a cap on this grid would be dead code that never fires. The tall,
  // genuinely list-like block on the store page is the forecourt table (21 measured
  // days, ~684px), so that is what the "More" control expands. See forecourt-more.js.
  var shell = grid.closest(".cal-shell");

  // Keep the cap hook for the case where a future month does exceed the viewport, but
  // base it on the VIEWPORT, not an arbitrary row count: a month taller than the
  // screen is the only real reason to clip a calendar.
  function applyCap() {
    if (!shell || !grid) return;
    shell.classList.remove("cal-clipped");
  }

  document.getElementById("cal-prev").addEventListener("click", function () {
    cursor = shiftMonth(cursor, -1); render();
  });
  document.getElementById("cal-next").addEventListener("click", function () {
    cursor = shiftMonth(cursor, 1); render();
  });

  // ---- month head --------------------------------------------------------
  // The three figures above the grid belong to the month the grid is showing, so they
  // are re-rendered every time the month changes, not once at load.
  //
  // The figure is SUMMED ON THE SERVER (Rust `month-summary`, over the same ledger rows
  // the cells come from). It is deliberately not re-added here from the day records:
  // month totals that a browser recomputes from a different rounding path is exactly how
  // a headline ends up disagreeing with the parts printed under it. The client's only
  // job is to show what the server returned, and to say "not measured" rather than 0.
  //
  // The opening month arrives embedded in the page so the first paint needs no request;
  // any other month is fetched once and cached for the life of the page.
  var monthCache = {};
  var monthPending = {};

  (function () {
    var el = document.getElementById("cal-month-data");
    if (!el) return;
    try {
      var d = JSON.parse(el.textContent || "{}");
      if (d && d.month && d.summary) monthCache[d.month] = d.summary;
    } catch (e) { /* the fetch below covers it */ }
  })();

  function setStat(vEl, sEl, value, sub, off) {
    if (!vEl) return;
    vEl.textContent = value;
    if (sEl) sEl.textContent = sub || "";
    var stat = vEl.parentNode;
    if (stat) {
      if (off) stat.classList.add("cal-stat-off");
      else stat.classList.remove("cal-stat-off");
    }
  }

  function plural(n, one, many) {
    return n === 1 ? one : many;
  }

  function paintMonth(m, s) {
    var vSales = document.getElementById("cm-sales");
    var vFuel = document.getElementById("cm-fuel");
    var vGal = document.getElementById("cm-gal");
    var sSales = document.getElementById("cm-sales-sub");
    var sFuel = document.getElementById("cm-fuel-sub");
    var sGal = document.getElementById("cm-gal-sub");
    if (!s || s.unavailable) {
      // An unreadable month is stated as unreadable. A 0 here would claim the store took
      // nothing that month, which is a different and false statement.
      setStat(vSales, sSales, "unavailable", "the ledger could not be read", true);
      setStat(vFuel, sFuel, "unavailable", "", true);
      setStat(vGal, sGal, "unavailable", "", true);
      return;
    }
    var dim = new Date(Date.UTC(parseInt(m.slice(0, 4), 10), parseInt(m.slice(5, 7), 10), 0))
      .getUTCDate();

    if (s.sales_days) {
      setStat(vSales, sSales, money2(s.sales),
        "ex-lottery · " + s.sales_days + " of " + dim + " " + plural(dim, "day", "days")
          + " with a till reading", false);
    } else {
      setStat(vSales, sSales, "not measured",
        s.no_till_days ? "no till reading this month" : "no data this month", true);
    }

    if (s.fuel_days) {
      setStat(vFuel, sFuel, money2(s.fuel_dollars),
        s.fuel_days + " " + plural(s.fuel_days, "day", "days") + " read at the pumps", false);
      setStat(vGal, sGal,
        Number(s.fuel_gallons).toLocaleString("en-US", { maximumFractionDigits: 1 }) + " gal",
        s.fuel_first === s.fuel_last ? "measured " + s.fuel_first
                                     : s.fuel_first + " – " + s.fuel_last, false);
    } else {
      // The pump feed is collected in batches: a month it never answered for has no
      // volume, which is not a measured zero.
      setStat(vFuel, sFuel, "not collected", "no pump reading this month", true);
      setStat(vGal, sGal, "not collected", "", true);
    }
  }

  function loadMonth(m) {
    if (monthCache[m]) { paintMonth(m, monthCache[m]); return; }
    // Say "loading", not a blank: an empty value slot reads as "no data" for the second
    // the request takes, which is a false statement about a month that has data.
    if (monthPending[m]) return;
    var vSales = document.getElementById("cm-sales");
    var sSales = document.getElementById("cm-sales-sub");
    if (vSales) { vSales.textContent = "…"; }
    if (sSales) { sSales.textContent = ""; }
    monthPending[m] = true;
    fetch("/store-month/" + encodeURIComponent(key.cc) + "/" +
          encodeURIComponent(key.sid) + "/" + encodeURIComponent(m),
          { headers: { "Accept": "application/json" } })
      .then(function (r) { return r.json().catch(function () { return { unavailable: true }; }); })
      .then(function (s) {
        monthPending[m] = false;
        // Only cache a result that can be trusted to stay true for the page's lifetime:
        // a 503 is an outage, and serving it from cache would outlive the outage.
        if (s && !s.unavailable) monthCache[m] = s;
        if (m === cursor) paintMonth(m, s);
      })
      .catch(function () {
        monthPending[m] = false;
        if (m === cursor) paintMonth(m, { unavailable: true });
      });
  }

  function syncMonthHead() { loadMonth(cursor); }

  // ---- modal -------------------------------------------------------------
  var modal = document.getElementById("day-modal");
  var dmTitle = document.getElementById("dm-title");
  var dmBody = document.getElementById("dm-body");
  var lastFocus = null;

  function closeModal() {
    modal.hidden = true;
    document.body.classList.remove("dm-open");
    /* Un-inert whatever openDay() made inert (WCAG 2.4.3). */
    var was = document.querySelectorAll('[data-dm-inert]');
    for (var i = 0; i < was.length; i++) {
      was[i].removeAttribute('inert');
      was[i].removeAttribute('data-dm-inert');
    }
    if (lastFocus) lastFocus.focus();
  }

  /* aria-modal="true" promises the rest of the page is unavailable while this dialog is open.
     It was not: the background stayed in the tab order for AT virtual cursors, so a screen
     reader could wander out of a modal it was told was modal (WCAG 2.4.3). Make every sibling
     of the dialog inert while it is open, and tag what we touched so closeModal() restores
     exactly that. No visual change. */
  function inertBackground() {
    if (!('inert' in HTMLElement.prototype)) return;   // older engines: leave as-is
    var body = document.body;
    for (var i = 0; i < body.children.length; i++) {
      var n = body.children[i];
      if (n === modal || n.contains(modal)) continue;
      if (n.getAttribute('data-dm-inert')) continue;
      n.setAttribute('inert', '');
      n.setAttribute('data-dm-inert', '1');
    }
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
    inertBackground();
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
})();

/* ---------------------------------------------------------------- back control
   Street View was removed site-wide (owner 2026-12-01). The store tile now carries only the
   outbound Maps deep links, so the fullscreen controller, the on-demand Google Maps loader and
   their data-* hooks are gone — no third-party script is fetched by this page at all.
   The back control is unrelated to either and stays. CSP is script-src 'self', so this is an
   external file with data-* hooks only; an inline onclick would be dropped by the browser. */
(function () {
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
    body.innerHTML = '<tr class="fx-empty-row"><td colspan="5" class="fx-empty">' +
      "No pump readings have been collected for this store.</td></tr>";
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
  // Escapes for text interpolated into innerHTML. Local to this block on purpose: the
  // forecourt renders independently of the calendar, so it must not depend on a helper
  // defined inside the calendar's scope — that coupling is exactly what left this table
  // blank on stores with no daily ledger.
  function esc(s) {
    return String(s === null || s === undefined ? "" : s)
      .replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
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
    // data-month lets the monthly digest filter these rows without re-rendering them.
    return "<tr data-month=\"" + String(r.date).slice(0, 7) + "\"" +
      (r.partial ? ' class="fx-partial"' : "") + ">" +
      '<td class="fx-d">' + esc(dateLabel(r.date)) +
        (r.partial ? ' <span class="fx-now">part day</span>' : "") + "</td>" +
      '<td class="num' + (zero ? " fx-zero" : "") + '" data-label="Gallons">' + gallons(r.gallons) + "</td>" +
      '<td class="num" data-label="Fuel revenue">' + cash(r.revenue) + "</td>" +
      '<td class="num" data-label="Price / gal">' + ppg(r.ppg) + "</td>" +
      '<td class="num" data-label="Peak hour">' + hour(r.peak_hour) + "</td>" +
      "</tr>";
  }).join("");

  // ---- monthly digest ---------------------------------------------------
  // The section leads with one row per month, not one row per day: a daily list grows by
  // a row every day forever (33 rows now, 365 by next December), while a monthly digest
  // grows by a row every thirty days and stays readable for years. Selecting a month
  // reveals that month's days underneath — so the detail is always available, but the
  // default view is bounded by the number of months, not the number of days.
  var months = (d && d.months) || [];
  var mbody = document.getElementById("fx-month-body");
  var dayWrap = document.getElementById("fx-day-wrap");
  var dayCap = document.getElementById("fx-day-cap");
  var moreFoot = document.getElementById("fx-more-foot");
  var moreBtn = document.getElementById("fx-more-btn");
  var live = document.getElementById("fx-live");

  function monthLabel(mk) {
    // "2026-12" -> "December 2026". Built from parts: new Date("2026-12") is UTC and can
    // render as the previous month west of Greenwich.
    var p = String(mk).split("-");
    var dd = new Date(Date.UTC(+p[0], +p[1] - 1, 1));
    return dd.toLocaleDateString("en-GB",
      { month: "long", year: "numeric", timeZone: "UTC" });
  }

  if (mbody && months.length) {
    mbody.innerHTML = months.map(function (m) {
      // The month name alone does not say the control opens a list, so the accessible
      // name carries both the action and the day count it will reveal.
      var _lbl = monthLabel(m.month) +
        (m.partial ? ", part month" : "") +
        ". Show " + m.days + " measured day" + (m.days === 1 ? "" : "s") + ".";
      return "<tr data-month=\"" + m.month + "\">" +
        '<td class="fx-m">' +
          '<button type="button" class="fx-mbtn" data-month-open="' + m.month + '"' +
            ' aria-expanded="false" aria-controls="fx-day-wrap"' +
            ' aria-label="' + _lbl.replace(/"/g, "&quot;") + '">' +
            monthLabel(m.month) +
            (m.partial ? ' <span class="fx-now">part month</span>' : "") +
          "</button></td>" +
        '<td class="num" data-label="Gallons">' + gallons(m.gallons) + "</td>" +
        '<td class="num" data-label="Fuel revenue">' + cash(m.revenue) + "</td>" +
        '<td class="num" data-label="Price / gal">' + ppg(m.ppg) + "</td>" +
        '<td class="num" data-label="Days">' + m.days + "</td>" +
        "</tr>";
    }).join("");

    // Days render once, newest-first; selecting a month filters them.
    // A month is capped at DAY_CAP rows so a 31-day month cannot push the rest of
    // the page down the screen; the remainder stays one press away.
    var DAY_CAP = 10;
    var dayCapShown = 0;      // how many of the selected month's days are on screen

    function showDays(mk, opener) {
      var sel = mk;
      var all = Array.prototype.slice.call(body.querySelectorAll("tr"));
      var n = 0;
      all.forEach(function (tr) {
        var keep = !sel || tr.getAttribute("data-month") === sel;
        // `hidden` alone is not enough: the responsive [data-adaptive] rules set
        // `display: grid` on these rows, which outranks the hidden attribute, so every
        // month looked fully visible. Toggle the property the rule actually sets.
        tr.hidden = !keep;
        if (keep) {
          tr.style.removeProperty("display");
          n++;
        } else {
          tr.style.setProperty("display", "none", "important");
        }
      });
      // Apply the cap on top of the month filter.
      dayCapShown = 0;
      if (sel) {
        var kept = all.filter(function (tr) { return tr.getAttribute("data-month") === sel; });
        kept.forEach(function (tr, i) {
          if (i >= DAY_CAP) tr.style.setProperty("display", "none", "important");
          else dayCapShown++;
        });
      }
      updateMore(sel, n);
      if (dayWrap) dayWrap.hidden = false;
      if (dayCap) {
        dayCap.textContent = sel
          ? "Fuel by measured day — " + monthLabel(sel) + " (" + n + " day" + (n === 1 ? "" : "s") + ")"
          : "Fuel by measured day, most recent first";
      }
      Array.prototype.forEach.call(mbody.querySelectorAll("[data-month-open]"), function (b) {
        b.setAttribute("aria-expanded", b.getAttribute("data-month-open") === sel ? "true" : "false");
      });
      // Bring the revealed days into view under the row the reader just pressed.
      if (sel && dayWrap) {
        try { dayWrap.scrollIntoView({ block: "nearest" }); } catch (e) {}
        announce("Showing " + dayCapShown + " of " + n + " measured day" + (n === 1 ? "" : "s") +
                 " for " + monthLabel(sel) + ".");
      }
    }

    // The "Show all" control lives in the table's own tfoot, so it inherits the
    // table styling rather than introducing a new visual element.
    function updateMore(sel, total) {
      if (!moreFoot || !moreBtn) return;
      var hidden = sel ? total - dayCapShown : 0;
      if (!sel || hidden <= 0) {
        moreFoot.hidden = true;
        moreBtn.textContent = "";
        moreBtn.removeAttribute("data-month-all");
        moreBtn.removeAttribute("aria-label");
        return;
      }
      moreFoot.hidden = false;
      moreBtn.setAttribute("data-month-all", sel);
      moreBtn.textContent = "Show all " + total + " days";
      moreBtn.setAttribute("aria-label",
        "Show all " + total + " measured days for " + monthLabel(sel) +
        ", " + hidden + " more than the " + dayCapShown + " shown");
    }

    if (moreBtn) {
      moreBtn.addEventListener("click", function (ev) {
        ev.preventDefault();
        var mk = moreBtn.getAttribute("data-month-all");
        if (!mk) return;
        Array.prototype.forEach.call(body.querySelectorAll("tr"), function (tr) {
          if (tr.getAttribute("data-month") === mk) tr.style.removeProperty("display");
        });
        dayCapShown = body.querySelectorAll('tr[data-month="' + mk + '"]').length;
        moreFoot.hidden = true;
        // The button just removed itself; without this, focus would sit on a hidden
        // element and the next Tab would start from the top of the page. Hand focus
        // back to the month that opened the list, which is still on screen.
        var opener = mbody.querySelector('[data-month-open="' + mk + '"]');
        if (opener) opener.focus();
        announce("Showing all " + dayCapShown + " measured days for " + monthLabel(mk) + ".");
      });
    }

    // A polite live region: the day list changing is otherwise silent to a screen
    // reader, which would leave "Show all" appearing to do nothing.
    function announce(msg) {
      if (!live) return;
      live.textContent = "";
      // A fresh node forces some readers to re-announce identical text.
      setTimeout(function () { live.textContent = msg; }, 30);
    }

    mbody.addEventListener("click", function (ev) {
      var btn = ev.target.closest("[data-month-open]");
      if (!btn) return;
      ev.preventDefault();
      var mk = btn.getAttribute("data-month-open");
      var already = btn.getAttribute("aria-expanded") === "true";
      if (already) {                      // same month again: collapse the detail away
        showDays(null, btn);
        if (dayWrap) dayWrap.hidden = true;
        btn.setAttribute("aria-expanded", "false");
        return;
      }
      showDays(mk, btn);
    });

    // Escape closes the revealed days and returns focus to the month that opened
    // them, so a keyboard user is never stranded inside the expanded list.
    document.addEventListener("keydown", function (ev) {
      if (ev.key !== "Escape" || !dayWrap || dayWrap.hidden) return;
      var open = mbody.querySelector('[data-month-open][aria-expanded="true"]');
      showDays(null, open);
      dayWrap.hidden = true;
      if (open) { open.setAttribute("aria-expanded", "false"); open.focus(); }
      announce("Day list collapsed.");
    });
  }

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
      " days actually read, not an estimate of the full period. The pump feed is collected " +
      "in batches, so days outside this window have no measurement \u2014 that is not a zero, " +
      "and no figure here is extrapolated to stand in for them.";
  }
})();
