/**
 * H-E-B MAX SCRAPER — Tor IP rotation, auto-recovery, scrape until 40K+
 * Rotates Tor circuit every 50 searches. Restarts Chrome on block.
 */
import { spawn, execSync } from 'child_process';
import { writeFileSync, readFileSync, existsSync, unlinkSync } from 'fs';
import http from 'http';
import net from 'net';

const PORT = 9222;
const TOR_SOCKS = 9050;
const TOR_CONTROL = 9051;
const PROFILE_DIR = (process.env.TEMP || '/tmp') + '/heb-tor-max';

function fetchJSON(url) {
  return new Promise((resolve, reject) => {
    http.get(url, res => { let d=''; res.on('data',c=>d+=c); res.on('end',()=>{ try{resolve(JSON.parse(d))}catch{resolve(null)} }); }).on('error', () => resolve(null));
  });
}
const sleep = ms => new Promise(r => setTimeout(r, ms));

// Signal Tor to get a new circuit (new IP)
function rotateTorIP() {
  return new Promise(resolve => {
    const sock = net.createConnection(TOR_CONTROL, '127.0.0.1');
    sock.on('connect', () => {
      sock.write('AUTHENTICATE ""\r\n');
      setTimeout(() => {
        sock.write('SIGNAL NEWNYM\r\n');
        setTimeout(() => { sock.end(); resolve(true); }, 500);
      }, 500);
    });
    sock.on('error', () => resolve(false));
    setTimeout(() => { try { sock.end(); } catch {} resolve(false); }, 3000);
  });
}

// Get current Tor IP
async function getTorIP() {
  try {
    return new Promise((resolve) => {
      const req = http.request({ host: '127.0.0.1', port: TOR_SOCKS, method: 'GET' }, () => {});
      req.on('error', () => resolve('unknown'));
      req.end();
      // Use curl instead
      try {
        const ip = execSync('curl -s --socks5-hostname 127.0.0.1:9050 https://check.torproject.org/api/ip 2>/dev/null', { timeout: 10000 }).toString();
        const m = ip.match(/"IP":"([^"]+)"/);
        resolve(m ? m[1] : 'unknown');
      } catch { resolve('unknown'); }
    });
  } catch { return 'unknown'; }
}

const EXTRACT_JS = `JSON.stringify((() => {
  const items = []; const seen = new Set();
  document.querySelectorAll('a[href*="/product-detail/"]').forEach(a => {
    const href = a.getAttribute('href');
    if (!href || seen.has(href)) return; seen.add(href);
    const card = a.closest('[data-qe-id]') || a.closest('[class*="product"]') || a.closest('[class*="Product"]') || a.parentElement;
    if (!card) return;
    let name = '';
    const h = card.querySelector('h2,h3,[data-qe-id="productTitle"]');
    if (h) name = h.textContent.trim();
    if (!name) { const t = a.textContent.trim().split('\\n')[0]; if (t.length > 3 && t.length < 200) name = t; }
    if (name.length < 3) return;
    let price = ''; const txt = card.textContent || '';
    const pm = txt.match(/\\$(\\d+\\.\\d{2})/); if (pm) price = pm[1];
    let img = ''; const ie = card.querySelector('img[src*="heb.com"]'); if (ie) img = (ie.src||'').split('?')[0];
    const snap = /snap|ebt/i.test(txt);
    let size = ''; const sm = txt.match(/(\\d+\\.?\\d*)\\s*(oz|fl oz|lb|ct|gal|ml|pk|count|each|ea)/i); if (sm) size = sm[0].trim();
    items.push(name.replace(/\\|/g,' ').replace(/\\n/g,' ') + '|' + price + '|' + size + '|' + img + '|https://www.heb.com' + href + '|' + (snap?'1':'0'));
  });
  return items;
})())`;

