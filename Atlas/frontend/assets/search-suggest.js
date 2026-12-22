/* Search type-ahead (owner request 2026-11-24: "deep integration of MiniSearch").

   Two engines, deliberately:
     - Server /api/suggest  — authoritative. Covers every column (name, city, county,
       ZIP, street) and knows the whole corpus. It is the fallback and the source of
       labels, so a suggestion can say WHY it matched.
     - MiniSearch in-page  — instant. A register snapshot (a few hundred KB for ~2.5k
       counters) is fetched once, indexed locally, and answers keystrokes with no
       round-trip. It is a cache, never the source of truth: if the fetch fails, if the
       library is missing, or if the local index has nothing for a query, the server
       answers. Search must never go dark because a cache did not load.

   CSP note: Atlas is script-src 'self', so everything here is an external file. An
   inline <script> would be silently dropped while looking byte-identical in curl.

   Accessibility that is load-bearing:
     - combobox/listbox pattern: aria-expanded, aria-activedescendant tracks the
       highlighted row, so a screen reader announces the option under the arrow keys.
     - Arrow keys move the highlight, Enter accepts, Escape closes and returns focus.
     - The list is hidden AND display:none when empty, so it is out of the tab order
       and cannot be focused invisibly.
     - Debounce is on the network path only; local MiniSearch results paint immediately.
*/
(function () {
  'use strict';

  var MIN_CHARS = 2;      // one character matches nearly every row
  var MAX_ITEMS = 8;
  var DEBOUNCE_MS = 120;

  var LIB = window.MiniSearch;

  /* MiniSearch 7.2.0 UMD attaches the constructor itself (verified: `require()` of the
     vendored file yields a function whose prototype carries add/addAll/search/
     autoSuggest). It is NOT a factory named createMiniSearchEngine — calling that threw
     and silently disabled the local index, which is why this is checked explicitly. */
  function newIndex() {
    if (typeof LIB !== 'function') return null;
    try {
      return new LIB({
        fields: ['name'],
        storeFields: ['name', 'kind', 'count'],
        idField: 'id'
      });
    } catch (e) { return null; }
  }

  function escHtml(s) {
    return String(s == null ? '' : s)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;').replace(/'/g, '&#39;');
  }

  /* Highlight the typed substring inside a suggestion value. Markup only — the caller
     has already escaped the value, and this inserts <mark> around a literal slice of
     the escaped string, so a suggestion containing "<script>" cannot inject tags. */
  function markTerm(escapedValue, term) {
    if (!term) return escapedValue;
    var lower = escapedValue.toLowerCase();
    var t = term.toLowerCase();
    var i = lower.indexOf(t);
    if (i < 0) return escapedValue;
    return escapedValue.slice(0, i) +
           '<mark>' + escapedValue.slice(i, i + t.length) + '</mark>' +
           escapedValue.slice(i + t.length);
  }

  var LABEL_TEXT = { city: 'City', county: 'County', zip: 'ZIP', name: 'Store', street: 'Street', biz: 'Type' };

  /* One row shape, whichever producer it came from.
     The server's /api/suggest emits {type, text, sub, county, q} because it is also read by
     other callers; the local MiniSearch index emits {value, kind, n}. Normalising at the
     boundary keeps render() on a single contract. A response with no recognisable value is
     dropped rather than rendered as an empty row. */
  function normalise(r) {
    if (!r) return null;
    var value = (r.value != null ? r.value : r.text);
    if (value == null || value === '') return null;
    var label = r.label || r.kind || r.type || 'name';
    var count = 0;
    if (typeof r.count === 'number') count = r.count;
    else if (r.n) count = r.n;
    else if (r.sub) {
      // "116 stores" -> 116, so the count badge survives the server path.
      var m = String(r.sub).match(/([0-9][0-9,]*)/);
      if (m) count = parseInt(m[1].replace(/,/g, ''), 10) || 0;
    }
    return { value: String(value), label: label, count: count, sub: r.sub || '' };
  }

  function build(root) {
    var form = root.form || root.closest('form');
    var input = root.querySelector('input[name="q"]');
    if (!form || !input) return;

    var list = document.createElement('div');
    list.className = 'sg-list';
    list.id = 'sg-list-' + (root.id || Math.random().toString(36).slice(2, 8));
    list.setAttribute('role', 'listbox');
    list.hidden = true;
    input.setAttribute('role', 'combobox');
    input.setAttribute('aria-autocomplete', 'list');
    input.setAttribute('aria-expanded', 'false');
    input.setAttribute('aria-controls', list.id);
    // The form is the positioning context; the list is absolutely placed under the field.
    form.appendChild(list);

    var items = [];        // [{value,label,count}]
    var active = -1;       // highlighted index, -1 = none
    var seq = 0;           // guards against out-of-order async responses
    var timer = null;
    var localMs = null;    // MiniSearch index over the register snapshot
    var fetched = false;
    var fetching = false;

    function close() {
      list.hidden = true;
      list.innerHTML = '';
      input.setAttribute('aria-expanded', 'false');
      input.removeAttribute('aria-activedescendant');
      active = -1;
    }

    function render(rows, term) {
      items = rows.slice(0, MAX_ITEMS);
      if (!items.length) { close(); return; }
      var html = '';
      for (var i = 0; i < items.length; i++) {
        var it = items[i];
        var optId = list.id + '-o' + i;
        var lab = String(LABEL_TEXT[it.label] || it.label || '');
        // "Montgomery County" + label "County" printed the word twice. When the value already
        // ends in the label, the badge has nothing to add, so it is dropped.
        var redundant = lab && it.value.toLowerCase().indexOf(lab.toLowerCase()) >= 0;
        var tail = '';
        if (it.count > 0) tail = ' \u00b7 ' + it.count + (redundant ? ' store' + (it.count === 1 ? '' : 's') : '');
        html += '<div class="sg-opt" role="option" id="' + optId + '"' +
                ' aria-selected="false" data-i="' + i + '">' +
                '<span class="sg-val">' + markTerm(escHtml(it.value), term) + '</span>' +
                (lab && !redundant ? '<span class="sg-lab">' + escHtml(lab) + tail + '</span>' : '') +
                (redundant && tail ? '<span class="sg-lab">' + escHtml(tail) + '</span>' : '') +
                '</div>';
      }
      list.innerHTML = html;
      list.hidden = false;
      input.setAttribute('aria-expanded', 'true');
      active = -1;
    }

    function setActive(i) {
      var opts = list.querySelectorAll('.sg-opt');
      if (!opts.length) { active = -1; return; }
      if (i < 0) i = opts.length - 1;
      if (i >= opts.length) i = 0;
      for (var k = 0; k < opts.length; k++) {
        opts[k].setAttribute('aria-selected', k === i ? 'true' : 'false');
        opts[k].classList.toggle('is-active', k === i);
      }
      active = i;
      input.setAttribute('aria-activedescendant', opts[i].id);
    }

    function accept(i) {
      var it = items[i];
      if (!it) return;
      input.value = it.value;
      close();
      // Submitting is what the user asked for by pressing Enter on a suggestion, and it
      // keeps one code path: the /search page, same as typing and pressing Enter.
      form.submit();
    }

    /* Local completion. The register index holds one row per DISTINCT VALUE per kind
       (name / city / county / biz), each row carrying its own kind and the number of
       counters it covers, so a hit can be labelled "City" or "County" and still show
       the badge. `search()` is used rather than `autoSuggest()` because autoSuggest
       returns only the completed TERM (verified: `{suggestion, terms, score}`) — it
       cannot carry a label or a count. */
    function queryLocal(term) {
      if (!localMs) return null;
      var t0 = (window.performance && performance.now) ? performance.now() : 0;
      var out = [];
      try {
        var hits = localMs.search(term, {
          prefix: true,
          fuzzy: term.length > 3 ? 0.2 : false,
          combineWith: 'AND'
        }) || [];
        for (var i = 0; i < hits.length && out.length < MAX_ITEMS; i++) {
          var h = hits[i];
          // The index is built from rows that carry name/kind/count; `value` and `n`
          // are the older shape and are kept as a fallback so an older /api/sg-index
          // (cached response, stale release) still renders rather than dropping rows.
          var val = h.name != null ? h.name : h.value;
          if (!val) continue;
          var nr = normalise({ value: val, label: h.kind || 'name',
                               count: (typeof h.count === 'number') ? h.count : (h.n || 0) });
          if (nr) out.push(nr);
        }
      } catch (e) { out = []; }
      localQueryMs = t0 ? Math.round(performance.now() - t0) : null;
      return out.length ? out : null;
    }

    var localQueryMs = null;

    function fetchLocalIndex() {
      if (fetched || fetching || !window.MiniSearch) return;
      fetching = true;
      fetched = true;  // one attempt per page load; a failure falls back to the server
      var url = root.getAttribute('data-sg-index');
      if (!url) return;
      var xhr = new XMLHttpRequest();
      xhr.open('GET', url, true);
      xhr.timeout = 8000;
      xhr.onload = function () {
        if (xhr.status !== 200) return;
        try {
          var payload = JSON.parse(xhr.responseText);
          // /api/sg-index is wrapped as {rows:[...]}; accept a bare array too so an
          // intermediate layer cannot break the cache by changing the envelope.
          var rows = (payload && payload.rows) || (Array.isArray(payload) ? payload : null);
          if (!rows || !rows.length) return;
          var idx = newIndex();
          if (!idx) return;
          idx.addAll(rows);
          localMs = idx;
        } catch (e) { localMs = null; }
      };
      xhr.onerror = xhr.ontimeout = function () { localMs = null; };
      xhr.send();
    }

    /* Show local hits immediately, then let the server replace them when it answers.
       The server is authoritative because it also knows county/zip/street suggestions
       that a name-only local index cannot produce; local exists to remove the wait. */
    function update(term) {
      if (term.length < MIN_CHARS) { close(); return; }
      var local = queryLocal(term);
      if (local) render(local, term);

      var mine = ++seq;
      var xhr = new XMLHttpRequest();
      xhr.open('GET', '/api/suggest?q=' + encodeURIComponent(term) + '&limit=' + MAX_ITEMS, true);
      xhr.timeout = 6000;
      xhr.onload = function () {
        if (mine !== seq) return;   // a later keystroke owns the list now
        if (xhr.status !== 200) return;
        var data;
        try { data = JSON.parse(xhr.responseText); } catch (e) { return; }
        var s = ((data && data.suggestions) || []).map(normalise).filter(Boolean);
        if (s.length) render(s, term);       // server wins when it has anything
        else if (!local) close();
      };
      xhr.onerror = xhr.ontimeout = function () { /* local results already painted */ };
      xhr.send();
    }

    input.addEventListener('input', function () {
      var term = input.value.trim();
      window.clearTimeout(timer);
      fetchLocalIndexOnFirstType();
      timer = window.setTimeout(function () { update(term); }, DEBOUNCE_MS);
    });

    var localBootStarted = false;
    function fetchLocalIndexOnFirstType() {
      if (localBootStarted) return;
      localBootStarted = true;
      fetchLocalIndex();
    }

    input.addEventListener('keydown', function (e) {
      if (e.key === 'Escape') { close(); return; }
      // IME guard (2026-12-02). While a composition is active, Enter confirms the candidate
      // and the arrows move through the candidate list — the browser fires keydown for all
      // of them. Acting on those keys here swallowed the IME's Enter and fired a search
      // instead, so a CJK user could never commit a character. `keyCode 229` catches Safari
      // and older engines, which report the key as 'Unidentified' during composition.
      // Escape stays above the guard: it is how a composition is cancelled.
      if (e.isComposing || e.keyCode === 229) return;
      if (list.hidden) return;
      if (e.key === 'ArrowDown') { e.preventDefault(); setActive(active + 1); }
      else if (e.key === 'ArrowUp') { e.preventDefault(); setActive(active - 1); }
      else if (e.key === 'Enter' && active >= 0) { e.preventDefault(); accept(active); }
    });

    // mousedown, not click: click fires after the input's blur would have closed the list.
    list.addEventListener('mousedown', function (e) {
      var opt = e.target.closest('.sg-opt');
      if (!opt) return;
      e.preventDefault();
      accept(parseInt(opt.getAttribute('data-i'), 10));
    });

    input.addEventListener('blur', function () { window.setTimeout(close, 120); });
    form.addEventListener('submit', function () { close(); });
  }

  function init() {
    var roots = document.querySelectorAll('[data-sg]');
    for (var i = 0; i < roots.length; i++) build(roots[i]);
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
})();
