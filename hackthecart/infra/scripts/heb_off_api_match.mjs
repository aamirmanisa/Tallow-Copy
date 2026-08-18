/**
 * H-E-B → Open Food Facts API Matching
 * Queries OFF API by product name for nutrition data.
 * 20 concurrent requests, no rate limit on OFF API.
 *
 * Usage: node heb_off_api_match.mjs [--limit N]
 */
import { readFileSync, writeFileSync, existsSync } from 'fs';
import path from 'path';

const DATA_DIR = path.resolve(import.meta.dirname, '../../data/csv');
const HEB_CHECKPOINT = path.join(DATA_DIR, '.heb_instacart_checkpoint.json');
const OUT_FILE = path.join(DATA_DIR, 'HEB_full.csv');

const args = process.argv.slice(2);
const limitIdx = args.indexOf('--limit');
const LIMIT = limitIdx >= 0 ? parseInt(args[limitIdx + 1]) : Infinity;
const CONCURRENCY = 15;
const DELAY_MS = 100;

function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }

async function searchOFF(name) {
  const query = encodeURIComponent(name.substring(0, 60));
  try {
    const resp = await fetch(
      `https://world.openfoodfacts.org/cgi/search.pl?search_terms=${query}&search_simple=1&action=process&json=1&page_size=1&fields=product_name,brands,code,nutriments,serving_size,ingredients_text,allergens_tags`,
      { headers: { 'User-Agent': 'HackTheCart/1.0' }, signal: AbortSignal.timeout(8000) }
    );
    if (!resp.ok) return null;
    const data = await resp.json();
    const p = data.products?.[0];
    if (!p?.nutriments) return null;

    const n = p.nutriments;
    return {
      off_name: p.product_name || '',
      brand: p.brands || '',
      upc: p.code || '',
      calories: n['energy-kcal_serving'] ?? n['energy-kcal_100g'] ?? null,
      fat_g: n.fat_serving ?? n.fat_100g ?? null,
      carbs_g: n.carbohydrates_serving ?? n.carbohydrates_100g ?? null,
      protein_g: n.proteins_serving ?? n.proteins_100g ?? null,
      sugar_g: n.sugars_serving ?? n.sugars_100g ?? null,
      sodium_mg: n.sodium_serving != null ? n.sodium_serving * 1000 : (n.sodium_100g != null ? n.sodium_100g * 1000 : null),
      fiber_g: n.fiber_serving ?? n.fiber_100g ?? null,
      serving_size: p.serving_size || '',
      ingredients: (p.ingredients_text || '').substring(0, 500),
      allergens: (p.allergens_tags || []).map(a => a.replace('en:', '')).join(', '),
      per: n['energy-kcal_serving'] != null ? 'serving' : '100g',
    };
  } catch { return null; }
}

function escCSV(s) {
  s = (s || '').replace(/\r?\n/g, ' ').trim();
  return s.includes(',') || s.includes('"') ? `"${s.replace(/"/g, '""')}"` : s;
}

async function main() {
  console.log('=== H-E-B → OPEN FOOD FACTS API MATCHING ===\n');

  const products = JSON.parse(readFileSync(HEB_CHECKPOINT, 'utf8'));
  const all = Object.values(products);
  console.log(`Total H-E-B products: ${all.length}`);

  const needNutr = all.filter(p => !p.calories && p.name?.length > 3);
  const limited = needNutr.slice(0, Math.min(LIMIT, needNutr.length));
  console.log(`Need nutrition: ${needNutr.length}`);
  console.log(`Processing: ${limited.length}\n`);

  const startTime = Date.now();
  let matched = 0, noMatch = 0;

  for (let i = 0; i < limited.length; i += CONCURRENCY) {
    const batch = limited.slice(i, i + CONCURRENCY);
    const results = await Promise.all(batch.map(p => searchOFF(p.name)));

    for (let j = 0; j < batch.length; j++) {
      const result = results[j];
      if (result?.calories) {
        Object.assign(batch[j], result);
        batch[j].nutrition_source = 'off_api';
        matched++;
      } else {
        noMatch++;
      }
    }

    const total = Math.min(i + CONCURRENCY, limited.length);
    if (total % 150 === 0 || total === limited.length) {
      const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
      const rate = (total / parseFloat(elapsed)).toFixed(0);
      console.log(`[${total}/${limited.length}] matched: ${matched} | no_match: ${noMatch} | ${elapsed}m | ${rate}/min`);
    }

    await sleep(DELAY_MS);
  }

  // Save updated checkpoint
  const updated = {};
  for (const p of all) {
    const key = p.instacart_id || p.name;
    updated[key] = p;
  }
  writeFileSync(HEB_CHECKPOINT, JSON.stringify(updated));

  // Write CSV
  const totalWithNutr = all.filter(p => p.calories).length;
  const header = 'Instacart ID,Name,Brand,UPC,Department,Price,Calories,Fat (g),Carbs (g),Protein (g),Sugar (g),Sodium (mg),Fiber (g),Serving Size,Ingredients,Allergens,Nutrition Source,Image URL';
  const rows = all.map(p =>
    [p.instacart_id || '', escCSV(p.name || ''), escCSV(p.brand || ''), p.upc || '',
     escCSV(p.department || ''), p.price || '',
     p.calories ?? '', p.fat_g ?? '', p.carbs_g ?? '', p.protein_g ?? '',
     p.sugar_g ?? '', p.sodium_mg ?? '', p.fiber_g ?? '', escCSV(p.serving_size || ''),
     escCSV(p.ingredients || ''), escCSV(p.allergens || ''),
     p.nutrition_source || (p.calories ? 'graphql' : ''), p.image || ''
    ].join(',')
  );
  writeFileSync(OUT_FILE, [header, ...rows].join('\n') + '\n');

  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  console.log(`\n=== COMPLETE ===`);
  console.log(`OFF API matched: ${matched} | No match: ${noMatch}`);
  console.log(`TOTAL with nutrition: ${totalWithNutr} / ${all.length} (${(totalWithNutr / all.length * 100).toFixed(1)}%)`);
  console.log(`Time: ${elapsed}m | Output: ${OUT_FILE}`);
}

main().catch(e => { console.error(e); process.exit(1); });
