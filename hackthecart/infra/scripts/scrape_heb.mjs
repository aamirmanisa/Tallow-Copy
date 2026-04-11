/**
 * H-E-B full product catalog scraper using Chrome CDP (via Tallow browser).
 *
 * Strategy:
 * 1. Launch Chrome with Tallow stealth features
 * 2. Navigate to H-E-B category pages
 * 3. Intercept GraphQL responses containing product data
 * 4. Extract: name, brand, UPC, image, price, size, nutrition, ingredients, department
 * 5. Run multiple tabs in parallel for max speed
 *
 * Usage: node scrape_heb.mjs
 */
import { execSync, spawn } from 'child_process';
import { writeFileSync, readFileSync } from 'fs';
import http from 'http';
import https from 'https';

// H-E-B departments to scrape
const DEPARTMENTS = [
  { name: 'Dairy', url: '/category/shop/dairy/490023' },
  { name: 'Produce', url: '/category/shop/fruit-vegetables/490020' },
  { name: 'Meat & Seafood', url: '/category/shop/meat-seafood/490021' },
  { name: 'Bakery & Bread', url: '/category/shop/bakery-bread/490051' },
  { name: 'Pantry', url: '/category/shop/pantry/490025' },
  { name: 'Snacks', url: '/category/shop/snacks-candy/490027' },
  { name: 'Beverages', url: '/category/shop/beverages/490024' },
  { name: 'Frozen', url: '/category/shop/frozen/490022' },
  { name: 'Breakfast & Cereal', url: '/category/shop/breakfast/490050' },
  { name: 'Condiments & Sauces', url: '/category/shop/condiments-sauces/490031' },
  { name: 'Deli', url: '/category/shop/deli/490049' },
];

// Search terms for deeper product discovery
const SEARCH_TERMS = [
  'milk', '2% milk', 'whole milk', 'organic milk', 'oat milk', 'almond milk',
  'eggs', 'large eggs', 'cage free eggs', 'organic eggs',
  'bread', 'wheat bread', 'sourdough', 'tortillas', 'bagels', 'buns',
  'chicken breast', 'ground beef', 'ground turkey', 'bacon', 'salmon', 'shrimp', 'sausage',
  'butter', 'cheese', 'cheddar', 'mozzarella', 'cream cheese', 'yogurt', 'sour cream',
  'rice', 'pasta', 'spaghetti', 'marinara', 'olive oil', 'peanut butter',
  'black beans', 'diced tomatoes', 'chicken broth', 'flour', 'sugar', 'honey',
  'cereal', 'cheerios', 'oatmeal', 'pancake mix', 'maple syrup',
  'orange juice', 'apple juice', 'coffee', 'water',
  'chips', 'crackers', 'cookies', 'trail mix', 'hummus',
  'ice cream', 'frozen pizza', 'frozen vegetables', 'chicken nuggets',
  'ketchup', 'mustard', 'mayonnaise', 'ranch', 'hot sauce', 'soy sauce',
  'banana', 'avocado', 'strawberries', 'blueberries', 'lemons',
  'broccoli', 'carrots', 'celery', 'onion', 'garlic', 'tomatoes', 'potatoes', 'spinach',
  'turkey', 'ham',
];

function fetchJSON(url, options = {}) {
  return new Promise((resolve, reject) => {
    const mod = url.startsWith('https') ? https : http;
    const req = mod.request(url, {
      headers: {
        'User-Agent': 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0',
        'Accept': 'application/json',
        ...options.headers,
      },
      method: options.method || 'GET',
    }, (res) => {
      let data = '';
      res.on('data', chunk => data += chunk);
      res.on('end', () => {
        try { resolve(JSON.parse(data)); } catch(e) { resolve(data); }
      });
    });
    req.on('error', reject);
    if (options.body) req.write(typeof options.body === 'string' ? options.body : JSON.stringify(options.body));
    req.end();
  });
}

async function launchChromeWithCDP() {
  const port = 9222;
  console.log('Launching Chrome with CDP...');

  const chrome = spawn('C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe', [
    '--remote-debugging-port=' + port,
    '--headless=new',
    '--disable-gpu',
    '--no-sandbox',
    '--disable-web-security',
    '--user-agent=Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36',
    '--window-size=1280,720',
    'about:blank',
  ], { stdio: 'pipe' });

  // Wait for Chrome to start
  await new Promise(r => setTimeout(r, 3000));

  // Get CDP websocket URL
  const info = await fetchJSON(`http://127.0.0.1:${port}/json/version`);
  console.log('Chrome CDP connected:', info.Browser || 'unknown');
  return { chrome, port };
}

