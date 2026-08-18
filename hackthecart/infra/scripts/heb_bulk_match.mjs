/**
 * H-E-B BULK NUTRITION MATCHING
 * Matches 50K H-E-B products against:
 *   1. USDA FoodData Central branded foods (450K products, full nutrients)
 *   2. Open Food Facts (3.5M products, nutrition + ingredients)
 * By UPC (if available) and fuzzy name+brand match.
 *
 * Usage: node heb_bulk_match.mjs [--usda-only] [--off-only]
 */
import { readFileSync, writeFileSync, existsSync, createReadStream } from 'fs';
import { createGunzip } from 'zlib';
import { createInterface } from 'readline';
import path from 'path';

const DATA_DIR = path.resolve(import.meta.dirname, '../../data/csv');
const BULK_DIR = path.resolve(import.meta.dirname, '../../data/bulk');
const HEB_CHECKPOINT = path.join(DATA_DIR, '.heb_instacart_checkpoint.json');
const NUTR_CHECKPOINT = path.join(DATA_DIR, '.heb_nutrition_checkpoint.json');
const OUT_FILE = path.join(DATA_DIR, 'HEB_full.csv');

const args = process.argv.slice(2);
const USDA_ONLY = args.includes('--usda-only');
const OFF_ONLY = args.includes('--off-only');

