/**
 * H-E-B UPC Scraper — visit each product detail page to extract UPC/GTIN
 * from JSON-LD structured data. Uses Tor + IP rotation.
 * Connects to already-running Chrome on port 9222.
 */
import { spawn, execSync } from 'child_process';
import { writeFileSync, readFileSync, existsSync } from 'fs';
import http from 'http';
import net from 'net';

const PORT = 9222;
const PROFILE_DIR = (process.env.TEMP || '/tmp') + '/heb-tor-max';

function fetchJSON(url) {
  return new Promise((resolve, reject) => {
    http.get(url, res => { let d=''; res.on('data',c=>d+=c); res.on('end',()=>{ try{resolve(JSON.parse(d))}catch{resolve(null)} }); }).on('error', () => resolve(null));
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

// Extract UPC + nutrition + ingredients from product detail page
const DETAIL_JS = `JSON.stringify((() => {
  const d = {};
  // UPC from JSON-LD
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
  // Nutrition
  const nutr = document.querySelector('[class*="nutrition" i], [class*="Nutrition" i]');
  if (nutr) {
    const txt = nutr.textContent;
    const cal = txt.match(/Calories[\\s:]*(\\d+)/i); if (cal) d.calories = parseInt(cal[1]);
    const fat = txt.match(/Total Fat[\\s:]*(\\d+\\.?\\d*)\\s*g/i); if (fat) d.fat = parseFloat(fat[1]);
    const sod = txt.match(/Sodium[\\s:]*(\\d+)\\s*mg/i); if (sod) d.sodium = parseInt(sod[1]);
    const carb = txt.match(/Total Carb[\\w]*[\\s:]*(\\d+\\.?\\d*)\\s*g/i); if (carb) d.carbs = parseFloat(carb[1]);
    const sug = txt.match(/(?:Total )?Sugars?[\\s:]*(\\d+\\.?\\d*)\\s*g/i); if (sug) d.sugar = parseFloat(sug[1]);
    const pro = txt.match(/Protein[\\s:]*(\\d+\\.?\\d*)\\s*g/i); if (pro) d.protein = parseFloat(pro[1]);
    const fib = txt.match(/Fiber[\\s:]*(\\d+\\.?\\d*)\\s*g/i); if (fib) d.fiber = parseFloat(fib[1]);
  }
  // Ingredients
  const ingr = document.querySelector('[class*="ingredient" i], [class*="Ingredient" i]');
  if (ingr) d.ingredients = ingr.textContent.trim().substring(0, 500);
  // SNAP
  d.snap = /snap|ebt/i.test(document.body.textContent || '');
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

async function connectCDP() {
  const { default: WebSocket } = await import('ws');
  const tabs = await fetchJSON(`http://127.0.0.1:${PORT}/json`);
  const tab = tabs?.find(t => t.url.includes('heb')) || tabs?.[0];
  if (!tab) return null;

  const ws = new WebSocket(tab.webSocketDebuggerUrl);
  await new Promise((r, j) => { ws.on('open', r); ws.on('error', j); setTimeout(() => j(new Error('ws timeout')), 10000); });

  let msgId = 1;
  const pending = new Map();
  ws.on('message', raw => { const m = JSON.parse(raw.toString()); if (m.id && pending.has(m.id)) { pending.get(m.id)(m.result); pending.delete(m.id); } });

  function cdp(method, params = {}) {
    return new Promise(resolve => {
      const id = msgId++;
      pending.set(id, resolve);
      ws.send(JSON.stringify({ id, method, params }));
      setTimeout(() => { pending.delete(id); resolve(null); }, 20000);
    });
  }

  const t = await cdp('Runtime.evaluate', { expression: 'document.title', returnByValue: true });
  return { ws, cdp, title: t?.result?.value || '' };
}

async function main() {
  console.log('=== H-E-B UPC SCRAPER — Product Detail Pages ===\n');

  // Load product URLs from CSV
  const csvPath = '../../import/data/heb_products.csv';
  const lines = readFileSync(csvPath, 'utf8').split('\n').slice(1).filter(l => l.trim());
  const products = lines.map(l => {
    const p = l.split('|');
    return { name: p[0], price: p[1], url: p[4], heb_id: (p[4]||'').match(/\/(\d+)$/)?.[1] || '' };
  }).filter(p => p.url && p.heb_id);

  // Load already-scraped UPCs to resume
  const upcFile = '../../import/data/heb_upcs.csv';
  const done = new Set();
  if (existsSync(upcFile)) {
    for (const line of readFileSync(upcFile, 'utf8').split('\n').slice(1)) {
      const id = line.split('|')[0];
      if (id) done.add(id);
    }
  }
  const todo = products.filter(p => !done.has(p.heb_id));
  console.log(`Total products: ${products.length}, already done: ${done.size}, remaining: ${todo.length}\n`);

  if (todo.length === 0) { console.log('All done!'); return; }

  // Launch Chrome with Tor
  let chrome = await launchChrome();
  let conn = await connectCDP();

  if (!conn || !conn.title.includes('H-E-B')) {
    console.log(`Title: "${conn?.title}" — rotating IP...`);
    await rotateTorIP(); await sleep(5000);
    chrome = await launchChrome();
    conn = await connectCDP();
  }

  if (!conn) { console.error('Cannot connect'); return; }
  console.log(`Connected: ${conn.title}\n`);

  const startTime = Date.now();
  const results = [];
  let consecutiveFails = 0;
  let lastSave = Date.now();

  for (let i = 0; i < todo.length; i++) {
    const p = todo[i];
    const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);

    // Rotate IP every 100 pages
    if (i > 0 && i % 100 === 0) {
      process.stdout.write('  [ROTATING IP] ');
      await rotateTorIP();
      await sleep(2000);
      console.log('done');
    }

    // Visit product page
    await conn.cdp('Page.navigate', { url: p.url });
    await sleep(4000);

    const r = await conn.cdp('Runtime.evaluate', { expression: DETAIL_JS, returnByValue: true });
    let detail = {};
    if (r?.result?.value) {
      try { detail = JSON.parse(r.result.value); } catch {}
    }

    const upc = detail.upc || '';
    results.push({
      heb_id: p.heb_id,
      upc,
      name: p.name,
      price: p.price,
      calories: detail.calories || '',
      protein: detail.protein || '',
      fat: detail.fat || '',
      carbs: detail.carbs || '',
      sugar: detail.sugar || '',
      sodium: detail.sodium || '',
      fiber: detail.fiber || '',
      ingredients: (detail.ingredients || '').replace(/\|/g, ' ').replace(/\n/g, ' '),
      brand: detail.brand || '',
      snap: detail.snap ? '1' : '0',
    });

    if (upc) consecutiveFails = 0;
    else consecutiveFails++;

    if (upc || i % 50 === 0) {
      console.log(`[${i+1}/${todo.length}] ${p.name.substring(0, 45)} → UPC: ${upc || 'NONE'} (${elapsed}m, ${results.filter(r=>r.upc).length} found)`);
    }

    // Auto-recover on 15 consecutive fails
    if (consecutiveFails >= 15) {
      console.log('\n  [BLOCKED] Rotating IP + restarting Chrome...');
      conn.ws.close();
      await rotateTorIP(); await sleep(5000);
      chrome = await launchChrome();
      conn = await connectCDP();
      if (conn) console.log(`  [RECOVERED] ${conn.title}`);
      consecutiveFails = 0;
    }

    // Save every 3 minutes
    if (Date.now() - lastSave > 180000) {
      saveResults(results, upcFile);
      console.log(`  [SAVED ${results.length} results]`);
      lastSave = Date.now();
    }
  }

  saveResults(results, upcFile);
  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  const found = results.filter(r => r.upc).length;
  console.log(`\n=== COMPLETE: ${found}/${results.length} UPCs found in ${elapsed}m ===`);

  conn.ws.close();
  try { chrome.kill(); } catch {}
}

function saveResults(results, path) {
  const header = 'heb_id|upc|name|price|calories|protein|fat|carbs|sugar|sodium|fiber|ingredients|brand|snap';
  const lines = [header, ...results.map(r =>
    `${r.heb_id}|${r.upc}|${r.name}|${r.price}|${r.calories}|${r.protein}|${r.fat}|${r.carbs}|${r.sugar}|${r.sodium}|${r.fiber}|${r.ingredients}|${r.brand}|${r.snap}`
  )];
  writeFileSync(path, lines.join('\n'));
}

main().catch(e => { console.error(e); process.exit(1); });
