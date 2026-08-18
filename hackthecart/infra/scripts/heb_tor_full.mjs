/**
 * H-E-B FULL CATALOG — Chrome + Tor IP Rotation
 * Routes Chrome through Tor SOCKS5 proxy to bypass Incapsula.
 * Rotates Tor circuit every 50 products for fresh IPs.
 * Extracts products from rendered pages via CDP.
 *
 * Usage: node heb_tor_full.mjs [--limit N]
 */
import { execSync, spawn } from 'child_process';
import { writeFileSync, readFileSync, existsSync } from 'fs';
import http from 'http';
import net from 'net';
import path from 'path';

const DATA_DIR = path.resolve(import.meta.dirname, '../../data/csv');
const OUT_FILE = path.join(DATA_DIR, 'HEB_full.csv');
const CHECKPOINT = path.join(DATA_DIR, '.heb_tor_checkpoint.json');
const CDP_PORT = 9333;
const TOR_SOCKS = '127.0.0.1:9050';
const TOR_CONTROL = 9051;

const args = process.argv.slice(2);
const limitIdx = args.indexOf('--limit');
const LIMIT = limitIdx >= 0 ? parseInt(args[limitIdx + 1]) : 5000;

function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }

function fetchJSON(url) {
  return new Promise((resolve) => {
    http.get(url, { timeout: 5000 }, res => {
      let d = '';
      res.on('data', c => d += c);
      res.on('end', () => { try { resolve(JSON.parse(d)); } catch { resolve(null); } });
    }).on('error', () => resolve(null));
  });
}

// Rotate Tor circuit for new IP
async function rotateTorIP() {
  return new Promise((resolve) => {
    const client = net.createConnection(TOR_CONTROL, '127.0.0.1', () => {
      client.write('AUTHENTICATE ""\r\n');
      client.write('SIGNAL NEWNYM\r\n');
      setTimeout(() => { client.end(); resolve(true); }, 500);
    });
    client.on('error', () => resolve(false));
    setTimeout(() => { try { client.end(); } catch {} resolve(false); }, 2000);
  });
}

async function launchChromeTor() {
  // Kill existing
  try { execSync('taskkill /F /IM chrome.exe 2>nul', { stdio: 'pipe' }); } catch {}
  await sleep(1000);

  const profileDir = (process.env.TEMP || '/tmp') + '/heb-tor-' + Date.now();
  const chrome = spawn('C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe', [
    `--remote-debugging-port=${CDP_PORT}`,
    `--proxy-server=socks5://${TOR_SOCKS}`,
    '--no-sandbox',
    '--disable-blink-features=AutomationControlled',
    '--disable-infobars',
    '--disable-extensions',
    '--no-first-run',
    '--disable-background-networking',
    '--user-agent=Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36',
    '--window-size=1920,1080',
    `--user-data-dir=${profileDir}`,
    'about:blank',
  ], { stdio: 'pipe', detached: true });

  for (let i = 0; i < 20; i++) {
    await sleep(500);
    const info = await fetchJSON(`http://127.0.0.1:${CDP_PORT}/json/version`);
    if (info?.Browser) {
      console.log(`Chrome+Tor ready: ${info.Browser}`);
      return chrome;
    }
  }
  throw new Error('Chrome failed to start');
}

async function scrapeURL(url, label) {
  const { default: WebSocket } = await import('ws');
  const tab = await fetchJSON(`http://127.0.0.1:${CDP_PORT}/json/new?url=${encodeURIComponent(url)}`);
  if (!tab?.webSocketDebuggerUrl) return [];

  const ws = new WebSocket(tab.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    ws.on('open', resolve);
    ws.on('error', reject);
    setTimeout(reject, 10000);
  }).catch(() => null);

  if (ws.readyState !== 1) return [];

  let msgId = 1;
  const pending = new Map();
  ws.on('message', (data) => {
    try {
      const msg = JSON.parse(data.toString());
      if (msg.id && pending.has(msg.id)) {
        pending.get(msg.id)(msg.result);
        pending.delete(msg.id);
      }
    } catch {}
  });

  function send(method, params = {}) {
    return new Promise((resolve) => {
      const id = msgId++;
      pending.set(id, resolve);
      try { ws.send(JSON.stringify({ id, method, params })); } catch { resolve(null); }
      setTimeout(() => { pending.delete(id); resolve(null); }, 15000);
    });
  }

  // Wait for page load + Incapsula challenge resolution
  await sleep(6000);

  // Check if we got past Incapsula
  const titleCheck = await send('Runtime.evaluate', {
    expression: 'document.title',
    returnByValue: true,
  });
  const title = titleCheck?.result?.value || '';
  if (title.includes('Request Unsuccessful') || title === '') {
    // Still on Incapsula challenge — wait more
    await sleep(5000);
  }

  // Scroll to load products
  await send('Runtime.evaluate', { expression: 'window.scrollTo(0, document.body.scrollHeight)' });
  await sleep(2000);
  await send('Runtime.evaluate', { expression: 'window.scrollTo(0, document.body.scrollHeight * 2)' });
  await sleep(1500);

  // Extract products
  const result = await send('Runtime.evaluate', {
    expression: `JSON.stringify((() => {
      const products = [];
      const seen = new Set();

      // JSON-LD
      document.querySelectorAll('script[type="application/ld+json"]').forEach(s => {
        try {
          const d = JSON.parse(s.textContent);
          const items = d['@type'] === 'ItemList' ? d.itemListElement : [d];
          items.forEach(item => {
            const p = item.item || item;
            if (p.name && !seen.has(p.name)) {
              seen.add(p.name);
              products.push({
                name: p.name, brand: typeof p.brand === 'string' ? p.brand : p.brand?.name || '',
                upc: p.gtin13 || p.gtin || p.sku || '',
                price: p.offers?.price || '', image: typeof p.image === 'string' ? p.image : '',
              });
            }
          });
        } catch {}
      });

      // DOM fallback
      document.querySelectorAll('a[href*="/product-detail/"]').forEach(link => {
        const card = link.closest('[class*="product"]') || link.parentElement;
        const nameEl = card?.querySelector('[class*="title"], [class*="name"], h3') || link;
        const name = nameEl?.textContent?.trim();
        if (!name || name.length < 3 || seen.has(name)) return;
        seen.add(name);
        const priceEl = card?.querySelector('[class*="price"]');
        const img = card?.querySelector('img[src*="heb"]');
        products.push({
          name: name.substring(0, 150), brand: '', upc: '',
          price: priceEl?.textContent?.match(/\\$(\\d+\\.\\d+)/)?.[1] || '',
          image: img?.src?.split('?')[0] || '',
        });
      });

      return products;
    })())`,
    returnByValue: true,
  });

  const products = [];
  if (result?.result?.value) {
    try { products.push(...JSON.parse(result.result.value)); } catch {}
  }

  try { ws.close(); } catch {}
  try { await fetchJSON(`http://127.0.0.1:${CDP_PORT}/json/close/${tab.id}`); } catch {}

  return products;
}

