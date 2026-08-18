/**
 * H-E-B 40K+ Product Scraper
 * Strategy: Browse every department page with URL pagination (?page=N)
 * Each page shows ~60 products. Departments have 50-100+ pages each.
 */
import { spawn } from 'child_process';
import { writeFileSync, readFileSync } from 'fs';
import http from 'http';

const PORT = 9222;

// HEB department URLs — these are the top-level categories
// Each has subcategories that we'll discover by scraping category links
const DEPT_URLS = [
  '/category/shop/dairy/490023',
  '/category/shop/fruit-vegetables/490020',
  '/category/shop/meat-seafood/490021',
  '/category/shop/bakery-bread/490051',
  '/category/shop/pantry/490025',
  '/category/shop/snacks-candy/490027',
  '/category/shop/beverages/490024',
  '/category/shop/frozen/490022',
  '/category/shop/breakfast/490050',
  '/category/shop/condiments-sauces/490031',
  '/category/shop/deli/490049',
  '/category/shop/baby-kids/490029',
  '/category/shop/health-beauty/490032',
  '/category/shop/household/490026',
  '/category/shop/pets/490028',
  '/category/shop/beer-wine/490048',
  '/category/shop/cooking-around-the-world/490053',
];

function fetchJSON(url) {
  return new Promise((resolve, reject) => {
    http.get(url, res => {
      let d = '';
      res.on('data', c => d += c);
      res.on('end', () => { try { resolve(JSON.parse(d)); } catch { resolve(null); } });
    }).on('error', reject);
  });
}
const sleep = ms => new Promise(r => setTimeout(r, ms));

const EXTRACT_JS = `JSON.stringify((() => {
  const items = [];
  const seen = new Set();
  document.querySelectorAll('a[href*="/product-detail/"]').forEach(a => {
    const href = a.getAttribute('href');
    if (!href || seen.has(href)) return;
    seen.add(href);
    const card = a.closest('[data-qe-id]') || a.closest('[class*="product"]') || a.closest('[class*="Product"]') || a.parentElement;
    if (!card) return;
    let name = '';
    const h = card.querySelector('h2,h3,[data-qe-id="productTitle"]');
    if (h) name = h.textContent.trim();
    if (!name) { const t = a.textContent.trim().split('\\n')[0]; if (t.length > 3 && t.length < 200) name = t; }
    if (name.length < 3) return;
    let price = '';
    const txt = card.textContent || '';
    const pm = txt.match(/\\$(\\d+\\.\\d{2})/);
    if (pm) price = pm[1];
    let img = '';
    const ie = card.querySelector('img[src*="heb.com"]');
    if (ie) img = (ie.src || '').split('?')[0];
    const snap = /snap|ebt/i.test(txt);
    let size = '';
    const sm = txt.match(/(\\d+\\.?\\d*)\\s*(oz|fl oz|lb|ct|gal|ml|pk|count|each|ea)/i);
    if (sm) size = sm[0].trim();
    items.push(name.replace(/\\|/g,' ').replace(/\\n/g,' ') + '|' + price + '|' + size + '|' + img + '|https://www.heb.com' + href + '|' + (snap?'1':'0'));
  });
  return items;
})())`;

// Extract subcategory links from a department page
const SUBCATS_JS = `JSON.stringify((() => {
  const cats = [];
  const seen = new Set();
  document.querySelectorAll('a[href*="/category/shop/"]').forEach(a => {
    const href = a.getAttribute('href');
    if (!href || seen.has(href) || href.split('/').length < 5) return;
    seen.add(href);
    const text = a.textContent.trim();
    if (text.length > 1 && text.length < 60) {
      cats.push(href + '|' + text);
    }
  });
  return cats;
})())`;

// Get total product count from page
const COUNT_JS = `(() => {
  const el = document.querySelector('[class*="count" i], [class*="total" i], [class*="result" i], [data-qe-id*="count"]');
  if (el) {
    const m = el.textContent.match(/(\\d[\\d,]+)/);
    if (m) return parseInt(m[1].replace(/,/g, ''));
  }
  // Try page title
  const tm = document.title.match(/(\\d[\\d,]+)\\s*product/i);
  if (tm) return parseInt(tm[1].replace(/,/g, ''));
  return 0;
})()`;

