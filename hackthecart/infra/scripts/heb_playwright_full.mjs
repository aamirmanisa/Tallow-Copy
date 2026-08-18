/**
 * H-E-B FULL CATALOG — Playwright Stealth (MAX SPEED)
 * 3 parallel browser contexts, each scraping different pages.
 * Playwright solves Incapsula JS challenges automatically.
 * Extracts: name, brand, UPC, price, image, product URL
 * Then fetches product detail pages for nutrition via GraphQL intercept.
 *
 * Usage: node heb_playwright_full.mjs [--limit N] [--contexts N]
 */
import { chromium } from 'playwright';
import { writeFileSync, readFileSync, existsSync } from 'fs';
import { parse } from 'csv-parse/sync';
import path from 'path';

const DATA_DIR = path.resolve(import.meta.dirname, '../../data/csv');
const OUT_FILE = path.join(DATA_DIR, 'HEB_full.csv');
const CHECKPOINT = path.join(DATA_DIR, '.heb_pw_checkpoint.json');

const args = process.argv.slice(2);
const limitIdx = args.indexOf('--limit');
const LIMIT = limitIdx >= 0 ? parseInt(args[limitIdx + 1]) : 10000;
const ctxIdx = args.indexOf('--contexts');
const NUM_CONTEXTS = ctxIdx >= 0 ? parseInt(args[ctxIdx + 1]) : 3;

const HEB_STORE = '680';

// All category + search URLs to crawl
const URLS = [];

// Categories with pagination
const CATEGORIES = [
  { name: 'Dairy', path: '/category/shop/dairy/490023' },
  { name: 'Produce', path: '/category/shop/fruit-vegetables/490020' },
  { name: 'Meat', path: '/category/shop/meat-seafood/490021' },
  { name: 'Bakery', path: '/category/shop/bakery-bread/490051' },
  { name: 'Pantry', path: '/category/shop/pantry/490025' },
  { name: 'Snacks', path: '/category/shop/snacks-candy/490027' },
  { name: 'Beverages', path: '/category/shop/beverages/490024' },
  { name: 'Frozen', path: '/category/shop/frozen/490022' },
  { name: 'Breakfast', path: '/category/shop/breakfast/490050' },
  { name: 'Condiments', path: '/category/shop/condiments-sauces/490031' },
  { name: 'Deli', path: '/category/shop/deli/490049' },
  { name: 'Baby', path: '/category/shop/baby/490032' },
  { name: 'Household', path: '/category/shop/household/490028' },
  { name: 'Pet', path: '/category/shop/pet/490034' },
];

// Add paginated category URLs (15 pages each)
for (const cat of CATEGORIES) {
  for (let p = 1; p <= 15; p++) {
    URLS.push({ url: `https://www.heb.com${cat.path}?page=${p}`, label: `${cat.name} p${p}`, dept: cat.name });
  }
}

// Search terms for extra coverage
const SEARCHES = [
  'milk', 'eggs', 'bread', 'chicken breast', 'ground beef', 'cheese', 'yogurt',
  'butter', 'rice', 'pasta', 'cereal', 'chips', 'cookies', 'ice cream',
  'frozen pizza', 'juice', 'soda', 'coffee', 'water', 'tea',
  'banana', 'apple', 'avocado', 'tomato', 'potato', 'onion', 'lettuce',
  'salmon', 'shrimp', 'bacon', 'sausage', 'peanut butter', 'olive oil',
  'ketchup', 'salsa', 'hummus', 'tortilla', 'queso', 'chorizo',
  'h-e-b brand', 'hill country fare', 'central market',
  'organic milk', 'gluten free', 'vegan', 'keto',
  'baby food', 'diapers', 'paper towels', 'detergent',
  'wine', 'beer', 'sparkling water', 'energy drink',
];
for (const term of SEARCHES) {
  URLS.push({ url: `https://www.heb.com/search?q=${encodeURIComponent(term)}`, label: `search: ${term}`, dept: '' });
}

function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }

function escCSV(s) {
  s = (s || '').replace(/\r?\n/g, ' ').trim();
  return s.includes(',') || s.includes('"') ? `"${s.replace(/"/g, '""')}"` : s;
}

