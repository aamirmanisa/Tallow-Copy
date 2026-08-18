/**
 * H-E-B via INSTACART — Playwright Full Catalog Scraper
 * Phase 1: Search Instacart H-E-B store with 200+ terms → discover all products
 * Phase 2: Visit each product detail page → extract nutrition, ingredients, UPC
 * Phase 3: Match UPCs with Kroger for cross-store sync
 *
 * Usage: node heb_instacart_full.mjs [--limit N] [--phase 1|2|both] [--skip-detail]
 */
import { chromium } from 'playwright';
import { writeFileSync, readFileSync, existsSync } from 'fs';
import { parse } from 'csv-parse/sync';
import path from 'path';

const DATA_DIR = path.resolve(import.meta.dirname, '../../data/csv');
const OUT_FILE = path.join(DATA_DIR, 'HEB_full.csv');
const CHECKPOINT = path.join(DATA_DIR, '.heb_instacart_checkpoint.json');
const DETAIL_CHECKPOINT = path.join(DATA_DIR, '.heb_instacart_detail_checkpoint.json');

const args = process.argv.slice(2);
const limitIdx = args.indexOf('--limit');
const LIMIT = limitIdx >= 0 ? parseInt(args[limitIdx + 1]) : 10000;
const phaseArg = args.includes('--phase') ? args[args.indexOf('--phase') + 1] : 'both';
const SKIP_DETAIL = args.includes('--skip-detail');

const SEARCH_TERMS = [
  // Dairy
  'milk', 'whole milk', '2% milk', 'oat milk', 'almond milk', 'soy milk',
  'cheese', 'cheddar', 'mozzarella', 'parmesan', 'cream cheese', 'cottage cheese',
  'yogurt', 'greek yogurt', 'butter', 'eggs', 'sour cream', 'heavy cream',
  'coffee creamer', 'whipped cream', 'half and half',
  // Produce
  'banana', 'apple', 'orange', 'strawberry', 'blueberry', 'grape', 'watermelon',
  'avocado', 'lemon', 'lime', 'mango', 'pineapple', 'peach',
  'tomato', 'potato', 'onion', 'garlic', 'lettuce', 'spinach', 'kale',
  'broccoli', 'carrot', 'celery', 'cucumber', 'pepper', 'mushroom', 'corn',
  'sweet potato', 'squash', 'zucchini', 'cauliflower', 'asparagus',
  // Meat
  'chicken breast', 'chicken thigh', 'ground beef', 'ground turkey', 'steak',
  'pork chop', 'bacon', 'sausage', 'ham', 'salmon', 'shrimp', 'tilapia',
  'tuna', 'hot dog', 'deli meat', 'turkey breast', 'brisket',
  // Bakery
  'bread', 'wheat bread', 'sourdough', 'tortillas', 'bagels', 'buns', 'rolls',
  'croissant', 'muffin', 'cake', 'pie', 'donut', 'cookie',
  // Pantry
  'rice', 'pasta', 'spaghetti', 'ramen', 'noodles',
  'peanut butter', 'jelly', 'honey', 'maple syrup', 'flour', 'sugar',
  'olive oil', 'vegetable oil', 'coconut oil', 'vinegar',
  'salt', 'pepper', 'spices', 'cumin', 'cinnamon', 'garlic powder',
  'canned tomatoes', 'tomato sauce', 'salsa', 'pasta sauce',
  'black beans', 'pinto beans', 'chickpeas', 'lentils',
  'chicken broth', 'soup', 'chili',
  'tuna can', 'sardines',
  // Breakfast
  'cereal', 'cheerios', 'oatmeal', 'granola', 'pancake mix',
  // Snacks
  'chips', 'doritos', 'lays', 'cheetos', 'popcorn', 'pretzels', 'crackers',
  'trail mix', 'nuts', 'almonds', 'granola bar', 'beef jerky',
  'hummus', 'cookies', 'oreo',
  // Frozen
  'frozen pizza', 'ice cream', 'frozen vegetables', 'frozen fruit',
  'chicken nuggets', 'fish sticks', 'frozen dinner', 'burrito',
  'popsicle', 'frozen waffles', 'hot pocket',
  // Beverages
  'water', 'sparkling water', 'juice', 'orange juice', 'apple juice',
  'coffee', 'tea', 'soda', 'coca cola', 'dr pepper', 'gatorade',
  'energy drink', 'kombucha', 'lemonade', 'beer', 'wine',
  // Condiments
  'ketchup', 'mustard', 'mayonnaise', 'ranch', 'hot sauce', 'sriracha',
  'soy sauce', 'bbq sauce', 'salad dressing', 'pickle', 'olive',
  // Hispanic
  'tortilla', 'queso', 'crema', 'chorizo', 'tamale', 'masa', 'jalapeno',
  'salsa verde', 'chipotle', 'pan dulce', 'horchata',
  // H-E-B brands
  'h-e-b', 'hill country fare', 'central market', 'h-e-b organics',
  'h-e-b select ingredients', 'mi tienda',
  // Baby & Household
  'baby food', 'diapers', 'formula', 'paper towels', 'toilet paper',
  'laundry detergent', 'dish soap', 'trash bags',
  // Health
  'vitamin', 'protein powder', 'shampoo', 'toothpaste',
  // Pet
  'dog food', 'cat food', 'cat litter',
];