async function launchChrome() {
  try { execSync('taskkill /F /IM chrome.exe 2>NUL', { stdio: 'pipe' }); } catch {}
  await sleep(2000);
  try { unlinkSync(PROFILE_DIR + '/SingletonLock'); } catch {}

  const chrome = spawn('C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe', [
    `--remote-debugging-port=${PORT}`, '--no-sandbox',
    '--disable-blink-features=AutomationControlled',
    `--proxy-server=socks5://127.0.0.1:${TOR_SOCKS}`,
    `--user-data-dir=${PROFILE_DIR}`, '--window-size=1280,720',
    'https://www.heb.com',
  ], { stdio: 'pipe' });

  await sleep(20000); // Wait for Incapsula
  return chrome;
}

async function connectCDP() {
  const { default: WebSocket } = await import('ws');
  const tabs = await fetchJSON(`http://127.0.0.1:${PORT}/json`);
  const tab = tabs?.find(t => t.url.includes('heb')) || tabs?.[0];
  if (!tab) return null;

  const ws = new WebSocket(tab.webSocketDebuggerUrl);
  await new Promise((r, j) => { ws.on('open', r); ws.on('error', j); setTimeout(() => j(new Error('timeout')), 10000); });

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

  // Check title
  const t = await cdp('Runtime.evaluate', { expression: 'document.title', returnByValue: true });
  const title = t?.result?.value || '';

  return { ws, cdp, title };
}

