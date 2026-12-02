/* Lazy loader for minisearch.js (2026-12-02).

   Measured on the homepage: minisearch.js was the slowest resource on the page at
   1,116 ms, still in flight after LCP, and every visitor paid it whether or not they
   ever used search. This file is tiny and deferred; it pulls the 86 KB library only
   when the reader actually touches a search door.

   Safety: search-suggest.js guards every use with `!window.MiniSearch` and answers
   from the server until the library arrives, so a failed or slow load degrades to
   exactly the pre-existing behaviour rather than breaking search. The loader is
   idempotent — repeated focus/pointer events append at most one script.

   Exposed as a separate file rather than an inline <script> because the site CSP is
   `script-src 'self'` with no 'unsafe-inline', so an inline block is dropped silently.
*/
(function () {
  "use strict";

  /* The URL lives on our own <script> tag (data-ms-src) so the version hash is
     substituted by the template and this file needs no build step. */
  var SELF = document.currentScript ||
             document.querySelector('script[src*="minisearch-loader.js"]');
  var SRC = SELF && SELF.getAttribute("data-ms-src");
  var started = false;

  if (!SRC) return;

  function load() {
    if (started || window.MiniSearch) return;
    started = true;
    var s = document.createElement("script");
    s.src = SRC;
    s.async = true;
    s.defer = true;
    s.onerror = function () { started = false; };  /* allow one retry on a real failure */
    document.head.appendChild(s);
  }

  window.loadMiniSearch = load;

  var SEL = 'form[data-sg], .mob-search-form, input[name="q"]';

  function maybe(ev) {
    var t = ev.target;
    if (t && t.closest && t.closest(SEL)) load();
  }

  ["focusin", "pointerdown", "keydown"].forEach(function (ev) {
    document.addEventListener(ev, maybe, { passive: true, capture: true });
  });
})();