async function extractProducts(page) {
  // Wait for product content
  try {
    await page.waitForSelector('a[href*="/product-detail/"]', { timeout: 8000 });
  } catch {
    return [];
  }

  // Scroll to load lazy items
  await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
  await sleep(1000);
  await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight * 2));
  await sleep(800);

  return await page.evaluate(() => {
    const products = [];
    const seen = new Set();

    // Extract from product detail links
    document.querySelectorAll('a[href*="/product-detail/"]').forEach(link => {
      const href = link.getAttribute('href') || '';
      if (seen.has(href)) return;

      const card = link.closest('[class*="product"], [class*="Product"], [data-qe-id]') || link.parentElement;
      if (!card) return;

      // Name: look in the link's accessible text or child elements
      const nameEl = card.querySelector('[class*="product_title"], [class*="ProductName"], h3, [data-qe-id*="name"]') || link;
      let name = '';
      // Walk through child nodes to get just the product name (not price/aisle)
      for (const el of (nameEl.querySelectorAll('span, div') || [nameEl])) {
        const t = el.textContent?.trim();
        if (t && t.length > 5 && !t.includes('$') && !t.includes('SNAP') && !t.includes('Aisle') && !t.includes('each')) {
          name = t.substring(0, 150);
          break;
        }
      }
      if (!name) {
        // Fallback: get just text nodes
        const walker = document.createTreeWalker(nameEl, NodeFilter.SHOW_TEXT);
        let text = '';
        while (walker.nextNode()) text += walker.currentNode.textContent;
        name = text.trim().split(/\$|SNAP|each/)[0].trim().substring(0, 150);
      }
      if (!name || name.length < 3 || seen.has(name)) return;
      seen.add(name);
      seen.add(href);

      // Price
      const priceMatch = card.textContent?.match(/\$([\d]+\.[\d]{2})/);
      const price = priceMatch ? priceMatch[1] : '';

      // Image
      const img = card.querySelector('img[src*="heb.com"], img[src*="HEBGrocery"], img[loading]');

      // UPC from URL (product-detail/{id} format)
      const idMatch = href.match(/\/product-detail\/([^/]+)/);

      products.push({
        name,
        price,
        image: img?.src?.split('?')[0] || '',
        url: href.startsWith('http') ? href : 'https://www.heb.com' + href,
        heb_id: idMatch ? idMatch[1] : '',
      });
    });

    return products;
  });
}

async function scrapeProductDetail(page, productUrl) {
  // Navigate to product detail page and extract nutrition + UPC
  try {
    await page.goto(productUrl, { waitUntil: 'domcontentloaded', timeout: 12000 });
    await sleep(2000);

    return await page.evaluate(() => {
      const detail = {};

      // JSON-LD for UPC
      document.querySelectorAll('script[type="application/ld+json"]').forEach(s => {
        try {
          const d = JSON.parse(s.textContent);
          if (d.gtin13) detail.upc = d.gtin13;
          if (d.gtin) detail.upc = detail.upc || d.gtin;
          if (d.sku) detail.sku = d.sku;
          if (d.brand) detail.brand = typeof d.brand === 'string' ? d.brand : d.brand.name || '';
          if (d.name) detail.name = d.name;
          if (d.offers?.price) detail.price = d.offers.price;
          if (d.image) detail.image = typeof d.image === 'string' ? d.image : '';
        } catch {}
      });

      // Nutrition from the page
      const nutritionSection = document.querySelector('[class*="nutrition"], [class*="Nutrition"], [data-qe-id*="nutrition"]');
      if (nutritionSection) {
        const text = nutritionSection.textContent || '';
        const calMatch = text.match(/Calories\s*(\d+)/i);
        const fatMatch = text.match(/Total Fat\s*([\d.]+)\s*g/i);
        const carbMatch = text.match(/Total Carb[^\d]*([\d.]+)\s*g/i);
        const protMatch = text.match(/Protein\s*([\d.]+)\s*g/i);
        const sugarMatch = text.match(/(?:Total )?Sugars?\s*([\d.]+)\s*g/i);
        const sodiumMatch = text.match(/Sodium\s*([\d.]+)\s*mg/i);
        const fiberMatch = text.match(/(?:Dietary )?Fiber\s*([\d.]+)\s*g/i);

        detail.calories = calMatch ? parseInt(calMatch[1]) : null;
        detail.fat_g = fatMatch ? parseFloat(fatMatch[1]) : null;
        detail.carbs_g = carbMatch ? parseFloat(carbMatch[1]) : null;
        detail.protein_g = protMatch ? parseFloat(protMatch[1]) : null;
        detail.sugar_g = sugarMatch ? parseFloat(sugarMatch[1]) : null;
        detail.sodium_mg = sodiumMatch ? parseFloat(sodiumMatch[1]) : null;
        detail.fiber_g = fiberMatch ? parseFloat(fiberMatch[1]) : null;
      }

      // Ingredients
      const ingrSection = document.querySelector('[class*="ingredient"], [class*="Ingredient"]');
      detail.ingredients = ingrSection ? ingrSection.textContent.trim().substring(0, 500) : '';

      return detail;
    });
  } catch {
    return null;
  }
}

