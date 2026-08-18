/**
 * H-E-B ↔ Kroger Name Matching
 * Matches 50K H-E-B products with 34K Kroger products by name similarity.
 * Syncs: nutrition, ingredients, allergens, dietary tags, department, UPC.
 *
 * Usage: node heb_kroger_namematch.mjs
 */
import { readFileSync, writeFileSync, existsSync } from 'fs';
import { parse } from 'csv-parse/sync';
import path from 'path';

const DATA_DIR = path.resolve(import.meta.dirname, '../../data/csv');
const HEB_CHECKPOINT = path.join(DATA_DIR, '.heb_instacart_checkpoint.json');
const KROGER_CSV = path.join(DATA_DIR, 'Kroger_full.csv');
const KROGER_NUTR_CSV = path.join(DATA_DIR, 'Kroger_nutrition.csv');
const OUT_FILE = path.join(DATA_DIR, 'HEB_matched.csv');

function normalize(name) {
  return (name || '').toLowerCase()
    .replace(/[®™©]/g, '')
    .replace(/\b(h-e-b|heb|kroger|kroger®|simple truth|private selection)\b/gi, '')
    .replace(/[^a-z0-9 ]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

function tokenize(name) {
  return normalize(name).split(' ').filter(w => w.length > 1);
}

function similarity(a, b) {
  const tokA = new Set(tokenize(a));
  const tokB = new Set(tokenize(b));
  if (tokA.size === 0 || tokB.size === 0) return 0;
  let overlap = 0;
  for (const t of tokA) if (tokB.has(t)) overlap++;
  return overlap / Math.max(tokA.size, tokB.size);
}

function escCSV(s) {
  s = (s || '').replace(/\r?\n/g, ' ').trim();
  return s.includes(',') || s.includes('"') ? `"${s.replace(/"/g, '""')}"` : s;
}

function main() {
  console.log('=== H-E-B ↔ KROGER NAME MATCHING ===\n');

  // Load H-E-B products from checkpoint
  const hebRaw = JSON.parse(readFileSync(HEB_CHECKPOINT, 'utf8'));
  const hebProducts = Object.values(hebRaw);
  console.log(`H-E-B products: ${hebProducts.length}`);

  // Load Kroger products with nutrition
  const krogerRaw = readFileSync(KROGER_CSV, 'utf8');
  const kroger = parse(krogerRaw, { columns: true, relax_quotes: true, relax_column_count: true });
  console.log(`Kroger products: ${kroger.length}`);

  // Load Kroger nutrition data (from Kroger API — has ingredients, allergens)
  let krogerNutr = new Map();
  if (existsSync(KROGER_NUTR_CSV)) {
    const nutrRaw = readFileSync(KROGER_NUTR_CSV, 'utf8');
    const nutrRows = parse(nutrRaw, { columns: true, relax_quotes: true, relax_column_count: true });
    for (const r of nutrRows) {
      if (r['UPC']) krogerNutr.set(r['UPC'], r);
    }
    console.log(`Kroger nutrition records: ${krogerNutr.size}`);
  }

  // Build Kroger index: normalized name → product
  const krogerByName = new Map();
  const krogerByNorm = new Map();
  const krogerByUPC = new Map();

  for (const r of kroger) {
    const name = r['Product Name'] || r.name || '';
    const upc = r['UPC'] || '';
    const norm = normalize(name);

    if (name) krogerByName.set(name.toLowerCase(), r);
    if (norm && norm.length > 3) krogerByNorm.set(norm, r);
    if (upc) krogerByUPC.set(upc, r);

    // Also index by first 3-4 significant words for fuzzy matching
    const tokens = tokenize(name);
    if (tokens.length >= 2) {
      const key2 = tokens.slice(0, 2).join(' ');
      const key3 = tokens.slice(0, 3).join(' ');
      const key4 = tokens.slice(0, 4).join(' ');
      if (!krogerByNorm.has(key4) && tokens.length >= 4) krogerByNorm.set(key4, r);
      if (!krogerByNorm.has(key3) && tokens.length >= 3) krogerByNorm.set(key3, r);
    }
  }

  console.log(`\nKroger name index: ${krogerByNorm.size} entries\n`);

  // Match H-E-B products to Kroger
  let exactMatch = 0, fuzzyMatch = 0, noMatch = 0;
  const startTime = Date.now();

  for (const heb of hebProducts) {
    const hebName = heb.name || '';
    const hebNorm = normalize(hebName);
    const hebTokens = tokenize(hebName);

    let match = null;
    let matchType = '';

    // 1. Exact normalized name match
    if (krogerByNorm.has(hebNorm)) {
      match = krogerByNorm.get(hebNorm);
      matchType = 'exact';
    }

    // 2. Try 4-word prefix match
    if (!match && hebTokens.length >= 4) {
      const key = hebTokens.slice(0, 4).join(' ');
      if (krogerByNorm.has(key)) {
        match = krogerByNorm.get(key);
        matchType = '4word';
      }
    }

    // 3. Try 3-word prefix match
    if (!match && hebTokens.length >= 3) {
      const key = hebTokens.slice(0, 3).join(' ');
      if (krogerByNorm.has(key)) {
        match = krogerByNorm.get(key);
        matchType = '3word';
      }
    }

    // 4. Fuzzy: find best match by token overlap (only if >60% similarity)
    if (!match && hebTokens.length >= 2) {
      let bestSim = 0.6;
      let bestMatch = null;
      // Search a subset for performance — use first 2 tokens as filter
      const searchKey = hebTokens.slice(0, 2).join(' ');
      for (const [norm, kr] of krogerByNorm) {
        if (!norm.includes(hebTokens[0])) continue; // must share first token
        const sim = similarity(hebName, kr['Product Name'] || kr.name || '');
        if (sim > bestSim) {
          bestSim = sim;
          bestMatch = kr;
        }
      }
      if (bestMatch) {
        match = bestMatch;
        matchType = `fuzzy(${(bestSim * 100).toFixed(0)}%)`;
      }
    }

    if (match) {
      const upc = match['UPC'] || '';
      const nutr = krogerNutr.get(upc) || match;

      heb.upc = upc;
      heb.kroger_name = match['Product Name'] || match.name || '';
      heb.kroger_price = match['Price'] || '';
      heb.match_type = matchType;

      // Sync nutrition
      heb.calories = nutr['Calories'] || '';
      heb.fat_g = nutr['Fat (g)'] || '';
      heb.sat_fat_g = nutr['Sat Fat (g)'] || '';
      heb.carbs_g = nutr['Carbs (g)'] || '';
      heb.fiber_g = nutr['Fiber (g)'] || '';
      heb.sugar_g = nutr['Sugar (g)'] || '';
      heb.protein_g = nutr['Protein (g)'] || '';
      heb.sodium_mg = nutr['Sodium (mg)'] || '';
      heb.cholesterol_mg = nutr['Cholesterol (mg)'] || '';
      heb.serving_size = nutr['Serving Size'] || '';

      // Sync ingredients & allergens
      heb.ingredients = nutr['Ingredients'] || '';
      heb.allergens = nutr['Allergens'] || '';

      // Sync department
      heb.department = heb.department || nutr['Department'] || match['Department'] || match['Category'] || '';

      if (matchType === 'exact') exactMatch++;
      else fuzzyMatch++;
    } else {
      noMatch++;
    }
  }

  const elapsed = ((Date.now() - startTime) / 1000).toFixed(1);
  console.log(`Matching complete in ${elapsed}s:\n`);
  console.log(`  Exact matches:  ${exactMatch}`);
  console.log(`  Fuzzy matches:  ${fuzzyMatch}`);
  console.log(`  No match:       ${noMatch}`);
  console.log(`  Total matched:  ${exactMatch + fuzzyMatch} / ${hebProducts.length} (${((exactMatch + fuzzyMatch) / hebProducts.length * 100).toFixed(1)}%)\n`);

  // Stats
  const withNutr = hebProducts.filter(p => p.calories).length;
  const withIngr = hebProducts.filter(p => p.ingredients && p.ingredients.length > 5).length;
  const withUPC = hebProducts.filter(p => p.upc).length;
  const withDept = hebProducts.filter(p => p.department).length;
  console.log(`  With nutrition:    ${withNutr}`);
  console.log(`  With ingredients:  ${withIngr}`);
  console.log(`  With UPC:          ${withUPC}`);
  console.log(`  With department:   ${withDept}\n`);

  // Write CSV
  const header = 'Instacart ID,H-E-B Name,Kroger Name,Match Type,Brand,UPC,Department,H-E-B Price,Kroger Price,Calories,Fat (g),Sat Fat (g),Carbs (g),Fiber (g),Sugar (g),Protein (g),Sodium (mg),Cholesterol (mg),Serving Size,Ingredients,Allergens,Image URL';
  const rows = hebProducts.map(p =>
    [p.instacart_id || '', escCSV(p.name || ''), escCSV(p.kroger_name || ''), p.match_type || '',
     escCSV(p.brand || ''), p.upc || '', escCSV(p.department || ''),
     p.price || '', p.kroger_price || '',
     p.calories || '', p.fat_g || '', p.sat_fat_g || '',
     p.carbs_g || '', p.fiber_g || '', p.sugar_g || '', p.protein_g || '',
     p.sodium_mg || '', p.cholesterol_mg || '', escCSV(p.serving_size || ''),
     escCSV(p.ingredients || ''), escCSV(p.allergens || ''), p.image || ''
    ].join(',')
  );
  writeFileSync(OUT_FILE, [header, ...rows].join('\n') + '\n');

  // Show sample matches
  console.log('=== SAMPLE MATCHES ===\n');
  const samples = hebProducts.filter(p => p.match_type).slice(0, 10);
  for (const s of samples) {
    console.log(`  "${s.name}" → "${s.kroger_name}" [${s.match_type}] cal:${s.calories} upc:${s.upc}`);
  }

  console.log(`\nOutput: ${OUT_FILE}`);
}

main();
