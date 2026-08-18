/**
 * H-E-B via INSTACART — DEEP CRAWL (Phase 2)
 * Crawls every subcategory + infinite scroll to get ALL products.
 * Run AFTER heb_instacart_full.mjs to fill gaps.
 *
 * Strategy:
 * 1. Discover all subcategories from department pages
 * 2. For each subcategory, scroll to bottom to load ALL products
 * 3. Also do 2-letter alphabetical searches (aa, ab, ac...) for max coverage
 *
 * Usage: node heb_instacart_deep.mjs [--limit N]
 */
import { chromium } from 'playwright';
import { writeFileSync, readFileSync, existsSync } from 'fs';
import { parse } from 'csv-parse/sync';
import path from 'path';

const DATA_DIR = path.resolve(import.meta.dirname, '../../data/csv');
const OUT_FILE = path.join(DATA_DIR, 'HEB_full.csv');
const CHECKPOINT = path.join(DATA_DIR, '.heb_instacart_checkpoint.json');

const args = process.argv.slice(2);
const limitIdx = args.indexOf('--limit');
const LIMIT = limitIdx >= 0 ? parseInt(args[limitIdx + 1]) : 50000;

// Top-level departments
const DEPARTMENTS = [
  'produce', 'fresh-fruits', 'fresh-vegetables', 'herbs',
  '3095-prepared-foods', 'meat-and-seafood', 'frozen', 'beverages',
  'dairy', '3089-deli', 'baked-goods', 'household',
  'canned-goods', 'pets', 'personal-care', 'dry-goods-pasta',
  'condiments-sauces', 'oils-vinegars-spices', 'snacks-and-candy',
  'health-care', 'kitchen-supplies', 'baking-essentials',
  'breakfast-foods', 'baby', '857-miscellaneous-grocery',
  'party-gifts', 'office-craft', '41367-floral',
  'dynamic_collection-sales',
];

// 2-letter alphabet combos for exhaustive search
const ALPHA_SEARCHES = [];
for (const c1 of 'abcdefghijklmnopqrstuvwxyz') {
  for (const c2 of 'abcdefghijklmnopqrstuvwxyz') {
    ALPHA_SEARCHES.push(c1 + c2);
  }
}

function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }
function escCSV(s) {
  s = (s || '').replace(/\r?\n/g, ' ').trim();
  return s.includes(',') || s.includes('"') ? `"${s.replace(/"/g, '""')}"` : s;
}

async function scrollAndExtract(page, maxScrolls = 30) {
  const products = [];
  const seen = new Set();
  let prevCount = 0;
  let noNewCount = 0;

  for (let scroll = 0; scroll < maxScrolls; scroll++) {
    // Extract current products
    const batch = await page.evaluate(() => {
      const items = [];
      document.querySelectorAll('a[href*="/products/"]').forEach(link => {
        const href = link.href;
        if (!href.includes('/products/')) return;
        const card = link.closest('li, [class*="item"], [class*="card"]') || link.parentElement;
        const text = card?.textContent || '';
        const priceMatch = text.match(/\$([\d]+\.[\d]{2})/);
        const img = card?.querySelector('img');
        const idMatch = href.match(/\/products\/(\d+)/);

        // Extract name — text between price and stock info
        let name = '';
        const parts = text.split(/\$\d+\.\d+/).filter(p => p.length > 5);
        for (const p of parts) {
          const clean = p.replace(/^\d+|\$\d+|Best seller|Store choice|Current price|Many in stock|Likely out|Low stock|SNAP EBT|Add to cart|Add$/gi, '').trim();
          if (clean.length > 5 && clean.length < 150) { name = clean.split('\n')[0].trim(); break; }
        }
        if (name) {
          items.push({
            name, price: priceMatch ? priceMatch[1] : '',
            image: img?.src || '', url: href,
            instacart_id: idMatch ? idMatch[1] : '',
          });
        }
      });
      return items;
    });

    for (const p of batch) {
      const key = p.instacart_id || p.name;
      if (!seen.has(key)) { seen.add(key); products.push(p); }
    }

    if (products.length === prevCount) {
      noNewCount++;
      if (noNewCount >= 3) break; // No new products after 3 scrolls
    } else {
      noNewCount = 0;
    }
    prevCount = products.length;

    // Scroll down
    await page.evaluate(() => window.scrollBy(0, window.innerHeight * 2));
    await sleep(1200);
  }

  return products;
}

