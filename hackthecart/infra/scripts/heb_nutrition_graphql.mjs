/**
 * H-E-B NUTRITION via INSTACART GraphQL — PARALLEL FETCH
 *
 * Uses Instacart's persisted ProductNutritionalInfo query replayed via
 * fetch() inside a browser context (uses session cookies automatically).
 * 6 parallel contexts × batches of 20 concurrent fetches = ~120 req/sec.
 *
 * No page navigation — pure GraphQL calls. Estimated: 50K in ~15-25 min.
 *
 * Usage: node heb_nutrition_graphql.mjs [--contexts N] [--batch N] [--limit N]
 */
import { chromium } from 'playwright';
import { writeFileSync, readFileSync, existsSync } from 'fs';
import path from 'path';

const DATA_DIR = path.resolve(import.meta.dirname, '../../data/csv');
const CHECKPOINT = path.join(DATA_DIR, '.heb_instacart_checkpoint.json');
const NUTR_CHECKPOINT = path.join(DATA_DIR, '.heb_nutrition_checkpoint.json');
const OUT_FILE = path.join(DATA_DIR, 'HEB_full.csv');

const SHOP_ID = '10659'; // H-E-B on Instacart
const NUTRITION_HASH = '9bc43a13c48e633ba4c8016118f101942a44603c5d10f913e9e471ffb730185a';

const args = process.argv.slice(2);
const ctxIdx = args.indexOf('--contexts');
const NUM_CONTEXTS = ctxIdx >= 0 ? parseInt(args[ctxIdx + 1]) : 6;
const batchIdx = args.indexOf('--batch');
const BATCH_SIZE = batchIdx >= 0 ? parseInt(args[batchIdx + 1]) : 20;
const limitIdx = args.indexOf('--limit');
const LIMIT = limitIdx >= 0 ? parseInt(args[limitIdx + 1]) : Infinity;

function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }
function escCSV(s) {
  s = (s || '').replace(/\r?\n/g, ' ').trim();
  return s.includes(',') || s.includes('"') ? `"${s.replace(/"/g, '""')}"` : s;
}

async function worker(id, browser, productIds, results) {
  const ctx = await browser.newContext({
    userAgent: `Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/${131 + id}.0.0.0 Safari/537.36`,
  });

  // Block resources for faster initial page load
  await ctx.route('**/*', route => {
    const type = route.request().resourceType();
    if (['image', 'stylesheet', 'font', 'media'].includes(type)) return route.abort();
    route.continue();
  });

  const page = await ctx.newPage();

  // Navigate once to establish session cookies — stagger to avoid hammering
  await sleep(id * 3000);
  await page.goto('https://www.instacart.com/store/h-e-b/storefront', {
    waitUntil: 'domcontentloaded', timeout: 30000
  });
  await sleep(3000);

  console.log(`[W${id}] Session established, fetching nutrition for ${productIds.length} products...`);

  let enriched = 0, failed = 0, rateLimit = 0;

  // Process in batches of BATCH_SIZE concurrent fetches
  for (let i = 0; i < productIds.length; i += BATCH_SIZE) {
    const batch = productIds.slice(i, i + BATCH_SIZE);

    const batchResults = await page.evaluate(async ({ ids, shopId, hash }) => {
      const results = [];
      const fetches = ids.map(async (productId) => {
        try {
          const url = `/graphql?operationName=ProductNutritionalInfo&variables=${encodeURIComponent(JSON.stringify({ productId, shopId }))}&extensions=${encodeURIComponent(JSON.stringify({ persistedQuery: { version: 1, sha256Hash: hash } }))}`;
          const resp = await fetch(url);
          if (resp.status === 429) return { id: productId, error: 'rate_limit' };
          if (!resp.ok) return { id: productId, error: `status_${resp.status}` };
          const json = await resp.json();
          const info = json?.data?.productNutritionalInfo?.nutritionalInfo;
          if (info) {
            return {
              id: productId,
              calories: info.calories,
              fat_g: info.fat,
              sat_fat_g: info.saturatedFat,
              trans_fat_g: info.transFat,
              carbs_g: info.carbohydrate,
              fiber_g: info.fiber,
              sugar_g: info.sugars,
              added_sugar_g: info.addedSugars,
              protein_g: info.protein,
              sodium_mg: info.sodium,
              cholesterol_mg: info.cholesterol,
              serving_size: info.servingSize || '',
              servings_per: info.servingsPerContainer || '',
            };
          }
          return { id: productId, error: 'no_data' };
        } catch (e) {
          return { id: productId, error: e.message };
        }
      });
      return Promise.all(fetches);
    }, { ids: batch, shopId: SHOP_ID, hash: NUTRITION_HASH });

    for (const r of (batchResults || [])) {
      if (r.error === 'rate_limit') { rateLimit++; continue; }
      if (r.error) { failed++; continue; }
      results.set(r.id, r);
      enriched++;
    }

    // Rate limit backoff
    if (rateLimit > 5) {
      console.log(`[W${id}] Rate limited, backing off 10s...`);
      await sleep(10000);
      rateLimit = 0;
    }

    const total = Math.min(i + BATCH_SIZE, productIds.length);
    if (total % 200 === 0 || total === productIds.length) {
      const rate = (total / ((Date.now() - worker.startTime) / 60000)).toFixed(0);
      console.log(`[W${id}] ${total}/${productIds.length} | enriched: ${enriched} | failed: ${failed} | ${rate}/min`);
    }

    await sleep(200); // Small delay between batches
  }

  await ctx.close();
  return { enriched, failed };
}

