/**
 * H-E-B scraper — single tab, sequential navigation.
 * Solves Incapsula once, then reuses the same tab for all searches.
 * Headed Chrome (visible) to bypass anti-bot.
 */
import { spawn } from 'child_process';
import { writeFileSync } from 'fs';
import http from 'http';

const SEARCH_TERMS = [
  'milk', 'eggs', 'bread', 'chicken', 'ground beef', 'pork', 'turkey',
  'fish', 'shrimp', 'cheese', 'yogurt', 'butter', 'cream cheese',
  'sour cream', 'juice', 'water', 'soda', 'coffee', 'tea',
  'cereal', 'oatmeal', 'rice', 'pasta', 'beans', 'soup', 'sauce',
  'salsa', 'ketchup', 'mustard', 'mayonnaise', 'hot sauce',
  'chips', 'crackers', 'cookies', 'candy', 'chocolate', 'ice cream',
  'frozen pizza', 'frozen vegetables', 'frozen meals',
  'deli meat', 'bacon', 'sausage', 'ham',
  'banana', 'apple', 'orange', 'grapes', 'strawberry', 'blueberry',
  'avocado', 'tomato', 'potato', 'onion', 'lettuce', 'broccoli',
  'carrots', 'peppers', 'cucumber', 'garlic', 'mushroom', 'corn',
  'spinach', 'celery',
  'flour', 'sugar', 'oil', 'vinegar', 'nuts', 'trail mix',
  'peanut butter', 'jelly', 'honey', 'syrup',
  'tortilla', 'hummus', 'ramen', 'granola',
  'protein bar', 'energy drink', 'sparkling water', 'almond milk',
  'oat milk', 'organic milk', 'gluten free', 'baby food',
  'dog food', 'cat food', 'paper towels', 'detergent',
];

const PORT = 9222;

function fetchJSON(url) {
  return new Promise((resolve, reject) => {
    http.get(url, res => {
      let data = '';
      res.on('data', c => data += c);
      res.on('end', () => { try { resolve(JSON.parse(data)); } catch { resolve(null); } });
    }).on('error', reject);
  });
}

async function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }

