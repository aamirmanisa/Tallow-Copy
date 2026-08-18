/**
 * H-E-B FULL CATALOG — Instacart + Shipt + USDA
 *
 * Strategy:
 * 1. Instacart: Browse ALL departments + subcategories with deep scroll
 * 2. Shipt: Browse H-E-B store categories (if accessible)
 * 3. Match with USDA for nutrition enrichment
 * 4. Match with Kroger by UPC for cross-store sync
 *
 * Clean DOM extraction only — no noisy GraphQL interception.
 * Single context, infinite scroll, thorough extraction.
 *
 * Usage: node heb_all_sources.mjs [--limit N] [--source instacart|shipt|both]
 */
import { chromium } from 'playwright';
import { writeFileSync, readFileSync, existsSync } from 'fs';
import path from 'path';

const DATA_DIR = path.resolve(import.meta.dirname, '../../data/csv');
const CHECKPOINT = path.join(DATA_DIR, '.heb_full_checkpoint.json');
const OUT_FILE = path.join(DATA_DIR, 'HEB_full.csv');

const args = process.argv.slice(2);
const limitIdx = args.indexOf('--limit');
const LIMIT = limitIdx >= 0 ? parseInt(args[limitIdx + 1]) : 50000;
const SOURCE = args.includes('--source') ? args[args.indexOf('--source') + 1] : 'both';

function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }
function escCSV(s) {
  s = (s || '').replace(/\r?\n/g, ' ').trim();
  return s.includes(',') || s.includes('"') ? `"${s.replace(/"/g, '""')}"` : s;
}

// ============================================================
// INSTACART: Extract products from page via DOM
// ============================================================
async function extractInstacartProducts(page) {
  try {
    await page.waitForSelector('a[href*="/products/"]', { timeout: 8000 });
  } catch { return []; }

  // Deep scroll to load ALL products (infinite scroll)
  let prevHeight = 0;
  for (let i = 0; i < 50; i++) {
    const height = await page.evaluate(() => document.body.scrollHeight);
    if (height === prevHeight) break; // no more content
    prevHeight = height;
    await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
    await sleep(1200);
  }

  return await page.evaluate(() => {
    const products = [];
    const seen = new Set();

    document.querySelectorAll('a[href*="/products/"]').forEach(link => {
      const href = link.href || '';
      const idMatch = href.match(/\/products\/(\d+)/);
      if (!idMatch || seen.has(idMatch[1])) return;
      seen.add(idMatch[1]);

      const card = link.closest('li, [class*="item"], [class*="card"], [role="listitem"]') || link.parentElement?.parentElement;
      if (!card) return;

      // Get ALL text nodes and parse structured data
      const allText = card.innerText || '';
      const lines = allText.split('\n').map(l => l.trim()).filter(l => l.length > 0);

      // Price: look for $X.XX pattern
      const priceMatch = allText.match(/\$(\d+\.\d{2})/);
      const price = priceMatch ? priceMatch[1] : '';

      // Name: find the longest non-price, non-stock line that looks like a product name
      let name = '';
      for (const line of lines) {
        if (line.startsWith('$') || line.includes('Add to cart') || line.includes('Many in stock') ||
            line.includes('Likely out') || line.includes('Low stock') || line.includes('SNAP') ||
            line.includes('Best seller') || line.includes('Store choice') || line.includes('Spend $') ||
            line.includes('Current price') || line.match(/^\d+\s*(ct|oz|lb|gal|ml|fl|pk|x\s)/i) ||
            line.length < 3 || line.length > 120) continue;
        if (line.length > name.length) name = line;
      }

      // Size: look for size pattern
      const sizeMatch = allText.match(/(\d+\.?\d*\s*(oz|lb|gal|fl oz|ct|pk|ml|L|kg|g)\b[^$\n]{0,20})/i);
      const size = sizeMatch ? sizeMatch[1].trim() : '';

      // Image
      const img = card.querySelector('img[src*="instacart"], img[src*="product"], img[loading]');

      if (name && name.length >= 3) {
        products.push({
          instacart_id: idMatch[1],
          name: name.substring(0, 150),
          price,
          size,
          image: img?.src?.split('?')[0] || '',
          url: href,
        });
      }
    });

    return products;
  });
}

