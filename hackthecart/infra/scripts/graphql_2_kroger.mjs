/**
 * SCRIPT 2: Kroger API Nutrition Scraper
 * Uses Kroger's own Product API — returns nutrition, ingredients, allergens per serving.
 * 10,000 calls/day limit. Products fetched by UPC from existing CSV.
 *
 * Usage: node graphql_2_kroger.mjs [--limit N] [--retry]
 */
import { writeFileSync, readFileSync, existsSync } from 'fs';
import { parse } from 'csv-parse/sync';
import https from 'https';
import path from 'path';

const OUT_DIR = path.resolve(import.meta.dirname, '../../data/csv');
const KROGER_CSV = path.join(OUT_DIR, 'Kroger.csv');
const OUT_FILE = path.join(OUT_DIR, 'Kroger_nutrition.csv');
const CHECKPOINT = path.join(OUT_DIR, '.kroger_nutrition_checkpoint.json');

const CLIENT_ID = process.env.KROGER_CLIENT_ID || "";
const CLIENT_SECRET = process.env.KROGER_CLIENT_SECRET || "";
const LOCATION_ID = '03400397';
const CONCURRENCY = 10; // Kroger allows decent parallelism
const DELAY_MS = 100;   // Fast — 10K/day limit is generous

const args = process.argv.slice(2);
const limitIdx = args.indexOf('--limit');
const LIMIT = limitIdx >= 0 ? parseInt(args[limitIdx + 1]) : Infinity;
const RETRY = args.includes('--retry');

function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }

function httpsRequest(url, options = {}) {
  return new Promise((resolve) => {
    const u = new URL(url);
    const opts = {
      hostname: u.hostname,
      path: u.pathname + u.search,
      method: options.method || 'GET',
      headers: { 'Accept': 'application/json', ...options.headers },
      timeout: 12000,
    };
    const req = https.request(opts, res => {
      let buf = '';
      res.on('data', c => buf += c);
      res.on('end', () => {
        try { resolve({ status: res.statusCode, data: JSON.parse(buf) }); }
        catch { resolve({ status: res.statusCode, data: null }); }
      });
    });
    req.on('error', () => resolve({ status: 0, data: null }));
    req.on('timeout', () => { req.destroy(); resolve({ status: 0, data: null }); });
    if (options.body) req.write(options.body);
    req.end();
  });
}

let token = null, tokenExpiry = 0;

async function getToken() {
  if (token && Date.now() < tokenExpiry) return token;
  const creds = Buffer.from(`${CLIENT_ID}:${CLIENT_SECRET}`).toString('base64');
  const resp = await httpsRequest('https://api.kroger.com/v1/connect/oauth2/token', {
    method: 'POST',
    headers: { 'Authorization': `Basic ${creds}`, 'Content-Type': 'application/x-www-form-urlencoded' },
    body: 'grant_type=client_credentials&scope=product.compact',
  });
  if (resp.data?.access_token) {
    token = resp.data.access_token;
    tokenExpiry = Date.now() + (resp.data.expires_in - 60) * 1000;
    return token;
  }
  throw new Error('Auth failed');
}

async function fetchProduct(upc) {
  const t = await getToken();
  const resp = await httpsRequest(
    `https://api.kroger.com/v1/products/${upc}?filter.locationId=${LOCATION_ID}`,
    { headers: { 'Authorization': `Bearer ${t}` } }
  );
  if (resp.status === 404 || !resp.data?.data) return null;
  if (resp.status === 429) { await sleep(5000); return null; } // rate limited
  return resp.data.data;
}

function extractNutrition(product) {
  const ni = product.nutritionInformation?.[0];
  if (!ni) return null;

  const nutrients = {};
  for (const n of (ni.nutrients || [])) {
    const code = n.code || '';
    const qty = n.quantity ?? null;
    if (code === 'ENER-' || code.startsWith('ENER')) nutrients.calories = qty;
    else if (code === 'FAT') nutrients.fat_g = qty;
    else if (code === 'FASAT') nutrients.sat_fat_g = qty;
    else if (code === 'FATRN') nutrients.trans_fat_g = qty;
    else if (code === 'CHOL-') nutrients.cholesterol_mg = qty;
    else if (code === 'NA') nutrients.sodium_mg = qty;
    else if (code === 'CHO-' || code === 'CHOAVL') nutrients.carbs_g = qty;
    else if (code === 'FIBTSW' || code === 'FIBTG') nutrients.fiber_g = qty;
    else if (code === 'SUGAR') nutrients.sugar_g = qty;
    else if (code === 'SUGAD') nutrients.added_sugar_g = qty;
    else if (code === 'PRO-') nutrients.protein_g = qty;
    else if (code === 'VITD-') nutrients.vitamin_d_mcg = qty;
    else if (code === 'CA') nutrients.calcium_mg = qty;
    else if (code === 'FE') nutrients.iron_mg = qty;
    else if (code === 'K') nutrients.potassium_mg = qty;
  }

  const servSize = ni.servingSize;
  const servText = servSize ? `${servSize.quantity || ''} ${servSize.unitOfMeasure?.abbreviation || servSize.unitOfMeasure?.name || ''}`.trim() : '';

  return {
    ...nutrients,
    serving_size: servText,
    ingredients: (ni.ingredientStatement || '').replace(/\r?\n/g, ' '),
  };
}

