/* Navigation feedback for the filter form (2026-12-03).

   Measured problem: every filter change on /stores/ is a full page load that costs
   0.35-0.80 s at the edge (origin itself answers in 41-46 ms; the rest is network).
   During that time the page gives no feedback at all, so a slow network reads as a
   broken control and people click Apply repeatedly.

   This does not make navigation faster - it makes it honest. On submit it marks the
   form busy, shows a progress bar, and disables the button, so the wait is visible and
   double-submits stop. The browser's own history/navigation handling is untouched.

   No design change: the bar and button states reuse existing tokens and the button's
   own geometry. Nothing here runs unless a filter form is submitted.
*/
(function () {
  "use strict";

  var form = document.querySelector("form.stores-filter");
  if (!form) return;

  var btn = form.querySelector('button[type="submit"]');
  var bar;

  function start() {
    if (form.dataset.busy === "1") return false;

    /* A second click while a navigation is in flight would queue another full load. */
    if (btn) {
      btn.dataset.oldLabel = btn.textContent;
      btn.disabled = true;
      btn.textContent = "Loading…";
    }

    form.dataset.busy = "1";
    form.setAttribute("aria-busy", "true");

    /* Progress bar: fixed to the top edge, clay token, no layout impact. */
    if (!bar) {
      bar = document.createElement("div");
      bar.className = "atlas-navbar";
      bar.setAttribute("role", "progressbar");
      bar.setAttribute("aria-hidden", "true");
      document.body.appendChild(bar);
    }
    bar.classList.add("is-on");
    return true;
  }

  form.addEventListener("submit", function () {
    /* Defer one frame so the submit is never blocked by our own work. */
    setTimeout(start, 0);
  });

  /* Back/forward cache: if the page is restored mid-flight, undo the busy state so the
     form is usable again instead of staying disabled forever. */
  window.addEventListener("pageshow", function (e) {
    if (!e.persisted) return;
    form.dataset.busy = "";
    form.removeAttribute("aria-busy");
    if (bar) bar.classList.remove("is-on");
    if (btn) {
      btn.disabled = false;
      if (btn.dataset.oldLabel) btn.textContent = btn.dataset.oldLabel;
    }
  });
})();