async function main() {
  console.log('=== H-E-B MAX SCRAPER — TOR IP ROTATION ===\n');

  // Load existing
  const allProducts = new Map();
  const csvPath = '../../import/data/heb_products.csv';
  if (existsSync(csvPath)) {
    const lines = readFileSync(csvPath, 'utf8').split('\n').slice(1);
    for (const line of lines) {
      const parts = line.split('|');
      if (parts.length >= 5 && parts[4]) allProducts.set(parts[4], { name: parts[0], price: parts[1], size: parts[2], image: parts[3], url: parts[4], snap: parts[5]==='1', department: parts[6]||'' });
    }
    console.log(`Loaded ${allProducts.size} existing products`);
  }

  // Build search terms: letters + 2-letter combos + food words
  const letters = 'abcdefghijklmnopqrstuvwxyz'.split('');
  const twoLetters = [];
  for (const a of letters) for (const b of letters) twoLetters.push(a + b);
  const foodWords = [
    'milk','eggs','bread','chicken','beef','pork','turkey','fish','shrimp','cheese',
    'yogurt','butter','juice','water','soda','coffee','tea','cereal','rice','pasta',
    'beans','soup','sauce','chips','cookies','candy','ice cream','frozen','pizza',
    'bacon','sausage','banana','apple','orange','avocado','tomato','potato','onion',
    'lettuce','broccoli','carrots','peppers','garlic','corn','mushroom','spinach',
    'flour','sugar','oil','nuts','honey','tortilla','salsa','ketchup','mustard',
    'mayo','ranch','hot sauce','crackers','granola','ramen','hummus','tofu',
    'oat milk','almond milk','organic','gluten free','vegan','keto','protein',
    'baby food','dog food','cat food','paper towels','detergent','shampoo',
    'beer','wine','deli meat','cream cheese','sour cream','trail mix',
    'energy drink','sparkling water','peanut butter','maple syrup',
  ];
  const allSearches = [...foodWords, ...letters, ...twoLetters];
  console.log(`${allSearches.length} total searches\n`);

  const startTime = Date.now();
  let chrome = await launchChrome();
  let conn = await connectCDP();
  let consecutiveFails = 0;
  let searchesSinceRotate = 0;
  let lastSave = Date.now();

  if (!conn || !conn.title.includes('H-E-B')) {
    console.log(`Initial title: "${conn?.title || 'NONE'}" — rotating IP and retrying...`);
    await rotateTorIP();
    await sleep(3000);
    chrome = await launchChrome();
    conn = await connectCDP();
    console.log(`Retry title: "${conn?.title || 'NONE'}"`);
  }

  if (!conn) { console.error('Cannot connect to Chrome'); return; }
  console.log(`Connected! Title: ${conn.title}\n`);

  // Set store
  await conn.cdp('Runtime.evaluate', { expression: `(() => { document.cookie='selectedStoreId=680;path=/;domain=.heb.com;max-age=86400'; document.cookie='heb_zip=77406;path=/;domain=.heb.com;max-age=86400'; })()`, returnByValue: true });

  for (let i = 0; i < allSearches.length; i++) {
    const term = allSearches[i];
    const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);

    // Rotate Tor IP every 50 searches
    if (searchesSinceRotate >= 50) {
      process.stdout.write('  [ROTATING IP] ');
      await rotateTorIP();
      await sleep(2000);
      searchesSinceRotate = 0;
      const ip = await getTorIP();
      console.log(`New IP: ${ip}`);
    }

    // Navigate and extract
    await conn.cdp('Page.navigate', { url: `https://www.heb.com/search?q=${encodeURIComponent(term)}` });
    await sleep(4500);
    await conn.cdp('Runtime.evaluate', { expression: 'window.scrollTo(0, document.body.scrollHeight)' });
    await sleep(1500);

    const r = await conn.cdp('Runtime.evaluate', { expression: EXTRACT_JS, returnByValue: true });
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
        consecutiveFails = 0;
      } catch {}
    }

    if (newCount === 0) {
      consecutiveFails++;
    } else {
      consecutiveFails = 0;
    }

    searchesSinceRotate++;

    if (newCount > 0 || i % 25 === 0) {
      console.log(`[${i+1}/${allSearches.length}] "${term}" → ${newCount} new (total: ${allProducts.size}, ${elapsed}m)`);
    }

    // If 10 consecutive fails, Incapsula probably blocked us — rotate + restart
    if (consecutiveFails >= 10) {
      console.log(`\n  [BLOCKED — ${consecutiveFails} fails] Rotating IP + restarting Chrome...`);
      conn.ws.close();
      await rotateTorIP();
      await sleep(5000);
      chrome = await launchChrome();
      conn = await connectCDP();
      if (conn) {
        console.log(`  [RECOVERED] Title: ${conn.title}`);
        await conn.cdp('Runtime.evaluate', { expression: `(() => { document.cookie='selectedStoreId=680;path=/;domain=.heb.com;max-age=86400'; })()`, returnByValue: true });
      } else {
        console.log('  [FAILED TO RECOVER] Skipping ahead...');
      }
      consecutiveFails = 0;
      searchesSinceRotate = 0;
    }

    // Save every 3 minutes
    if (Date.now() - lastSave > 180000) {
      const csv = ['name|price|size|image|url|snap|department'];
      for (const [_, p] of allProducts) csv.push(`${p.name}|${p.price}|${p.size}|${p.image}|${p.url}|${p.snap?'1':'0'}|${p.department}`);
      writeFileSync(csvPath, csv.join('\n'));
      console.log(`  [SAVED ${allProducts.size} products to disk]`);
      lastSave = Date.now();
    }
  }

  // Final save
  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  console.log(`\n=== COMPLETE: ${allProducts.size} products in ${elapsed}m ===`);
  const csv = ['name|price|size|image|url|snap|department'];
  for (const [_, p] of allProducts) csv.push(`${p.name}|${p.price}|${p.size}|${p.image}|${p.url}|${p.snap?'1':'0'}|${p.department}`);
  writeFileSync(csvPath, csv.join('\n'));
  writeFileSync('/tmp/heb_products.json', JSON.stringify({ store:'heb', total: allProducts.size, products: [...allProducts.values()] }, null, 2));
  console.log(`With prices: ${[...allProducts.values()].filter(p=>p.price).length}/${allProducts.size}`);

  conn.ws.close();
  try { chrome.kill(); } catch {}
}

main().catch(e => { console.error(e); process.exit(1); });