async function main() {
  console.log('=== H-E-B 40K+ FULL CATALOG SCRAPER ===');
  console.log('Strategy: Department subcategories + pagination\n');

  const { default: WebSocket } = await import('ws');
  const profileDir = (process.env.TEMP || '/tmp') + '/heb-chrome-profile';

  // Clear lock
  try { const fs = await import('fs'); fs.unlinkSync(profileDir + '/SingletonLock'); } catch {}

  const chrome = spawn('C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe', [
    `--remote-debugging-port=${PORT}`,
    '--no-sandbox',
    '--disable-blink-features=AutomationControlled',
    `--user-data-dir=${profileDir}`,
    '--window-size=1280,720',
    'about:blank',
  ], { stdio: 'pipe' });

  await sleep(3000);
  const tabs = await fetchJSON(`http://127.0.0.1:${PORT}/json`);
  if (!tabs?.[0]) { console.error('No tab'); chrome.kill(); return; }

  const ws = new WebSocket(tabs[0].webSocketDebuggerUrl);
  await new Promise((r, j) => { ws.on('open', r); ws.on('error', j); });

  let msgId = 1;
  const pending = new Map();
  ws.on('message', raw => {
    const msg = JSON.parse(raw.toString());
    if (msg.id && pending.has(msg.id)) { pending.get(msg.id)(msg.result); pending.delete(msg.id); }
  });
  function cdp(method, params = {}) {
    return new Promise(resolve => {
      const id = msgId++;
      pending.set(id, resolve);
      ws.send(JSON.stringify({ id, method, params }));
      setTimeout(() => { pending.delete(id); resolve(null); }, 25000);
    });
  }

  // Solve Incapsula
  console.log('Solving Incapsula...');
  await cdp('Page.navigate', { url: 'https://www.heb.com' });
  await sleep(12000);
  const t = await cdp('Runtime.evaluate', { expression: 'document.title', returnByValue: true });
  const title = t?.result?.value || '';
  console.log(`Title: ${title}`);
  if (!title.includes('H-E-B')) {
    console.log('Incapsula failed! Waiting 15 more seconds...');
    await sleep(15000);
  }

  // Set store
  await cdp('Runtime.evaluate', {
    expression: `(() => {
      document.cookie='selectedStoreId=680;path=/;domain=.heb.com;max-age=86400';
      document.cookie='heb_zip=77406;path=/;domain=.heb.com;max-age=86400';
      try{localStorage.setItem('selectedStoreId','680');}catch(e){}
    })()`, returnByValue: true
  });

  const allProducts = new Map();
  const allSubcats = new Set();
  const startTime = Date.now();

  // Helper: scrape one page, return count of new products
  async function scrapePage(url, label) {
    await cdp('Page.navigate', { url: `https://www.heb.com${url}` });
    await sleep(3500);
    await cdp('Runtime.evaluate', { expression: 'window.scrollTo(0, document.body.scrollHeight)' });
    await sleep(1500);

    const r = await cdp('Runtime.evaluate', { expression: EXTRACT_JS, returnByValue: true });
    const val = r?.result?.value;
    let newCount = 0;
    if (val) {
      try {
        const items = JSON.parse(val);
        for (const line of items) {
          const parts = line.split('|');
          const purl = parts[4] || '';
          if (purl && !allProducts.has(purl)) {
            allProducts.set(purl, {
              name: parts[0], price: parts[1], size: parts[2],
              image: parts[3], url: purl, snap: parts[5] === '1',
              department: label,
            });
            newCount++;
          }
        }
      } catch {}
    }
    return newCount;
  }

  // PHASE 1: Discover all subcategories
  console.log('\n=== PHASE 1: Discovering subcategories ===');
  for (let i = 0; i < DEPT_URLS.length; i++) {
    const dept = DEPT_URLS[i];
    process.stdout.write(`[${i+1}/${DEPT_URLS.length}] ${dept}... `);

    await cdp('Page.navigate', { url: `https://www.heb.com${dept}` });
    await sleep(4000);

    // Get subcategory links
    const scr = await cdp('Runtime.evaluate', { expression: SUBCATS_JS, returnByValue: true });
    const scVal = scr?.result?.value;
    let subCount = 0;
    if (scVal) {
      try {
        const subs = JSON.parse(scVal);
        for (const s of subs) {
          const subUrl = s.split('|')[0];
          if (!allSubcats.has(subUrl)) {
            allSubcats.add(subUrl);
            subCount++;
          }
        }
      } catch {}
    }

    // Also scrape products from this page
    const newProducts = await scrapePage(dept, dept.split('/')[3] || 'unknown');
    console.log(`${subCount} subcats, ${newProducts} products`);
  }

  console.log(`\nDiscovered ${allSubcats.size} subcategories, ${allProducts.size} products so far`);

  // PHASE 2: Scrape each subcategory with pagination
  console.log('\n=== PHASE 2: Scraping all subcategories with pagination ===');
  const subcatList = [...allSubcats];

  for (let i = 0; i < subcatList.length; i++) {
    const subcat = subcatList[i];
    const label = subcat.split('/').slice(-2).join('/');
    const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
    process.stdout.write(`[${i+1}/${subcatList.length}] ${label} (${elapsed}m, ${allProducts.size} total)... `);

    let pageNum = 1;
    let totalNew = 0;
    let consecutiveZero = 0;

    while (pageNum <= 100) { // Max 100 pages per subcategory
      const pageUrl = pageNum === 1 ? subcat : `${subcat}?page=${pageNum}`;
      const newCount = await scrapePage(pageUrl, label);
      totalNew += newCount;

      if (newCount === 0) {
        consecutiveZero++;
        if (consecutiveZero >= 2) break; // 2 empty pages = done
      } else {
        consecutiveZero = 0;
      }

      pageNum++;
    }

    console.log(`${totalNew} new (${pageNum-1} pages)`);
  }

  // PHASE 3: Search terms for anything missed
  console.log('\n=== PHASE 3: Search gap-fill ===');
  const SEARCH_FILL = [
    'h-e-b', 'central market', 'hill country fare', 'organic', 'gluten free',
    'vegan', 'keto', 'sugar free', 'low sodium', 'whole grain',
    'mexican food', 'asian food', 'indian food', 'italian',
    'queso', 'tamales', 'barbacoa', 'tortilla', 'salsa verde',
    'naan', 'curry', 'tofu', 'soy sauce', 'kimchi', 'miso',
    'protein', 'supplement', 'vitamin',
  ];

  for (let i = 0; i < SEARCH_FILL.length; i++) {
    const term = SEARCH_FILL[i];
    process.stdout.write(`[${i+1}/${SEARCH_FILL.length}] "${term}"... `);
    const newCount = await scrapePage(`/search?q=${encodeURIComponent(term)}`, term);
    console.log(`${newCount} new`);
  }

  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  console.log(`\n=== COMPLETE: ${allProducts.size} products in ${elapsed} minutes ===\n`);

  // Save
  const csv = ['name|price|size|image|url|snap|department'];
  for (const [_, p] of allProducts) {
    csv.push(`${p.name}|${p.price}|${p.size}|${p.image}|${p.url}|${p.snap}|${p.department}`);
  }
  writeFileSync('../../import/data/heb_products.csv', csv.join('\n'));

  writeFileSync('/tmp/heb_products.json', JSON.stringify({
    store: 'heb', store_name: 'H-E-B', zip: '77406', store_id: '680',
    scraped_at: new Date().toISOString(), total: allProducts.size,
    products: [...allProducts.values()],
  }, null, 2));

  const withPrices = [...allProducts.values()].filter(p => p.price).length;
  const withImages = [...allProducts.values()].filter(p => p.image).length;
  console.log(`With prices: ${withPrices}/${allProducts.size}`);
  console.log(`With images: ${withImages}/${allProducts.size}`);

  ws.close();
  chrome.kill();
}

main().catch(e => { console.error(e); process.exit(1); });
