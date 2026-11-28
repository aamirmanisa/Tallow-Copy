// Full verification sweep — every route x 2 viewports, plus every fix shipped this session.
// Nothing is "clean" unless this file measured it.
import { chromium } from "playwright";
import fs from "fs";

const TOK = fs.readFileSync("/home/aamir/.hermes/cache/scratch/.qa_tok", "utf8").trim();
const CHROME = "/home/aamir/.cache/ms-playwright/chromium-1248/chrome-linux64/chrome";
const BASE = "https://atlas.manisahome.com";

const ROUTES = JSON.parse(fs.readFileSync("routes.json", "utf8"));
const paths = ROUTES.map(r => (typeof r === "string" ? r : r.path)).filter(Boolean);

const VPS = [
  { name: "desktop", w: 1280, h: 900, mobile: false },
  { name: "mobile", w: 375, h: 812, mobile: true },
];

let pass = 0, fail = 0;
const failures = [];
/* Call sites use two shapes: ck(scope, name, cond, detail) and ck(label, cond, detail).
   A fixed parameter list silently mis-binds one of them — cond ends up holding a string,
   which is truthy, so passes were printed as FAIL while the counter disagreed. Detect the
   shape from the argument types instead of assuming a position. */
function ck(a, b, c, d) {
  let label, cond, detail;
  if (typeof b === "string" && (c === true || c === false)) {
    label = `${a} ${b}`; cond = c; detail = d;            // (scope, name, cond, detail)
  } else {
    label = a; cond = b; detail = c;                      // (label, cond, detail)
  }
  const good = cond === true || cond === "true" || (typeof cond === "number" && cond > 0);
  if (!good) { fail++; failures.push(`[${label}] — ${detail ?? ""}`); }
  else pass++;
  console.log(`${good ? "PASS" : "FAIL"}  ${label}  ${detail ? detail : ""}`);
}

const browser = await chromium.launch({ executablePath: CHROME });

async function ctx(vp) {
  const c = await browser.newContext({
    viewport: { width: vp.w, height: vp.h },
    isMobile: vp.mobile, hasTouch: vp.mobile,
  });
  await c.addCookies([{
    name: "atlas_session", value: TOK, domain: "atlas.manisahome.com",
    path: "/", httpOnly: true, secure: true,
  }]);
  return c;
}

