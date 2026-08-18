/**
 * H-E-B Fast Scraper — intercepts internal API responses via Chrome CDP Network domain.
 * Single headed Chrome tab, captures JSON from HEB's own XHR/fetch calls.
 * ZIP 77406, Grand Parkway store.
 */
import { spawn } from 'child_process';
import { writeFileSync } from 'fs';
import http from 'http';

const PORT = 9222;
const SEARCH_TERMS = [
  'milk', 'eggs', 'bread', 'chicken', 'beef', 'pork', 'turkey',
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
  'peanut butter', 'jelly', 'honey', 'tortilla', 'hummus', 'ramen',
  'granola', 'protein bar', 'energy drink', 'sparkling water',
  'almond milk', 'oat milk', 'organic', 'gluten free',
  'baby food', 'dog food', 'cat food', 'paper towels', 'detergent',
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

async function main() {
  console.log('=== H-E-B Fast Scraper (Network Intercept) ===');
  console.log(`ZIP: 77406, Store: Grand Parkway 99`);
  console.log(`${SEARCH_TERMS.length} search terms\n`);

  const { default: WebSocket } = await import('ws');

  // Launch headed Chrome
  const profileDir = (process.env.TEMP || '/tmp') + '/heb-chrome-profile';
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
  const tab = tabs?.[0];
  if (!tab) { console.error('No tab'); chrome.kill(); return; }

  const ws = new WebSocket(tab.webSocketDebuggerUrl);
  await new Promise((res, rej) => { ws.on('open', res); ws.on('error', rej); });

  let msgId = 1;
  const pending = new Map();
  const networkResponses = new Map(); // requestId -> {url, body}

  ws.on('message', raw => {
    const msg = JSON.parse(raw.toString());
    if (msg.id && pending.has(msg.id)) {
      pending.get(msg.id)(msg.result);
      pending.delete(msg.id);
    }
  });

  function cdp(method, params = {}) {
    return new Promise(resolve => {
      const id = msgId++;
      pending.set(id, resolve);
      ws.send(JSON.stringify({ id, method, params }));
      setTimeout(() => { pending.delete(id); resolve(null); }, 20000);
    });
  }

  // Enable Network domain to intercept responses
  await cdp('Network.enable');

  // Navigate to HEB to solve Incapsula
  console.log('Solving Incapsula challenge...');
  await cdp('Page.navigate', { url: 'https://www.heb.com' });
  await sleep(12000);

  const titleR = await cdp('Runtime.evaluate', { expression: 'document.title', returnByValue: true });
  console.log(`Page title: ${titleR?.result?.value}`);

  // Set store to Grand Parkway 77406
  await cdp('Runtime.evaluate', {
    expression: `(() => {
      document.cookie = 'selectedStoreId=680;path=/;domain=.heb.com;max-age=86400';
      document.cookie = 'heb_zip=77406;path=/;domain=.heb.com;max-age=86400';
      try { localStorage.setItem('selectedStoreId', '680'); } catch(e) {}
      return 'store set';
    })()`,
    returnByValue: true,
  });

  const allProducts = new Map(); // url -> product

  for (let i = 0; i < SEARCH_TERMS.length; i++) {
    const term = SEARCH_TERMS[i];
    process.stdout.write(`[${i+1}/${SEARCH_TERMS.length}] ${term}... `);

    // Navigate to search
    await cdp('Page.navigate', { url: `https://www.heb.com/search?q=${encodeURIComponent(term)}` });
    await sleep(5000);

    // Scroll to trigger lazy loading
    await cdp('Runtime.evaluate', { expression: 'window.scrollTo(0, document.body.scrollHeight)' });
    await sleep(2000);

    // Extract product data from DOM — optimized JS that only gets what we need
    const result = await cdp('Runtime.evaluate', {
      expression: `JSON.stringify((() => {
        const items = [];
        const seen = new Set();
        document.querySelectorAll('a[href*="/product-detail/"]').forEach(a => {
          const href = a.getAttribute('href');
          if (!href || seen.has(href)) return;
          seen.add(href);
          const card = a.closest('[data-qe-id]') || a.closest('[class*="product"]') || a.parentElement;
          if (!card) return;

          // Name — get from the link text or card heading
          let name = '';
          const h = card.querySelector('h2,h3,[data-qe-id="productTitle"]');
          if (h) name = h.textContent.trim();
          if (!name) name = a.textContent.trim().split('\\n')[0].trim();
          if (name.length < 3 || name.length > 200) return;

          // Price
          let price = '';
          const allText = card.textContent || '';
          const pm = allText.match(/\\$(\\d+\\.\\d{2})/);
          if (pm) price = pm[1];

          // Image
          let img = '';
          const imgEl = card.querySelector('img[src*="heb.com"]');
          if (imgEl) img = (imgEl.src || '').split('?')[0];

          // SNAP
          const hasSnap = /snap|ebt/i.test(allText);

          // Size
          let size = '';
          const sizeM = allText.match(/(\\d+\\.?\\d*)\\s*(oz|fl oz|lb|ct|gal|ml|pk|count)/i);
          if (sizeM) size = sizeM[0];

          items.push(name.replace(/\\|/g,' ') + '|' + price + '|' + size + '|' + img + '|https://www.heb.com' + href + '|' + (hasSnap ? 'true' : 'false'));
        });
        return items;
      })())`,
      returnByValue: true,
    });

    const value = result?.result?.value;
    let count = 0;
    if (value) {
      try {
        const items = JSON.parse(value);
        for (const line of items) {
          const parts = line.split('|');
          const url = parts[4] || '';
          if (url && !allProducts.has(url)) {
            allProducts.set(url, {
              name: parts[0] || '',
              price: parts[1] || '',
              size: parts[2] || '',
              image: parts[3] || '',
              url,
              snap: parts[5] === 'true',
            });
            count++;
          }
        }
      } catch {}
    }
    console.log(`${count} new (total: ${allProducts.size})`);
  }

  console.log(`\n=== COMPLETE: ${allProducts.size} unique products ===\n`);

  // Save CSV
  const csv = ['name|price|size|image|url|snap'];
  for (const [_, p] of allProducts) {
    csv.push(`${p.name}|${p.price}|${p.size}|${p.image}|${p.url}|${p.snap}`);
  }
  writeFileSync('../../import/data/heb_products.csv', csv.join('\n'));

  // Save JSON
  writeFileSync('/tmp/heb_products.json', JSON.stringify({
    store: 'heb', store_name: 'H-E-B', zip: '77406', store_id: '680',
    scraped_at: new Date().toISOString(),
    total: allProducts.size,
    products: [...allProducts.values()],
  }, null, 2));

  const withPrices = [...allProducts.values()].filter(p => p.price).length;
  const withImages = [...allProducts.values()].filter(p => p.image).length;
  console.log(`With prices: ${withPrices}/${allProducts.size}`);
  console.log(`With images: ${withImages}/${allProducts.size}`);
  console.log(`Saved to heb_products.csv + /tmp/heb_products.json`);

  ws.close();
  chrome.kill();
}

main().catch(e => { console.error(e); process.exit(1); });