async function createTab(port) {
  const tab = await fetchJSON(`http://127.0.0.1:${port}/json/new`);
  return tab;
}

async function navigateAndScrape(port, tabId, url) {
  // Use CDP to navigate and extract data
  // For simplicity, use the HTTP endpoint to get page content
  const evalUrl = `http://127.0.0.1:${port}/json`;
  return null; // CDP websocket needed for full control
}

// Alternative: Use H-E-B's internal search API directly
async function searchHEB(query, page = 1) {
  const url = `https://www.heb.com/graphql`;
  const body = {
    operationName: "SearchProducts",
    variables: {
      query: query,
      page: page,
      pageSize: 48,
      storeId: "390", // Houston store
    },
    query: `query SearchProducts($query: String!, $page: Int, $pageSize: Int, $storeId: String) {
      searchProducts(query: $query, page: $page, pageSize: $pageSize, storeId: $storeId) {
        products {
          id
          name
          brand
          upc
          imageUrl
          price { regular sale }
          size
          department
          nutrition { calories totalFat saturatedFat sodium totalCarbs fiber sugar protein }
          ingredients
        }
        totalCount
      }
    }`
  };

  try {
    const resp = await fetchJSON(url, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    });
    return resp;
  } catch(e) {
    return null;
  }
}

// Use Chrome CDP to scrape H-E-B with full JS rendering
async function scrapeWithChrome(port, searchTerm) {
  const products = [];

  // Create a new tab
  const tab = await fetchJSON(`http://127.0.0.1:${port}/json/new?url=${encodeURIComponent('https://www.heb.com/search?q=' + encodeURIComponent(searchTerm))}`);

  if (!tab || !tab.id) return products;

  // Wait for page to load
  await new Promise(r => setTimeout(r, 6000));

  // Get page content via CDP evaluate
  const WebSocket = (await import('ws')).default;
  const ws = new WebSocket(tab.webSocketDebuggerUrl);

  await new Promise((resolve, reject) => {
    ws.on('open', resolve);
    ws.on('error', reject);
  });

  let msgId = 1;
  function sendCDP(method, params = {}) {
    return new Promise((resolve) => {
      const id = msgId++;
      ws.send(JSON.stringify({ id, method, params }));
      const handler = (data) => {
        const msg = JSON.parse(data.toString());
        if (msg.id === id) {
          ws.removeListener('message', handler);
          resolve(msg.result);
        }
      };
      ws.on('message', handler);
      setTimeout(() => resolve(null), 10000);
    });
  }

  // Scroll down to load more products
  await sendCDP('Runtime.evaluate', {
    expression: 'window.scrollTo(0, document.body.scrollHeight)',
  });
  await new Promise(r => setTimeout(r, 3000));

  // Extract product data from the rendered page
  const result = await sendCDP('Runtime.evaluate', {
    expression: `
      JSON.stringify((() => {
        const products = [];
        const cards = document.querySelectorAll('[class*="product"], [class*="Product"], [data-qe-id]');
        const seen = new Set();

        for (const card of cards) {
          // Find product link with name
          const links = card.querySelectorAll('a[href*="/product-detail/"]');
          for (const link of links) {
            const href = link.getAttribute('href');
            if (!href || seen.has(href)) continue;
            seen.add(href);

            // Get product image
            const img = card.querySelector('img[src*="heb.com"], img[src*="HEBGrocery"]');

            // Get price
            const priceEl = card.querySelector('[class*="price"], [data-qe-id*="price"]');

            // Get name from link text or nearby heading
            const nameEl = link.querySelector('[class*="title"], [class*="name"]') || link;
            const name = nameEl.textContent.trim();

            if (name.length > 3 && !name.includes('Category') && !name.includes('Skip')) {
              products.push({
                name: name.substring(0, 150),
                url: 'https://www.heb.com' + href,
                image: img ? img.src.split('?')[0] : '',
                price: priceEl ? priceEl.textContent.trim() : '',
              });
            }
          }
        }
        return products;
      })())
    `,
    returnByValue: true,
  });

  if (result && result.result && result.result.value) {
    try {
      const parsed = JSON.parse(result.result.value);
      products.push(...parsed);
    } catch(e) {}
  }

  // Close tab
  await fetchJSON(`http://127.0.0.1:${port}/json/close/${tab.id}`);
  ws.close();

  return products;
}

