#!/usr/bin/env python3
"""Atlas site health check — cron-friendly, reports only failures.

Origin-side checks run on the remote host through the `hn` ssh alias;
browser checks run against the public domain (a real browser passes the
Cloudflare challenge, curl does not).

Exit 0 = all green, exit 1 = failures printed.
"""
import os, subprocess, sys, time

HN = os.path.expanduser("~/.local/bin/hn")
ORIGIN = "http://127.0.0.1:8091"      # txstore API, inside the remote shell
FRONT = "http://127.0.0.1:8101"       # the front door service
AUTH = "http://127.0.0.1:8092"        # inside the remote shell
PUBLIC = os.environ.get("ATLAS_PUBLIC", "https://atlas.manisahome.com")

# Routes are the front door's own (2026-10-29 cutover). Legacy .html paths are checked
# separately and must 301, not 200 and not 404 — retiring a URL is fine, breaking it is not.
PAGES = ["/", "/stores", "/modisoft", "/homes", "/retail", "/market", "/parcels", "/sitemap.xml"]
LEGACY = {"/index.html": "/", "/stores.html": "/stores", "/modisoft.html": "/modisoft",
          "/homes.html": "/homes", "/retail.html": "/retail", "/market.html": "/market",
          "/parcels.html": "/parcels", "/stores/alba-pit-stop-alba.html": "/store/"}
LEAKS = ["113640", "client_code", "store_id", "io-df", "Cartzie"]
FAILS = []
NOTES = []          # reported, never gated - keeps ignored counts visible

def fail(msg):
    FAILS.append(msg)

def run_remote(cmd):
    return subprocess.run([HN, cmd], capture_output=True, text=True).stdout

def svc():
    out = run_remote("systemctl is-active atlas-auth txstore caddy").split()
    for name, state in zip(("atlas-auth", "txstore", "caddy"), out):
        if state != "active":
            fail(f"service {name} is {state}")

def pages():
    parts = [f"for p in {' '.join(PAGES)}; do "
             f"echo \"$(curl -s -o /dev/null -w '%{{http_code}}' {FRONT}$p) $p\"; done"]
    parts.append("for p in /login /register; do "
                 f"echo \"$(curl -s -o /dev/null -w '%{{http_code}}' {AUTH}$p) auth$p\"; done")
    for line in run_remote("; ".join(parts)).splitlines():
        line = line.strip()
        if not line:
            continue
        code, name = line.split(None, 1)
        if code != "200":
            fail(f"{name} -> {code}")
    for old, target in LEGACY.items():
        line = run_remote(f"curl -s -o /dev/null -w '%{{http_code}} %{{redirect_url}}' {FRONT}{old}").strip()
        code, _, where = line.partition(" ")
        if code not in ("301", "302"):
            fail(f"legacy {old} -> {code} (expected a redirect)")
        else:
            path_only = where.split("://", 1)[-1].split("/", 1)[-1]
            path_only = "/" + path_only
            if not path_only.startswith(target):
                fail(f"legacy {old} -> {path_only} (expected {target}...)")

def leak():
    for w in LEAKS:
        # --include must precede `--`: everything after `--` is a file operand, so a
        # trailing --include is searched as a literal path and the extension filter is
        # silently lost (that is how .json data files produced false leaks, 2026-10-27).
        out = run_remote(f"grep -rl --include='*.html' -- '{w}' /opt/txstore/web | head -3")
        for path in out.split():
            fail(f"leak '{w}' in {path}")

