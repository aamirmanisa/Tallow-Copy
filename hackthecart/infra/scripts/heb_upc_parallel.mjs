/**
 * H-E-B UPC Scraper — 10 PARALLEL TABS via Chrome CDP
 * Resumes from existing progress. Extracts UPC, nutrition, ingredients, brand.
 * Tor IP rotation every 200 products. Auto-recovery on blocks.
 */
import { spawn, execSync } from 'child_process';
import { writeFileSync, readFileSync, existsSync } from 'fs';
import http from 'http';
import net from 'net';

const PORT = 9222;
const CONCURRENCY = 5;
const WAIT_MS = 5000;
const PROFILE_DIR = (process.env.TEMP || '/tmp') + '/heb-tor-max';

function fetchJSON(url) {
  return new Promise((resolve, reject) => {
    const req = http.get(url, res => { let d=''; res.on('data',c=>d+=c); res.on('end',()=>{ try{resolve(JSON.parse(d))}catch{resolve(null)} }); });
    req.on('error', () => resolve(null));
    req.setTimeout(10000, () => { req.destroy(); resolve(null); });
  });
}
const sleep = ms => new Promise(r => setTimeout(r, ms));

function rotateTorIP() {
  return new Promise(resolve => {
    const sock = net.createConnection(9051, '127.0.0.1');
    sock.on('connect', () => {
      sock.write('AUTHENTICATE ""\r\n');
      setTimeout(() => { sock.write('SIGNAL NEWNYM\r\n'); setTimeout(() => { sock.end(); resolve(true); }, 500); }, 500);
    });
    sock.on('error', () => resolve(false));
    setTimeout(() => { try { sock.end(); } catch {} resolve(false); }, 3000);
  });
}

const DETAIL_JS = `JSON.stringify((() => {
  const d = {};
  const scripts = document.querySelectorAll('script[type="application/ld+json"]');
  for (const s of scripts) {
    try {
      const j = JSON.parse(s.textContent);
      if (j.gtin13) d.upc = j.gtin13;
      else if (j.gtin) d.upc = j.gtin;
      else if (j.sku) d.upc = j.sku;
      if (j.brand) d.brand = typeof j.brand === 'string' ? j.brand : j.brand.name || '';
      if (j.offers && j.offers.price) d.price = j.offers.price;
    } catch {}
  }
  const nutr = document.querySelector('[class*="nutrition" i], [class*="Nutrition" i], [data-qe-id*="nutrition"]');
  if (nutr) {
    const t = nutr.textContent;
    const cal = t.match(/Calories[\\s:]*(\\d+)/i); if (cal) d.calories = parseInt(cal[1]);
    const fat = t.match(/Total Fat[\\s:]*(\\d+\\.?\\d*)\\s*g/i); if (fat) d.fat = parseFloat(fat[1]);
    const sfat = t.match(/Saturated Fat[\\s:]*(\\d+\\.?\\d*)\\s*g/i); if (sfat) d.sat_fat = parseFloat(sfat[1]);
    const sod = t.match(/Sodium[\\s:]*(\\d+)\\s*mg/i); if (sod) d.sodium = parseInt(sod[1]);
    const carb = t.match(/Total Carb[\\w]*[\\s:]*(\\d+\\.?\\d*)\\s*g/i); if (carb) d.carbs = parseFloat(carb[1]);
    const sug = t.match(/(?:Total )?Sugars?[\\s:]*(\\d+\\.?\\d*)\\s*g/i); if (sug) d.sugar = parseFloat(sug[1]);
    const pro = t.match(/Protein[\\s:]*(\\d+\\.?\\d*)\\s*g/i); if (pro) d.protein = parseFloat(pro[1]);
    const fib = t.match(/Fiber[\\s:]*(\\d+\\.?\\d*)\\s*g/i); if (fib) d.fiber = parseFloat(fib[1]);
    const chol = t.match(/Cholesterol[\\s:]*(\\d+)\\s*mg/i); if (chol) d.cholesterol = parseInt(chol[1]);
  }
  const ingr = document.querySelector('[class*="ingredient" i], [class*="Ingredient" i]');
  if (ingr) d.ingredients = ingr.textContent.trim().substring(0, 500);
  const allerg = document.querySelector('[class*="allergen" i], [class*="Allergen" i], [class*="Contains"]');
  if (allerg) d.allergens = allerg.textContent.trim().substring(0, 200);
  d.snap = /snap|ebt/i.test(document.body.textContent || '');
  const sz = document.querySelector('[class*="unitSize" i], [class*="size" i], [data-qe-id*="size"]');
  if (sz) d.size = sz.textContent.trim();
  return d;
})())`;