// Scrape individual product detail page for nutrition + ingredients
async function scrapeProductDetail(port, productUrl) {
  const tab = await fetchJSON(`http://127.0.0.1:${port}/json/new?url=${encodeURIComponent(productUrl)}`);
  if (!tab || !tab.id) return null;

  await new Promise(r => setTimeout(r, 5000));

  const WebSocket = (await import('ws')).default;
  const ws = new WebSocket(tab.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    ws.on('open', resolve);
    ws.on('error', reject);
  });

  let msgId = 1;
  function sendCDP(method, params = {}) {
    return new Promise((resolve) => {
      const id = msgId++;
      ws.send(JSON.stringify({ id, method, params }));
      const handler = (data) => {
        const msg = JSON.parse(data.toString());
        if (msg.id === id) {
          ws.removeListener('message', handler);
          resolve(msg.result);
        }
      };
      ws.on('message', handler);
      setTimeout(() => resolve(null), 8000);
    });
  }

  // Extract product details
  const result = await sendCDP('Runtime.evaluate', {
    expression: `
      JSON.stringify((() => {
        const detail = {};

        // Product name
        const nameEl = document.querySelector('h1, [class*="productName"], [data-qe-id="productTitle"]');
        detail.name = nameEl ? nameEl.textContent.trim() : '';

        // Brand
        const brandEl = document.querySelector('[class*="brand"], [data-qe-id="productBrand"]');
        detail.brand = brandEl ? brandEl.textContent.trim() : '';

        // Price
        const priceEl = document.querySelector('[class*="price"], [data-qe-id="productPrice"]');
        detail.price = priceEl ? priceEl.textContent.trim() : '';

        // Size
        const sizeEl = document.querySelector('[class*="unitSize"], [class*="size"], [data-qe-id="productSize"]');
        detail.size = sizeEl ? sizeEl.textContent.trim() : '';

        // Image
        const img = document.querySelector('img[src*="HEBGrocery"], img[src*="heb.com/is/image"]');
        detail.image = img ? img.src.split('?')[0] : '';

        // UPC from page data or URL
        const scripts = document.querySelectorAll('script[type="application/ld+json"]');
        for (const s of scripts) {
          try {
            const d = JSON.parse(s.textContent);
            if (d.gtin13 || d.gtin || d.sku) {
              detail.upc = d.gtin13 || d.gtin || d.sku;
            }
            if (d.brand) detail.brand = typeof d.brand === 'string' ? d.brand : d.brand.name || '';
          } catch(e) {}
        }

        // Nutrition facts
        const nutritionSection = document.querySelector('[class*="nutrition"], [class*="Nutrition"]');
        if (nutritionSection) {
          const rows = nutritionSection.querySelectorAll('[class*="row"], tr, li, div');
          detail.nutrition = {};
          for (const row of rows) {
            const text = row.textContent.trim().toLowerCase();
            if (text.includes('calories')) {
              const m = text.match(/(\\d+)\\s*$/);
              if (m) detail.nutrition.calories = parseInt(m[1]);
            }
            if (text.includes('total fat')) {
              const m = text.match(/(\\d+\\.?\\d*)\\s*g/);
              if (m) detail.nutrition.total_fat_g = parseFloat(m[1]);
            }
            if (text.includes('sodium')) {
              const m = text.match(/(\\d+)\\s*mg/);
              if (m) detail.nutrition.sodium_mg = parseInt(m[1]);
            }
            if (text.includes('total carb')) {
              const m = text.match(/(\\d+\\.?\\d*)\\s*g/);
              if (m) detail.nutrition.carbs_g = parseFloat(m[1]);
            }
            if (text.includes('protein')) {
              const m = text.match(/(\\d+\\.?\\d*)\\s*g/);
              if (m) detail.nutrition.protein_g = parseFloat(m[1]);
            }
            if (text.includes('sugar') && !text.includes('added')) {
              const m = text.match(/(\\d+\\.?\\d*)\\s*g/);
              if (m) detail.nutrition.sugar_g = parseFloat(m[1]);
            }
          }
        }

        // Ingredients
        const ingrSection = document.querySelector('[class*="ingredient"], [class*="Ingredient"]');
        detail.ingredients = ingrSection ? ingrSection.textContent.trim().substring(0, 500) : '';

        // Department / breadcrumbs
        const breadcrumbs = document.querySelectorAll('[class*="breadcrumb"] a, nav a');
        detail.department = Array.from(breadcrumbs).map(a => a.textContent.trim()).filter(t => t.length > 1 && !t.includes('Home') && !t.includes('H-E-B')).join(' > ');

        return detail;
      })())
    `,
    returnByValue: true,
  });

  await fetchJSON(`http://127.0.0.1:${port}/json/close/${tab.id}`);
  ws.close();

  if (result && result.result && result.result.value) {
    try {
      return JSON.parse(result.result.value);
    } catch(e) {}
  }
  return null;
}

