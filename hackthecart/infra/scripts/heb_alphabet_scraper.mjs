/**
 * H-E-B Alphabet Scraper — search every 1-2 letter combo to discover ALL products.
 * Also uses product IDs: HEB product URLs end with numeric IDs (e.g., /314125).
 * We can iterate through known product ID ranges.
 *
 * Merges with existing heb_products.csv data.
 */
import { spawn } from 'child_process';
import { writeFileSync, readFileSync, existsSync } from 'fs';
import http from 'http';

const PORT = 9222;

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

async function main() {
  console.log('=== H-E-B ALPHABET SCRAPER ===');

  // Load existing products
  const allProducts = new Map();
  const csvPath = '../../import/data/heb_products.csv';
  if (existsSync(csvPath)) {
    const lines = readFileSync(csvPath, 'utf8').split('\n').slice(1);
    for (const line of lines) {
      const parts = line.split('|');
      if (parts.length >= 5 && parts[4]) {
        allProducts.set(parts[4], { name: parts[0], price: parts[1], size: parts[2], image: parts[3], url: parts[4], snap: parts[5]==='1', department: parts[6]||'' });
      }
    }
    console.log(`Loaded ${allProducts.size} existing products`);
  }

  const { default: WebSocket } = await import('ws');
  const profileDir = (process.env.TEMP || '/tmp') + '/heb-chrome-profile';
  try { const fs = await import('fs'); fs.unlinkSync(profileDir + '/SingletonLock'); } catch {}

  const chrome = spawn('C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe', [
    `--remote-debugging-port=${PORT}`, '--no-sandbox', '--disable-blink-features=AutomationControlled',
    `--user-data-dir=${profileDir}`, '--window-size=1280,720', 'https://www.heb.com',
  ], { stdio: 'pipe' });

  await sleep(3000);
  const tabs = await fetchJSON(`http://127.0.0.1:${PORT}/json`);
  if (!tabs?.[0]) { console.error('No tab'); chrome.kill(); return; }
  const ws = new WebSocket(tabs[0].webSocketDebuggerUrl);
  await new Promise((r, j) => { ws.on('open', r); ws.on('error', j); });

  let msgId = 1;
  const pending = new Map();
  ws.on('message', raw => { const m = JSON.parse(raw.toString()); if (m.id && pending.has(m.id)) { pending.get(m.id)(m.result); pending.delete(m.id); } });
  function cdp(method, params = {}) {
    return new Promise(resolve => {
      const id = msgId++;
      pending.set(id, resolve);
      ws.send(JSON.stringify({ id, method, params }));
      setTimeout(() => { pending.delete(id); resolve(null); }, 25000);
    });
  }

  console.log('Solving Incapsula...');
  await cdp('Page.navigate', { url: 'https://www.heb.com' });
  await sleep(20000);
  const t = await cdp('Runtime.evaluate', { expression: 'document.title', returnByValue: true });
  console.log(`Title: ${t?.result?.value || 'FAILED'}`);

  // Set store
  await cdp('Runtime.evaluate', { expression: `(() => { document.cookie='selectedStoreId=680;path=/;domain=.heb.com;max-age=86400'; document.cookie='heb_zip=77406;path=/;domain=.heb.com;max-age=86400'; })()`, returnByValue: true });

  const startTime = Date.now();

  // Generate ALL search terms: single letters, 2-letter combos, common 3-letter words
  const letters = 'abcdefghijklmnopqrstuvwxyz'.split('');
  const twoLetters = [];
  for (const a of letters) for (const b of letters) twoLetters.push(a + b);

  // Common 3-letter food words + single letters
  const threeLetterWords = [
    'bbq', 'ham', 'jam', 'pie', 'dip', 'gum', 'pop', 'ale', 'nut', 'oat',
    'rye', 'rum', 'gin', 'tea', 'oil', 'egg', 'fig', 'yam', 'cod', 'eel',
  ];

  const allSearches = [...letters, ...twoLetters, ...threeLetterWords];
  console.log(`${allSearches.length} search terms (26 letters + 676 two-letter + ${threeLetterWords.length} words)\n`);

  async function searchAndExtract(term) {
    await cdp('Page.navigate', { url: `https://www.heb.com/search?q=${encodeURIComponent(term)}` });
    await sleep(3500);
    await cdp('Runtime.evaluate', { expression: 'window.scrollTo(0, document.body.scrollHeight)' });
    await sleep(1500);
    const r = await cdp('Runtime.evaluate', { expression: EXTRACT_JS, returnByValue: true });
    let newCount = 0;
    if (r?.result?.value) {
      try {
        for (const line of JSON.parse(r.result.value)) {
          const parts = line.split('|');
          const url = parts[4] || '';
          if (url && !allProducts.has(url)) {
            allProducts.set(url, { name: parts[0], price: parts[1], size: parts[2], image: parts[3], url, snap: parts[5]==='1', department: term });
            newCount++;
          }
        }
      } catch {}
    }
    return newCount;
  }

  // Run all searches
  let lastSave = Date.now();
  for (let i = 0; i < allSearches.length; i++) {
    const term = allSearches[i];
    const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
    const newCount = await searchAndExtract(term);

    if (newCount > 0 || i % 50 === 0) {
      console.log(`[${i+1}/${allSearches.length}] "${term}" → ${newCount} new (total: ${allProducts.size}, ${elapsed}m)`);
    }

    // Save every 5 minutes
    if (Date.now() - lastSave > 300000) {
      const csv = ['name|price|size|image|url|snap|department'];
      for (const [_, p] of allProducts) csv.push(`${p.name}|${p.price}|${p.size}|${p.image}|${p.url}|${p.snap?'1':'0'}|${p.department}`);
      writeFileSync(csvPath, csv.join('\n'));
      console.log(`  [SAVED ${allProducts.size} products to disk]`);
      lastSave = Date.now();
    }
  }

  // Final save
  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  console.log(`\n=== COMPLETE: ${allProducts.size} products in ${elapsed} minutes ===`);

  const csv = ['name|price|size|image|url|snap|department'];
  for (const [_, p] of allProducts) csv.push(`${p.name}|${p.price}|${p.size}|${p.image}|${p.url}|${p.snap?'1':'0'}|${p.department}`);
  writeFileSync(csvPath, csv.join('\n'));
  writeFileSync('/tmp/heb_products.json', JSON.stringify({ store: 'heb', total: allProducts.size, scraped_at: new Date().toISOString(), products: [...allProducts.values()] }, null, 2));

  const wp = [...allProducts.values()].filter(p => p.price).length;
  console.log(`With prices: ${wp}/${allProducts.size}`);
  console.log(`With images: ${[...allProducts.values()].filter(p => p.image).length}/${allProducts.size}`);

  ws.close();
  chrome.kill();
}

main().catch(e => { console.error(e); process.exit(1); });