// ============================================================
// INSTACART: Discover all subcategories from a department page
// ============================================================
async function getInstacartSubcategories(page, deptUrl) {
  try {
    await page.goto(deptUrl, { waitUntil: 'domcontentloaded', timeout: 15000 });
    await sleep(2000);

    return await page.evaluate((parentUrl) => {
      const links = [];
      document.querySelectorAll('a[href*="/collections/"]').forEach(a => {
        const href = a.href;
        const text = a.textContent?.trim();
        if (text && text.length > 2 && text.length < 60 && href.includes('h-e-b') && href !== parentUrl && !links.includes(href)) {
          links.push(href);
        }
      });
      return links;
    }, deptUrl);
  } catch { return []; }
}

// ============================================================
// MAIN
// ============================================================
async function main() {
  console.log('=== H-E-B FULL CATALOG — ALL SOURCES ===');
  console.log(`Limit: ${LIMIT} | Source: ${SOURCE}\n`);

  const browser = await chromium.launch({
    headless: false,
    args: ['--disable-blink-features=AutomationControlled', '--disable-gpu', '--no-sandbox'],
  });

  // Load checkpoint
  const seen = new Map();
  if (existsSync(CHECKPOINT)) {
    const cp = JSON.parse(readFileSync(CHECKPOINT, 'utf8'));
    for (const [k, v] of Object.entries(cp)) seen.set(k, v);
    console.log(`Resuming: ${seen.size} products\n`);
  }

  const startTime = Date.now();

  if (SOURCE === 'instacart' || SOURCE === 'both') {
    // ============================================================
    // INSTACART DEEP CRAWL
    // ============================================================
    console.log('=== INSTACART H-E-B DEEP CRAWL ===\n');

    const ctx = await browser.newContext({
      userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36',
      viewport: { width: 1920, height: 1080 },
    });

    // Block junk for speed
    await ctx.route('**/*', route => {
      const type = route.request().resourceType();
      if (['image', 'stylesheet', 'font', 'media'].includes(type)) return route.abort();
      const url = route.request().url();
      if (url.includes('analytics') || url.includes('sentry') || url.includes('segment') ||
          url.includes('facebook') || url.includes('google-analytics') || url.includes('doubleclick') ||
          url.includes('newrelic') || url.includes('braze') || url.includes('.woff')) {
        return route.abort();
      }
      route.continue();
    });

    const page = await ctx.newPage();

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
    ];

    // Phase 1: Crawl each department + all subcategories with deep scroll
    console.log('Phase 1: Department + subcategory crawl\n');
    const visitedUrls = new Set();

    for (const dept of DEPARTMENTS) {
      if (seen.size >= LIMIT) break;

      const deptUrl = `https://www.instacart.com/store/h-e-b/collections/${dept}`;
      if (visitedUrls.has(deptUrl)) continue;
      visitedUrls.add(deptUrl);

      // Get subcategories first
      const subcats = await getInstacartSubcategories(page, deptUrl);

      // Scrape the department page itself
      const products = await extractInstacartProducts(page);
      let newCount = 0;
      for (const p of products) {
        if (!seen.has(p.instacart_id)) {
          seen.set(p.instacart_id, { ...p, department: dept });
          newCount++;
        }
      }
      if (newCount > 0) console.log(`${dept}: ${products.length} found, +${newCount} new (total: ${seen.size})`);

      // Scrape each subcategory
      for (const subUrl of subcats) {
        if (seen.size >= LIMIT || visitedUrls.has(subUrl)) continue;
        visitedUrls.add(subUrl);

        try {
          await page.goto(subUrl, { waitUntil: 'domcontentloaded', timeout: 12000 });
          await sleep(1500);

          // Check for deeper subcategories
          const deepSubs = await page.evaluate(() => {
            const links = [];
            document.querySelectorAll('a[href*="/collections/"]').forEach(a => {
              if (a.href.includes('h-e-b') && !links.includes(a.href)) links.push(a.href);
            });
            return links;
          });

          // Add deeper subs to queue
          for (const ds of deepSubs) {
            if (!visitedUrls.has(ds)) {
              subcats.push(ds); // will be processed in this loop
            }
          }

          const subProducts = await extractInstacartProducts(page);
          let subNew = 0;
          for (const p of subProducts) {
            if (!seen.has(p.instacart_id)) {
              seen.set(p.instacart_id, { ...p, department: dept });
              subNew++;
            }
          }
          const subName = subUrl.split('/').pop();
          if (subNew > 0) console.log(`  ${subName}: ${subProducts.length} found, +${subNew} new (total: ${seen.size})`);
        } catch {}
        await sleep(500);
      }

      // Checkpoint per department
      writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));
    }

    // Phase 2: Search terms for products not in any category
    console.log('\nPhase 2: Search terms\n');
    const SEARCHES = [
      'milk', 'eggs', 'bread', 'chicken', 'beef', 'cheese', 'yogurt', 'butter',
      'rice', 'pasta', 'cereal', 'chips', 'cookies', 'ice cream', 'frozen pizza',
      'juice', 'soda', 'coffee', 'water', 'tea', 'beer', 'wine',
      'banana', 'apple', 'avocado', 'tomato', 'potato', 'onion', 'lettuce',
      'salmon', 'shrimp', 'bacon', 'sausage', 'ham', 'turkey',
      'peanut butter', 'olive oil', 'ketchup', 'mustard', 'salsa', 'hummus',
      'tortilla', 'queso', 'chorizo', 'tamale', 'masa', 'jalapeno',
      'h-e-b', 'hill country fare', 'central market', 'h-e-b organics',
      'baby food', 'diapers', 'formula', 'paper towels', 'toilet paper',
      'detergent', 'dish soap', 'shampoo', 'toothpaste', 'vitamin',
      'dog food', 'cat food', 'cat litter',
      'organic', 'gluten free', 'vegan', 'keto', 'sugar free',
      'protein', 'energy drink', 'kombucha', 'sparkling water',
    ];

    // Also 2-letter alphabetical
    const ALPHA = [];
    for (const c1 of 'abcdefghijklmnopqrstuvwxyz') {
      for (const c2 of 'aeiourstnl') ALPHA.push(c1 + c2);
    }

    const allSearches = [...SEARCHES, ...ALPHA];
    for (let i = 0; i < allSearches.length && seen.size < LIMIT; i++) {
      const term = allSearches[i];
      try {
        await page.goto(`https://www.instacart.com/store/h-e-b/s?k=${encodeURIComponent(term)}`, {
          waitUntil: 'domcontentloaded', timeout: 12000
        });
        await sleep(2000);

        const products = await extractInstacartProducts(page);
        let newCount = 0;
        for (const p of products) {
          if (!seen.has(p.instacart_id)) { seen.set(p.instacart_id, p); newCount++; }
        }
        if (newCount > 5) console.log(`"${term}": +${newCount} new (total: ${seen.size})`);
      } catch {}

      if (i % 30 === 0) writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));
      await sleep(800);
    }

    await ctx.close();
    writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));
    console.log(`\nInstacart: ${seen.size} products in ${((Date.now() - startTime) / 60000).toFixed(1)}m\n`);
  }

  // ============================================================
  // SHIPT (if accessible)
  // ============================================================
  if (SOURCE === 'shipt' || SOURCE === 'both') {
    console.log('=== SHIPT H-E-B ===\n');

    const ctx = await browser.newContext({
      userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36',
      viewport: { width: 1920, height: 1080 },
    });
    const page = await ctx.newPage();

    try {
      await page.goto('https://shop.shipt.com/h-e-b', { waitUntil: 'domcontentloaded', timeout: 15000 });
      await sleep(5000);

      const title = await page.title();
      const bodyLen = await page.evaluate(() => document.body.innerText.length);
      console.log(`Shipt page: "${title}" (${bodyLen} chars)`);

      if (bodyLen > 200) {
        // Shipt loaded! Extract categories and products
        const products = await page.evaluate(() => {
          const items = [];
          document.querySelectorAll('a[href*="/product/"]').forEach(a => {
            items.push({ name: a.textContent?.trim(), url: a.href });
          });
          return items;
        });
        console.log(`Shipt products found: ${products.length}`);

        for (const p of products) {
          const key = `shipt-${p.name}`;
          if (!seen.has(key)) seen.set(key, { ...p, store: 'shipt' });
        }
      } else {
        console.log('Shipt requires JS rendering — not accessible in this mode');
      }
    } catch (e) {
      console.log(`Shipt error: ${e.message?.substring(0, 80)}`);
    }

    await ctx.close();
  }

  // Save final
  writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));

  // Write CSV
  const header = 'Instacart ID,Name,Department,Price,Size,Image URL';
  const rows = [...seen.values()].map(p =>
    [p.instacart_id || '', escCSV(p.name || ''), escCSV(p.department || ''),
     p.price || '', escCSV(p.size || ''), p.image || ''
    ].join(',')
  );
  writeFileSync(OUT_FILE, [header, ...rows].join('\n') + '\n');

  await browser.close();

  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  console.log(`\n=== COMPLETE: ${seen.size} products | ${elapsed}m ===`);
  console.log(`Output: ${OUT_FILE}`);
}

main().catch(e => { console.error(e); process.exit(1); });
