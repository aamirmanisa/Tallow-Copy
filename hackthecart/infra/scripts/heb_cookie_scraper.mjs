/**
 * H-E-B COOKIE SCRAPER — 1000x faster
 * 1. Open ONE browser to solve Incapsula
 * 2. Steal cookies
 * 3. Use cookies with 50 concurrent HTTP requests (no browser needed)
 * 4. Extract __NEXT_DATA__ JSON from each page (UPC, nutrition, ingredients, everything)
 * 5. Refresh cookies every 20 minutes
 */
import { spawn, execSync } from 'child_process';
import { writeFileSync, readFileSync, existsSync } from 'fs';
import http from 'http';
import https from 'https';
import net from 'net';

const PORT = 9222;
const CONCURRENCY = 30;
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
    sock.on('connect', () => { sock.write('AUTHENTICATE ""\r\n'); setTimeout(() => { sock.write('SIGNAL NEWNYM\r\n'); setTimeout(() => { sock.end(); resolve(true); }, 500); }, 500); });
    sock.on('error', () => resolve(false));
    setTimeout(() => { try { sock.end(); } catch {} resolve(false); }, 3000);
  });
}

// Fetch via Tor SOCKS5 proxy with stolen cookies
async function fetchWithCookies(url, cookies) {
  const { SocksProxyAgent } = await import('socks-proxy-agent');
  const agent = new SocksProxyAgent('socks5h://127.0.0.1:9050');

  return new Promise((resolve) => {
    const parsedUrl = new URL(url);
    const options = {
      hostname: parsedUrl.hostname,
      port: 443,
      path: parsedUrl.pathname + parsedUrl.search,
      method: 'GET',
      agent,
      headers: {
        'Cookie': cookies,
        'User-Agent': 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36',
        'Accept': 'text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8',
        'Accept-Language': 'en-US,en;q=0.9',
        'Accept-Encoding': 'identity',
        'Referer': 'https://www.heb.com/',
        'Sec-Fetch-Dest': 'document',
        'Sec-Fetch-Mode': 'navigate',
        'Sec-Fetch-Site': 'same-origin',
      },
      timeout: 15000,
    };

    const req = https.request(options, res => {
      let data = '';
      res.on('data', c => data += c);
      res.on('end', () => resolve({ status: res.statusCode, body: data }));
    });
    req.on('error', () => resolve({ status: 0, body: '' }));
    req.on('timeout', () => { req.destroy(); resolve({ status: 0, body: '' }); });
    req.end();
  });
}

