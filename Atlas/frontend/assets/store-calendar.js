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
        '<td class="num' + (zero ? " fx-zero" : "") + '" data-label="Gallons">' + gallons(r.gallons) + "</td>" +
        '<td class="num" data-label="Fuel revenue">' + cash(r.revenue) + "</td>" +
        '<td class="num" data-label="Price / gal">' + ppg(r.ppg) + "</td>" +
        '<td class="num" data-label="Peak hour">' + hour(r.peak_hour) + "</td>" +
        "</tr>";
    }).join("");

    // ---- collapse the forecourt list -------------------------------------
    // 21 measured days is ~684px of rows and the tallest list-like block on the page, so
    // this is the one place a "More" control earns its keep. A month grid cannot be
    // truncated the same way: 7 columns x 6 rows is the calendar's whole structure, so
    // slicing days off it would break the weekday alignment it exists to show.
    (function () {
      var SHOW = 7;
      var wrap = document.getElementById("cal-more-wrap");
      var btn = document.getElementById("cal-more");
      var count = document.getElementById("cal-more-count");
      if (!wrap || !btn) return;
      var trs = Array.prototype.slice.call(body.querySelectorAll("tr"));
      // A store with one "no readings" row has nothing to collapse — hide the control
      // rather than offer a button that expands nothing.
      if (trs.length <= SHOW) { wrap.hidden = true; return; }
      var expanded = false;
      function apply() {
        trs.forEach(function (tr, i) { tr.hidden = !expanded && i >= SHOW; });
        btn.setAttribute("aria-expanded", expanded ? "true" : "false");
        btn.firstChild.nodeValue = expanded ? "Show less" : "More";
        if (count) {
          count.textContent = expanded
            ? ""
            : SHOW + " of " + trs.length + " days";
        }
      }
      btn.addEventListener("click", function () {
        expanded = !expanded;
        apply();
        // Collapsing pushes the button down the page; keep it under the reader's thumb.
        if (!expanded) btn.focus({ preventScroll: true });
      });
      wrap.hidden = false;
      apply();
    })();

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

  /* One place decides what an unavailable panorama looks like, so every failure mode is
     distinguishable from success: the decorative tile returns, the caption says why, and the
     Links (Open in Maps / Directions) stay — they are still the useful action when Google has
     no imagery or the API is unreachable. */
  var sawReady = false, panicTimer = null;
  function failOpen(why) {
    ph.classList.remove('sv-has-pano');
    setNote(why);
    if (panicTimer) { window.clearTimeout(panicTimer); panicTimer = null; }
  }

  /* Google reports its own failures through PanoramaStatus. Anything that is not OK means the
     tile must not keep claiming a live view. */
  function statusText(st) {
    if (st === 'OK') return null;
    if (st === 'ZERO_RESULTS') return 'No imagery here';
    if (st === 'OVER_QUERY_LIMIT') return 'Street view unavailable (quota)';
    if (st === 'REQUEST_DENIED') return 'Street view unavailable (key)';
    if (st === 'UNKNOWN_ERROR') return 'Street view did not load';
    return 'Street view unavailable';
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

    /* Do NOT claim success before the API has said anything. This used to add sv-has-pano and
       write "Live panorama" here, unconditionally, at construction time — so a script that
       never loaded, a blocked key, an exhausted quota and a referrer-denied key all produced
       the exact same tile as a working panorama: a hatch frame, a pin and a confident
       "Live panorama" caption. Only the panorama's own status can promote the tile (audit M6). */
    setNote('Loading street view…');

    panicTimer = window.setTimeout(function () {
      if (!sawReady) failOpen('Street view did not load');
    }, 12000);

    /* Google's panorama control stack is anchored to the pano's bottom-right and is taller
       than the 132px strip, so its top controls (motion tracking, rotate, reset) sit ABOVE
       the visible pano. Clipping the pano (CSS) stops them being clickable, but they stay in
       the tab order: a keyboard user then lands on a control they cannot see (audit H3,
       measured at 1280 — focus stops at y=203..265 while the pano starts at y=306).
       Remove exactly those controls from the tab order, and restore them the moment the tile
       is full screen, where the whole stack is visible. Re-run on resize and on the
       fullscreen event because the stack is rebuilt by Google, not by us. */
    function gatePanoControls() {
      var full = ph.closest('.sv-tile') && ph.closest('.sv-tile').classList.contains('sv-fs-on');
      var box = ph.getBoundingClientRect();
      var nodes = panoEl.querySelectorAll('button, [role="button"], a[href]');
      for (var i = 0; i < nodes.length; i++) {
        var n = nodes[i];
        var b = n.getBoundingClientRect();
        var clipped = !full && b.height > 0 && (b.top < box.top - 1 || b.bottom > box.bottom + 1);
        if (clipped) {
          if (!n.hasAttribute('data-sv-tab')) n.setAttribute('data-sv-tab', n.getAttribute('tabindex') || '');
          n.setAttribute('tabindex', '-1');
        } else if (n.hasAttribute('data-sv-tab')) {
          var prev = n.getAttribute('data-sv-tab');
          if (prev) n.setAttribute('tabindex', prev); else n.removeAttribute('tabindex');
          n.removeAttribute('data-sv-tab');
        }
      }
    }
    gatePanoControls();
    if (window.ResizeObserver) new ResizeObserver(gatePanoControls).observe(panoEl);
    /* Google REPLACES its control nodes after the panorama finishes initialising, so a
       one-shot call at addListener time runs before the stack exists and gates nothing
       (measured: every control still had tabindex=null). Watch the pano subtree so each
       rebuild is re-gated, and run again on the full-screen event. */
    if (window.MutationObserver) {
      new MutationObserver(gatePanoControls)
        .observe(panoEl, { childList: true, subtree: true });
    }
    window.addEventListener('sv-fullscreen-change', function () { setTimeout(gatePanoControls, 80); });
    setTimeout(gatePanoControls, 400);
    setTimeout(gatePanoControls, 1500);

    panorama.addListener('status_changed', function () {
      /* Every status Google reports goes through statusText(). Previously only ZERO_RESULTS
         was handled, so a blocked script, an exhausted quota and a referrer-denied key all
         failed silently and left "Live panorama" above an empty box (audit M6). */
      var st = panorama.getStatus();
      if (st === 'OK') {
        sawReady = true;
        if (panicTimer) { window.clearTimeout(panicTimer); panicTimer = null; }
        ph.classList.add('sv-has-pano');
        setNote('Live panorama');
        return;
      }
      failOpen(statusText(st) || 'Street view unavailable');
    });
    /* The first status may already be settled before the listener attaches. */
    if (typeof panorama.getStatus === 'function') {
      var initial = panorama.getStatus();
      if (initial && initial !== 'OK') failOpen(statusText(initial) || 'Street view unavailable');
    }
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
    /* A blocked request (CSP, tracker blocker, corporate proxy, offline) fires here and used
       to leave loading=false with no visible change at all: the tile kept its confident
       caption over a decorative hatch frame (audit M6). Say what happened instead; the
       Open in Maps / Directions links in the caption remain the working action. */
    s.onerror = function () {
      loading = false;
      setNote('Street view did not load');
      ph.classList.remove('sv-has-pano');
    };
    window.__atlasSvBoot = function () { loading = false; boot(); };
    document.head.appendChild(s);
  }

  /* Loaded on demand (owner decision 2026-11-28, audit C1). The Maps JS + Street View stack
     is ~428 KB in ten requests, and the tile sits ABOVE the fold on 119 of 120 stores
     measured, so a visibility gate would fire immediately and save nothing. Instead the
     stack is fetched when the visitor actually engages with the panorama — pressing
     "Full screen" or clicking the tile — so a passive reader pays 0 bytes. Everything
     below the trigger is the unchanged, guarded load() path: a blocked or failed request
     still leaves the placeholder intact and says so. */
  var armed = false;
  function requestLoad() {
    if (armed || panorama || loading) return;
    armed = true;
    load();
  }
  /* Trigger: the tile's own click handler lives in a different IIFE and cannot be reached
     from here, so bind on this scope's elements instead. `ph` is the placeholder that
     receives the click, and it is also where "Full screen" bubbles to. */
  function fireOn(ev) {
    if (!ev || !ev.target) return;
    if (ev.target.closest && (ev.target.closest('[data-sv-fullscreen]') || ev.target.closest('.sv-ph') || ev.target.closest('#sv-ph'))) {
      requestLoad();
    }
  }
  if (ph) {
    ph.addEventListener('click', fireOn);
    /* focusin only — NOT pointerenter. Hover is not intent: the tile sits above the fold on
       119/120 stores, so merely moving the cursor toward the masthead crosses it and would
       load the full ~428 KB Maps stack for a reader who never asked for a panorama. Click
       and keyboard focus are deliberate; hover is not. Measured 2026-11-28: a plain
       mouse-move across the tile fired all 13 requests. */
    ph.addEventListener('focusin', requestLoad);
  }
  /* The Full screen button sits beside the placeholder, not inside it, so bind it directly.
     Keyboard parity comes free: it is a real <button>, so Enter/Space fire click. */
  var fsBtn = document.querySelector('[data-sv-fullscreen]');
  if (fsBtn) fsBtn.addEventListener('click', requestLoad);

})();
})();