function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }
function escCSV(s) {
  s = (s || '').replace(/\r?\n/g, ' ').trim();
  return s.includes(',') || s.includes('"') ? `"${s.replace(/"/g, '""')}"` : s;
}

async function extractSearchProducts(page) {
  try {
    await page.waitForSelector('a[href*="/products/"]', { timeout: 8000 });
  } catch { return []; }

  // Scroll to load all
  for (let i = 0; i < 5; i++) {
    await page.evaluate(() => window.scrollBy(0, window.innerHeight));
    await sleep(600);
  }

  return await page.evaluate(() => {
    const products = [];
    const seen = new Set();
    document.querySelectorAll('a[href*="/products/"]').forEach(link => {
      const href = link.href || '';
      if (seen.has(href) || !href.includes('/products/')) return;
      seen.add(href);

      const card = link.closest('li, [class*="item"], [class*="card"]') || link.parentElement;
      const text = card?.textContent || '';

      // Parse name: remove price, "SNAP", "Many in stock" etc
      let name = '';
      const nameMatch = text.match(/(?:Best seller|Store choice|Whole|Organic)?\s*Current price[^$]*\$[\d.]+\$?\d*([A-Z][^$\n]{3,100})/);
      if (nameMatch) name = nameMatch[1].split(/Many in stock|Likely out|Low stock|SNAP/)[0].trim();
      if (!name) {
        // Fallback: get text between price and stock info
        const parts = text.split(/\$\d+\.\d+/).filter(p => p.length > 5);
        for (const p of parts) {
          const clean = p.replace(/^\d+|\$\d+|Best seller|Store choice|Current price|Many in stock|Likely out|Low stock|SNAP EBT/gi, '').trim();
          if (clean.length > 5 && clean.length < 120) { name = clean.split('\n')[0]; break; }
        }
      }
      if (!name || name.length < 3) return;

      const priceMatch = text.match(/\$([\d]+\.[\d]{2})/);
      const img = card?.querySelector('img');
      const idMatch = href.match(/\/products\/(\d+)/);

      products.push({
        name: name.substring(0, 150),
        price: priceMatch ? priceMatch[1] : '',
        image: img?.src || '',
        url: href,
        instacart_id: idMatch ? idMatch[1] : '',
      });
    });
    return products;
  });
}

