// Atlas — mobile share sheet.
//
// One button in the masthead, one sheet, five actions. Why a sheet rather than
// calling navigator.share() straight from the button:
//   - navigator.share() is absent on desktop Firefox and on insecure origins,
//     and it REJECTS on iOS when called outside a user gesture. A sheet always
//     opens, so the feature exists everywhere and the native path is an option
//     inside it rather than the only path.
//   - Copy is often what someone actually wants, and it must never depend on
//     the share API existing.
//
// No inline handlers (CSP has no 'unsafe-inline'); every listener is attached
// here. All text is set with textContent.
(function () {
  "use strict";

  var openBtn = document.getElementById("share-open");
  var sheet = document.getElementById("share-sheet");
  var scrim = document.getElementById("share-scrim");
  var closeBtn = document.getElementById("share-close");
  var urlEl = document.getElementById("share-url");
  var statusEl = document.getElementById("share-status");
  var copyLbl = document.getElementById("share-copy-lbl");
  if (!openBtn || !sheet || !scrim) return;

  var TITLE = document.title || "Atlas";
  var TEXT = "Atlas — Texas counter register";
  var lastFocus = null;
  var statusTimer = null;

  function pageUrl() {
    // Prefer the canonical form so shares do not carry ?v= cache busters or
    // tracking query noise.
    var link = document.querySelector('link[rel="canonical"]');
    if (link && link.href) return link.href;
    return window.location.origin + window.location.pathname;
  }

  function setStatus(msg, ms) {
    if (!statusEl) return;
    statusEl.textContent = msg;
    statusEl.classList.toggle("is-visible", !!msg);
    if (statusTimer) clearTimeout(statusTimer);
    if (msg && ms) statusTimer = setTimeout(function () { setStatus("", 0); }, ms);
  }


  // The shell elements that sit behind an overlay.
  function bgEls() {
    return Array.prototype.slice.call(
      document.querySelectorAll("header.masthead, main, footer, .strip"));
  }
  function openSheet() {
    lastFocus = document.activeElement;
    urlEl.textContent = pageUrl();
    scrim.hidden = false;
    sheet.classList.add("is-open");
    sheet.setAttribute("aria-hidden", "false");
    openBtn.setAttribute("aria-expanded", "true");
    // Lock the page behind the sheet so a touch-scroll cannot move it.
    document.documentElement.classList.add("share-locked");
    // aria-modal promises the background is inert; nothing enforced it, and 23
    // focusable elements behind the scrim stayed Tab-reachable (measured).
    bgEls().forEach(function (el) { el.setAttribute("inert", ""); });
    // Focus the first option, not the close button: on a phone the sheet is
    // opened to act immediately.
    var first = sheet.querySelector(".share-opt");
    if (first) first.focus();
  }

  function closeSheet() {
    sheet.classList.remove("is-open");
    sheet.setAttribute("aria-hidden", "true");
    scrim.hidden = true;
    openBtn.setAttribute("aria-expanded", "false");
    document.documentElement.classList.remove("share-locked");
    bgEls().forEach(function (el) { el.removeAttribute("inert"); });
    // aria-hidden leaves descendants focusable; [hidden] removes them from the
    // tab order. Without this the sheet's 9 controls were invisible tab stops.
    sheet.hidden = true;
    setStatus("", 0);
    if (lastFocus && lastFocus.focus) lastFocus.focus();
  }

  async function copyLink() {
    var url = pageUrl();
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(url);
      } else {
        // Older iOS Safari and non-secure contexts only expose execCommand.
        var ta = document.createElement("textarea");
        ta.value = url;
        ta.setAttribute("readonly", "");
        ta.className = "share-offscreen";
        document.body.appendChild(ta);
        ta.select();
        ta.setSelectionRange(0, url.length);
        var ok = document.execCommand("copy");
        document.body.removeChild(ta);
        if (!ok) throw new Error("execCommand copy failed");
      }
      setStatus("Link copied", 2200);
      if (copyLbl) copyLbl.textContent = "Copied";
      setTimeout(function () { if (copyLbl) copyLbl.textContent = "Copy link"; }, 2200);
    } catch (err) {
      // Never claim a copy that did not happen: show the URL so it can be
      // selected by hand instead.
      setStatus("Could not copy — select the link above", 4000);
    }
  }

  function shareNative() {
    if (navigator.share) {
      navigator.share({ title: TITLE, text: TEXT, url: pageUrl() })
        .then(function () { closeSheet(); })
        .catch(function (e) {
          // AbortError = the user dismissed the OS sheet. That is not a failure.
          if (e && e.name !== "AbortError") {
            setStatus("Sharing unavailable — copy the link instead", 3500);
          }
        });
      return;
    }
    setStatus("This browser has no share sheet — copy the link instead", 3500);
  }

  function openTarget(kind) {
    var url = encodeURIComponent(pageUrl());
    var t = encodeURIComponent(TEXT + " — " + TITLE);
    var map = {
      whatsapp: "https://wa.me/?text=" + t + "%20" + url,
      sms: "sms:?&body=" + t + "%20" + url,
      email: "mailto:?subject=" + encodeURIComponent(TITLE) + "&body=" + t + "%20" + url
    };
    var href = map[kind];
    if (!href) return;
    window.location.href = href;
    closeSheet();
  }

  openBtn.addEventListener("click", openSheet);
  closeBtn.addEventListener("click", closeSheet);
  scrim.addEventListener("click", closeSheet);

  Array.prototype.forEach.call(sheet.querySelectorAll(".share-opt"), function (btn) {
    btn.addEventListener("click", function () {
      var kind = btn.getAttribute("data-share");
      if (kind === "copy") return copyLink();
      if (kind === "native") return shareNative();
      return openTarget(kind);
    });
  });

  document.addEventListener("keydown", function (e) {
    if (!sheet.classList.contains("is-open")) return;
    if (e.key === "Escape") { e.preventDefault(); closeSheet(); return; }
    if (e.key !== "Tab") return;
    // Keep focus inside the dialog while it is open.
    var f = sheet.querySelectorAll("button, [href], input, select, textarea");
    if (!f.length) return;
    var first = f[0], last = f[f.length - 1];
    if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
  });

  // The button is CSS-hidden above the mobile breakpoint, but if it is ever
  // reachable on desktop it must still work — no width check here.

  // ── concept-01 card ──────────────────────────────────────────────────────
  // The card shows what is being shared and carries an optional message. Send
  // prefers the OS sheet and falls back to copying the link plus the message.
  var msgEl = document.getElementById("share-msg");
  var sendBtn = document.getElementById("share-send");
  var destEl = document.getElementById("share-card-dest");
  var copyTop = document.getElementById("share-copy-top");

  function shareMessage() {
    return msgEl && msgEl.value ? msgEl.value.trim() : "";
  }

  function composition() {
    // A spoken sentence beats "text + url + text + url" concatenation: the
    // reason goes first, then the link, which is how a person would write it.
    var m = shareMessage();
    if (!m) return { title: TITLE, text: TEXT, url: pageUrl() };
    return { title: TITLE, text: m + "\n" + TEXT, url: pageUrl() };
  }

  function fillCard() {
    if (destEl) destEl.textContent = pageUrl();
  }

  // Prime the card from the same click that opens the sheet. Attached as a
  // second listener on the button rather than by replacing openSheet(): the
  // original listener is already bound, and reassigning the function would
  // leave that first binding pointing at the old body.
  if (openBtn) {
    openBtn.addEventListener("click", function () {
      fillCard();
      if (msgEl) msgEl.value = "";
    });
  }

  async function sendLink() {
    var c = composition();
    if (navigator.share) {
      try {
        await navigator.share(c);
        if (msgEl) msgEl.value = "";
        closeSheet();
        return;
      } catch (e) {
        // AbortError is the user dismissing the OS sheet: not a failure, and
        // not a reason to fall through to copying.
        if (e && e.name === "AbortError") return;
      }
    }
    // No share sheet, or it failed for a real reason: copy link + message.
    var payload = c.url + (shareMessage() ? "\n" + shareMessage() : "");
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(payload);
      } else {
        throw new Error("no clipboard");
      }
      setStatus("Link copied — paste it anywhere", 2600);
    } catch (err) {
      setStatus("Could not copy — select the link above", 4000);
    }
  }

  if (sendBtn) sendBtn.addEventListener("click", sendLink);
  if (copyTop) {
    copyTop.addEventListener("click", function () {
      copyLink();
      if (msgEl) msgEl.value = "";
    });
  }

  window.__atlasShare = { open: openSheet, close: closeSheet, copy: copyLink };
})();