async function worker(id, browser, urlQueue, seen, results) {
  const context = await browser.newContext({
    userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36',
    viewport: { width: 1920, height: 1080 },
  });
  const page = await context.newPage();

  while (urlQueue.length > 0 && seen.size < LIMIT) {
    const { url, label, dept } = urlQueue.shift();

    try {
      await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 15000 });
      await sleep(2000);

      const products = await extractProducts(page);
      let newCount = 0;

      for (const p of products) {
        const key = p.heb_id || p.name;
        if (!seen.has(key)) {
          seen.set(key, { ...p, department: dept || '' });
          newCount++;
        }
      }

      if (newCount > 0 || products.length > 0) {
        console.log(`[W${id}] ${label}: ${products.length} found, +${newCount} new (total: ${seen.size})`);
      }

      // If page had < 5 products, skip remaining pages of this category
      if (products.length < 5 && label.includes(' p') && !label.includes('p1')) {
        // drain remaining pages of this category
        const catPrefix = label.split(' p')[0];
        while (urlQueue.length > 0 && urlQueue[0].label.startsWith(catPrefix)) {
          urlQueue.shift();
        }
      }
    } catch (e) {
      console.log(`[W${id}] ${label}: ERROR ${e.message?.substring(0, 60)}`);
    }
  }

  await context.close();
}