async function main() {
  console.log('=== H-E-B INSTACART DEEP CRAWL ===\n');

  const browser = await chromium.launch({
    headless: false,
    args: ['--disable-blink-features=AutomationControlled'],
  });

  // Load existing products from Phase 1
  const seen = new Map();
  if (existsSync(CHECKPOINT)) {
    const cp = JSON.parse(readFileSync(CHECKPOINT, 'utf8'));
    for (const [k, v] of Object.entries(cp)) seen.set(k, v);
    console.log(`Loaded ${seen.size} products from Phase 1\n`);
  }

  const ctx = await browser.newContext({
    userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36',
    viewport: { width: 1920, height: 1080 },
  });
  const page = await ctx.newPage();

  const startTime = Date.now();

  // === STAGE 1: DEEP CRAWL DEPARTMENTS ===
  console.log('=== STAGE 1: DEPARTMENT DEEP CRAWL ===\n');

  for (const dept of DEPARTMENTS) {
    if (seen.size >= LIMIT) break;

    const url = `https://www.instacart.com/store/h-e-b/collections/${dept}`;
    try {
      await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 15000 });
      await sleep(2000);

      // First discover subcategories
      const subcats = await page.evaluate(() => {
        const links = [];
        document.querySelectorAll('a[href*="/collections/"]').forEach(a => {
          const href = a.href;
          const text = a.textContent?.trim();
          if (text && text.length > 2 && text.length < 50 && href.includes('h-e-b')
              && !links.find(l => l === href) && !href.endsWith('/storefront')) {
            links.push(href);
          }
        });
        return links;
      });

      // Scroll this page to get all products
      const products = await scrollAndExtract(page, 40);
      let newCount = 0;
      for (const p of products) {
        const key = p.instacart_id || p.name;
        if (!seen.has(key)) { seen.set(key, { ...p, department: dept }); newCount++; }
      }
      if (newCount > 0) console.log(`${dept}: ${products.length} found, +${newCount} new (total: ${seen.size})`);

      // Now crawl each subcategory
      for (const subUrl of subcats) {
        if (seen.size >= LIMIT) break;
        if (subUrl === url) continue; // skip self

        try {
          await page.goto(subUrl, { waitUntil: 'domcontentloaded', timeout: 12000 });
          await sleep(1500);
          const subProducts = await scrollAndExtract(page, 40);
          let subNew = 0;
          for (const p of subProducts) {
            const key = p.instacart_id || p.name;
            if (!seen.has(key)) { seen.set(key, { ...p, department: dept }); subNew++; }
          }
          const subName = subUrl.split('/').pop();
          if (subNew > 0) console.log(`  ${subName}: +${subNew} new (total: ${seen.size})`);
        } catch {}
        await sleep(500);
      }
    } catch (e) {
      console.log(`${dept}: ERROR ${e.message?.substring(0, 50)}`);
    }

    writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));
  }

  const stage1Time = ((Date.now() - startTime) / 60000).toFixed(1);
  console.log(`\nStage 1: ${seen.size} products in ${stage1Time}m\n`);

  // === STAGE 2: ALPHABETICAL SEARCH ===
  console.log('=== STAGE 2: ALPHABETICAL SEARCH (676 combos) ===\n');

  let searchesRun = 0;
  for (const term of ALPHA_SEARCHES) {
    if (seen.size >= LIMIT) break;

    try {
      await page.goto(`https://www.instacart.com/store/h-e-b/s?k=${term}`, {
        waitUntil: 'domcontentloaded', timeout: 12000
      });
      await sleep(2000);

      const products = await scrollAndExtract(page, 15); // less scrolling for search
      let newCount = 0;
      for (const p of products) {
        const key = p.instacart_id || p.name;
        if (!seen.has(key)) { seen.set(key, p); newCount++; }
      }

      searchesRun++;
      if (newCount > 5) console.log(`"${term}": +${newCount} new (total: ${seen.size})`);
      if (searchesRun % 50 === 0) {
        console.log(`  [${searchesRun}/676 searches, ${seen.size} products]`);
        writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));
      }
    } catch {}
    await sleep(600);
  }

  // === KROGER UPC MATCH ===
  console.log('\n=== KROGER UPC SYNC ===\n');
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
    console.log(`Kroger matches: ${krogerMatches}`);
  }

  // Write CSV
  const header = 'Instacart ID,Name,Brand,UPC,Department,H-E-B Price,Kroger Price,Calories,Fat (g),Carbs (g),Protein (g),Sugar (g),Sodium (mg),Fiber (g),Serving Size,Ingredients,Image URL';
  const rows = [...seen.values()].map(p =>
    [p.instacart_id || '', escCSV(p.name || ''), escCSV(p.brand || ''), p.upc || '',
     escCSV(p.department || ''), p.price || '', p.kroger_price || '',
     p.calories || '', p.fat_g || '', p.carbs_g || '', p.protein_g || '',
     p.sugar_g || '', p.sodium_mg || '', p.fiber_g || '', escCSV(p.serving_size || ''),
     escCSV(p.ingredients || ''), p.image || ''
    ].join(',')
  );
  writeFileSync(OUT_FILE, [header, ...rows].join('\n') + '\n');
  writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));

  await browser.close();

  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  console.log(`\n=== COMPLETE: ${seen.size} products | ${elapsed}m ===`);
  console.log(`Output: ${OUT_FILE}`);
}

main().catch(e => { console.error(e); process.exit(1); });
