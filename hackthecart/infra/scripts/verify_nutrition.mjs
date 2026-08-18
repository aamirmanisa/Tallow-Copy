/**
 * NUTRITION VERIFICATION SCRIPT
 * Reads all store CSVs, extracts UPC + nutrition facts,
 * cross-checks against Open Food Facts API (free, no key)
 * and USDA FoodData Central API (free, no key).
 *
 * Usage: node verify_nutrition.mjs [--limit N] [--store StoreName]
 */
import { readFileSync, writeFileSync, existsSync } from 'fs';
import { parse } from 'csv-parse/sync';
import path from 'path';

const DATA_DIR = path.resolve(import.meta.dirname, '../../data/csv');
const REPORT_FILE = path.resolve(import.meta.dirname, '../../data/nutrition_verification_report.json');
const CONCURRENCY = 5;
const DELAY_MS = 200; // be nice to APIs

// Nutrition columns in the non-Kroger CSVs
const NUTRITION_STORES = [
  'Aldi', 'Central_Market', 'Costco', 'Fiesta_Mart', 'H-E-B',
  'H_Mart', 'Sams_Club', 'Sprouts', 'Target', 'Trader_Joes',
  'Walmart', 'Whole_Foods'
];

const args = process.argv.slice(2);
const limitIdx = args.indexOf('--limit');
const LIMIT = limitIdx >= 0 ? parseInt(args[limitIdx + 1]) : 50;
const storeIdx = args.indexOf('--store');
const STORE_FILTER = storeIdx >= 0 ? args[storeIdx + 1] : null;

function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }

async function fetchJSON(url, retries = 2) {
  for (let i = 0; i <= retries; i++) {
    try {
      const resp = await fetch(url, {
        headers: { 'User-Agent': 'HackTheCart-NutritionVerifier/1.0' },
        signal: AbortSignal.timeout(10000),
      });
      if (resp.ok) return await resp.json();
      if (resp.status === 404) return null;
      if (resp.status === 429) { await sleep(2000); continue; }
    } catch { if (i < retries) await sleep(1000); }
  }
  return null;
}

// Open Food Facts: https://world.openfoodfacts.org/api/v2/product/{barcode}.json
async function queryOpenFoodFacts(upc) {
  const barcode = upc.replace(/^0+/, '') || upc; // try without leading zeros too
  let data = await fetchJSON(`https://world.openfoodfacts.org/api/v2/product/${upc}.json`);
  if (!data?.product?.nutriments && barcode !== upc) {
    data = await fetchJSON(`https://world.openfoodfacts.org/api/v2/product/${barcode}.json`);
  }
  if (!data?.product?.nutriments) return null;
  const n = data.product.nutriments;
  return {
    source: 'OpenFoodFacts',
    product_name: data.product.product_name || '',
    calories: n['energy-kcal_serving'] ?? n['energy-kcal_100g'] ?? null,
    fat_g: n.fat_serving ?? n.fat_100g ?? null,
    carbs_g: n.carbohydrates_serving ?? n.carbohydrates_100g ?? null,
    protein_g: n.proteins_serving ?? n.proteins_100g ?? null,
    sugar_g: n.sugars_serving ?? n.sugars_100g ?? null,
    sodium_mg: (n.sodium_serving ?? n.sodium_100g ?? null) != null
      ? (n.sodium_serving ?? n.sodium_100g) * 1000
      : null,
    fiber_g: n.fiber_serving ?? n.fiber_100g ?? null,
    serving_size: data.product.serving_size || '',
    per: n['energy-kcal_serving'] != null ? 'serving' : '100g',
  };
}

// USDA FoodData Central: https://api.nal.usda.gov/fdc/v1/foods/search
async function queryUSDA(upc, productName) {
  // Search by UPC first
  let data = await fetchJSON(
    `https://api.nal.usda.gov/fdc/v1/foods/search?query=${upc}&dataType=Branded&pageSize=1&api_key=DEMO_KEY`
  );
  if (!data?.foods?.length && productName) {
    data = await fetchJSON(
      `https://api.nal.usda.gov/fdc/v1/foods/search?query=${encodeURIComponent(productName)}&dataType=Branded&pageSize=1&api_key=DEMO_KEY`
    );
  }
  if (!data?.foods?.length) return null;
  const food = data.foods[0];
  const get = (id) => {
    const n = food.foodNutrients?.find(n => n.nutrientId === id);
    return n?.value ?? null;
  };
  return {
    source: 'USDA',
    product_name: food.description || '',
    fdc_id: food.fdcId,
    calories: get(1008),
    fat_g: get(1004),
    carbs_g: get(1005),
    protein_g: get(1003),
    sugar_g: get(2000),
    sodium_mg: get(1093),
    fiber_g: get(1079),
    serving_size: food.servingSize ? `${food.servingSize}${food.servingSizeUnit || 'g'}` : '',
    per: '100g', // USDA branded is per 100g
  };
}