async function launchChrome() {
  try { execSync('taskkill /F /IM chrome.exe 2>NUL', { stdio: 'pipe' }); } catch {}
  await sleep(2000);
  try { const fs = await import('fs'); fs.unlinkSync(PROFILE_DIR + '/SingletonLock'); } catch {}

  const chrome = spawn('C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe', [
    `--remote-debugging-port=${PORT}`, '--no-sandbox',
    '--disable-blink-features=AutomationControlled',
    `--proxy-server=socks5://127.0.0.1:9050`,
    `--user-data-dir=${PROFILE_DIR}`, '--window-size=1280,720',
    'https://www.heb.com',
  ], { stdio: 'pipe' });

  await sleep(20000);
  return chrome;
}

// Scrape a single product URL using a dedicated tab
async function scrapeOneProduct(cdpBase, wsModule, url, js) {
  const tabInfo = await fetchJSON(`${cdpBase}/json/new?url=${url.replace(/ /g, '%20')}`);
  if (!tabInfo?.id || !tabInfo?.webSocketDebuggerUrl) return { url, data: {} };

  const ws = new wsModule(tabInfo.webSocketDebuggerUrl);
  try {
    await new Promise((r, j) => { ws.on('open', r); ws.on('error', j); setTimeout(() => j('ws timeout'), 10000); });
  } catch {
    try { ws.close(); } catch {}
    await fetchJSON(`${cdpBase}/json/close/${tabInfo.id}`);
    return { url, data: {} };
  }

  let msgId = 1;
  function cdp(method, params = {}) {
    return new Promise(resolve => {
      const id = msgId++;
      const handler = raw => {
        const m = JSON.parse(raw.toString());
        if (m.id === id) { ws.removeListener('message', handler); resolve(m.result); }
      };
      ws.on('message', handler);
      ws.send(JSON.stringify({ id, method, params }));
      setTimeout(() => { ws.removeListener('message', handler); resolve(null); }, 12000);
    });
  }

  // Humanized page wait — 4-7 seconds, varies each time
  await sleep(WAIT_MS + Math.floor(Math.random() * 2000));

  // Simulate scroll like a human would
  await cdp('Runtime.evaluate', { expression: 'window.scrollTo(0, 300 + Math.random() * 500)' });
  await sleep(500 + Math.floor(Math.random() * 800));

  const r = await cdp('Runtime.evaluate', { expression: js, returnByValue: true });
  let data = {};
  if (r?.result?.value) {
    try { data = JSON.parse(r.result.value); } catch {}
  }

  ws.close();
  await fetchJSON(`${cdpBase}/json/close/${tabInfo.id}`);
  return { url, data };
}

