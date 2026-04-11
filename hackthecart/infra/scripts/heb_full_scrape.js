/**
 * H-E-B full catalog scraper using Chrome CDP (non-headless).
 * Extracts real product names, images, prices, UPCs, nutrition, ingredients.
 */
const WebSocket = require('ws');
const http = require('http');
const fs = require('fs');
const { execSync } = require('child_process');

const PORT = 9222;
const SEARCH_TERMS = [
  'milk', '2% milk', 'whole milk', 'organic milk', 'oat milk', 'almond milk',
  'eggs', 'large eggs', 'cage free eggs',
  'bread', 'wheat bread', 'sourdough bread', 'tortillas corn', 'tortillas flour', 'bagels', 'hamburger buns',
  'chicken breast', 'chicken thighs', 'ground beef', 'ground turkey', 'bacon', 'salmon', 'shrimp', 'pork chops', 'sausage',
  'butter', 'cheddar cheese', 'mozzarella cheese', 'cream cheese', 'parmesan', 'greek yogurt', 'sour cream', 'cottage cheese', 'heavy cream',
  'rice white', 'rice brown', 'pasta spaghetti', 'pasta penne', 'marinara sauce', 'alfredo sauce',
  'olive oil', 'canola oil', 'peanut butter', 'jelly', 'honey', 'maple syrup',
  'black beans', 'pinto beans', 'diced tomatoes', 'tomato sauce', 'chicken broth', 'beef broth',
  'flour', 'sugar', 'brown sugar', 'baking powder', 'vanilla extract',
  'cereal cheerios', 'cereal frosted flakes', 'oatmeal', 'granola', 'pancake mix',
  'orange juice', 'apple juice', 'coffee ground', 'coffee k cup', 'tea bags', 'water bottles', 'sparkling water',
  'potato chips', 'tortilla chips', 'crackers', 'cookies', 'trail mix', 'nuts almonds', 'hummus', 'salsa',
  'ice cream', 'frozen pizza', 'frozen vegetables', 'frozen fruit', 'chicken nuggets', 'frozen burritos', 'french fries',
  'ketchup', 'mustard', 'mayonnaise', 'ranch dressing', 'hot sauce', 'soy sauce', 'bbq sauce', 'salad dressing',
  'banana', 'avocado', 'strawberries', 'blueberries', 'grapes', 'apples', 'oranges', 'lemons', 'limes',
  'broccoli', 'carrots', 'celery', 'onion', 'garlic', 'tomatoes', 'potatoes', 'sweet potatoes', 'spinach', 'lettuce', 'bell pepper', 'cucumber', 'corn', 'mushrooms', 'zucchini',
  'turkey deli', 'ham deli', 'rotisserie chicken', 'sliced cheese',
];

function cdpConnect(wsUrl) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(wsUrl);
    ws.on('open', () => resolve(ws));
    ws.on('error', reject);
  });
}

function cdpSend(ws, method, params = {}) {
  if (!ws._idCounter) ws._idCounter = 1;
  return new Promise(resolve => {
    const id = ws._idCounter++;
    ws.send(JSON.stringify({ id, method, params }));
    const handler = (data) => {
      const msg = JSON.parse(data.toString());
      if (msg.id === id) { ws.removeListener('message', handler); resolve(msg.result); }
    };
    ws.on('message', handler);
    setTimeout(() => resolve(null), 12000);
  });
}

async function getTabs() {
  return new Promise((resolve) => {
    http.get(`http://127.0.0.1:${PORT}/json`, res => {
      let data = '';
      res.on('data', c => data += c);
      res.on('end', () => resolve(JSON.parse(data)));
    }).on('error', () => resolve([]));
  });
}

async function newTab(url) {
  return new Promise((resolve) => {
    http.get(`http://127.0.0.1:${PORT}/json/new?url=${encodeURIComponent(url)}`, res => {
      let data = '';
      res.on('data', c => data += c);
      res.on('end', () => resolve(JSON.parse(data)));
    }).on('error', () => resolve(null));
  });
}

async function closeTab(tabId) {
  return new Promise((resolve) => {
    http.get(`http://127.0.0.1:${PORT}/json/close/${tabId}`, res => {
      let data = '';
      res.on('data', c => data += c);
      res.on('end', () => resolve(data));
    }).on('error', () => resolve(null));
  });
}