async function main() {
  console.log('=== H-E-B Product Catalog Scraper ===');
  console.log(`${SEARCH_TERMS.length} search terms, max parallel tabs\n`);

  // Install ws package if needed
  try { await import('ws'); } catch(e) {
    console.log('Installing ws package...');
    execSync('npm install ws', { cwd: import.meta.dirname });
  }

  const { chrome, port } = await launchChromeWithCDP();

  const allProducts = [];
  const seen = new Set();

  // Phase 1: Search for products (parallel batches of 5)
  const BATCH_SIZE = 5;
  for (let i = 0; i < SEARCH_TERMS.length; i += BATCH_SIZE) {
    const batch = SEARCH_TERMS.slice(i, i + BATCH_SIZE);
    console.log(`\nBatch ${Math.floor(i/BATCH_SIZE)+1}/${Math.ceil(SEARCH_TERMS.length/BATCH_SIZE)}: ${batch.join(', ')}`);

    const results = await Promise.all(
      batch.map(term => scrapeWithChrome(port, term).catch(e => {
        console.log(`  ERROR: ${term}: ${e.message?.substring(0, 50)}`);
        return [];
      }))
    );

    for (let j = 0; j < batch.length; j++) {
      const products = results[j];
      const newProducts = products.filter(p => {
        if (seen.has(p.name)) return false;
        seen.add(p.name);
        return true;
      });
      allProducts.push(...newProducts);
      console.log(`  ${batch[j]}: ${products.length} found, ${newProducts.length} new (total: ${allProducts.length})`);
    }

    // Brief pause between batches
    await new Promise(r => setTimeout(r, 1000));
  }

  console.log(`\nPhase 1 complete: ${allProducts.length} unique products found`);

  // Phase 2: Get detailed info for top products (parallel batches of 3)
  console.log('\nPhase 2: Scraping product details (nutrition, ingredients)...');
  const DETAIL_BATCH = 3;
  const productsWithUrls = allProducts.filter(p => p.url);
  const maxDetails = Math.min(productsWithUrls.length, 200); // Cap at 200 for speed

  for (let i = 0; i < maxDetails; i += DETAIL_BATCH) {
    const batch = productsWithUrls.slice(i, i + DETAIL_BATCH);
    const details = await Promise.all(
      batch.map(p => scrapeProductDetail(port, p.url).catch(() => null))
    );

    for (let j = 0; j < batch.length; j++) {
      if (details[j]) {
        Object.assign(batch[j], details[j]);
      }
    }

    process.stdout.write(`\r  Details: ${Math.min(i + DETAIL_BATCH, maxDetails)}/${maxDetails}`);
    await new Promise(r => setTimeout(r, 500));
  }

  console.log('\n\nPhase 2 complete');

  // Save results
  const output = {
    store: 'heb',
    store_name: 'H-E-B',
    scraped_at: new Date().toISOString(),
    total_products: allProducts.length,
    products: allProducts,
  };

  writeFileSync('/tmp/heb_products.json', JSON.stringify(output, null, 2));
  console.log(`\nSaved ${allProducts.length} products to /tmp/heb_products.json`);

  // Print summary
  const withImages = allProducts.filter(p => p.image).length;
  const withPrices = allProducts.filter(p => p.price).length;
  const withNutrition = allProducts.filter(p => p.nutrition && Object.keys(p.nutrition).length > 0).length;
  const withIngredients = allProducts.filter(p => p.ingredients).length;
  console.log(`\nSummary:`);
  console.log(`  Total: ${allProducts.length}`);
  console.log(`  With images: ${withImages}`);
  console.log(`  With prices: ${withPrices}`);
  console.log(`  With nutrition: ${withNutrition}`);
  console.log(`  With ingredients: ${withIngredients}`);

  // Cleanup
  chrome.kill();
}

main().catch(e => { console.error(e); process.exit(1); });