async function main() {
  console.log('=== H-E-B Single-Tab Scraper ===');

  // Install ws
  try { await import('ws'); } catch {
    const { execSync } = await import('child_process');
    execSync('npm install ws', { cwd: import.meta.dirname, stdio: 'pipe' });
  }
  const { default: WebSocket } = await import('ws');

  // Launch headed Chrome with persistent profile
  const profileDir = (process.env.TEMP || 'C:\\Users\\Aamir\\AppData\\Local\\Temp') + '\\heb-chrome-profile';
  const chrome = spawn('C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe', [
    `--remote-debugging-port=${PORT}`,
    '--no-sandbox',
    '--disable-blink-features=AutomationControlled',
    '--disable-infobars',
    '--user-agent=Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36',
    '--window-size=1280,720',
    `--user-data-dir=${profileDir}`,
    'https://www.heb.com',
  ], { stdio: 'pipe' });

  console.log('Chrome launched, waiting 15s for Incapsula challenge...');
  await sleep(15000);

  // Get the existing page (not a new tab)
  let tabs;
  try {
    tabs = await fetchJSON(`http://127.0.0.1:${PORT}/json`);
  } catch (e) {
    console.error('Cannot connect to Chrome CDP:', e.message);
    chrome.kill();
    return;
  }

  const mainTab = tabs.find(t => t.url.includes('heb.com')) || tabs[0];
  if (!mainTab) {
    console.error('No tab found');
    chrome.kill();
    return;
  }

  console.log(`Connected to tab: ${mainTab.url}`);

  // Connect websocket to main tab
  const ws = new WebSocket(mainTab.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    ws.on('open', resolve);
    ws.on('error', reject);
    setTimeout(() => reject(new Error('WS timeout')), 10000);
  });

  let msgId = 1;
  function cdp(method, params = {}) {
    return new Promise(resolve => {
      const id = msgId++;
      ws.send(JSON.stringify({ id, method, params }));
      const handler = data => {
        const msg = JSON.parse(data.toString());
        if (msg.id === id) {
          ws.removeListener('message', handler);
          resolve(msg.result);
        }
      };
      ws.on('message', handler);
      setTimeout(() => resolve(null), 15000);
    });
  }

  // Check if we passed Incapsula
  const titleResult = await cdp('Runtime.evaluate', { expression: 'document.title', returnByValue: true });
  const pageTitle = titleResult?.result?.value || '';
  console.log(`Page title: "${pageTitle}"`);

  if (!pageTitle || pageTitle.length < 3) {
    console.log('Incapsula challenge not solved. Waiting 20 more seconds...');
    await sleep(20000);
    const retry = await cdp('Runtime.evaluate', { expression: 'document.title', returnByValue: true });
    console.log(`Retry title: "${retry?.result?.value}"`);
  }

  // Extract JS for product cards
  const EXTRACT_JS = `JSON.stringify((() => {
    const items = [];
    const seen = new Set();
    const links = document.querySelectorAll('a[href*="product-detail"]');
    links.forEach(link => {
      try {
        const href = link.getAttribute('href');
        if (!href || seen.has(href)) return;
        seen.add(href);
        const card = link.closest('[class*="product"]') || link.closest('[class*="Product"]') || link.parentElement?.parentElement;
        if (!card) return;
        const nameEl = card.querySelector('h2, h3, [class*="title"], [class*="name"], [class*="Title"], [class*="Name"]') || link;
        let name = nameEl.textContent.trim().replace(/\\n/g, ' ').replace(/\\s+/g, ' ');
        if (name.length < 3 || name.includes('Skip') || name.includes('Category')) return;
        name = name.substring(0, 150);
        const priceEls = card.querySelectorAll('[class*="price"], [class*="Price"]');
        let price = '';
        priceEls.forEach(pe => {
          const m = pe.textContent.match(/\\$(\\d+\\.\\d{2})/);
          if (m && !price) price = m[1];
        });
        const img = card.querySelector('img[src*="heb"], img[src*="HEB"]');
        const imgUrl = img ? (img.src || '').split('?')[0] : '';
        const snapEl = card.querySelector('[class*="snap" i], [alt*="SNAP" i], [class*="ebt" i]');
        const brandEl = card.querySelector('[class*="brand" i], [class*="Brand"]');
        const brand = brandEl ? brandEl.textContent.trim().replace(/\\|/g,' ') : '';
        const sizeEl = card.querySelector('[class*="size" i], [class*="unit" i]');
        const size = sizeEl ? sizeEl.textContent.trim() : '';
        items.push({
          name: name.replace(/\\|/g, ' '),
          brand: brand,
          price: price,
          size: size,
          image: imgUrl,
          url: 'https://www.heb.com' + href,
          snap: !!snapEl,
        });
      } catch(e) {}
    });
    return items;
  })())`;

  const allProducts = [];
  const seenUrls = new Set();

  for (let i = 0; i < SEARCH_TERMS.length; i++) {
    const term = SEARCH_TERMS[i];
    const searchUrl = `https://www.heb.com/search?q=${encodeURIComponent(term)}`;

    process.stdout.write(`[${i+1}/${SEARCH_TERMS.length}] ${term}... `);

    // Navigate in the SAME tab
    await cdp('Page.navigate', { url: searchUrl });
    await sleep(4000);

    // Scroll to load lazy content
    await cdp('Runtime.evaluate', { expression: 'window.scrollTo(0, document.body.scrollHeight)' });
    await sleep(2000);
    await cdp('Runtime.evaluate', { expression: 'window.scrollTo(0, document.body.scrollHeight * 2)' });
    await sleep(1500);

    // Extract
    const result = await cdp('Runtime.evaluate', { expression: EXTRACT_JS, returnByValue: true });
    const value = result?.result?.value;

    if (value) {
      try {
        const products = JSON.parse(value);
        let newCount = 0;
        for (const p of products) {
          if (!seenUrls.has(p.url)) {
            seenUrls.add(p.url);
            allProducts.push(p);
            newCount++;
          }
        }
        console.log(`${products.length} found, ${newCount} new (total: ${allProducts.length})`);
      } catch {
        console.log('parse error');
      }
    } else {
      console.log('0 found');
    }
  }

  console.log(`\n=== PHASE 1 COMPLETE: ${allProducts.length} unique products ===\n`);

  // Save results
  const csv = ['name|brand|price|size|image|url|snap'];
  for (const p of allProducts) {
    csv.push(`${p.name}|${p.brand}|${p.price}|${p.size}|${p.image}|${p.url}|${p.snap}`);
  }
  writeFileSync('../../import/data/heb_products.csv', csv.join('\n'));

  const json = {
    store: 'heb',
    store_name: 'H-E-B',
    scraped_at: new Date().toISOString(),
    total: allProducts.length,
    products: allProducts,
  };
  writeFileSync('/tmp/heb_products.json', JSON.stringify(json, null, 2));

  console.log(`Saved ${allProducts.length} products`);
  console.log(`  With prices: ${allProducts.filter(p => p.price).length}`);
  console.log(`  With images: ${allProducts.filter(p => p.image).length}`);

  ws.close();
  chrome.kill();
}

main().catch(e => { console.error(e); process.exit(1); });