async function extractProductDetail(page, url) {
  try {
    await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 12000 });
    await sleep(2500);

    // Click "Nutrition info" tab if it exists
    try {
      const nutritionTab = await page.$('text=Nutrition info');
      if (nutritionTab) await nutritionTab.click();
      await sleep(1000);
    } catch {}

    return await page.evaluate(() => {
      const text = document.body.innerText;
      const detail = {};

      // UPC/barcode
      const upcMatch = text.match(/UPC[:\s]*([\d]{8,14})/i);
      detail.upc = upcMatch ? upcMatch[1] : '';

      // Nutrition
      const calMatch = text.match(/Calories\s*(\d+)/i);
      const fatMatch = text.match(/Total Fat\s*([\d.]+)\s*g/i);
      const satFatMatch = text.match(/Saturated Fat\s*([\d.]+)\s*g/i);
      const carbMatch = text.match(/Total Carb[^\d]*([\d.]+)\s*g/i);
      const fiberMatch = text.match(/(?:Dietary )?Fiber\s*([\d.]+)\s*g/i);
      const sugarMatch = text.match(/(?:Total )?Sugars?\s*([\d.]+)\s*g/i);
      const protMatch = text.match(/Protein\s*([\d.]+)\s*g/i);
      const sodiumMatch = text.match(/Sodium\s*([\d.]+)\s*mg/i);
      const cholMatch = text.match(/Cholesterol\s*([\d.]+)\s*mg/i);
      const servMatch = text.match(/Serving Size[:\s]*([^\n]{2,50})/i);

      detail.calories = calMatch ? parseInt(calMatch[1]) : null;
      detail.fat_g = fatMatch ? parseFloat(fatMatch[1]) : null;
      detail.sat_fat_g = satFatMatch ? parseFloat(satFatMatch[1]) : null;
      detail.carbs_g = carbMatch ? parseFloat(carbMatch[1]) : null;
      detail.fiber_g = fiberMatch ? parseFloat(fiberMatch[1]) : null;
      detail.sugar_g = sugarMatch ? parseFloat(sugarMatch[1]) : null;
      detail.protein_g = protMatch ? parseFloat(protMatch[1]) : null;
      detail.sodium_mg = sodiumMatch ? parseFloat(sodiumMatch[1]) : null;
      detail.cholesterol_mg = cholMatch ? parseFloat(cholMatch[1]) : null;
      detail.serving_size = servMatch ? servMatch[1].trim() : '';

      // Ingredients
      const ingrMatch = text.match(/Ingredients[:\s]*\n?([^\n]{10,1000})/i);
      detail.ingredients = ingrMatch ? ingrMatch[1].trim().substring(0, 500) : '';

      // Brand from JSON-LD
      document.querySelectorAll('script[type="application/ld+json"]').forEach(s => {
        try {
          const d = JSON.parse(s.textContent);
          if (d.brand) detail.brand = typeof d.brand === 'string' ? d.brand : d.brand.name || '';
          if (d.gtin13) detail.upc = d.gtin13;
          if (d.name) detail.full_name = d.name;
        } catch {}
      });

      return detail;
    });
  } catch {
    return null;
  }
}