// Extract product data from __NEXT_DATA__ JSON in HTML
function extractProductData(html) {
  const d = {};

  // Method 1: __NEXT_DATA__ (richest source)
  const nextMatch = html.match(/<script id="__NEXT_DATA__"[^>]*>(.*?)<\/script>/s);
  if (nextMatch) {
    try {
      const nextData = JSON.parse(nextMatch[1]);
      const props = nextData?.props?.pageProps;
      const product = props?.productData || props?.product || props?.initialData?.product;

      if (product) {
        d.upc = product.gtin12 || product.twelveDigitUPC || product.gtin13 || product.upc || '';
        d.name = product.name || product.description || '';
        d.brand = product.brand?.name || product.brand || '';
        d.snap = product.isEbtSnapProduct || product.snapEligible || false;
        d.size = product.unitSize || product.size || '';

        // Price
        if (product.price) {
          d.price = product.price.listPrice || product.price.regular || product.price.salePrice || '';
        } else if (product.listPrice) {
          d.price = product.listPrice;
        }

        // Nutrition
        const nutri = product.nutritionFacts || product.nutrition || product.nutritionInformation;
        if (nutri) {
          if (Array.isArray(nutri)) {
            for (const n of nutri) {
              const name = (n.name || n.nutrientName || '').toLowerCase();
              const val = n.value || n.amount || n.quantity;
              if (name.includes('calorie')) d.calories = val;
              else if (name.includes('total fat')) d.fat = val;
              else if (name.includes('sodium')) d.sodium = val;
              else if (name.includes('total carb')) d.carbs = val;
              else if (name.includes('sugar') && !name.includes('added')) d.sugar = val;
              else if (name.includes('protein')) d.protein = val;
              else if (name.includes('fiber')) d.fiber = val;
              else if (name.includes('cholesterol')) d.cholesterol = val;
            }
          } else if (typeof nutri === 'object') {
            d.calories = nutri.calories || nutri.caloriesPerServing;
            d.fat = nutri.totalFat;
            d.sodium = nutri.sodium;
            d.carbs = nutri.totalCarbohydrates || nutri.totalCarbs;
            d.sugar = nutri.totalSugars || nutri.sugars;
            d.protein = nutri.protein;
            d.fiber = nutri.dietaryFiber || nutri.fiber;
          }
        }

        // Ingredients
        d.ingredients = product.ingredientStatement || product.ingredients || '';
        if (typeof d.ingredients === 'object') d.ingredients = '';

        // Allergens
        d.allergens = product.safetyWarning || product.allergens || '';
        if (typeof d.allergens === 'object') d.allergens = '';
      }
    } catch {}
  }

  // Method 2: JSON-LD fallback
  if (!d.upc) {
    const ldMatch = html.match(/<script type="application\/ld\+json">(.*?)<\/script>/gs);
    if (ldMatch) {
      for (const m of ldMatch) {
        try {
          const clean = m.replace(/<\/?script[^>]*>/g, '');
          const j = JSON.parse(clean);
          if (j.gtin13) d.upc = j.gtin13;
          else if (j.gtin12) d.upc = j.gtin12;
          else if (j.gtin) d.upc = j.gtin;
          else if (j.sku) d.upc = j.sku;
          if (j.brand) d.brand = typeof j.brand === 'string' ? j.brand : j.brand.name || '';
          if (j.name && !d.name) d.name = j.name;
        } catch {}
      }
    }
  }

  // Method 3: Regex fallback for nutrition in HTML
  if (!d.calories) {
    const calM = html.match(/Calories[\s:]*(\d+)/i);
    if (calM) d.calories = parseInt(calM[1]);
    const proM = html.match(/Protein[\s:]*(\d+\.?\d*)\s*g/i);
    if (proM) d.protein = parseFloat(proM[1]);
    const fatM = html.match(/Total Fat[\s:]*(\d+\.?\d*)\s*g/i);
    if (fatM) d.fat = parseFloat(fatM[1]);
    const sodM = html.match(/Sodium[\s:]*(\d+)\s*mg/i);
    if (sodM) d.sodium = parseInt(sodM[1]);
    const carbM = html.match(/Total Carb[\w]*[\s:]*(\d+\.?\d*)\s*g/i);
    if (carbM) d.carbs = parseFloat(carbM[1]);
    const sugM = html.match(/Sugars?[\s:]*(\d+\.?\d*)\s*g/i);
    if (sugM) d.sugar = parseFloat(sugM[1]);
    const fibM = html.match(/Fiber[\s:]*(\d+\.?\d*)\s*g/i);
    if (fibM) d.fiber = parseFloat(fibM[1]);
  }

  return d;
}

async function getCookiesFromBrowser() {
  const { default: WebSocket } = await import('ws');

  try { execSync('taskkill /F /IM chrome.exe 2>NUL', { stdio: 'pipe' }); } catch {}
  await sleep(2000);
  try { const fs = await import('fs'); fs.unlinkSync(PROFILE_DIR + '/SingletonLock'); } catch {}

  console.log('Launching Chrome to solve Incapsula...');
  const chrome = spawn('C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe', [
    `--remote-debugging-port=${PORT}`, '--no-sandbox',
    '--disable-blink-features=AutomationControlled',
    `--proxy-server=socks5://127.0.0.1:9050`,
    `--user-data-dir=${PROFILE_DIR}`, '--window-size=1280,720',
    'https://www.heb.com',
  ], { stdio: 'pipe' });

  await sleep(20000);

  const tabs = await fetchJSON(`http://127.0.0.1:${PORT}/json`);
  const tab = tabs?.find(t => t.url.includes('heb'));
  if (!tab) { console.error('No HEB tab'); chrome.kill(); return null; }

  console.log(`Title: ${tab.title}`);
  if (!tab.title.includes('H-E-B')) {
    console.log('Incapsula not solved, waiting 15 more seconds...');
    await sleep(15000);
  }

  // Extract cookies via CDP
  const ws = new WebSocket(tab.webSocketDebuggerUrl);
  await new Promise((r, j) => { ws.on('open', r); ws.on('error', j); });

  let msgId = 1;
  const pending = new Map();
  ws.on('message', raw => { const m = JSON.parse(raw.toString()); if (m.id && pending.has(m.id)) { pending.get(m.id)(m.result); pending.delete(m.id); } });
  function cdp(method, params = {}) {
    return new Promise(resolve => {
      const id = msgId++;
      pending.set(id, resolve);
      ws.send(JSON.stringify({ id, method, params }));
      setTimeout(() => { pending.delete(id); resolve(null); }, 10000);
    });
  }

  // Get ALL cookies for heb.com
  const cookieResult = await cdp('Network.getCookies', { urls: ['https://www.heb.com'] });
  const cookies = cookieResult?.cookies || [];

  const cookieString = cookies.map(c => `${c.name}=${c.value}`).join('; ');
  console.log(`Got ${cookies.length} cookies (${cookieString.length} chars)`);

  // Important cookies for Incapsula:
  const important = cookies.filter(c =>
    c.name.startsWith('incap_ses') ||
    c.name.startsWith('visid_incap') ||
    c.name === 'reese84' ||
    c.name === '_abck' ||
    c.name === 'bm_sz' ||
    c.name.includes('CURR_SESSION') ||
    c.name.includes('SHOPPING_STORE')
  );
  console.log(`Important cookies: ${important.map(c => c.name).join(', ')}`);

  ws.close();
  chrome.kill();

  return cookieString;
}