async function scrapeSearchResults(searchTerm) {
  const url = `https://www.heb.com/search?q=${encodeURIComponent(searchTerm)}`;
  const tab = await newTab(url);
  if (!tab || !tab.webSocketDebuggerUrl) return [];

  await new Promise(r => setTimeout(r, 5000));

  let ws;
  try {
    ws = await cdpConnect(tab.webSocketDebuggerUrl);
  } catch(e) {
    await closeTab(tab.id);
    return [];
  }

  // Scroll to load more
  await cdpSend(ws, 'Runtime.evaluate', { expression: 'window.scrollTo(0, 3000)' });
  await new Promise(r => setTimeout(r, 2000));
  await cdpSend(ws, 'Runtime.evaluate', { expression: 'window.scrollTo(0, 6000)' });
  await new Promise(r => setTimeout(r, 2000));

  // Extract products from DOM
  const result = await cdpSend(ws, 'Runtime.evaluate', {
    expression: `JSON.stringify((() => {
      const products = [];
      const seen = new Set();
      const links = document.querySelectorAll('a[href*="product-detail"]');
      for (const link of links) {
        const href = link.getAttribute('href');
        if (!href || seen.has(href)) continue;
        seen.add(href);

        const card = link.closest('[class*="product"], [class*="Product"], div') || link.parentElement;

        // Name: get text from the link, clean up price/badge text
        let name = '';
        const nameEl = card.querySelector('[class*="title"], [class*="name"], h3, h2');
        if (nameEl) name = nameEl.textContent.trim();
        if (!name) name = link.textContent.trim();

        // Clean name: remove price, SNAP, badge text
        name = name.replace(/\\$[\\d.]+[^\\n]*/g, '').replace(/SNAP EBT/g, '').replace(/In .*/g, '').trim();
        if (name.length < 4) continue;

        // Image
        const img = card.querySelector('img[src*="heb.com"], img[src*="HEBGrocery"]');
        let imageUrl = img ? img.src : '';
        // Get high-res version
        if (imageUrl.includes('hei=360')) {
          imageUrl = imageUrl.replace(/hei=\\d+/, 'hei=600').replace(/wid=\\d+/, 'wid=600');
        }

        // Price
        let price = '';
        const priceEl = card.querySelector('[class*="price"]');
        if (priceEl) {
          const m = priceEl.textContent.match(/\\$([\\d.]+)/);
          if (m) price = m[0];
        }

        // Unit price
        let unitPrice = '';
        if (priceEl) {
          const m2 = priceEl.textContent.match(/\\(\\$([\\d.]+)\\s*\\/\\s*([^)]+)\\)/);
          if (m2) unitPrice = '$' + m2[1] + '/' + m2[2];
        }

        // Size from name
        let size = '';
        const sizeMatch = name.match(/,\\s*([\\d.]+\\s*(?:oz|fl oz|lb|gal|ct|pk|qt|pt|ml|L|kg|g)\\b.*?)$/i);
        if (sizeMatch) {
          size = sizeMatch[1].trim();
          name = name.substring(0, name.indexOf(sizeMatch[0])).trim();
        }

        // SNAP eligible
        const snapEligible = card.textContent.includes('SNAP') || card.textContent.includes('EBT');

        // Department from breadcrumb or category text
        let dept = '';
        const deptEl = card.querySelector('[class*="category"], [class*="dept"]');
        if (deptEl) dept = deptEl.textContent.trim();

        products.push({
          name, size, price, unitPrice, imageUrl,
          url: 'https://www.heb.com' + href,
          snapEligible, department: dept,
        });
      }
      return products;
    })())`,
    returnByValue: true,
  });

  ws.close();
  await closeTab(tab.id);

  if (result?.result?.value) {
    try { return JSON.parse(result.result.value); } catch(e) {}
  }
  return [];
}