function loadProducts() {
  const products = [];
  const stores = STORE_FILTER ? [STORE_FILTER] : NUTRITION_STORES;

  for (const store of stores) {
    const file = path.join(DATA_DIR, `${store}.csv`);
    if (!existsSync(file)) { console.log(`  skip: ${store}.csv not found`); continue; }
    const raw = readFileSync(file, 'utf8');
    const rows = parse(raw, { columns: true, skip_empty_lines: true, relax_quotes: true, relax_column_count: true });

    for (const row of rows) {
      const upc = (row['UPC'] || '').trim();
      const cal = parseFloat(row['Calories']);
      if (!upc || isNaN(cal)) continue;
      products.push({
        store,
        upc,
        name: row['Product Name'] || '',
        brand: row['Brand'] || '',
        our_nutrition: {
          calories: cal,
          fat_g: parseFloat(row['Fat (g)']) || 0,
          carbs_g: parseFloat(row['Carbs (g)']) || 0,
          protein_g: parseFloat(row['Protein (g)']) || 0,
          sugar_g: parseFloat(row['Sugar (g)']) || 0,
          sodium_mg: parseFloat(row['Sodium (mg)']) || 0,
          fiber_g: parseFloat(row['Fiber (g)']) || 0,
          serving_size: row['Serving Size'] || '',
        },
        ingredients: row['Ingredients'] || '',
      });
    }
    console.log(`  ${store}: ${rows.length} rows loaded`);
  }
  return products;
}

function compareNutrition(ours, theirs, field) {
  const a = ours[field];
  const b = theirs[field];
  if (a == null || b == null || (a === 0 && b === 0)) return { field, ours: a, theirs: b, diff: null, status: 'no_data' };
  if (a === 0 || b === 0) {
    const diff = Math.abs(a - b);
    return { field, ours: a, theirs: b, diff, pct: null, status: diff > 5 ? 'MISMATCH' : 'ok' };
  }
  const pct = Math.abs(a - b) / Math.max(a, b) * 100;
  // >25% difference is a red flag
  const status = pct > 25 ? 'MISMATCH' : pct > 10 ? 'WARNING' : 'ok';
  return { field, ours: a, theirs: b, diff: Math.abs(a - b), pct: Math.round(pct * 10) / 10, status };
}

function parseServingG(s) {
  if (!s) return null;
  s = s.trim().toLowerCase();
  const m = s.match(/^([\d.]+)\s*(g|ml|grm)?/i);
  if (m) return parseFloat(m[1]);
  const p = s.match(/\(([\d.]+)\s*(g|ml)\)/i);
  if (p) return parseFloat(p[1]);
  return null;
}

async function verifyBatch(products) {
  const results = [];
  for (let i = 0; i < products.length; i += CONCURRENCY) {
    const batch = products.slice(i, i + CONCURRENCY);
    const promises = batch.map(async (p) => {
      // Try Open Food Facts first, then USDA
      let ref = await queryOpenFoodFacts(p.upc);
      if (!ref) {
        await sleep(100);
        ref = await queryUSDA(p.upc, p.name);
      }
      if (!ref) return { ...p, verification: 'NOT_FOUND', ref_source: null, comparisons: [] };

      // If ref is per 100g and ours is per serving, normalize ref to per serving
      let normalizedRef = { ...ref };
      if (ref.per === '100g' && p.our_nutrition.serving_size) {
        const servG = parseServingG(p.our_nutrition.serving_size);
        if (servG && servG > 0 && servG !== 100) {
          const factor = servG / 100;
          for (const f of ['calories', 'fat_g', 'carbs_g', 'protein_g', 'sugar_g', 'sodium_mg', 'fiber_g']) {
            if (normalizedRef[f] != null) normalizedRef[f] = Math.round(normalizedRef[f] * factor * 100) / 100;
          }
          normalizedRef.per = `serving (normalized from 100g × ${factor.toFixed(2)})`;
        }
      }

      const fields = ['calories', 'fat_g', 'carbs_g', 'protein_g', 'sugar_g', 'sodium_mg', 'fiber_g'];
      const comparisons = fields.map(f => compareNutrition(p.our_nutrition, normalizedRef, f));
      const mismatches = comparisons.filter(c => c.status === 'MISMATCH').length;
      const warnings = comparisons.filter(c => c.status === 'WARNING').length;

      let verification = 'PASS';
      if (mismatches >= 3) verification = 'FAIL';
      else if (mismatches >= 1) verification = 'MISMATCH';
      else if (warnings >= 2) verification = 'WARNING';

      return {
        store: p.store,
        upc: p.upc,
        name: p.name,
        brand: p.brand,
        our_nutrition: p.our_nutrition,
        ref_nutrition: ref,
        ref_source: ref.source,
        ref_per: ref.per,
        comparisons,
        verification,
      };
    });
    const batchResults = await Promise.all(promises);
    results.push(...batchResults);

    const done = Math.min(i + CONCURRENCY, products.length);
    const pass = results.filter(r => r.verification === 'PASS').length;
    const fail = results.filter(r => r.verification === 'FAIL').length;
    const mismatch = results.filter(r => r.verification === 'MISMATCH').length;
    const notFound = results.filter(r => r.verification === 'NOT_FOUND').length;
    process.stdout.write(`\r  [${done}/${products.length}] PASS:${pass} MISMATCH:${mismatch} FAIL:${fail} NOT_FOUND:${notFound}`);

    await sleep(DELAY_MS);
  }
  console.log();
  return results;
}