async function main() {
  console.log('=== H-E-B via INSTACART — PLAYWRIGHT SCRAPER ===');
  console.log(`${SEARCH_TERMS.length} search terms | Limit: ${LIMIT} | Phase: ${phaseArg}\n`);

  const browser = await chromium.launch({
    headless: false, // Need full browser for Instacart
    args: ['--disable-blink-features=AutomationControlled', '--no-sandbox'],
  });

  const seen = new Map();
  if (existsSync(CHECKPOINT)) {
    const cp = JSON.parse(readFileSync(CHECKPOINT, 'utf8'));
    for (const [k, v] of Object.entries(cp)) seen.set(k, v);
    console.log(`Resuming: ${seen.size} products\n`);
  }

  const startTime = Date.now();

  // === PHASE 1: DISCOVER ===
  if (phaseArg === '1' || phaseArg === 'both') {
    console.log('=== PHASE 1: PRODUCT DISCOVERY ===\n');
    const ctx = await browser.newContext({
      userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36',
      viewport: { width: 1920, height: 1080 },
    });
    const page = await ctx.newPage();

    for (let i = 0; i < SEARCH_TERMS.length && seen.size < LIMIT; i++) {
      const term = SEARCH_TERMS[i];
      try {
        await page.goto(`https://www.instacart.com/store/h-e-b/s?k=${encodeURIComponent(term)}`, {
          waitUntil: 'domcontentloaded', timeout: 15000
        });
        await sleep(2500);

        const products = await extractSearchProducts(page);
        let newCount = 0;
        for (const p of products) {
          const key = p.instacart_id || p.name;
          if (!seen.has(key)) { seen.set(key, p); newCount++; }
        }

        if (newCount > 0) {
          console.log(`[${i + 1}/${SEARCH_TERMS.length}] "${term}": ${products.length} found, +${newCount} new (total: ${seen.size})`);
        }
      } catch (e) {
        console.log(`[${i + 1}] "${term}": ERROR ${e.message?.substring(0, 50)}`);
      }

      if (i % 20 === 0) writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));
      await sleep(800);
    }

    await ctx.close();
    writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));
    console.log(`\nPhase 1: ${seen.size} products in ${((Date.now() - startTime) / 60000).toFixed(1)}m\n`);
  }

  // === PHASE 2: DETAIL PAGES ===
  if ((phaseArg === '2' || phaseArg === 'both') && !SKIP_DETAIL) {
    console.log('=== PHASE 2: NUTRITION DETAILS ===\n');

    const detailDone = new Map();
    if (existsSync(DETAIL_CHECKPOINT)) {
      const cp = JSON.parse(readFileSync(DETAIL_CHECKPOINT, 'utf8'));
      for (const [k, v] of Object.entries(cp)) detailDone.set(k, v);
      console.log(`Detail checkpoint: ${detailDone.size} already done\n`);
    }

    const todo = [...seen.entries()].filter(([k, p]) => p.url && !detailDone.has(k)).slice(0, LIMIT);
    console.log(`Detail pages to fetch: ${todo.length}\n`);

    const ctx = await browser.newContext({
      userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36',
    });
    const page = await ctx.newPage();
    let enriched = 0;

    for (let i = 0; i < todo.length; i++) {
      const [key, product] = todo[i];
      const detail = await extractProductDetail(page, product.url);

      if (detail) {
        Object.assign(product, detail);
        seen.set(key, product);
        detailDone.set(key, detail);
        if (detail.calories) enriched++;
      } else {
        detailDone.set(key, {});
      }

      if ((i + 1) % 10 === 0) {
        process.stdout.write(`\r  [${i + 1}/${todo.length}] nutrition: ${enriched}`);
        writeFileSync(DETAIL_CHECKPOINT, JSON.stringify(Object.fromEntries(detailDone)));
      }
      await sleep(500);
    }
    await ctx.close();
    writeFileSync(DETAIL_CHECKPOINT, JSON.stringify(Object.fromEntries(detailDone)));
    console.log(`\n  Phase 2: ${enriched} with nutrition\n`);
  }

  // === PHASE 3: KROGER MATCH ===
  console.log('=== PHASE 3: KROGER UPC SYNC ===\n');
  const krogerFile = path.join(DATA_DIR, 'Kroger_full.csv');
  let krogerMatches = 0;
  if (existsSync(krogerFile)) {
    const krogerRaw = readFileSync(krogerFile, 'utf8');
    const kroger = parse(krogerRaw, { columns: true, relax_quotes: true, relax_column_count: true });
    const krogerByUPC = new Map();
    for (const r of kroger) if (r.UPC) krogerByUPC.set(r.UPC, r);

    for (const [key, product] of seen) {
      if (product.upc && krogerByUPC.has(product.upc)) {
        const kr = krogerByUPC.get(product.upc);
        product.kroger_price = kr['Price'] || '';
        if (!product.calories && kr['Calories']) {
          product.calories = kr['Calories'];
          product.fat_g = kr['Fat (g)']; product.carbs_g = kr['Carbs (g)'];
          product.protein_g = kr['Protein (g)']; product.sugar_g = kr['Sugar (g)'];
          product.sodium_mg = kr['Sodium (mg)']; product.fiber_g = kr['Fiber (g)'];
          product.ingredients = kr['Ingredients'];
        }
        krogerMatches++;
      }
    }
    console.log(`Kroger UPC matches: ${krogerMatches}\n`);
  }

  // Write CSV
  const header = 'Instacart ID,Name,Brand,UPC,H-E-B Price,Kroger Price,Calories,Fat (g),Carbs (g),Protein (g),Sugar (g),Sodium (mg),Fiber (g),Serving Size,Ingredients,Image URL';
  const rows = [...seen.values()].map(p =>
    [p.instacart_id || '', escCSV(p.name || p.full_name || ''), escCSV(p.brand || ''), p.upc || '',
     p.price || '', p.kroger_price || '',
     p.calories || '', p.fat_g || '', p.carbs_g || '', p.protein_g || '',
     p.sugar_g || '', p.sodium_mg || '', p.fiber_g || '', escCSV(p.serving_size || ''),
     escCSV(p.ingredients || ''), p.image || ''
    ].join(',')
  );
  writeFileSync(OUT_FILE, [header, ...rows].join('\n') + '\n');
  writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));

  await browser.close();

  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  const withUPC = [...seen.values()].filter(p => p.upc).length;
  const withNutr = [...seen.values()].filter(p => p.calories).length;
  console.log(`=== COMPLETE ===`);
  console.log(`Products: ${seen.size} | With UPC: ${withUPC} | With nutrition: ${withNutr}`);
  console.log(`Kroger matches: ${krogerMatches} | Time: ${elapsed}m`);
  console.log(`Output: ${OUT_FILE}`);
}

main().catch(e => { console.error(e); process.exit(1); });