async function scrapeProductDetail(productUrl) {
  const tab = await newTab(productUrl);
  if (!tab || !tab.webSocketDebuggerUrl) return null;

  await new Promise(r => setTimeout(r, 5000));

  let ws;
  try {
    ws = await cdpConnect(tab.webSocketDebuggerUrl);
  } catch(e) {
    await closeTab(tab.id);
    return null;
  }

  // Scroll to load nutrition section
  await cdpSend(ws, 'Runtime.evaluate', { expression: 'window.scrollTo(0, 2000)' });
  await new Promise(r => setTimeout(r, 2000));

  const result = await cdpSend(ws, 'Runtime.evaluate', {
    expression: `JSON.stringify((() => {
      const d = {};

      // Name
      const h1 = document.querySelector('h1');
      d.name = h1 ? h1.textContent.trim() : '';

      // Brand
      const brandEl = document.querySelector('[class*="brand"], [class*="Brand"]');
      d.brand = brandEl ? brandEl.textContent.trim() : '';

      // Price
      const priceEl = document.querySelector('[class*="productPrice"], [class*="price"]');
      if (priceEl) {
        const m = priceEl.textContent.match(/\\$([\\d.]+)/);
        d.price = m ? m[0] : '';
      }

      // Size
      const sizeEl = document.querySelector('[class*="unitSize"], [class*="size"]');
      d.size = sizeEl ? sizeEl.textContent.trim() : '';

      // Image (high res)
      const img = document.querySelector('img[src*="HEBGrocery"]');
      d.image = img ? img.src.split('?')[0] : '';

      // UPC from JSON-LD
      const scripts = document.querySelectorAll('script[type="application/ld+json"]');
      for (const s of scripts) {
        try {
          const j = JSON.parse(s.textContent);
          if (j.gtin13) d.upc = j.gtin13;
          else if (j.gtin) d.upc = j.gtin;
          else if (j.sku) d.upc = j.sku;
          if (j.brand) d.brand = typeof j.brand === 'object' ? j.brand.name : j.brand;
          if (j.offers) d.price = j.offers.price ? '$' + j.offers.price : d.price;
        } catch(e) {}
      }

      // Nutrition - look for the nutrition facts section
      d.nutrition = {};
      const body = document.body.textContent;
      const calMatch = body.match(/Calories\\s*(\\d+)/i);
      if (calMatch) d.nutrition.calories = parseInt(calMatch[1]);
      const fatMatch = body.match(/Total Fat\\s*([\\d.]+)\\s*g/i);
      if (fatMatch) d.nutrition.fat_g = parseFloat(fatMatch[1]);
      const sodiumMatch = body.match(/Sodium\\s*(\\d+)\\s*mg/i);
      if (sodiumMatch) d.nutrition.sodium_mg = parseInt(sodiumMatch[1]);
      const carbMatch = body.match(/Total Carb[a-z]*\\s*([\\d.]+)\\s*g/i);
      if (carbMatch) d.nutrition.carbs_g = parseFloat(carbMatch[1]);
      const protMatch = body.match(/Protein\\s*([\\d.]+)\\s*g/i);
      if (protMatch) d.nutrition.protein_g = parseFloat(protMatch[1]);
      const sugarMatch = body.match(/Total Sugars?\\s*([\\d.]+)\\s*g/i);
      if (sugarMatch) d.nutrition.sugar_g = parseFloat(sugarMatch[1]);
      const fiberMatch = body.match(/Dietary Fiber\\s*([\\d.]+)\\s*g/i);
      if (fiberMatch) d.nutrition.fiber_g = parseFloat(fiberMatch[1]);

      // Ingredients
      const ingrEls = document.querySelectorAll('[class*="ingredient"], [class*="Ingredient"]');
      for (const el of ingrEls) {
        const text = el.textContent.trim();
        if (text.length > 10 && text.length < 2000 && !text.includes('Nutrition')) {
          d.ingredients = text.replace(/^Ingredients:?\\s*/i, '').substring(0, 500);
          break;
        }
      }
      if (!d.ingredients) {
        // Try finding ingredients in page text
        const m = body.match(/Ingredients:?\\s*([A-Z][^.]{20,500})\\.?/);
        if (m) d.ingredients = m[1].substring(0, 500);
      }

      // Department from breadcrumbs
      const crumbs = document.querySelectorAll('[class*="breadcrumb"] a, [class*="Breadcrumb"] a, nav[aria-label*="bread"] a');
      d.department = Array.from(crumbs).map(a => a.textContent.trim()).filter(t => t && t !== 'H-E-B' && t !== 'Home').join(' > ');

      return d;
    })())`,
    returnByValue: true,
  });

  ws.close();
  await closeTab(tab.id);

  if (result?.result?.value) {
    try { return JSON.parse(result.result.value); } catch(e) {}
  }
  return null;
}