function escCSV(s) {
  s = (s || '').replace(/\r?\n/g, ' ').trim();
  return s.includes(',') || s.includes('"') ? `"${s.replace(/"/g, '""')}"` : s;
}

async function main() {
  console.log('=== KROGER API NUTRITION SCRAPER ===');
  console.log(`Concurrency: ${CONCURRENCY} | Limit: ${LIMIT === Infinity ? 'ALL' : LIMIT}\n`);

  const raw = readFileSync(KROGER_CSV, 'utf8');
  const rows = parse(raw, { columns: true, skip_empty_lines: true, relax_quotes: true, relax_column_count: true });
  console.log(`Loaded ${rows.length} Kroger products\n`);

  // Load checkpoint
  const done = new Map();
  if (existsSync(CHECKPOINT)) {
    const cp = JSON.parse(readFileSync(CHECKPOINT, 'utf8'));
    for (const [k, v] of Object.entries(cp)) done.set(k, v);
    console.log(`Checkpoint: ${done.size} products cached`);
    const withNutr = [...done.values()].filter(v => v?.calories).length;
    console.log(`  ${withNutr} with nutrition, ${done.size - withNutr} without\n`);
  }

  // Filter to products needing work
  const todo = rows.filter(r => {
    const key = r['UPC'] || r['Product ID'];
    if (!done.has(key)) return true;
    if (RETRY) return !done.get(key)?.calories;
    return false;
  });
  const limited = todo.slice(0, Math.min(LIMIT, todo.length));
  console.log(`To process: ${limited.length}\n`);

  if (limited.length === 0) {
    console.log('Nothing to do!');
    return;
  }

  await getToken();
  console.log('Kroger API authenticated\n');

  const startTime = Date.now();
  let enriched = 0, failed = 0, rateLimited = 0;

  for (let i = 0; i < limited.length; i += CONCURRENCY) {
    const batch = limited.slice(i, i + CONCURRENCY);
    const results = await Promise.all(batch.map(async (row) => {
      const upc = (row['UPC'] || '').trim();
      if (!upc) return { row, nutr: null };
      const product = await fetchProduct(upc);
      if (!product) return { row, nutr: null };
      return { row, nutr: extractNutrition(product), allergens: product.allergensDescription || '' };
    }));

    for (const { row, nutr, allergens } of results) {
      const key = row['UPC'] || row['Product ID'];
      if (nutr?.calories) {
        done.set(key, { ...nutr, allergens: allergens || '' });
        enriched++;
      } else {
        done.set(key, done.get(key) || null); // keep existing if retry
        failed++;
      }
    }

    const total = Math.min(i + CONCURRENCY, limited.length);
    const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
    const rate = (total / ((Date.now() - startTime) / 60000)).toFixed(0);
    process.stdout.write(`\r  [${total}/${limited.length}] enriched: ${enriched} failed: ${failed} | ${elapsed}m | ${rate}/min`);

    // Save checkpoint every 500
    if (total % 500 === 0) {
      writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(done)));
    }
    await sleep(DELAY_MS);
  }

  console.log('\n');

  // Save checkpoint
  writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(done)));

  // Write full CSV
  const header = 'Product ID,Product Name,Brand,UPC,Department,Price,On Sale,SNAP,Calories,Fat (g),Sat Fat (g),Trans Fat (g),Carbs (g),Fiber (g),Sugar (g),Added Sugar (g),Protein (g),Sodium (mg),Cholesterol (mg),Calcium (mg),Iron (mg),Potassium (mg),Serving Size,Ingredients,Allergens,Image URL';
  const csvRows = rows.map(row => {
    const key = row['UPC'] || row['Product ID'];
    const n = done.get(key);
    return [
      row['Product ID'], escCSV(row['Product Name']), escCSV(row['Brand']), row['UPC'],
      escCSV(row['Department'] || row['Category'] || ''), row['Price'] || '', 'No', 'Yes',
      n?.calories ?? '', n?.fat_g ?? '', n?.sat_fat_g ?? '', n?.trans_fat_g ?? '',
      n?.carbs_g ?? '', n?.fiber_g ?? '', n?.sugar_g ?? '', n?.added_sugar_g ?? '',
      n?.protein_g ?? '', n?.sodium_mg ?? '', n?.cholesterol_mg ?? '',
      n?.calcium_mg ?? '', n?.iron_mg ?? '', n?.potassium_mg ?? '',
      escCSV(n?.serving_size || ''), escCSV(n?.ingredients || ''), escCSV(n?.allergens || ''),
      row['Image URL'] || ''
    ].join(',');
  });

  writeFileSync(OUT_FILE, [header, ...csvRows].join('\n') + '\n');

  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  const totalWithNutr = [...done.values()].filter(v => v?.calories).length;
  console.log(`=== COMPLETE ===`);
  console.log(`Processed: ${limited.length} | New enriched: ${enriched} | Failed: ${failed}`);
  console.log(`Total with nutrition: ${totalWithNutr} / ${rows.length} (${(totalWithNutr / rows.length * 100).toFixed(1)}%)`);
  console.log(`Rate: ${((enriched + failed) / parseFloat(elapsed)).toFixed(0)}/min | Time: ${elapsed}m`);
  console.log(`Output: ${OUT_FILE}`);
}

main().catch(e => { console.error(e); process.exit(1); });
