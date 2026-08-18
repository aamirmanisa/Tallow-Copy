/**
 * H-E-B UPC Scraper — 5 PRE-WARMED TABS, navigate in parallel.
 * Strategy: Create 5 tabs, solve Incapsula in each, then navigate them
 * to different product pages simultaneously. Cookies are shared across tabs
 * because they're in the same browser process.
 */
import { spawn, execSync } from 'child_process';
import { writeFileSync, readFileSync, existsSync } from 'fs';
import http from 'http';
import net from 'net';

const PORT = 9222;
const NUM_TABS = 5;
const PROFILE_DIR = (process.env.TEMP || '/tmp') + '/heb-tor-max';

function fetchJSON(url) {
  return new Promise((resolve, reject) => {
    const req = http.get(url, res => { let d=''; res.on('data',c=>d+=c); res.on('end',()=>{ try{resolve(JSON.parse(d))}catch{resolve(null)} }); });
    req.on('error', () => resolve(null));
    req.setTimeout(10000, () => { req.destroy(); resolve(null); });
  });
}
const sleep = ms => new Promise(r => setTimeout(r, ms));
const randSleep = (min, max) => sleep(min + Math.random() * (max - min));

function rotateTorIP() {
  return new Promise(resolve => {
    const sock = net.createConnection(9051, '127.0.0.1');
    sock.on('connect', () => { sock.write('AUTHENTICATE ""\r\n'); setTimeout(() => { sock.write('SIGNAL NEWNYM\r\n'); setTimeout(() => { sock.end(); resolve(true); }, 500); }, 500); });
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
    } catch {}
  }
  const nutr = document.querySelector('[class*="nutrition" i], [class*="Nutrition" i]');
  if (nutr) {
    const t = nutr.textContent;
    const cal = t.match(/Calories[\\s:]*(\\d+)/i); if (cal) d.calories = parseInt(cal[1]);
    const fat = t.match(/Total Fat[\\s:]*(\\d+\\.?\\d*)\\s*g/i); if (fat) d.fat = parseFloat(fat[1]);
    const sod = t.match(/Sodium[\\s:]*(\\d+)\\s*mg/i); if (sod) d.sodium = parseInt(sod[1]);
    const carb = t.match(/Total Carb[\\w]*[\\s:]*(\\d+\\.?\\d*)\\s*g/i); if (carb) d.carbs = parseFloat(carb[1]);
    const sug = t.match(/(?:Total )?Sugars?[\\s:]*(\\d+\\.?\\d*)\\s*g/i); if (sug) d.sugar = parseFloat(sug[1]);
    const pro = t.match(/Protein[\\s:]*(\\d+\\.?\\d*)\\s*g/i); if (pro) d.protein = parseFloat(pro[1]);
    const fib = t.match(/Fiber[\\s:]*(\\d+\\.?\\d*)\\s*g/i); if (fib) d.fiber = parseFloat(fib[1]);
  }
  const ingr = document.querySelector('[class*="ingredient" i]');
  if (ingr) d.ingredients = ingr.textContent.trim().substring(0, 500);
  const allerg = document.querySelector('[class*="allergen" i], [class*="Contains"]');
  if (allerg) d.allergens = allerg.textContent.trim().substring(0, 200);
  d.snap = /snap|ebt/i.test(document.body.textContent || '');
  return d;
})())`;

class CDPTab {
  constructor(ws, WebSocket) {
    this.ws = new WebSocket(ws);
    this.msgId = 1;
    this.pending = new Map();
    this.ready = new Promise((r, j) => {
      this.ws.on('open', r);
      this.ws.on('error', j);
      setTimeout(() => j('timeout'), 10000);
    });
    this.ws.on('message', raw => {
      const m = JSON.parse(raw.toString());
      if (m.id && this.pending.has(m.id)) { this.pending.get(m.id)(m.result); this.pending.delete(m.id); }
    });
  }
  cdp(method, params = {}) {
    return new Promise(resolve => {
      const id = this.msgId++;
      this.pending.set(id, resolve);
      this.ws.send(JSON.stringify({ id, method, params }));
      setTimeout(() => { this.pending.delete(id); resolve(null); }, 15000);
    });
  }
  async navigate(url) { return this.cdp('Page.navigate', { url }); }
  async evaluate(js) { return this.cdp('Runtime.evaluate', { expression: js, returnByValue: true }); }
  close() { try { this.ws.close(); } catch {} }
}

async function main() {
  console.log(`=== H-E-B UPC SCRAPER — ${NUM_TABS} PARALLEL TABS (pre-warmed) ===\n`);
  const { default: WebSocket } = await import('ws');

  // Load products + resume state
  const csvPath = '../../import/data/heb_products.csv';
  const lines = readFileSync(csvPath, 'utf8').split('\n').slice(1).filter(l => l.trim());
  const products = lines.map(l => {
    const p = l.split('|');
    return { name: p[0], price: p[1], url: p[4], heb_id: (p[4]||'').match(/\/(\d+)$/)?.[1] || '' };
  }).filter(p => p.url && p.heb_id);

  const upcFile = '../../import/data/heb_upcs.csv';
  const done = new Set();
  const existingResults = [];
  if (existsSync(upcFile)) {
    for (const line of readFileSync(upcFile, 'utf8').split('\n').slice(1)) {
      const id = line.split('|')[0]; if (id) { done.add(id); existingResults.push(line); }
    }
  }
  const todo = products.filter(p => !done.has(p.heb_id));
  console.log(`Total: ${products.length}, done: ${done.size}, remaining: ${todo.length}\n`);

  // Launch Chrome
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

  console.log('Waiting 20s for Incapsula on main tab...');
  await sleep(20000);

  // Create additional tabs — they share the browser's cookie jar
  console.log(`Creating ${NUM_TABS - 1} additional tabs...`);
  const cdpBase = `http://127.0.0.1:${PORT}`;
  for (let t = 0; t < NUM_TABS - 1; t++) {
    await fetchJSON(`${cdpBase}/json/new?url=https://www.heb.com`);
    await randSleep(2000, 4000); // Human-like gap between opening tabs
  }

  // Wait for all tabs to solve Incapsula
  console.log('Waiting 15s for all tabs to settle...');
  await sleep(15000);

  // Get all tab WebSocket URLs
  const allTabs = await fetchJSON(`${cdpBase}/json`);
  const hebTabs = (allTabs || []).filter(t => t.url.includes('heb.com') && t.webSocketDebuggerUrl);
  console.log(`${hebTabs.length} HEB tabs ready`);

  if (hebTabs.length === 0) {
    console.error('No tabs available!');
    chrome.kill();
    return;
  }

  // Check titles
  for (const t of hebTabs) {
    console.log(`  Tab: ${t.title}`);
  }

  // Connect CDP to each tab
  const tabs = [];
  for (const t of hebTabs.slice(0, NUM_TABS)) {
    const tab = new CDPTab(t.webSocketDebuggerUrl, WebSocket);
    try { await tab.ready; tabs.push(tab); } catch { console.log('  Tab connection failed'); }
  }
  console.log(`\n${tabs.length} tabs connected, starting parallel scrape...\n`);

  const results = [...existingResults];
  const startTime = Date.now();
  let totalWithUPC = done.size;
  let consecutiveFails = 0;
  let lastSave = Date.now();
  let productsSinceRotate = 0;

  // Process in chunks of tabs.length
  for (let i = 0; i < todo.length; i += tabs.length) {
    const batch = todo.slice(i, i + tabs.length);
    const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);

    // Rotate IP every 200 products
    if (productsSinceRotate >= 200) {
      process.stdout.write('  [ROTATING IP] ');
      await rotateTorIP();
      await sleep(3000);
      productsSinceRotate = 0;
      console.log('done');
    }

    // Navigate all tabs simultaneously
    const navPromises = batch.map((p, j) => tabs[j % tabs.length].navigate(p.url));
    await Promise.all(navPromises);

    // Human-like wait — 4-6 seconds
    await randSleep(4000, 6000);

    // Scroll in each tab (human behavior)
    await Promise.all(tabs.slice(0, batch.length).map(t =>
      t.evaluate('window.scrollTo(0, 300 + Math.random() * 500)')
    ));
    await randSleep(500, 1200);

    // Extract data from all tabs simultaneously
    const evalPromises = batch.map((_, j) => tabs[j % tabs.length].evaluate(DETAIL_JS));
    const evalResults = await Promise.all(evalPromises);

    let batchUPCs = 0;
    for (let j = 0; j < batch.length; j++) {
      const p = batch[j];
      let data = {};
      const r = evalResults[j];
      if (r?.result?.value) { try { data = JSON.parse(r.result.value); } catch {} }

      results.push(`${p.heb_id}|${data.upc||''}|${p.name}|${p.price}|${data.calories||''}|${data.protein||''}|${data.fat||''}|${data.carbs||''}|${data.sugar||''}|${data.sodium||''}|${data.fiber||''}|${(data.ingredients||'').replace(/\|/g,' ')}|${data.brand||''}|${data.snap?'1':'0'}|${(data.allergens||'').replace(/\|/g,' ')}`);

      if (data.upc) { totalWithUPC++; batchUPCs++; consecutiveFails = 0; }
      else consecutiveFails++;
    }

    productsSinceRotate += batch.length;
    console.log(`[${i + batch.length}/${todo.length}] ${batchUPCs}/${batch.length} UPCs | total: ${totalWithUPC} | ${elapsed}m`);

    // Random between-batch pause
    await randSleep(800, 2500);

    // Auto-recover
    if (consecutiveFails >= 25) {
      console.log('\n  [BLOCKED] Rotating + restarting...');
      tabs.forEach(t => t.close());
      try { chrome.kill(); } catch {}
      await rotateTorIP(); await sleep(5000);
      // Re-launch would need full restart — for now just save and exit
      console.log('  Saving progress and exiting. Re-run to continue.');
      break;
    }

    // Save every 2 min
    if (Date.now() - lastSave > 120000) {
      const header = 'heb_id|upc|name|price|calories|protein|fat|carbs|sugar|sodium|fiber|ingredients|brand|snap|allergens';
      writeFileSync(upcFile, [header, ...results].join('\n'));
      console.log(`  [SAVED ${results.length}]`);
      lastSave = Date.now();
    }
  }

  // Final save
  const header = 'heb_id|upc|name|price|calories|protein|fat|carbs|sugar|sodium|fiber|ingredients|brand|snap|allergens';
  writeFileSync(upcFile, [header, ...results].join('\n'));
  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  console.log(`\n=== ${totalWithUPC} UPCs in ${elapsed}m ===`);

  tabs.forEach(t => t.close());
  try { chrome.kill(); } catch {}
}

main().catch(e => { console.error(e); process.exit(1); });
