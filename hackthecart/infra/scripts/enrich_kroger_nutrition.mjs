/**
 * Enrich Kroger CSV with nutrition data from USDA FoodData Central.
 * Kroger CSV has: Product ID,Product Name,Brand,UPC,Department,Category,Size,Price,Aisle,Image URL
 * Output CSV will match the other stores' format with nutrition columns.
 *
 * Usage: node enrich_kroger_nutrition.mjs [--limit N]
 */
import { readFileSync, writeFileSync, existsSync } from 'fs';
import { parse } from 'csv-parse/sync';
import path from 'path';

const DATA_DIR = path.resolve(import.meta.dirname, '../../data/csv');
const INPUT = path.join(DATA_DIR, 'Kroger.csv');
const OUTPUT = path.join(DATA_DIR, 'Kroger_enriched.csv');
const CHECKPOINT = path.join(DATA_DIR, '.kroger_enrich_checkpoint.json');
const CONCURRENCY = 3;
const DELAY_MS = 400; // DEMO_KEY rate limit is 30/hr, use own key for bulk

const args = process.argv.slice(2);
const limitIdx = args.indexOf('--limit');
const LIMIT = limitIdx >= 0 ? parseInt(args[limitIdx + 1]) : 200;

function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }

async function fetchJSON(url, retries = 2) {
  for (let i = 0; i <= retries; i++) {
    try {
      const resp = await fetch(url, {
        headers: { 'User-Agent': 'HackTheCart-Enricher/1.0' },
        signal: AbortSignal.timeout(10000),
      });
      if (resp.ok) return await resp.json();
      if (resp.status === 429) { await sleep(3000); continue; }
    } catch { if (i < retries) await sleep(1000); }
  }
  return null;
}

async function lookupUSDA(name, brand, upc) {
  // Try UPC first
  if (upc) {
    const data = await fetchJSON(
      `https://api.nal.usda.gov/fdc/v1/foods/search?query=${upc}&dataType=Branded&pageSize=1&api_key=3GBfEdqGKoXwnyjD2qbQGB8S90iUiHhZkHS8oObP`
    );
    if (data?.foods?.length) return extractNutrition(data.foods[0]);
  }

  // Fallback to name search
  const query = encodeURIComponent(`${brand || ''} ${name}`.substring(0, 80).replace(/[®™©]/g, ''));
  const data = await fetchJSON(
    `https://api.nal.usda.gov/fdc/v1/foods/search?query=${query}&dataType=Branded&pageSize=1&api_key=3GBfEdqGKoXwnyjD2qbQGB8S90iUiHhZkHS8oObP`
  );
  if (!data?.foods?.length) return null;
  return extractNutrition(data.foods[0]);
}

function extractNutrition(food) {
  const get = (name) => {
    const n = food.foodNutrients?.find(x => x.nutrientName === name);
    return n?.value ?? 0;
  };

  // USDA values are per 100g — convert to per serving
  const servG = food.servingSize || 100;
  const factor = servG / 100;

  return {
    calories: Math.round(get('Energy') * factor * 100) / 100,
    fat_g: Math.round(get('Total lipid (fat)') * factor * 100) / 100,
    carbs_g: Math.round(get('Carbohydrate, by difference') * factor * 100) / 100,
    protein_g: Math.round(get('Protein') * factor * 100) / 100,
    sugar_g: Math.round(get('Total Sugars') * factor * 100) / 100,
    sodium_mg: Math.round(get('Sodium, Na') * factor * 100) / 100,
    fiber_g: Math.round(get('Fiber, total dietary') * factor * 100) / 100,
    serving_size: `${servG} ${food.servingSizeUnit || 'g'}`,
    ingredients: (food.ingredients || '').substring(0, 500),
  };
}

async function main() {
  console.log('=== KROGER NUTRITION ENRICHMENT ===');
  const raw = readFileSync(INPUT, 'utf8');
  const rows = parse(raw, { columns: true, skip_empty_lines: true, relax_quotes: true, relax_column_count: true });
  console.log(`Loaded ${rows.length} Kroger products`);

  // Load checkpoint
  const done = new Map();
  if (existsSync(CHECKPOINT)) {
    const cp = JSON.parse(readFileSync(CHECKPOINT, 'utf8'));
    for (const [k, v] of Object.entries(cp)) done.set(k, v);
    console.log(`Resuming from checkpoint: ${done.size} already done`);
  }

  const todo = rows.filter(r => !done.has(r['UPC'] || r['Product ID']));
  const limited = todo.slice(0, LIMIT);
  console.log(`To process: ${limited.length} (--limit ${LIMIT})\n`);

  let enriched = 0, failed = 0;
  const start = Date.now();

  for (let i = 0; i < limited.length; i += CONCURRENCY) {
    const batch = limited.slice(i, i + CONCURRENCY);
    const results = await Promise.all(batch.map(async (row) => {
      const key = row['UPC'] || row['Product ID'];
      const result = await lookupUSDA(row['Product Name'], row['Brand'], row['UPC']);
      return { key, result };
    }));

    for (const { key, result } of results) {
      done.set(key, result);
      if (result && result.calories > 0) enriched++;
      else failed++;
    }

    const total = Math.min(i + CONCURRENCY, limited.length);
    process.stdout.write(`\r  [${total}/${limited.length}] enriched: ${enriched} failed: ${failed}`);

    // Save checkpoint every 50
    if (total % 50 === 0 || total === limited.length) {
      writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(done)));
    }

    await sleep(DELAY_MS);
  }

  console.log(`\n\nEnriched ${enriched}/${limited.length} products`);

  // Write enriched CSV
  const header = 'Product ID,Product Name,Brand,UPC,Department,Price,On Sale,SNAP,Calories,Fat (g),Carbs (g),Protein (g),Sugar (g),Sodium (mg),Fiber (g),Serving Size,Ingredients,Image URL';
  const lines = rows.map(row => {
    const key = row['UPC'] || row['Product ID'];
    const n = done.get(key);
    const esc = (s) => {
      s = s || '';
      return s.includes(',') || s.includes('"') ? `"${s.replace(/"/g, '""')}"` : s;
    };
    return [
      row['Product ID'], esc(row['Product Name']), esc(row['Brand']), row['UPC'],
      esc(row['Department']), row['Price'] || '', 'No', 'Yes',
      n?.calories || '', n?.fat_g || '', n?.carbs_g || '', n?.protein_g || '',
      n?.sugar_g || '', n?.sodium_mg || '', n?.fiber_g || '',
      n?.serving_size || '', esc(n?.ingredients || ''), row['Image URL'] || ''
    ].join(',');
  });
  writeFileSync(OUTPUT, [header, ...lines].join('\n') + '\n');
  console.log(`Written to: ${OUTPUT}`);
  console.log(`Time: ${((Date.now() - start) / 1000).toFixed(1)}s`);
}

main().catch(e => { console.error(e); process.exit(1); });