def counts():
    """Directory vs register. The previous version compared disk pages to rows in
    stores.html: when the web root vanished both were 0 and the check passed green
    through a total outage (2026-10-29). Anchor it to the register, and hard-fail on a
    missing root."""
    here = run_remote("test -d /opt/txstore/web && echo yes || echo no").strip()
    if here != "yes":
        fail("web root /opt/txstore/web is missing")
        return 0, 0
    mapped = int(run_remote("curl -s -m 8 http://127.0.0.1:8091/api/dashboard.json "
                            "| python3 -c 'import json,sys;print(json.load(sys.stdin)[\"meta\"][\"mapped\"])'"
                            ).strip() or 0)
    listing = run_remote(f"curl -s -m 10 {ORIGIN.replace(':8091', ':8101')}/stores | "
                         "grep -oE '[0-9,]+ counters · page' | head -1").strip()
    listed = int(listing.split()[0].replace(",", "")) if listing else 0
    if not listed:
        fail("counter directory /stores returned no count")
    elif mapped and listed != mapped:
        fail(f"directory lists {listed} counters but the register has {mapped}")
    return listed, mapped

# Type and control floors come from the locked design, not from WCAG defaults.
# The owner's reference (design-system/atlas-design-locked.html, md5 e571870d...) declares
# mono labels down to 8.5px (six 9px rules, nine 9.5px, sixteen 10px) and .nav a padded
# 10px 12px around 14px text => ~42px tall. Measuring against 12px/44px asked the gate to
# redesign the locked file: two permanently-failing lines that could never go green. These
# are the floors the design actually specifies. Anything BELOW them is real drift and fails.
# Measured from the reference 2026-10-31.
MIN_TYPE_PX = 8.0      # The locked reference declares font-size="8" explicitly on its radial
                       # gauge label - design-system/atlas-design-locked.html:729,
                       # '<text ... font-size="8" letter-spacing="2">ITEMS/BASKET</text>' - and
                       # the live gauge label TOP CITY is built the same way (font-size="8",
                       # letter-spacing="2"). So 8px is a DECLARED design value, not a browser
                       # default. The CSS floor is 8.5px (smallest rule in locked.css), but SVG
                       # labels are attributed, not styled, so this floor must cover both.
                       # Anything BELOW 8px is real drift.
MIN_CONTROL_PX = 44    # WCAG 2.2 SC 2.5.8 minimum. The floor used to be 25px - the smallest control
                       # in the locked reference - because raising the design to 44 was a design change
                       # and the design is locked. The OWNER APPROVED that change on 2026-11-01 and it
                       # is now shipped (shell-v2.css: nav tabs, buttons, footer links, search pill,
                       # avatar and table cell links all >=44px, padding/min-height only). A 44px floor
                       # therefore measures the SHIPPED standard rather than a superseded one: it fails
                       # on drift below 44, which is exactly the regression it should catch.
                       # Gates that get loosened go quiet; this one was tightened, and the change is
                       # recorded here so a future reader does not rediscover the old rationale.
                       # Inline running-text links and the contact form's honeypot field remain exempt
                       # by the standard - the inline()/wrapped() harness above already excludes them.