function escCSV(s) {
  s = (s || '').replace(/\r?\n/g, ' ').trim();
  return s.includes(',') || s.includes('"') ? `"${s.replace(/"/g, '""')}"` : s;
}

async function main() {
  console.log('=== H-E-B FULL CATALOG — TOR + CHROME ===\n');

  try { await import('ws'); } catch {
    execSync('npm install ws', { cwd: import.meta.dirname });
  }

  // Check Tor
  const torRotated = await rotateTorIP();
  console.log(`Tor circuit rotation: ${torRotated ? 'OK' : 'FAILED (no control port — IPs will not rotate)'}`);

  const chrome = await launchChromeTor();

  // First test: can we reach H-E-B through Tor?
  console.log('\nTesting H-E-B access via Tor...');
  const testProducts = await scrapeURL('https://www.heb.com/category/shop/dairy/490023', 'test');
  console.log(`Test page: ${testProducts.length} products found`);

  if (testProducts.length === 0) {
    console.log('\nIncapsula still blocking via Tor. Trying with longer wait...');
    const test2 = await scrapeURL('https://www.heb.com/search?q=milk', 'test2');
    console.log(`Search test: ${test2.length} products`);
    if (test2.length === 0) {
      console.log('\nH-E-B is blocking all automated access (Tor exit nodes are flagged).');
      console.log('Options:');
      console.log('  1. Use residential proxy (not Tor)');
      console.log('  2. Use Playwright with stealth plugin');
      console.log('  3. Use a VPN with residential IPs');
      chrome.kill();
      return;
    }
  }

  // Load checkpoint
  const seen = new Map();
  if (existsSync(CHECKPOINT)) {
    const cp = JSON.parse(readFileSync(CHECKPOINT, 'utf8'));
    for (const [k, v] of Object.entries(cp)) seen.set(k, v);
    console.log(`\nResuming: ${seen.size} products\n`);
  }

  const CATEGORIES = [
    '/category/shop/dairy/490023', '/category/shop/fruit-vegetables/490020',
    '/category/shop/meat-seafood/490021', '/category/shop/bakery-bread/490051',
    '/category/shop/pantry/490025', '/category/shop/snacks-candy/490027',
    '/category/shop/beverages/490024', '/category/shop/frozen/490022',
    '/category/shop/breakfast/490050', '/category/shop/condiments-sauces/490031',
    '/category/shop/deli/490049',
  ];

  const startTime = Date.now();
  let rotations = 0;

  for (const cat of CATEGORIES) {
    if (seen.size >= LIMIT) break;

    for (let page = 1; page <= 10; page++) {
      const url = `https://www.heb.com${cat}?page=${page}`;
      const products = await scrapeURL(url, cat);

      let newCount = 0;
      for (const p of products) {
        const key = p.upc || p.name;
        if (!seen.has(key)) { seen.set(key, p); newCount++; }
      }

      const catName = cat.split('/').pop();
      console.log(`${catName} p${page}: ${products.length} found, +${newCount} new (total: ${seen.size})`);

      if (products.length < 5) break;

      // Rotate Tor IP every 50 products
      if (seen.size % 50 < 10 && torRotated) {
        await rotateTorIP();
        rotations++;
        await sleep(3000); // wait for new circuit
      }
    }

    writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));
  }

  // Write output
  const header = 'Name,Brand,UPC,Price,Image URL';
  const rows = [...seen.values()].map(p =>
    [escCSV(p.name), escCSV(p.brand), p.upc || '', p.price || '', p.image || ''].join(',')
  );
  writeFileSync(OUT_FILE, [header, ...rows].join('\n') + '\n');

  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  console.log(`\n=== COMPLETE: ${seen.size} products | ${rotations} IP rotations | ${elapsed}m ===`);
  console.log(`Output: ${OUT_FILE}`);

  chrome.kill();
}

main().catch(e => { console.error(e); process.exit(1); });