async function main() {
  console.log('=== H-E-B COOKIE SCRAPER — MAXIMUM SPEED ===');
  console.log(`Concurrency: ${CONCURRENCY} parallel HTTP requests\n`);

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

  // Get cookies from browser
  let cookies = await getCookiesFromBrowser();
  if (!cookies) { console.error('Failed to get cookies'); return; }

  // Test: fetch one product with cookies
  console.log('\nTesting cookie-based fetch...');
  const testResp = await fetchWithCookies(todo[0].url, cookies);
  console.log(`Test status: ${testResp.status}, body: ${testResp.body.length} chars`);
  const hasNextData = testResp.body.includes('__NEXT_DATA__');
  const hasJsonLd = testResp.body.includes('application/ld+json');
  console.log(`Has __NEXT_DATA__: ${hasNextData}, Has JSON-LD: ${hasJsonLd}`);

  if (testResp.status !== 200 || testResp.body.length < 1000) {
    console.error('Cookie fetch failed! Page might still be Incapsula challenge.');
    console.log('First 500 chars:', testResp.body.substring(0, 500));
    return;
  }

  // Test extraction
  const testData = extractProductData(testResp.body);
  console.log(`Test extract: UPC=${testData.upc}, calories=${testData.calories}, brand=${testData.brand}`);
  console.log(`\nCookie fetch WORKS! Starting bulk scrape...\n`);

  const results = [...existingResults];
  const startTime = Date.now();
  let totalWithUPC = done.size;
  let lastSave = Date.now();
  let cookieRefreshTime = Date.now();

  // Process in batches of CONCURRENCY
  for (let i = 0; i < todo.length; i += CONCURRENCY) {
    const batch = todo.slice(i, i + CONCURRENCY);
    const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);

    // Refresh cookies every 20 minutes
    if (Date.now() - cookieRefreshTime > 20 * 60 * 1000) {
      console.log('  [REFRESHING COOKIES]');
      cookies = await getCookiesFromBrowser();
      if (!cookies) { console.log('  Cookie refresh failed, continuing with old cookies'); }
      else { console.log('  Cookies refreshed'); cookieRefreshTime = Date.now(); }
    }

    // Fetch all pages in parallel
    const fetchPromises = batch.map(p => fetchWithCookies(p.url, cookies));
    const responses = await Promise.all(fetchPromises);

    let batchUPCs = 0;
    for (let j = 0; j < batch.length; j++) {
      const p = batch[j];
      const resp = responses[j];
      let data = {};

      if (resp.status === 200 && resp.body.length > 1000) {
        data = extractProductData(resp.body);
      }

      const upc = data.upc || '';
      if (upc) { totalWithUPC++; batchUPCs++; }

      results.push(`${p.heb_id}|${upc}|${data.name || p.name}|${data.price || p.price}|${data.calories||''}|${data.protein||''}|${data.fat||''}|${data.carbs||''}|${data.sugar||''}|${data.sodium||''}|${data.fiber||''}|${(data.ingredients||'').replace(/\|/g,' ')}|${data.brand||''}|${data.snap?'1':'0'}|${(data.allergens||'').replace(/\|/g,' ')}`);
    }

    const rate = ((i + batch.length) / ((Date.now() - startTime) / 60000)).toFixed(0);
    console.log(`[${i + batch.length}/${todo.length}] ${batchUPCs}/${batch.length} UPCs | total: ${totalWithUPC} | ${elapsed}m | ${rate}/min`);

    // Save every minute
    if (Date.now() - lastSave > 60000) {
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
  const withUPC = results.filter(r => r.split('|')[1]).length;
  const withNutrition = results.filter(r => r.split('|')[4]).length;
  console.log(`\n=== COMPLETE ===`);
  console.log(`  Total: ${results.length}`);
  console.log(`  With UPC: ${withUPC}`);
  console.log(`  With nutrition: ${withNutrition}`);
  console.log(`  Time: ${elapsed} minutes`);
  console.log(`  Rate: ${(results.length / parseFloat(elapsed)).toFixed(0)} products/min`);
}

main().catch(e => { console.error(e); process.exit(1); });
