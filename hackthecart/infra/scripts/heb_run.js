const WebSocket = require("ws");
const http = require("http");
const fs = require("fs");

const CATS = ["milk","eggs","bread","chicken breast","ground beef","rice","pasta",
  "cheese","yogurt","butter","orange juice","coffee","chips","cereal",
  "banana","avocado","broccoli","carrots","onion","garlic","bacon",
  "salmon","tortillas","peanut butter","ice cream","frozen pizza",
  "ketchup","olive oil","shrimp","cream cheese","honey","flour",
  "mustard","mayonnaise","hot sauce","black beans","chicken broth",
  "strawberries","potatoes","spinach","lettuce","celery",
  "turkey deli","rotisserie chicken","frozen vegetables",
  "bagels","hamburger buns","almond milk","oat milk","soy sauce",
  "trail mix","hummus","crackers","cookies","ranch dressing"];

async function fetchJ(url) {
  return new Promise((resolve, reject) => {
    http.get(url, res => {
      let d = "";
      res.on("data", c => d += c);
      res.on("end", () => { try { resolve(JSON.parse(d)); } catch(e) { resolve(null); } });
    }).on("error", reject);
  });
}

const JS_EXTRACT = `JSON.stringify(Array.from(document.querySelectorAll('a[href*="product-detail"]')).reduce((a,l)=>{const h=l.getAttribute('href');if(!h||a.s.has(h))return a;a.s.add(h);const c=l.closest('[class*=product]')||l.parentElement;const n=(c.querySelector('h3,h2,[class*=title]')||l).textContent.trim().replace(/SNAP.*/g,'').trim();if(n.length<4)return a;const i=c.querySelector('img[src*=heb]');const p=c.querySelector('[class*=price]');const pr=p?(p.textContent.match(/[0-9]+[.][0-9]+/)||[''])[0]:'';a.r.push({n,p:pr,i:i?i.src.split('?')[0]:'',u:'https://www.heb.com'+h});return a},{s:new Set(),r:[]}).r)`;

async function scrape(q) {
  const url = "https://www.heb.com/search?q=" + encodeURIComponent(q);
  const tab = await fetchJ("http://127.0.0.1:9222/json/new?url=" + encodeURIComponent(url));
  if (!tab || !tab.webSocketDebuggerUrl) return [];

  await new Promise(r => setTimeout(r, 6000));

  let ws;
  try {
    ws = new WebSocket(tab.webSocketDebuggerUrl);
    await new Promise((r, j) => { ws.on("open", r); ws.on("error", j); });
  } catch(e) {
    await fetchJ("http://127.0.0.1:9222/json/close/" + tab.id).catch(() => {});
    return [];
  }

  let id = 1;
  function send(method, params = {}) {
    return new Promise(resolve => {
      const mid = id++;
      ws.send(JSON.stringify({ id: mid, method, params }));
      const handler = d => {
        const msg = JSON.parse(d.toString());
        if (msg.id === mid) { ws.removeListener("message", handler); resolve(msg.result); }
      };
      ws.on("message", handler);
      setTimeout(() => resolve(null), 12000);
    });
  }

  // Scroll to load more products
  await send("Runtime.evaluate", { expression: "window.scrollTo(0,3000)" });
  await new Promise(r => setTimeout(r, 2000));
  await send("Runtime.evaluate", { expression: "window.scrollTo(0,6000)" });
  await new Promise(r => setTimeout(r, 2000));

  const res = await send("Runtime.evaluate", {
    expression: JS_EXTRACT,
    returnByValue: true,
  });

  ws.close();
  await fetchJ("http://127.0.0.1:9222/json/close/" + tab.id).catch(() => {});

  if (res && res.result && res.result.value) {
    try { return JSON.parse(res.result.value); } catch(e) {}
  }
  return [];
}

async function main() {
  const all = [];
  const seen = new Set();

  for (let i = 0; i < CATS.length; i++) {
    const cat = CATS[i];
    process.stdout.write(`[${i + 1}/${CATS.length}] ${cat}...`);
    try {
      const products = await scrape(cat);
      let nc = 0;
      for (const p of products) {
        const k = p.u || p.n;
        if (!seen.has(k)) { seen.add(k); all.push({ ...p, category: cat }); nc++; }
      }
      console.log(` ${products.length} found, ${nc} new (total: ${all.length})`);
    } catch(e) {
      console.log(` ERROR: ${(e.message || '').substring(0, 50)}`);
    }
    await new Promise(r => setTimeout(r, 2000)); // rate limit
  }

  fs.writeFileSync("/tmp/heb_products.json", JSON.stringify({
    store: "heb",
    store_name: "H-E-B",
    scraped_at: new Date().toISOString(),
    total: all.length,
    with_images: all.filter(p => p.i).length,
    with_prices: all.filter(p => p.p).length,
    products: all,
  }, null, 2));

  console.log(`\nDone! ${all.length} H-E-B products saved to /tmp/heb_products.json`);
  console.log(`  With images: ${all.filter(p => p.i).length}`);
  console.log(`  With prices: ${all.filter(p => p.p).length}`);
}

main().catch(e => { console.error(e); process.exit(1); });
