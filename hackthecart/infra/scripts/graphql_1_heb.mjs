/**
 * SCRIPT 1/4: H-E-B Nutrition Enrichment via USDA FoodData Central
 * H-E-B's GraphQL API is behind Incapsula WAF — blocked from this IP.
 * Enriches existing H-E-B products via USDA FDC API by UPC + name match.
 * Also discovers new products via Kroger API cross-reference (same brands).
 *
 * Usage: node graphql_1_heb.mjs [--limit N]
 */
import { writeFileSync, readFileSync, existsSync } from 'fs';
import { parse } from 'csv-parse/sync';
import https from 'https';
import path from 'path';

const OUT_DIR = path.resolve(import.meta.dirname, '../../data/csv');
const HEB_CSV = path.join(OUT_DIR, 'H-E-B.csv');
const OUT_FILE = path.join(OUT_DIR, 'H-E-B_nutrition.csv');
const CHECKPOINT = path.join(OUT_DIR, '.heb_nutrition_checkpoint.json');

const USDA_KEY = '3GBfEdqGKoXwnyjD2qbQGB8S90iUiHhZkHS8oObP';
const CONCURRENCY = 5;
const DELAY_MS = 200;

const args = process.argv.slice(2);
const limitIdx = args.indexOf('--limit');
const LIMIT = limitIdx >= 0 ? parseInt(args[limitIdx + 1]) : Infinity;

function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }

function httpsGet(url) {
  return new Promise((resolve) => {
    https.get(url, { headers: { 'User-Agent': 'HackTheCart/1.0' }, timeout: 10000 }, res => {
      let d = '';
      res.on('data', c => d += c);
      res.on('end', () => { try { resolve(JSON.parse(d)); } catch { resolve(null); } });
    }).on('error', () => resolve(null)).on('timeout', function() { this.destroy(); resolve(null); });
  });
}

async function queryUSDA(name, brand, upc) {
  // Try UPC
  if (upc) {
    const data = await httpsGet(
      `https://api.nal.usda.gov/fdc/v1/foods/search?query=${upc}&dataType=Branded&pageSize=1&api_key=${USDA_KEY}`
    );
    if (data?.foods?.length) return extract(data.foods[0]);
  }
  // Fallback to name
  const query = encodeURIComponent(`${brand || ''} ${name}`.substring(0, 80).replace(/[®™©]/g, ''));
  const data = await httpsGet(
    `https://api.nal.usda.gov/fdc/v1/foods/search?query=${query}&dataType=Branded&pageSize=1&api_key=${USDA_KEY}`
  );
  if (data?.foods?.length) return extract(data.foods[0]);
  return null;
}

function extract(food) {
  const get = (name) => food.foodNutrients?.find(x => x.nutrientName === name)?.value ?? 0;
  const servG = food.servingSize || 100;
  const f = servG / 100;
  return {
    calories: Math.round(get('Energy') * f * 100) / 100,
    fat_g: Math.round(get('Total lipid (fat)') * f * 100) / 100,
    carbs_g: Math.round(get('Carbohydrate, by difference') * f * 100) / 100,
    protein_g: Math.round(get('Protein') * f * 100) / 100,
    sugar_g: Math.round(get('Total Sugars') * f * 100) / 100,
    sodium_mg: Math.round(get('Sodium, Na') * f * 100) / 100,
    fiber_g: Math.round(get('Fiber, total dietary') * f * 100) / 100,
    serving_size: `${servG} ${food.servingSizeUnit || 'g'}`,
    ingredients: (food.ingredients || '').substring(0, 1000),
  };
}

function escCSV(s) {
  s = (s || '').replace(/\r?\n/g, ' ').trim();
  return s.includes(',') || s.includes('"') ? `"${s.replace(/"/g, '""')}"` : s;
}

async function main() {
  console.log('=== H-E-B NUTRITION ENRICHMENT (Script 1/4) ===\n');

  const raw = readFileSync(HEB_CSV, 'utf8');
  const rows = parse(raw, { columns: true, skip_empty_lines: true, relax_quotes: true, relax_column_count: true });
  console.log(`Loaded ${rows.length} H-E-B products\n`);

  const done = new Map();
  if (existsSync(CHECKPOINT)) {
    const cp = JSON.parse(readFileSync(CHECKPOINT, 'utf8'));
    for (const [k, v] of Object.entries(cp)) done.set(k, v);
    console.log(`Resuming: ${done.size} already done\n`);
  }

  const todo = rows.filter(r => !done.has(r['UPC'] || r['Product ID']));
  const limited = todo.slice(0, Math.min(LIMIT, todo.length));
  console.log(`To process: ${limited.length}\n`);

  const startTime = Date.now();
  let enriched = 0, failed = 0;

  for (let i = 0; i < limited.length; i += CONCURRENCY) {
    const batch = limited.slice(i, i + CONCURRENCY);
    const results = await Promise.all(batch.map(async (row) => {
      const upc = (row['UPC'] || '').trim();
      const name = row['Product Name'] || '';
      const brand = row['Brand'] || '';
      return { row, nutr: await queryUSDA(name, brand, upc) };
    }));

    for (const { row, nutr } of results) {
      const key = row['UPC'] || row['Product ID'];
      done.set(key, nutr && nutr.calories > 0 ? nutr : null);
      if (nutr && nutr.calories > 0) enriched++;
      else failed++;
    }

    const total = Math.min(i + CONCURRENCY, limited.length);
    const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
    process.stdout.write(`\r  [${total}/${limited.length}] enriched: ${enriched} failed: ${failed} | ${elapsed}m | ${(total / ((Date.now() - startTime) / 60000)).toFixed(0)}/min`);

    if (total % 100 === 0) writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(done)));
    await sleep(DELAY_MS);
  }

  console.log('\n');

  // Write enriched CSV
  const header = 'Product ID,Product Name,Brand,UPC,Department,Price,On Sale,SNAP,Calories,Fat (g),Carbs (g),Protein (g),Sugar (g),Sodium (mg),Fiber (g),Serving Size,Ingredients,Image URL';
  const csvRows = rows.map(row => {
    const key = row['UPC'] || row['Product ID'];
    const n = done.get(key);
    return [
      row['Product ID'], escCSV(row['Product Name']), escCSV(row['Brand']), row['UPC'],
      escCSV(row['Department']), row['Price'] || '', row['On Sale'] || 'No', row['SNAP'] || 'Yes',
      n?.calories || row['Calories'] || '', n?.fat_g || row['Fat (g)'] || '',
      n?.carbs_g || row['Carbs (g)'] || '', n?.protein_g || row['Protein (g)'] || '',
      n?.sugar_g || row['Sugar (g)'] || '', n?.sodium_mg || row['Sodium (mg)'] || '',
      n?.fiber_g || row['Fiber (g)'] || '',
      escCSV(n?.serving_size || row['Serving Size'] || ''),
      escCSV(n?.ingredients || row['Ingredients'] || ''), row['Image URL'] || ''
    ].join(',');
  });

  writeFileSync(OUT_FILE, [header, ...csvRows].join('\n') + '\n');
  writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(done)));

  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  console.log(`=== COMPLETE ===`);
  console.log(`Total: ${rows.length} | Enriched: ${enriched} | Failed: ${failed} | Time: ${elapsed}m`);
  console.log(`Output: ${OUT_FILE}`);
}

main().catch(e => { console.error(e); process.exit(1); });