async function main() {
  console.log(`=== H-E-B PLAYWRIGHT SCRAPER (${NUM_CONTEXTS} contexts) ===`);
  console.log(`URLs to crawl: ${URLS.length} | Limit: ${LIMIT}\n`);

  const browser = await chromium.launch({
    headless: true,
    args: [
      '--disable-blink-features=AutomationControlled',
      '--no-sandbox',
    ],
  });

  // Load checkpoint
  const seen = new Map();
  if (existsSync(CHECKPOINT)) {
    const cp = JSON.parse(readFileSync(CHECKPOINT, 'utf8'));
    for (const [k, v] of Object.entries(cp)) seen.set(k, v);
    console.log(`Resuming: ${seen.size} products\n`);
  }

  const startTime = Date.now();
  const urlQueue = [...URLS];

  // Phase 1: Discover products from category/search pages
  console.log('=== PHASE 1: PRODUCT DISCOVERY ===\n');
  const workers = [];
  for (let i = 0; i < NUM_CONTEXTS; i++) {
    workers.push(worker(i, browser, urlQueue, seen, []));
  }
  await Promise.all(workers);

  // Save checkpoint
  writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));

  const phase1Time = ((Date.now() - startTime) / 60000).toFixed(1);
  console.log(`\nPhase 1: ${seen.size} products in ${phase1Time}m\n`);

  // Phase 2: Get nutrition from product detail pages (top products)
  console.log('=== PHASE 2: NUTRITION (detail pages) ===\n');
  const productsNeedingNutrition = [...seen.entries()].filter(([_, p]) => p.url && !p.calories).slice(0, Math.min(500, LIMIT));
  console.log(`Fetching nutrition for ${productsNeedingNutrition.length} products...\n`);

  const detailCtx = await browser.newContext({
    userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36',
  });
  const detailPage = await detailCtx.newPage();
  let enriched = 0;

  for (let i = 0; i < productsNeedingNutrition.length; i++) {
    const [key, product] = productsNeedingNutrition[i];
    const detail = await scrapeProductDetail(detailPage, product.url);

    if (detail) {
      if (detail.upc) product.upc = detail.upc;
      if (detail.brand) product.brand = detail.brand;
      if (detail.calories) {
        product.calories = detail.calories;
        product.fat_g = detail.fat_g;
        product.carbs_g = detail.carbs_g;
        product.protein_g = detail.protein_g;
        product.sugar_g = detail.sugar_g;
        product.sodium_mg = detail.sodium_mg;
        product.fiber_g = detail.fiber_g;
        product.ingredients = detail.ingredients;
        enriched++;
      }
      seen.set(key, product);
    }

    if ((i + 1) % 25 === 0) {
      process.stdout.write(`\r  [${i + 1}/${productsNeedingNutrition.length}] enriched: ${enriched}`);
      writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));
    }
  }
  await detailCtx.close();
  console.log(`\n  Nutrition enriched: ${enriched}\n`);

  // Phase 3: Match UPCs with Kroger
  console.log('=== PHASE 3: KROGER UPC SYNC ===\n');
  const krogerFile = path.join(DATA_DIR, 'Kroger_full.csv');
  let krogerMatches = 0;
  if (existsSync(krogerFile)) {
    const krogerRaw = readFileSync(krogerFile, 'utf8');
    const kroger = parse(krogerRaw, { columns: true, relax_quotes: true, relax_column_count: true });
    const krogerByUPC = new Map();
    for (const r of kroger) if (r.UPC) krogerByUPC.set(r.UPC, r);
    console.log(`Kroger products loaded: ${kroger.length}`);

    for (const [key, product] of seen) {
      if (product.upc && krogerByUPC.has(product.upc)) {
        const kr = krogerByUPC.get(product.upc);
        product.kroger_price = kr['Price'] || '';
        product.kroger_name = kr['Product Name'] || '';
        // Sync nutrition from Kroger if H-E-B doesn't have it
        if (!product.calories && kr['Calories']) {
          product.calories = kr['Calories'];
          product.fat_g = kr['Fat (g)'];
          product.carbs_g = kr['Carbs (g)'];
          product.protein_g = kr['Protein (g)'];
          product.sugar_g = kr['Sugar (g)'];
          product.sodium_mg = kr['Sodium (mg)'];
          product.fiber_g = kr['Fiber (g)'];
          product.ingredients = kr['Ingredients'];
        }
        krogerMatches++;
      }
    }
    console.log(`UPC matches with Kroger: ${krogerMatches}`);
  }

  // Write CSV
  const header = 'HEB ID,Name,Brand,UPC,Department,H-E-B Price,Kroger Price,Calories,Fat (g),Carbs (g),Protein (g),Sugar (g),Sodium (mg),Fiber (g),Ingredients,Image URL';
  const rows = [...seen.values()].map(p =>
    [p.heb_id || '', escCSV(p.name), escCSV(p.brand || ''), p.upc || '', escCSV(p.department || ''),
     p.price || '', p.kroger_price || '',
     p.calories || '', p.fat_g || '', p.carbs_g || '', p.protein_g || '',
     p.sugar_g || '', p.sodium_mg || '', p.fiber_g || '',
     escCSV(p.ingredients || ''), p.image || ''
    ].join(',')
  );
  writeFileSync(OUT_FILE, [header, ...rows].join('\n') + '\n');
  writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));

  await browser.close();

  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  const withUPC = [...seen.values()].filter(p => p.upc).length;
  const withNutr = [...seen.values()].filter(p => p.calories).length;
  console.log(`\n=== COMPLETE ===`);
  console.log(`Total H-E-B products: ${seen.size}`);
  console.log(`With UPC: ${withUPC}`);
  console.log(`With nutrition: ${withNutr}`);
  console.log(`Kroger UPC matches: ${krogerMatches}`);
  console.log(`Time: ${elapsed}m`);
  console.log(`Output: ${OUT_FILE}`);
}

main().catch(e => { console.error(e); process.exit(1); });