async function main() {
  console.log('=== NUTRITION FACTS VERIFICATION ===');
  console.log(`Checking against Open Food Facts + USDA FoodData Central\n`);

  console.log('Loading products...');
  let products = loadProducts();
  console.log(`\nTotal products with nutrition: ${products.length}`);

  // Deduplicate by UPC — keep first occurrence
  const seen = new Set();
  products = products.filter(p => {
    if (seen.has(p.upc)) return false;
    seen.add(p.upc);
    return true;
  });
  console.log(`Unique UPCs: ${products.length}`);

  // Limit for testing
  if (LIMIT && products.length > LIMIT) {
    // Sample evenly across stores
    const byStore = {};
    for (const p of products) {
      (byStore[p.store] ??= []).push(p);
    }
    const sampled = [];
    const perStore = Math.max(1, Math.ceil(LIMIT / Object.keys(byStore).length));
    for (const [store, items] of Object.entries(byStore)) {
      // Shuffle and take perStore
      for (let i = items.length - 1; i > 0; i--) {
        const j = Math.floor(Math.random() * (i + 1));
        [items[i], items[j]] = [items[j], items[i]];
      }
      sampled.push(...items.slice(0, perStore));
    }
    products = sampled.slice(0, LIMIT);
    console.log(`Sampled ${products.length} products (--limit ${LIMIT})`);
  }

  console.log('\nVerifying against external APIs...');
  const results = await verifyBatch(products);

  // Summary
  const pass = results.filter(r => r.verification === 'PASS');
  const warn = results.filter(r => r.verification === 'WARNING');
  const mismatch = results.filter(r => r.verification === 'MISMATCH');
  const fail = results.filter(r => r.verification === 'FAIL');
  const notFound = results.filter(r => r.verification === 'NOT_FOUND');

  console.log('\n=== VERIFICATION SUMMARY ===');
  console.log(`PASS:      ${pass.length} (nutrition matches external source)`);
  console.log(`WARNING:   ${warn.length} (minor differences 10-25%)`);
  console.log(`MISMATCH:  ${mismatch.length} (1-2 fields differ >25%)`);
  console.log(`FAIL:      ${fail.length} (3+ fields differ >25%)`);
  console.log(`NOT_FOUND: ${notFound.length} (UPC not in Open Food Facts or USDA)`);

  if (mismatch.length + fail.length > 0) {
    console.log('\n=== MISMATCHED PRODUCTS ===');
    for (const r of [...fail, ...mismatch]) {
      console.log(`\n  ${r.name} (${r.store}) — UPC: ${r.upc} — ${r.verification}`);
      console.log(`  Source: ${r.ref_source} (per ${r.ref_per})`);
      if (r.ref_per === '100g') console.log(`  ⚠ Reference is per 100g, ours is per serving — compare with caution`);
      for (const c of r.comparisons.filter(c => c.status !== 'ok' && c.status !== 'no_data')) {
        console.log(`    ${c.field}: OURS=${c.ours} vs REF=${c.theirs} (${c.pct != null ? c.pct + '%' : 'n/a'} diff) [${c.status}]`);
      }
    }
  }

  // Save full report
  const report = {
    generated: new Date().toISOString(),
    summary: { total: results.length, pass: pass.length, warning: warn.length, mismatch: mismatch.length, fail: fail.length, not_found: notFound.length },
    results,
  };
  writeFileSync(REPORT_FILE, JSON.stringify(report, null, 2));
  console.log(`\nFull report: ${REPORT_FILE}`);
}

main().catch(e => { console.error(e); process.exit(1); });