async function main() {
  console.log(`=== H-E-B UPC SCRAPER — ${CONCURRENCY} PARALLEL TABS ===\n`);

  const { default: WebSocket } = await import('ws');

  // Load product URLs
  const csvPath = '../../import/data/heb_products.csv';
  const lines = readFileSync(csvPath, 'utf8').split('\n').slice(1).filter(l => l.trim());
  const products = lines.map(l => {
    const p = l.split('|');
    return { name: p[0], price: p[1], url: p[4], heb_id: (p[4] || '').match(/\/(\d+)$/)?.[1] || '' };
  }).filter(p => p.url && p.heb_id);

  // Load already-done UPCs to resume
  const upcFile = '../../import/data/heb_upcs.csv';
  const done = new Set();
  const existingResults = [];
  if (existsSync(upcFile)) {
    const upcLines = readFileSync(upcFile, 'utf8').split('\n');
    for (const line of upcLines.slice(1)) {
      const id = line.split('|')[0];
      if (id) { done.add(id); existingResults.push(line); }
    }
  }
  const todo = products.filter(p => !done.has(p.heb_id));
  console.log(`Total: ${products.length}, already done: ${done.size}, remaining: ${todo.length}`);
  console.log(`Concurrency: ${CONCURRENCY} tabs, wait: ${WAIT_MS}ms\n`);

  if (todo.length === 0) { console.log('All done!'); return; }

  let chrome = await launchChrome();
  const startTime = Date.now();
  const results = [...existingResults];
  let totalNew = 0;
  let totalWithUPC = done.size;
  let consecutiveFails = 0;
  let lastSave = Date.now();
  let productsSinceRotate = 0;

  const cdpBase = `http://127.0.0.1:${PORT}`;

  for (let i = 0; i < todo.length; i += CONCURRENCY) {
    const batch = todo.slice(i, i + CONCURRENCY);
    const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);

    // Rotate IP every 200 products
    if (productsSinceRotate >= 200) {
      process.stdout.write('  [ROTATING IP] ');
      await rotateTorIP();
      await sleep(2000);
      productsSinceRotate = 0;
      console.log('done');
    }

    // Humanized scraping — stagger tabs with random delays like a real person
    const batchPromises = [];
    for (let k = 0; k < batch.length; k++) {
      if (k > 0) await sleep(800 + Math.random() * 1500); // 0.8-2.3s random gap between tabs
      batchPromises.push(scrapeOneProduct(cdpBase, WebSocket, batch[k].url, DETAIL_JS).catch(() => ({ url: batch[k].url, data: {} })));
    }
    const batchResults = await Promise.all(batchPromises);

    // Random pause between batches (1-3 sec, occasionally 5-8 sec)
    const pauseMs = Math.random() < 0.15
      ? 5000 + Math.random() * 3000   // 15% chance: long pause (5-8s)
      : 1000 + Math.random() * 2000;  // 85% chance: short pause (1-3s)
    await sleep(pauseMs);

    let batchNew = 0;
    for (let j = 0; j < batch.length; j++) {
      const p = batch[j];
      const { data } = batchResults[j];
      const upc = data.upc || '';

      results.push(`${p.heb_id}|${upc}|${p.name}|${p.price}|${data.calories || ''}|${data.protein || ''}|${data.fat || ''}|${data.carbs || ''}|${data.sugar || ''}|${data.sodium || ''}|${data.fiber || ''}|${(data.ingredients || '').replace(/\|/g, ' ')}|${data.brand || ''}|${data.snap ? '1' : '0'}|${(data.allergens || '').replace(/\|/g, ' ')}|${data.size || ''}|${data.cholesterol || ''}`);

      if (upc) { totalWithUPC++; batchNew++; consecutiveFails = 0; }
      else { consecutiveFails++; }
    }

    totalNew += batchNew;
    productsSinceRotate += batch.length;

    const done_now = done.size + totalNew + (i + batch.length - totalNew);
    console.log(`[${i + batch.length}/${todo.length}] batch: ${batchNew}/${batch.length} UPCs | total UPCs: ${totalWithUPC} | ${elapsed}m`);

    // Auto-recover on 30 consecutive fails (3 full batches of 0)
    if (consecutiveFails >= 30) {
      console.log('\n  [BLOCKED] Rotating IP + restarting Chrome...');
      try { chrome.kill(); } catch {}
      await rotateTorIP();
      await sleep(5000);
      chrome = await launchChrome();
      consecutiveFails = 0;
      productsSinceRotate = 0;

      // Check if recovered
      const tabs = await fetchJSON(`${cdpBase}/json`);
      const title = tabs?.[0]?.title || '';
      console.log(`  [${title.includes('H-E-B') ? 'RECOVERED' : 'FAILED'}] ${title}`);
    }

    // Save every 2 minutes
    if (Date.now() - lastSave > 120000) {
      const header = 'heb_id|upc|name|price|calories|protein|fat|carbs|sugar|sodium|fiber|ingredients|brand|snap|allergens|size|cholesterol';
      writeFileSync(upcFile, [header, ...results].join('\n'));
      console.log(`  [SAVED ${results.length} results to disk]`);
      lastSave = Date.now();
    }
  }

  // Final save
  const header = 'heb_id|upc|name|price|calories|protein|fat|carbs|sugar|sodium|fiber|ingredients|brand|snap|allergens|size|cholesterol';
  writeFileSync(upcFile, [header, ...results].join('\n'));

  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  console.log(`\n=== COMPLETE: ${totalWithUPC} UPCs found in ${elapsed}m ===`);
  console.log(`Results saved to ${upcFile}`);

  try { chrome.kill(); } catch {}
}

main().catch(e => { console.error(e); process.exit(1); });