function normalize(name) {
  return (name || '').toLowerCase()
    .replace(/[®™©]/g, '')
    .replace(/[^a-z0-9 ]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

function tokenSet(name) {
  return new Set(normalize(name).split(' ').filter(w => w.length > 1));
}

function jaccardSimilarity(setA, setB) {
  if (setA.size === 0 || setB.size === 0) return 0;
  let intersection = 0;
  for (const t of setA) if (setB.has(t)) intersection++;
  return intersection / (setA.size + setB.size - intersection);
}

function escCSV(s) {
  s = (s || '').replace(/\r?\n/g, ' ').trim();
  return s.includes(',') || s.includes('"') ? `"${s.replace(/"/g, '""')}"` : s;
}

// ============================================================
// LOAD USDA BRANDED FOODS
// ============================================================
async function loadUSDA() {
  const zipPath = path.join(BULK_DIR, 'usda_branded.zip');
  if (!existsSync(zipPath)) { console.log('  USDA zip not found, skipping'); return new Map(); }

  console.log('  Extracting USDA zip...');
  const { execSync } = await import('child_process');

  // Extract to temp dir
  const extractDir = path.join(BULK_DIR, 'usda');
  try {
    execSync(`powershell -Command "Expand-Archive -Force -Path '${zipPath}' -DestinationPath '${extractDir}'"`, { stdio: 'pipe', timeout: 120000 });
  } catch {
    // Try 7z or tar as fallback
    try { execSync(`tar -xf "${zipPath}" -C "${extractDir}"`, { stdio: 'pipe' }); } catch {}
  }

  // Find the CSV files
  // Find the actual directory (may be nested)
  const subDir = path.join(extractDir, 'FoodData_Central_branded_food_csv_2024-10-31');
  const baseDir = existsSync(path.join(subDir, 'branded_food.csv')) ? subDir : extractDir;
  const foodFile = path.join(baseDir, 'branded_food.csv');
  const nutrientFile = path.join(baseDir, 'food_nutrient.csv');
  const foodMainFile = path.join(baseDir, 'food.csv');

  if (!existsSync(foodFile)) {
    console.log('  branded_food.csv not found'); return new Map();
  }

  console.log('  Loading USDA branded foods (streaming)...');
  const foodNames = new Map();
  const foodStream = createReadStream(foodFile, 'utf8');
  const foodRL = createInterface({ input: foodStream });
  let foodHeaderParsed = false;
  let fdcIdx, brandIdx, gtinIdx, servIdx, servUnitIdx, ingrIdx;

  for await (const line of foodRL) {
    if (!foodHeaderParsed) {
      const h = line.split(',').map(c => c.replace(/"/g, '').trim());
      fdcIdx = h.indexOf('fdc_id');
      brandIdx = h.indexOf('brand_owner');
      gtinIdx = h.indexOf('gtin_upc');
      servIdx = h.indexOf('serving_size');
      servUnitIdx = h.indexOf('serving_size_unit');
      ingrIdx = h.indexOf('ingredients');
      foodHeaderParsed = true;
      continue;
    }
    const cols = line.split(',');
    if (cols.length < 5) continue;
    const fdcId = cols[fdcIdx]?.replace(/"/g, '');
    if (!fdcId) continue;
    foodNames.set(fdcId, {
      brand: cols[brandIdx]?.replace(/"/g, '') || '',
      upc: cols[gtinIdx]?.replace(/"/g, '') || '',
      serving: `${cols[servIdx]?.replace(/"/g, '') || ''} ${cols[servUnitIdx]?.replace(/"/g, '') || ''}`.trim(),
      ingredients: cols[ingrIdx]?.replace(/"/g, '').substring(0, 500) || '',
    });
    if (foodNames.size % 500000 === 0) console.log(`    ${foodNames.size} foods loaded...`);
  }
  console.log(`  USDA branded foods loaded: ${foodNames.size}`);

  // Also load food.csv for product names (streaming)
  if (existsSync(foodMainFile)) {
    console.log('  Loading USDA food names...');
    const mainRL = createInterface({ input: createReadStream(foodMainFile, 'utf8') });
    let mainHeader = false, mFdcIdx, mDescIdx;
    for await (const line of mainRL) {
      if (!mainHeader) {
        const h = line.split(',').map(c => c.replace(/"/g, '').trim());
        mFdcIdx = h.indexOf('fdc_id');
        mDescIdx = h.indexOf('description');
        mainHeader = true; continue;
      }
      const cols = line.split(',');
      const fdcId = cols[mFdcIdx]?.replace(/"/g, '');
      if (fdcId && foodNames.has(fdcId)) {
        foodNames.get(fdcId).name = cols[mDescIdx]?.replace(/"/g, '') || '';
      }
    }
  }

  // Load nutrients
  console.log('  Loading USDA nutrients (streaming)...');
  const nutrients = new Map();
  const NUTR_MAP = {
    '1008': 'calories', '1003': 'protein_g', '1004': 'fat_g',
    '1005': 'carbs_g', '1079': 'fiber_g', '2000': 'sugar_g',
    '1093': 'sodium_mg', '1253': 'cholesterol_mg', '1258': 'sat_fat_g',
  };
  const relevantIds = new Set(foodNames.keys());
  const nutrCSVPath = nutrientFile;
  if (existsSync(nutrCSVPath)) {
    const nutrRL = createInterface({ input: createReadStream(nutrCSVPath, 'utf8') });
    let nutrHeader = false, nFdcIdx, nNutrIdx, nAmtIdx, count = 0;
    for await (const line of nutrRL) {
      if (!nutrHeader) {
        const h = line.split(',').map(c => c.replace(/"/g, '').trim());
        nFdcIdx = h.indexOf('fdc_id'); nNutrIdx = h.indexOf('nutrient_id'); nAmtIdx = h.indexOf('amount');
        nutrHeader = true; continue;
      }
      const cols = line.split(',');
      const fdcId = cols[nFdcIdx]?.replace(/"/g, '');
      if (!relevantIds.has(fdcId)) continue;
      const field = NUTR_MAP[cols[nNutrIdx]?.replace(/"/g, '')];
      if (!field) continue;
      const amount = parseFloat(cols[nAmtIdx]?.replace(/"/g, ''));
      if (!isNaN(amount)) {
        if (!nutrients.has(fdcId)) nutrients.set(fdcId, {});
        nutrients.get(fdcId)[field] = amount;
      }
      count++;
      if (count % 2000000 === 0) console.log(`    ${(count/1e6).toFixed(0)}M nutrient rows...`);
    }
  }
  console.log(`  USDA nutrient records: ${nutrients.size}`);

  // Build final USDA index: name → nutrition data
  const usdaByName = new Map();
  const usdaByUPC = new Map();
  for (const [fdcId, food] of foodNames) {
    const nutr = nutrients.get(fdcId) || {};
    const entry = { ...food, ...nutr };
    const name = food.name || '';
    if (name) usdaByName.set(normalize(name), entry);
    if (food.upc) usdaByUPC.set(food.upc, entry);
  }
  console.log(`  USDA name index: ${usdaByName.size} | UPC index: ${usdaByUPC.size}\n`);

  return { byName: usdaByName, byUPC: usdaByUPC };
}

// ============================================================
// LOAD OPEN FOOD FACTS (streaming JSONL)
// ============================================================
async function loadOFF() {
  const gzPath = path.join(BULK_DIR, 'off_products.jsonl.gz');
  if (!existsSync(gzPath)) { console.log('  OFF file not found, skipping'); return { byName: new Map(), byUPC: new Map() }; }

  console.log('  Streaming Open Food Facts (this takes a few minutes)...');
  const offByName = new Map();
  const offByUPC = new Map();

  const stream = createReadStream(gzPath).pipe(createGunzip());
  const rl = createInterface({ input: stream });

  let count = 0;
  for await (const line of rl) {
    try {
      const p = JSON.parse(line);
      if (!p.product_name || !p.nutriments) continue;

      const n = p.nutriments;
      const entry = {
        name: p.product_name,
        brand: p.brands || '',
        upc: p.code || '',
        calories: n['energy-kcal_100g'] || n['energy-kcal_serving'] || null,
        fat_g: n.fat_100g || n.fat_serving || null,
        carbs_g: n.carbohydrates_100g || n.carbohydrates_serving || null,
        protein_g: n.proteins_100g || n.proteins_serving || null,
        sugar_g: n.sugars_100g || n.sugars_serving || null,
        sodium_mg: n.sodium_100g != null ? n.sodium_100g * 1000 : null,
        fiber_g: n.fiber_100g || n.fiber_serving || null,
        serving_size: p.serving_size || '',
        ingredients: (p.ingredients_text || '').substring(0, 500),
        allergens: (p.allergens || '').replace(/en:/g, '').replace(/,/g, ', '),
        per: n['energy-kcal_serving'] ? 'serving' : '100g',
      };

      const norm = normalize(p.product_name);
      if (norm.length > 3 && entry.calories) {
        offByName.set(norm, entry);
      }
      if (p.code && entry.calories) {
        offByUPC.set(p.code, entry);
      }

      count++;
      if (count % 500000 === 0) {
        console.log(`    ${(count / 1000000).toFixed(1)}M products scanned, ${offByName.size} with nutrition indexed`);
      }
    } catch {}
  }

  console.log(`  OFF loaded: ${count} total, ${offByName.size} indexed by name, ${offByUPC.size} by UPC\n`);
  return { byName: offByName, byUPC: offByUPC };
}

// ============================================================
// MAIN MATCHING
// ============================================================
async function main() {
  console.log('=== H-E-B BULK NUTRITION MATCHING ===\n');

  // Load H-E-B products
  const hebRaw = JSON.parse(readFileSync(HEB_CHECKPOINT, 'utf8'));
  const hebProducts = Object.values(hebRaw);
  console.log(`H-E-B products: ${hebProducts.length}`);

  // Load existing GraphQL nutrition
  let graphqlNutr = new Map();
  if (existsSync(NUTR_CHECKPOINT)) {
    const cp = JSON.parse(readFileSync(NUTR_CHECKPOINT, 'utf8'));
    for (const [k, v] of Object.entries(cp)) if (v?.calories) graphqlNutr.set(k, v);
    console.log(`GraphQL nutrition: ${graphqlNutr.size}`);
  }

  // Apply GraphQL nutrition first
  let graphqlApplied = 0;
  for (const p of hebProducts) {
    if (p.instacart_id && graphqlNutr.has(p.instacart_id)) {
      const n = graphqlNutr.get(p.instacart_id);
      Object.assign(p, n);
      graphqlApplied++;
    }
  }
  console.log(`GraphQL applied: ${graphqlApplied}\n`);

  // Load bulk databases
  let usda = { byName: new Map(), byUPC: new Map() };
  let off = { byName: new Map(), byUPC: new Map() };

  if (!OFF_ONLY) {
    console.log('Loading USDA...');
    usda = await loadUSDA();
  }
  if (!USDA_ONLY) {
    console.log('Loading Open Food Facts...');
    off = await loadOFF();
  }

  // Match products that still need nutrition
  console.log('=== MATCHING ===\n');
  const needNutr = hebProducts.filter(p => !p.calories);
  console.log(`Products still needing nutrition: ${needNutr.length}\n`);

  let usdaUPC = 0, usdaName = 0, offUPC = 0, offName = 0, stillMissing = 0;

  for (const p of needNutr) {
    const name = p.name || '';
    const norm = normalize(name);
    let matched = false;

    // 1. Try USDA by UPC
    if (p.upc && usda.byUPC.has(p.upc)) {
      Object.assign(p, usda.byUPC.get(p.upc));
      p.nutrition_source = 'usda_upc';
      usdaUPC++; matched = true;
    }

    // 2. Try OFF by UPC
    if (!matched && p.upc && off.byUPC.has(p.upc)) {
      Object.assign(p, off.byUPC.get(p.upc));
      p.nutrition_source = 'off_upc';
      offUPC++; matched = true;
    }

    // 3. Try USDA by name
    if (!matched && usda.byName.has(norm)) {
      const entry = usda.byName.get(norm);
      // Convert USDA per-100g to per-serving if we have serving size
      Object.assign(p, entry);
      p.nutrition_source = 'usda_name';
      usdaName++; matched = true;
    }

    // 4. Try OFF by name
    if (!matched && off.byName.has(norm)) {
      Object.assign(p, off.byName.get(norm));
      p.nutrition_source = 'off_name';
      offName++; matched = true;
    }

    // 5. Fuzzy match USDA (first 3 tokens)
    if (!matched) {
      const tokens = normalize(name).split(' ').filter(w => w.length > 2);
      if (tokens.length >= 3) {
        const key = tokens.slice(0, 3).join(' ');
        for (const [usdaNorm, entry] of usda.byName) {
          if (usdaNorm.includes(key)) {
            Object.assign(p, entry);
            p.nutrition_source = 'usda_fuzzy';
            usdaName++; matched = true;
            break;
          }
        }
      }
    }

    if (!matched) stillMissing++;
  }

  const totalWithNutr = hebProducts.filter(p => p.calories).length;
  console.log(`Results:`);
  console.log(`  GraphQL:        ${graphqlApplied}`);
  console.log(`  USDA by UPC:    ${usdaUPC}`);
  console.log(`  USDA by name:   ${usdaName}`);
  console.log(`  OFF by UPC:     ${offUPC}`);
  console.log(`  OFF by name:    ${offName}`);
  console.log(`  Still missing:  ${stillMissing}`);
  console.log(`  TOTAL with nutrition: ${totalWithNutr} / ${hebProducts.length} (${(totalWithNutr / hebProducts.length * 100).toFixed(1)}%)\n`);

  // Update checkpoint
  const updatedCheckpoint = {};
  for (const p of hebProducts) {
    const key = p.instacart_id || p.name;
    updatedCheckpoint[key] = p;
  }
  writeFileSync(HEB_CHECKPOINT, JSON.stringify(updatedCheckpoint));

  // Write CSV
  const header = 'Instacart ID,Name,Brand,UPC,Department,Price,Calories,Fat (g),Sat Fat (g),Carbs (g),Fiber (g),Sugar (g),Protein (g),Sodium (mg),Cholesterol (mg),Serving Size,Ingredients,Allergens,Nutrition Source,Image URL';
  const rows = hebProducts.map(p =>
    [p.instacart_id || '', escCSV(p.name || ''), escCSV(p.brand || ''), p.upc || '',
     escCSV(p.department || ''), p.price || '',
     p.calories ?? '', p.fat_g ?? '', p.sat_fat_g ?? '',
     p.carbs_g ?? '', p.fiber_g ?? '', p.sugar_g ?? '', p.protein_g ?? '',
     p.sodium_mg ?? '', p.cholesterol_mg ?? '', escCSV(p.serving_size || ''),
     escCSV(p.ingredients || ''), escCSV(p.allergens || ''),
     p.nutrition_source || (p.calories ? 'graphql' : ''), p.image || ''
    ].join(',')
  );
  writeFileSync(OUT_FILE, [header, ...rows].join('\n') + '\n');

  console.log(`Output: ${OUT_FILE}`);
}

main().catch(e => { console.error(e); process.exit(1); });