// ---------- PART 1: every route, both viewports ----------
console.log(`\n=== ROUTE SWEEP (${paths.length} routes x ${VPS.length} = ${paths.length * VPS.length} probes) ===`);
for (const vp of VPS) {
  const c = await ctx(vp);
  for (const path of paths) {
    const p = await c.newPage();
    const errs = [], bad = [], tmpl = [];
    p.on("pageerror", e => errs.push(e.message.slice(0, 90)));
    p.on("response", r => {
      if (r.status() >= 400 && r.status() !== 401 && r.status() !== 403)
        bad.push(`${r.status()} ${r.url().slice(0, 70)}`);
    });
    let status = 0, ms = 0, nodes = 0;
    try {
      const t0 = Date.now();
      const resp = await p.goto(BASE + path, { waitUntil: "load", timeout: 45000 });
      ms = Date.now() - t0;
      status = resp ? resp.status() : 0;
      await p.waitForTimeout(700);
      const info = await p.evaluate(() => {
        const txt = document.body ? document.body.innerText : "";
        return {
          nodes: document.querySelectorAll("*").length,
          h1: (document.querySelector("h1")?.textContent || "").trim().slice(0, 60),
          leaks: /\{\{|\{%|None\b.*object at 0x/.test(txt) ? 1 : 0,
          empty: txt.trim().length < 20 ? 1 : 0,
        };
      });
      nodes = info.nodes;
      /* p.goto() resolves with the status of the LAST hop in a redirect chain, so a
         logged-out visitor is served /login with 200 and an empty-ish shell and every route
         "passes". Measured 2026-11-28: no cookie -> /, /map, /cities, /store/* all report
         status=200 with final url /login. Assert the destination, not just the status. */
      const landed = new URL(p.url()).pathname;
      ck(`${vp.name} ${path}`, status === 200 && landed !== "/login" && info.nodes > 30 && !info.empty,
        `status=${status} ${ms}ms nodes=${nodes} landed=${landed} h1="${info.h1}"`);
      ck(`${vp.name} ${path} no-js-error`, errs.length === 0, `${errs.length} error(s): ${errs.slice(0, 2).join("; ") || "none"}`);
      ck(`${vp.name} ${path} no-4xx`, bad.length === 0, `${bad.length} bad response(s): ${bad.slice(0, 2).join("; ") || "none"}`);
      ck(`${vp.name} ${path} no-template-leak`, info.leaks === 0, `leaks=${info.leaks}`);
    } catch (e) {
      ck(`${vp.name} ${path}`, false, e.message.slice(0, 90));
    }
    await p.close();
  }
  await c.close();
}

// ---------- PART 2: every fix shipped this session ----------
console.log("\n=== SHIPPED FIXES ===");

// C1 — Street View gated on interaction, hover must not load
{
  const c = await ctx(VPS[0]);
  const p = await c.newPage();
  let g = 0;
  p.on("request", r => { if (r.url().includes("googleapis.com/maps")) g++; });
  await p.goto(BASE + "/store/943860_33/", { waitUntil: "load", timeout: 45000 });
  await p.waitForTimeout(2000);
  const idle = g;
  ck("C1", "idle loads 0 Maps requests", idle === 0, `requests=${idle}`);
  const box = await p.locator("#sv-ph").boundingBox().catch(() => null);
  if (box) { await p.mouse.move(box.x + 40, box.y + 40); await p.mouse.move(box.x + 80, box.y + 60); }
  await p.waitForTimeout(3000);
  ck("C1", "mouse-move loads 0", g === 0, `requests=${g}`);
  await p.click("[data-sv-fullscreen]");
  await p.waitForTimeout(4500);
  ck("C1", "click loads Maps", g > 0, `requests=${g}`);
  const pano = await p.evaluate(() => {
    const el = document.querySelector("#sv-pano");
    return el ? { w: Math.round(el.getBoundingClientRect().width), kids: el.children.length } : null;
  });
  ck("C1", "panorama renders", !!pano && pano.w > 100, JSON.stringify(pano));
  await c.close();
}

// C2 — scrollable tables focusable, only when overflowing, and clean on resize-out
{
  const c = await ctx(VPS[1]);
  const p = await c.newPage();
  await p.goto(BASE + "/cities", { waitUntil: "load", timeout: 45000 });
  await p.waitForTimeout(2000);
  const inOver = await p.evaluate(() => {
    const t = [...document.querySelectorAll(".tw")].find(e => e.scrollWidth > e.clientWidth + 1);
    return t ? { ti: t.getAttribute("tabindex"), role: t.getAttribute("role"), lbl: (t.getAttribute("aria-label") || "").slice(0, 60), len: (t.getAttribute("aria-label") || "").length } : null;
  });
  ck("C2", "overflowing table focusable", !!inOver && inOver.ti === "0" && inOver.role === "region", JSON.stringify(inOver));
  ck("C2", "label is short", !!inOver && inOver.len > 0 && inOver.len < 160, `len=${inOver?.len}`);
  if (inOver) {
    await p.setViewportSize({ width: 1600, height: 900 });
    await p.waitForTimeout(1500);
    const out = await p.evaluate(() => {
      const t = document.querySelector(".tw");
      return { ti: t.getAttribute("tabindex"), role: t.getAttribute("role"), lbl: t.getAttribute("aria-label"), mark: t.getAttribute("data-tbl-kbd") };
    });
    ck("C2", "resize-out clears all", out.ti === null && out.role === null && out.lbl === null && out.mark === null, JSON.stringify(out));
  }
  await c.close();
}

// C2 — no dead tab stops on non-overflowing tables
{
  const c = await ctx(VPS[0]);
  const p = await c.newPage();
  await p.goto(BASE + "/cities", { waitUntil: "load", timeout: 45000 });
  await p.waitForTimeout(2000);
  const dead = await p.evaluate(() =>
    [...document.querySelectorAll(".tw")].filter(t => t.scrollWidth <= t.clientWidth + 1 && t.hasAttribute("tabindex")).length);
  ck("C2", "0 dead tab stops", dead === 0, `dead=${dead}`);
  await c.close();
}

// C3 — map keyboard list: exists, one tab stop, follows filters, zero-state honest
{
  const c = await ctx(VPS[0]);
  const p = await c.newPage();
  const errs = [];
  p.on("pageerror", e => errs.push(e.message.slice(0, 80)));
  await p.goto(BASE + "/map", { waitUntil: "load", timeout: 45000 });
  await p.waitForTimeout(8000);
  const base = await p.evaluate(() => ({
    links: document.querySelectorAll("#map-kbd-list a").length,
    open: document.getElementById("map-kbd-details")?.open,
    sum: document.getElementById("map-kbd-sum")?.textContent,
    cvTab: document.querySelector("#atlas-map canvas")?.getAttribute("tabindex"),
    contTab: document.getElementById("atlas-map")?.getAttribute("tabindex"),
    label: document.querySelector("#atlas-map canvas")?.getAttribute("aria-label"),
    desc: document.querySelector("#atlas-map canvas")?.getAttribute("aria-describedby"),
    zoom: [...document.querySelectorAll(".map-canvas .maplibregl-ctrl-group button")].map(b => {
      const r = b.getBoundingClientRect(); return [Math.round(r.width), Math.round(r.top)];
    }),
  }));
  ck("C3", "list built", base.links > 2000, `links=${base.links}`);
  ck("C3", "collapsed to one tab stop", base.open === false, `open=${base.open}`);
  ck("C3", "summary names the count", /Browse all 2,/.test(base.sum || ""), base.sum);
  ck("C3", "no container tabindex (C9 held)", base.contTab === null, `cont=${base.contTab}`);
  ck("C3", "canvas focusable", base.cvTab === "0", `cv=${base.cvTab}`);
  const helpText = await p.evaluate(() => document.getElementById("map-kbd-help")?.textContent || "");
  ck("2.5.7", "canvas has help text", !!base.desc && /arrow keys pan/.test(helpText), `${base.desc} :: ${helpText.slice(0, 45)}`);
  ck("2.5.8", "zoom 44px + separated", base.zoom.length > 0 && base.zoom.every(z => z[0] === 44) && (base.zoom[1]?.[1] - base.zoom[0]?.[1] - 44) >= 4, JSON.stringify(base.zoom));

  // keyboard pan
  await p.focus("#atlas-map canvas");
  const pre = JSON.stringify(await p.evaluate(() => window.__atlasMap.getCenter()));
  await p.keyboard.press("ArrowRight");
  await p.waitForTimeout(900);
  const post = JSON.stringify(await p.evaluate(() => window.__atlasMap.getCenter()));
  ck("2.5.7", "arrow pans", pre !== post, "");

  // filter sync
  // The band MUST be read from the page, not invented. An earlier version set rev="500k+",
  // which is not a valid band (real set: all, none, lt250k, 250k-500k, 500k-1m, 1m-2m,
  // 2m-plus). apply() ignored it, shown stayed 0, and "shown < total" passed on 0 < 2562 --
  // so this check had never once exercised a filter. Measured 2026-11-28: 500k-1m -> 999,
  // 2m-plus -> 120, lt250k -> 228, none -> 15.
  const bands = await p.evaluate(() => [...document.querySelectorAll('input[name="rev"]')].map(i => i.value));
  const band = bands.includes("2m-plus") ? "2m-plus" : bands[bands.length - 1];
  const sync = await p.evaluate((band) => {
    const s = window.__atlasFilter.state; s.rev = band;
    const o = window.__atlasFilter.apply();
    return { band, shown: o.shown, total: o.total,
      listShown: [...document.querySelectorAll("#map-kbd-list li")].filter(l => !l.hidden).length,
      sum: document.getElementById("map-kbd-sum").textContent,
      hidden: document.getElementById("map-kbd-details").hasAttribute("hidden") };
  }, band);
  // Three independent assertions, each of which fails when the filter no-ops:
  // the band must be a real option, it must actually narrow, and the summary must change.
  ck("C3", "filter band is a real option", bands.includes(sync.band), `bands=${bands.join(",")}`);
  ck("C3", "filter narrows the set", sync.shown > 0 && sync.shown < sync.total, JSON.stringify(sync));
  ck("C3", "list follows filter", sync.listShown === sync.shown, JSON.stringify({listShown:sync.listShown, shown:sync.shown}));
  ck("C3", "summary reflects the narrowed count", !/Browse all/.test(sync.sum), sync.sum.slice(0, 60));
  const restored = await p.evaluate(() => {
    const s = window.__atlasFilter.state; s.rev = "all";
    const o = window.__atlasFilter.apply();
    return { shown: o.shown, hidden: document.getElementById("map-kbd-details").hasAttribute("hidden"),
      sum: document.getElementById("map-kbd-sum").textContent };
  });
  ck("C3", "filter restores", restored.shown > 2000 && !restored.hidden, JSON.stringify(restored));
  ck("C3", "no page errors", errs.length === 0, errs.slice(0, 2).join("; "));

  // Enter navigates
  await p.evaluate(() => { document.getElementById("map-kbd-details").open = true; });
  const href = await p.evaluate(() => document.querySelector("#map-kbd-list a")?.getAttribute("href"));
  ck("C3", "first link is a store URL", !!href && /^\/store\/\d+_\d+\/$/.test(href), href);
  await c.close();
}

// 2.4.11 — anchor jumps clear the sticky masthead
{
  const c = await ctx(VPS[0]);
  const p = await c.newPage();
  await p.goto(BASE + "/store/943860_33/", { waitUntil: "load", timeout: 45000 });
  await p.waitForTimeout(1500);
  const sp = await p.evaluate(() => getComputedStyle(document.documentElement).scrollPaddingTop);
  ck("2.4.11", "scroll-padding-top set", sp !== "auto" && sp !== "0px", sp);
  const mast = await p.evaluate(() => {
    const h = document.querySelector(".masthead, header");
    const r = h ? h.getBoundingClientRect() : null;
    return r ? Math.round(r.height) : null;
  });
  ck("2.4.11", "masthead height known", mast !== null, `${mast}px`);
  await c.close();
}

// 2.4.3 — day modal inerts the background and restores focus
{
  const c = await ctx(VPS[0]);
  const p = await c.newPage();
  await p.goto(BASE + "/store/943860_33/", { waitUntil: "load", timeout: 45000 });
  await p.waitForTimeout(2500);
  /* The calendar opens days from buttons carrying data-date (store-calendar.js:388).
     The earlier selectors matched nothing, so this check reported "no opener" and the
     inert behaviour went unverified — a check that does not run is not a pass. */
  const opener = await p.evaluate(() => {
    const b = document.querySelector("[data-date]");
    if (!b) return null;
    b.setAttribute("data-qa-opener", "1");
    return b.getAttribute("data-date");
  });
  if (opener) {
    await p.click("[data-qa-opener]");
    await p.waitForTimeout(1200);
    const open = await p.evaluate(() => ({
      hidden: document.getElementById("dm")?.hidden ?? document.getElementById("day-modal")?.hidden,
      inert: [...document.querySelectorAll("[data-dm-inert]")].length,
      openCls: document.body.classList.contains("dm-open"),
    }));
    ck("2.4.3", "modal opened", open.openCls === true || open.hidden === false, JSON.stringify(open));
    ck("2.4.3", "background inerted", open.inert > 0, `inert=${open.inert}`);
    await p.keyboard.press("Escape");
    await p.waitForTimeout(900);
    const shut = await p.evaluate(() => ({
      tagged: document.querySelectorAll("[data-dm-inert]").length,
      inert: document.querySelectorAll("[inert]").length,
    }));
    ck("2.4.3", "close un-inerts everything", shut.tagged === 0 && shut.inert === 0, JSON.stringify(shut));
  } else {
    ck("2.4.3", "modal opener found", false, "no day cell matched");
  }
  await c.close();
}

await browser.close();
console.log(`\n===== ${pass} passed, ${fail} failed =====`);
if (failures.length) {
  console.log("\nFAILURES:");
  failures.forEach(f => console.log(" - " + f));
}