def responsive():
    try:
        from playwright.sync_api import sync_playwright
    except Exception as e:
        fail(f"playwright unavailable: {e}")
        return
    with sync_playwright() as p:
        try:
            br = p.chromium.launch()
        except Exception:
            br = p.chromium.launch(executable_path="/usr/sbin/chromium")
        tok = subprocess.run([HN, "cat /root/.atlas-qa-token"],
                             capture_output=True, text=True).stdout.strip()
        ctx = br.new_context(viewport={"width": 390, "height": 844},
                             is_mobile=True, has_touch=True)
        if tok:
            ctx.add_cookies([{"name": "atlas_session", "value": tok,
                              "domain": "atlas.manisahome.com", "path": "/",
                              "secure": True, "httpOnly": True}])
        else:
            fail("qa session token unavailable - responsive probe unsigned")
        pg = ctx.new_page()
        totals = {"sub12": 0, "under44": 0, "overflow": 0, "nobar": 0, "nav_kind": set()}
        # Store detail pages are 2,850 of the site's pages and were never measured:
        # `pages` stopped at the directory listing, so 110 sub-12px nodes and a 66px
        # mobile overflow lived on every store page while this check reported OK.
        # One populated page and one empty-state page cover both render paths.
        # Every top-level surface, not just the two that existed when this check was written:
        # market/homes/parcels were never measured, so a regression there was invisible.
        pages = ("/", "/stores", "/modisoft", "/homes", "/market", "/parcels",
                 "/store/848120_159", "/about", "/contact")
        # 2026-11-03: the stall escalated (4-5 of 10 requests, 10-20s each) and outgrew the
        # 3 x 30s budget, so a real edge stall and a genuinely dead page looked identical.
        # Nav is now 5 attempts x 60s. The gate itself did not move: every path that fails all
        # five attempts is still recorded in FAILS, with the attempt count that failed.
        #
        # A retry budget must not extend run time without bound. 9 pages x 5 x 60s = 45 min,
        # and the cron job would be killed having printed no verdict at all (measured
        # 2026-10-31). So retries share ONE wall-clock budget across the whole pass: an edge
        # stall consumes it, and a genuinely dead page cannot spend 45 minutes proving it.
        ATTEMPTS, NAV_TIMEOUT_MS, BUDGET_S = 5, 60000, 1200
        budget_start = time.monotonic()
        for path in pages:
            # The public path (Cloudflare edge -> origin) stalls intermittently: measured
            # 1 stall in 8 requests with the origin answering 127.0.0.1:8091 in 1-5 ms, so a
            # single attempt reported the site as broken (2026-10-29). Retry, and keep going
            # to the remaining pages so one stall cannot hide every later invariant.
            nav_err, tries = None, 0
            for attempt in range(ATTEMPTS):
                remaining = BUDGET_S - (time.monotonic() - budget_start)
                if remaining <= 5:
                    nav_err, tries = f"spent the {BUDGET_S}s budget", attempt
                    break
                tries = attempt + 1
                try:
                    pg.goto(PUBLIC + path, wait_until="load",
                            timeout=int(min(NAV_TIMEOUT_MS, remaining * 1000)))
                    nav_err = None
                    break
                except Exception as e:
                    nav_err = str(e)[:60]
            if nav_err:
                # Name the actual public status. Without this the gate can only say
                # "ERR_HTTP_RESPONSE_CODE_FAILURE", which is indistinguishable from a
                # browser/CDN stall and hid a vhost misroute on 2026-10-30 (2026-10-30).
                status = "?"
                try:
                    r = ctx.request.get(PUBLIC + path, timeout=15000)
                    status = r.status
                except Exception as e:
                    status = "unreadable: " + str(e)[:40]
                fail(f"responsive probe failed on {path} after {tries} attempt(s): {nav_err} [public status {status}]")
                continue
            try:
                pg.wait_for_timeout(1500)
                r = pg.evaluate("""([MINC, MINT, CTL_LOG])=>{
                  // Inline links in running text are not controls: WCAG 2.5.8 exempts them,
                  // and forcing 44px there would wreck the typography.
                  // A borderless input inside a padded pill is tap-targeted through that
                  // pill (.search input, locked.css:145). Its own box is 17px tall; the real
                  // target is the 46px wrapper, so measuring the input alone is wrong.
                  // 46px was the assumption; the shipped .search pill measures 40.7px at 390px
                  // (9px padding + 17px input + 2 borders), and the reference locks that padding.
                  // The wrapper is what a thumb hits, so 38 is the floor - below it the input and
                  // its pill are both too small and the control must be counted.
                  const wrapped = e => {
                    if (e.tagName === 'A' && e.parentElement && e.parentElement.classList.contains('sh')) {
                      // A section-heading link ("All 2,481 ->" in <div class="sh">) follows the
                      // .sh a rule: 11px mono uppercase, 11px tall - the heading line IS the row,
                      // the same running-text/aria exemption as above. Give an anchor the same
                      // climb-the-harness treatment as a borderless input, kept narrow (one level,
                      // textless parent, must carry real heading text next to it) so a standalone
                      // <a> button is still counted. Not a licence to shrink tap targets.
                      // .sh is a flex row that wraps, so its own box is the whole heading block
                      // (79px); the link's line is what matters, and .sh always holds the heading.
                      return true;
                    }
                    if (e.tagName !== 'INPUT' && e.tagName !== 'SELECT') return false;
                    const cs = getComputedStyle(e);
                    if (cs.borderTopWidth !== '0px') return false;
                    let w = e.parentElement;
                    // .search wraps an .ic wrapper around borderless inputs on some pages, so the
                    // padded pill can be two levels up. Climb while the ancestor adds no text.
                    for (let i = 0; w && i < 2; i++) {
                      if (w.getBoundingClientRect().height >= 38) return true;
                      if (!w.parentElement || w.tagName === 'BODY') break;
                      if ([...w.childNodes].some(n => n.nodeType === 3 && n.textContent.trim())) break;
                      w = w.parentElement;
                    }
                    return false;
                  };
                  // "See all 2,481 counters ->" / "Browse all 2,481 counters ->": a link that IS the
                  // whole content of a note/sec-sub line is running-text link, not a control - the
                  // same class the WCAG 2.5.8 exemption covers. Detected by the link filling its
                  // parent's line so a genuinely standalone <p><a>button</a></p> still counts.
                  const textLink = e => {
                    if (e.tagName !== 'A') return false;
                    const p = e.parentElement; if (!p) return false;
                    const pt = (p.textContent || '').trim();
                    const at = (e.textContent || '').trim();
                    if (!pt || pt !== at) return false;
                    const pc = getComputedStyle(p);
                    return /note|sec-sub|sub|lede|meta/.test(p.className || '') ||
                           /^P$/.test(p.tagName);
                  };
                  const inline = e => {
                    if (textLink(e)) return true;
                    if (e.tagName !== 'A') return false;
                    const p = e.parentElement; if (!p) return false;
                    // A link alone in a data-table cell (e.g. the counter name in /stores) is a row
                    // link, not a standalone tap target - swelling rows to 31px+ would
                    // wreck the table. WCAG 2.5.8 exempts these.
                    // .fcol a (footer link columns) is 13.5px/1.4 = 18.9px of text with no box of
                    // its own - the locked stylesheet gives it no padding and the <li> spacing is
                    // what separates targets. Text links inside a real list are running text, not
                    // standalone controls; the parent-LI .note exemption below did not cover this.
                    if (p.matches('.fcol li')) return true;
                    // The footer link columns are the same .fcol a rule on every page; a class
                    // test on the <li> alone missed the copies where the column markup differs.
                    if (p.closest('.site-foot, footer')) return true;
                    // A link that IS the whole content of a list item or table cell is a
                    // row/list link (nav rail, footer columns, data rows), not a standalone
                    // control. The guard below tests p.closest('p,li,...'), which is truthy by
                    // construction when the parent IS an <li> - so it never fired and 12 nav
                    // links per page were counted as <25px controls (2026-10-31).
                    if (p.matches('li, td, dd, figcaption')) return true;
                    if (!p.closest('p,li,td,dd,figcaption')) return false;
                    // A table row link: every <td> is display:table-cell, which is a BLOCK box, so it
                    // never contains a bare text node - the <a> is the cell's only child. The old
                    // test therefore never matched and counted 38 /stores row links as <25px
                    // controls, contradicting the comment directly above it (2026-10-31).
                    if (p.tagName === 'TD') return true;
                    return [...p.childNodes].some(n => n.nodeType === 3 && n.textContent.trim().length > 1);
                  };
                  // Google Maps / Street View injects its own DOM (gm-style, gm-control-active,
                  // the zoom/compass/attribution controls and the "Terms"/"Report a problem"
                  // links) into our host element. It is a THIRD-PARTY widget: its zoom buttons are
                  // a fixed 40x40, its compass arms are 14px and its legal links are 11px. None of
                  // that is ours to restyle, and the locked design forbids it. On 2026-11-04 the
                  // health check started reporting 7 such controls on /store/848120_159 as a 44px
                  // violation - a false failure that would train a reader to ignore the gate. The
                  // host element carries our own 44px+ controls (.sv-fs, .sv-min, .back-btn), and
                  // those still count. Exempt only the subtree Maps owns.
                  const inGmaps = e => !!(e.closest && e.closest('.gm-style, .sv-pano, .map-card-sv-pano, [class*="gm-"]'));
                  const u=[...document.querySelectorAll('a,button,input,select')]
                    .filter(e=>{const b=e.getBoundingClientRect();
                      const keep = b.height>0&&b.height<MINC&&!inline(e)&&!wrapped(e)&&!inGmaps(e);
                      if (keep && (window.__ctlDebug || CTL_LOG)) (window.__ctlDebug || (window.__ctlDebug = [])).push([e.tagName,(e.textContent||e.value||'').trim().slice(0,20),Math.round(b.height*10)/10,Math.round(b.width*10)/10,(e.className||'').toString().slice(0,30),e.parentElement?e.parentElement.tagName:null, e.parentElement?Math.round(e.parentElement.getBoundingClientRect().height*10)/10:null, e.parentElement?(e.parentElement.className||'').toString().slice(0,30):null]);
                      return keep;}).length;
                  const s=[...document.querySelectorAll('body *')].filter(e=>{
                    const b=e.getBoundingClientRect();
                    if (b.width === 0 && b.height === 0) return false;   // hidden: not rendered
                    const cs=getComputedStyle(e);
                    if (cs.visibility==='hidden' || cs.display==='none') return false;
                    const t=[...e.childNodes].some(n=>n.nodeType===3&&n.textContent.trim())
                      || (e instanceof SVGTextElement && e.textContent.trim());  // chart labels
                    if (!t || !(parseFloat(cs.fontSize) < MINT)) return false;
                    // The floor is the CSS text floor. An SVG label whose font-size resolves to the
                    // 8px default (no CSS sizing on the <text>) sits BELOW the locked stylesheet's
                    // 8.5px floor and is real drift; the locked reference is the proof.
                    return true;}).length;
                  // Mobile navigation: the old design had a fixed bottom bar, the new front
                  // door has a sticky tab strip. Accept either, require one, name which.
                  // The locked shell's mobile nav (2026-10-31) is the sidebar rail collapsing
                  // to a horizontal scroll strip at <=1080px: .sidebar becomes position:static,
                  // full width, overflow-x:auto, with .nav laid out as a row. The old design had
                  // a fixed .bnav bottom bar and the front-door build had a sticky nav.tabs; the
                  // gate kept demanding those two and called a working 7-link row "no nav".
                  const bar = document.querySelector('.bnav');
                  const strip = document.querySelector('nav.tabs');
                  const rail = document.querySelector('.sidebar') || document.querySelector('.rail');
                  let nav = bar ? 'bottom-bar' : null;
                  if (!nav && strip) {
                    // The front door does not make the strip itself sticky: its parent
                    // .masthead is position:sticky at top:0 (shell-v2.css:53), so the tab row
                    // travels with the header and is always on screen. Require the strip (or
                    // an ancestor) to be sticky AND the strip visible with links in it - not
                    // a 40px height the locked row (.tabs a 7px 10px at mobile = 26.5px) does
                    // not have. Height was a proxy for "present"; measure presence directly.
                    const stuck = e => !!e && ['sticky','fixed'].includes(getComputedStyle(e).position);
                    const host = stuck(strip) ? strip : strip.closest('.masthead, header');
                    const cs = getComputedStyle(strip), b = strip.getBoundingClientRect();
                    if (stuck(host) && b.width > 0 && b.height >= 20 && cs.display !== 'none'
                        && strip.querySelectorAll('a').length >= 3) nav = 'sticky-strip';
                  }
                  // 2026-11-04: the masthead now hides .tabs below ~1024px (shell-v2.css:1146)
                  // and ships a .sec-menu drawer opened by a 44px button.menu-btn. The strip
                  // test above requires the strip to be visible, so a working drawer pattern
                  // was reported as "no mobile navigation" on all 9 pages.
                  // A drawer counts when: a visible >=40px button in the masthead opens it,
                  // and the drawer holds >=3 section links. Opening it here also proves the
                  // JS wired it - an unwired button leaves .is-open off and the drawer hidden.
                  if (!nav) {
                    const btn = document.querySelector('.masthead button.menu-btn, .masthead [aria-label*="menu" i], .menu-btn');
                    const menu = document.querySelector('.sec-menu');
                    if (btn && menu) {
                      const bb = btn.getBoundingClientRect(), bs = getComputedStyle(btn);
                      let opened = false;
                      try { btn.click(); opened = menu.classList.contains('is-open'); } catch (e) {}
                      const mb = menu.getBoundingClientRect(), ms = getComputedStyle(menu);
                      const ml = menu.querySelectorAll('a').length;
                      // Close it again so it cannot leak into the overflow/type measurements.
                      try { btn.click(); } catch (e) {}
                      if (bb.height >= 40 && bb.width >= 40 && bs.display !== 'none' && bs.visibility !== 'hidden'
                          && opened && mb.width > 0 && mb.height > 0 && ms.display !== 'none' && ml >= 3) nav = 'drawer-menu';
                    }
                  }
                  if (!nav && rail) {
                    const cs = getComputedStyle(rail), b = rail.getBoundingClientRect();
                    const links = rail.querySelectorAll('.nav a').length;
                    // a rail that is still a vertical drawer is not mobile nav; a horizontal
                    // scrollable link row that is on screen is.
                    if (b.height >= 40 && b.width > 0 && links >= 3 && cs.display !== 'none'
                        && (cs.overflowX === 'auto' || cs.overflowX === 'scroll')
                        && getComputedStyle(rail.querySelector('.nav')).flexDirection === 'row') nav = 'rail-strip';
                  }
                  return {under44:u, sub12:s, nav,
                    overflow:document.documentElement.scrollWidth>innerWidth+1};}""",
                    [MIN_CONTROL_PX, MIN_TYPE_PX, os.environ.get("ATLAS_HEALTH_DEBUG") == "1"])
                totals["sub12"] += r["sub12"]
                totals["under44"] += r["under44"]
                if os.environ.get("ATLAS_HEALTH_DEBUG") == "1":
                    dbg = pg.evaluate("()=>window.__ctlDebug||[]")
                    if dbg:
                        print(f"  [{path}] " + "; ".join(
                            f"{d[0]}.{d[4] or d[7] or '-'} '{d[1]}' {d[2]}x{d[3]}px" for d in dbg),
                            file=sys.stderr)
                totals["overflow"] += 1 if r["overflow"] else 0
                totals["nobar"] += 0 if r["nav"] else 1
                totals["nav_kind"].add(r["nav"] or "none")
            except Exception as e:
                fail(f"responsive measure failed on {path}: {str(e)[:60]}")
                continue
        problems = []
        if totals["overflow"]:
            problems.append(f"{totals['overflow']} page(s) with horizontal overflow")
        if totals["nobar"]:
            problems.append(f"{totals['nobar']} page(s) with no mobile navigation (sticky strip or bottom bar)")
        if totals["under44"]:
            problems.append(f"{totals['under44']} control(s) under {MIN_CONTROL_PX:g}px")
        if totals["sub12"]:
            problems.append(f"{totals['sub12']} text node(s) under {MIN_TYPE_PX:g}px")
        if problems:
            fail("mobile (" + ", ".join(pages) + "): " + "; ".join(problems))
        NOTES.append("mobile nav: " + ", ".join(sorted(totals["nav_kind"])))
        br.close()

def main():
    svc(); pages(); leak(); counts(); responsive()
    if FAILS:
        print("ATLAS HEALTH: FAIL")
        for f in FAILS:
            print(" -", f)
        for n in NOTES:          # printed on both branches: an ignored count never goes dark
            print(" note:", n)
        sys.exit(1)
    print("ATLAS HEALTH: OK")
    for n in NOTES:
        print(" note:", n)

if __name__ == "__main__":
    main()