async function main() {
  console.log('=== H-E-B NUTRITION via INSTACART GraphQL ===');
  console.log(`Contexts: ${NUM_CONTEXTS} | Batch: ${BATCH_SIZE} concurrent fetches\n`);

  // Load products
  if (!existsSync(CHECKPOINT)) {
    console.log('No product checkpoint found. Run heb_instacart_max.mjs first.');
    return;
  }
  const products = JSON.parse(readFileSync(CHECKPOINT, 'utf8'));
  const allIds = Object.entries(products)
    .filter(([k, v]) => v.instacart_id)
    .map(([k, v]) => v.instacart_id);
  console.log(`Total products: ${Object.keys(products).length}`);
  console.log(`With Instacart ID: ${allIds.length}`);

  // Load existing nutrition checkpoint
  const nutrDone = new Map();
  if (existsSync(NUTR_CHECKPOINT)) {
    const cp = JSON.parse(readFileSync(NUTR_CHECKPOINT, 'utf8'));
    for (const [k, v] of Object.entries(cp)) nutrDone.set(k, v);
    console.log(`Already have nutrition for: ${nutrDone.size}`);
  }

  // Filter to IDs needing nutrition
  const todo = allIds.filter(id => !nutrDone.has(id)).slice(0, LIMIT);
  console.log(`To fetch: ${todo.length}\n`);

  if (todo.length === 0) {
    console.log('All done!');
    return;
  }

  const browser = await chromium.launch({
    headless: false,
    args: ['--disable-blink-features=AutomationControlled', '--disable-gpu', '--no-sandbox'],
  });

  // Split work across contexts
  const chunks = [];
  const chunkSize = Math.ceil(todo.length / NUM_CONTEXTS);
  for (let i = 0; i < NUM_CONTEXTS; i++) {
    chunks.push(todo.slice(i * chunkSize, (i + 1) * chunkSize));
  }

  worker.startTime = Date.now();

  // Checkpoint saver
  const checkpointInterval = setInterval(() => {
    writeFileSync(NUTR_CHECKPOINT, JSON.stringify(Object.fromEntries(nutrDone)));
    const elapsed = ((Date.now() - worker.startTime) / 60000).toFixed(1);
    console.log(`[SAVE] ${nutrDone.size} nutrition records | ${elapsed}m`);
  }, 30000);

  // Launch parallel workers
  const results = await Promise.all(chunks.map((chunk, i) => {
    const workerResults = nutrDone; // shared map
    return worker(i, browser, chunk, workerResults);
  }));

  clearInterval(checkpointInterval);

  // Save final nutrition checkpoint
  writeFileSync(NUTR_CHECKPOINT, JSON.stringify(Object.fromEntries(nutrDone)));

  // Merge nutrition into products
  let totalEnriched = 0;
  for (const [key, product] of Object.entries(products)) {
    const id = product.instacart_id;
    if (id && nutrDone.has(id)) {
      const n = nutrDone.get(id);
      if (n.calories != null) {
        product.calories = n.calories;
        product.fat_g = n.fat_g;
        product.sat_fat_g = n.sat_fat_g;
        product.carbs_g = n.carbs_g;
        product.fiber_g = n.fiber_g;
        product.sugar_g = n.sugar_g;
        product.protein_g = n.protein_g;
        product.sodium_mg = n.sodium_mg;
        product.cholesterol_mg = n.cholesterol_mg;
        product.serving_size = n.serving_size;
        totalEnriched++;
      }
    }
  }

  // Write updated checkpoint
  writeFileSync(CHECKPOINT, JSON.stringify(products));

  // Write CSV
  const header = 'Instacart ID,Name,Brand,UPC,Department,Price,Calories,Fat (g),Sat Fat (g),Carbs (g),Fiber (g),Sugar (g),Protein (g),Sodium (mg),Cholesterol (mg),Serving Size,Ingredients,Allergens,Image URL';
  const rows = Object.values(products).map(p =>
    [p.instacart_id || '', escCSV(p.name || ''), escCSV(p.brand || ''), p.upc || '',
     escCSV(p.department || ''), p.price || '',
     p.calories ?? '', p.fat_g ?? '', p.sat_fat_g ?? '',
     p.carbs_g ?? '', p.fiber_g ?? '', p.sugar_g ?? '', p.protein_g ?? '',
     p.sodium_mg ?? '', p.cholesterol_mg ?? '', escCSV(p.serving_size || ''),
     escCSV(p.ingredients || ''), escCSV(p.allergens || ''), p.image || ''
    ].join(',')
  );
  writeFileSync(OUT_FILE, [header, ...rows].join('\n') + '\n');

  await browser.close();

  const elapsed = ((Date.now() - worker.startTime) / 60000).toFixed(1);
  const totalStats = results.reduce((a, r) => ({ e: a.e + r.enriched, f: a.f + r.failed }), { e: 0, f: 0 });
  console.log(`\n=== COMPLETE ===`);
  console.log(`Fetched: ${totalStats.e + totalStats.f} | With nutrition: ${totalStats.e} | Failed: ${totalStats.f}`);
  console.log(`Total products with nutrition: ${totalEnriched} / ${Object.keys(products).length}`);
  console.log(`Time: ${elapsed}m | Rate: ${((totalStats.e + totalStats.f) / parseFloat(elapsed)).toFixed(0)}/min`);
  console.log(`Output: ${OUT_FILE}`);
}

main().catch(e => { console.error(e); process.exit(1); });