async function main() {
  console.log('=== H-E-B Full Catalog Scraper ===');
  console.log(`${SEARCH_TERMS.length} search terms\n`);

  const allProducts = [];
  const seen = new Set();
  const BATCH = 3; // 3 parallel tabs

  // Phase 1: Search all categories
  for (let i = 0; i < SEARCH_TERMS.length; i += BATCH) {
    const batch = SEARCH_TERMS.slice(i, i + BATCH);
    process.stdout.write(`Search batch ${Math.floor(i/BATCH)+1}/${Math.ceil(SEARCH_TERMS.length/BATCH)}: ${batch.join(', ')}...`);

    const results = await Promise.all(batch.map(t => scrapeSearchResults(t).catch(() => [])));

    let newCount = 0;
    for (const products of results) {
      for (const p of products) {
        const key = p.url || p.name;
        if (!seen.has(key)) {
          seen.add(key);
          allProducts.push(p);
          newCount++;
        }
      }
    }
    console.log(` +${newCount} (total: ${allProducts.length})`);
    await new Promise(r => setTimeout(r, 1500));
  }

  console.log(`\nPhase 1: ${allProducts.length} unique products\n`);

  // Phase 2: Get details for products with URLs
  const withUrls = allProducts.filter(p => p.url);
  const detailLimit = Math.min(withUrls.length, 300);
  console.log(`Phase 2: Scraping ${detailLimit} product detail pages...\n`);

  for (let i = 0; i < detailLimit; i += BATCH) {
    const batch = withUrls.slice(i, i + BATCH);
    const details = await Promise.all(batch.map(p => scrapeProductDetail(p.url).catch(() => null)));

    for (let j = 0; j < batch.length; j++) {
      if (details[j]) {
        // Merge detail data
        const d = details[j];
        if (d.brand) batch[j].brand = d.brand;
        if (d.upc) batch[j].upc = d.upc;
        if (d.nutrition && Object.keys(d.nutrition).length > 0) batch[j].nutrition = d.nutrition;
        if (d.ingredients) batch[j].ingredients = d.ingredients;
        if (d.department) batch[j].department = d.department;
        if (d.image && !batch[j].imageUrl) batch[j].imageUrl = d.image;
        if (d.size && !batch[j].size) batch[j].size = d.size;
      }
    }

    process.stdout.write(`\r  Details: ${Math.min(i + BATCH, detailLimit)}/${detailLimit} | with nutrition: ${allProducts.filter(p => p.nutrition).length} | with ingredients: ${allProducts.filter(p => p.ingredients).length}`);
    await new Promise(r => setTimeout(r, 1000));
  }

  // Save
  const output = {
    store: 'heb',
    store_name: 'H-E-B',
    scraped_at: new Date().toISOString(),
    total: allProducts.length,
    with_images: allProducts.filter(p => p.imageUrl).length,
    with_prices: allProducts.filter(p => p.price).length,
    with_nutrition: allProducts.filter(p => p.nutrition && Object.keys(p.nutrition).length > 0).length,
    with_ingredients: allProducts.filter(p => p.ingredients).length,
    with_upc: allProducts.filter(p => p.upc).length,
    products: allProducts,
  };

  fs.writeFileSync('e:/Nixe/heb_products.json', JSON.stringify(output, null, 2));
  console.log(`\n\nSaved ${allProducts.length} products to e:/Nixe/heb_products.json`);
  console.log(`  Images: ${output.with_images}`);
  console.log(`  Prices: ${output.with_prices}`);
  console.log(`  Nutrition: ${output.with_nutrition}`);
  console.log(`  Ingredients: ${output.with_ingredients}`);
  console.log(`  UPCs: ${output.with_upc}`);

  // Sample
  console.log('\nSample products:');
  allProducts.slice(0, 5).forEach(p => {
    console.log(`  ${p.name} | ${p.size} | ${p.price} | ${p.imageUrl?.substring(0, 60)}`);
  });
}

main().catch(console.error);
