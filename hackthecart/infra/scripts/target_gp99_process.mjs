// TARGET GRAND PARKWAY 99 — DATA PROCESSOR + USDA NUTRITION ENRICHMENT
// Reads raw JSON from Tallow stealth scraper (target_data/gp99/wave_*.json)
// Deduplicates, enriches with USDA FDC nutrition, builds final catalog
//
// Run: node hackthecart/infra/scripts/target_gp99_process.mjs
// Input: target_data/gp99/wave_*.json (from target_gp99_scrape.tl)
// Output: target_data/gp99/target_gp99_catalog.json
//         target_data/gp99/target_gp99_catalog.csv
//         target_data/gp99/target_gp99_meili.json (Meilisearch-ready)

import fs from 'fs';
import path from 'path';

const STORE_ID = '2868';
const STORE_NAME = 'Target Grand Parkway 99';
const STORE_ADDRESS = '10241 W Grand Pkwy S, Richmond, TX 77407';
const KEY = 'ff457966e64d5e877fdbad070f276d18ecec4a01';
const UA = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36';
const USDA_KEY = process.env.USDA_API_KEY || 'DEMO_KEY';
const DATA_DIR = 'hackthecart/infra/scripts/target_data/gp99';

// Rate limit helper
const sleep = ms => new Promise(r => setTimeout(r, ms));

// ── PHASE 1: Parse all wave JSON files ─────────────────────────────────
async function parseWaveFiles() {
  const files = fs.readdirSync(DATA_DIR).filter(f => f.startsWith('wave_') && f.endsWith('.json'));
  console.log(`Found ${files.length} wave files`);

  const productMap = new Map();

  for (const file of files) {
    try {
      const raw = fs.readFileSync(path.join(DATA_DIR, file), 'utf-8');
      // Wave files contain array of Response structs from stealth_fetch_proxied
      // Each Response has {status, body, url}
      // The body is the actual Redsky API JSON response
      let responses;
      try {
        responses = JSON.parse(raw);
      } catch {
        // Try parsing as newline-delimited or other formats
        console.log(`  Skipping ${file} (parse error)`);
        continue;
      }

      if (!Array.isArray(responses)) responses = [responses];

      for (const resp of responses) {
        let body = resp;
        // If it's a Response struct with .body field
        if (resp.body && typeof resp.body === 'string') {
          try { body = JSON.parse(resp.body); } catch { continue; }
        }

        // Navigate to products array
        const products = body?.data?.search?.products || [];
        for (const p of products) {
          if (!p?.tcin || productMap.has(p.tcin)) continue;

          productMap.set(p.tcin, {
            tcin: p.tcin,
            dpci: p.item?.dpci || '',
            name: (p.item?.product_description?.title || '').replace(/&#\d+;/g, m => {
              const code = parseInt(m.replace(/&#|;/g, ''));
              return String.fromCharCode(code);
            }),
            brand: p.item?.product_brand?.brand || '',
            price_cents: Math.round((p.price?.current_retail || p.price?.reg_retail || 0) * 100),
            reg_price_cents: Math.round((p.price?.reg_retail || 0) * 100),
            on_sale: (p.price?.current_retail || 0) < (p.price?.reg_retail || 0),
            unit_price: p.price?.unit_price?.price || '',
            image: p.item?.enrichment?.images?.primary_image_url || '',
            images: [
              p.item?.enrichment?.images?.primary_image_url,
              ...(p.item?.enrichment?.images?.alternate_image_urls || []),
            ].filter(Boolean),
            snap_eligible: p.item?.eligibility_rules?.snap?.is_snap_eligible || false,
            category: p.item?.product_classification?.product_type_name || '',
            item_type: p.item?.product_classification?.item_type?.name || '',
            department_id: p.item?.merchandise_classification?.department_id || '',
            class_id: p.item?.merchandise_classification?.class_id || '',
            rating: p.ratings_and_reviews?.statistics?.rating?.average || 0,
            review_count: p.ratings_and_reviews?.statistics?.rating?.count || 0,
            bullets: p.item?.product_description?.bullet_descriptions || [],
            url: p.item?.enrichment?.buy_url || `https://www.target.com/p/-/A-${p.tcin}`,
            // Nutrition fields (populated in Phase 3)
            calories: null,
            fat_g: null,
            carbs_g: null,
            protein_g: null,
            fiber_g: null,
            sugar_g: null,
            sodium_mg: null,
            ingredients: '',
            upc: '',
          });
        }
      }
    } catch (e) {
      console.log(`  Error reading ${file}: ${e.message}`);
    }
  }

  console.log(`Phase 1: ${productMap.size} unique products from wave files`);
  return productMap;
}

// ── PHASE 2: Fetch PDP details for UPC + categories ────────────────────
async function fetchPDPDetails(productMap) {
  const tcins = [...productMap.keys()];
  console.log(`\nPhase 2: Fetching PDP details for ${tcins.length} products...`);

  let enriched = 0;
  let errors = 0;

  // Batch 10 at a time
  for (let i = 0; i < tcins.length; i += 10) {
    const batch = tcins.slice(i, i + 10);
    const results = await Promise.all(batch.map(async tcin => {
      try {
        const url = `https://redsky.target.com/redsky_aggregations/v1/web/pdp_client_v1?key=${KEY}&tcin=${tcin}&store_id=${STORE_ID}&pricing_store_id=${STORE_ID}&has_pricing_store_id=true&channel=WEB&visitor_id=${Math.random().toString(16).slice(2)}`;
        const resp = await fetch(url, {
          headers: { 'Accept': 'application/json', 'User-Agent': UA }
        });
        if (resp.status !== 200) return null;
        return resp.json();
      } catch { return null; }
    }));

    for (const result of results) {
      if (!result?.data?.product) { errors++; continue; }
      const prod = result.data.product;
      const child = prod.children?.[0] || prod;
      const existing = productMap.get(prod.tcin);
      if (!existing) continue;

      // UPC from PDP
      existing.upc = child.item?.primary_barcode || '';
      // Category breadcrumbs
      if (prod.item?.category?.breadcrumbs) {
        existing.category_path = prod.item.category.breadcrumbs
          .map(b => b.name).join(' > ');
      }
      // Wellness attributes
      existing.wellness = (prod.item?.wellness_attributes || [])
        .map(w => w.wellness_attribute_name);
      // Description
      existing.description = (prod.item?.product_description?.downstream_description || '')
        .substring(0, 1000);

      enriched++;
    }

    if (i % 100 === 0 && i > 0) {
      process.stdout.write(`  ${enriched}/${tcins.length} enriched\r`);
      await sleep(200);
    }
  }

  console.log(`Phase 2: ${enriched} enriched, ${errors} errors`);
}

// ── PHASE 3: USDA FDC Nutrition Enrichment ─────────────────────────────
async function enrichNutrition(productMap) {
  // Only enrich grocery/food products (skip household, pet, personal care)
  const skipCategories = ['household', 'cleaning', 'pet', 'personal care', 'beauty',
    'health', 'medicine', 'diaper', 'baby care', 'paper', 'trash', 'laundry'];

  const foodProducts = [...productMap.values()].filter(p => {
    const cat = (p.category + ' ' + p.item_type + ' ' + (p.category_path || '')).toLowerCase();
    return !skipCategories.some(s => cat.includes(s));
  });

  console.log(`\nPhase 3: USDA nutrition enrichment for ${foodProducts.length} food products...`);

  let enriched = 0;
  let notFound = 0;

  for (let i = 0; i < foodProducts.length; i++) {
    const p = foodProducts[i];
    // Skip if already has nutrition
    if (p.calories !== null) continue;

    try {
      // Search USDA Branded Foods by product name + brand
      const query = encodeURIComponent(`${p.brand} ${p.name}`.substring(0, 100));
      const url = `https://api.nal.usda.gov/fdc/v1/foods/search?query=${query}&dataType=Branded&pageSize=3&api_key=${USDA_KEY}`;
      const resp = await fetch(url);
      if (resp.status !== 200) { notFound++; continue; }
      const data = await resp.json();

      const food = data.foods?.[0];
      if (!food) { notFound++; continue; }

      // Extract nutrients
      const getNutrient = (id) => {
        const n = food.foodNutrients?.find(n => n.nutrientId === id);
        return n?.value || 0;
      };

      p.calories = getNutrient(1008);     // Energy (kcal)
      p.fat_g = getNutrient(1004);        // Total fat
      p.carbs_g = getNutrient(1005);      // Carbohydrate
      p.protein_g = getNutrient(1003);    // Protein
      p.fiber_g = getNutrient(1079);      // Fiber
      p.sugar_g = getNutrient(2000);      // Total Sugars
      p.sodium_mg = getNutrient(1093);    // Sodium
      p.ingredients = food.ingredients || '';
      p.serving_size = food.servingSize ? `${food.servingSize}${food.servingSizeUnit || 'g'}` : '';

      enriched++;
    } catch {
      notFound++;
    }

    // Rate limit: USDA allows 1000/hour for DEMO_KEY
    if (i % 5 === 0) await sleep(200);
    if (i % 50 === 0 && i > 0) {
      process.stdout.write(`  ${enriched}/${i} enriched (${notFound} not found)\r`);
    }
  }

  console.log(`Phase 3: ${enriched} enriched, ${notFound} not found`);
}

// ── PHASE 4: Build Final Catalog ───────────────────────────────────────
function buildCatalog(productMap) {
  const products = [...productMap.values()];
  console.log(`\nPhase 4: Building final catalog...`);

  // Stats
  const withPrice = products.filter(p => p.price_cents > 0);
  const withUpc = products.filter(p => p.upc);
  const withNutrition = products.filter(p => p.calories !== null);
  const withIngredients = products.filter(p => p.ingredients);
  const withImages = products.filter(p => p.images.length > 0);
  const snapProducts = products.filter(p => p.snap_eligible);
  const onSale = products.filter(p => p.on_sale);
  const brands = [...new Set(products.map(p => p.brand).filter(Boolean))];
  const categories = [...new Set(products.map(p => p.category).filter(Boolean))];

  console.log('=== TARGET GRAND PARKWAY 99 CATALOG ===');
  console.log(`Total products:    ${products.length}`);
  console.log(`With price:        ${withPrice.length} (${pct(withPrice, products)})`);
  console.log(`With UPC:          ${withUpc.length} (${pct(withUpc, products)})`);
  console.log(`With nutrition:    ${withNutrition.length} (${pct(withNutrition, products)})`);
  console.log(`With ingredients:  ${withIngredients.length} (${pct(withIngredients, products)})`);
  console.log(`With images:       ${withImages.length} (${pct(withImages, products)})`);
  console.log(`SNAP eligible:     ${snapProducts.length}`);
  console.log(`On sale:           ${onSale.length}`);
  console.log(`Unique brands:     ${brands.length}`);
  console.log(`Categories:        ${categories.length}`);
  if (withPrice.length) {
    const prices = withPrice.map(p => p.price_cents);
    console.log(`Price range:       $${(Math.min(...prices)/100).toFixed(2)} - $${(Math.max(...prices)/100).toFixed(2)}`);
  }

  // Save full catalog JSON
  fs.writeFileSync(
    path.join(DATA_DIR, 'target_gp99_catalog.json'),
    JSON.stringify(products, null, 2)
  );

  // Save CSV
  let csv = 'tcin,upc,dpci,name,brand,category,price_cents,reg_price_cents,on_sale,unit_price,snap_eligible,calories,fat_g,carbs_g,protein_g,sugar_g,sodium_mg,serving_size,rating,review_count,image,url\n';
  for (const p of products) {
    csv += [
      p.tcin, p.upc, p.dpci,
      `"${(p.name || '').replace(/"/g, '""')}"`,
      `"${(p.brand || '').replace(/"/g, '""')}"`,
      `"${p.category}"`,
      p.price_cents, p.reg_price_cents, p.on_sale, `"${p.unit_price}"`,
      p.snap_eligible, p.calories || '', p.fat_g || '', p.carbs_g || '',
      p.protein_g || '', p.sugar_g || '', p.sodium_mg || '',
      `"${p.serving_size || ''}"`, p.rating, p.review_count,
      p.image, p.url
    ].join(',') + '\n';
  }
  fs.writeFileSync(path.join(DATA_DIR, 'target_gp99_catalog.csv'), csv);

  // Save Meilisearch-ready JSON
  const meiliDocs = products.map(p => ({
    id: `target-${p.tcin}`,
    equivalence_group_id: `target-${p.tcin}`,
    name: p.name,
    brand: p.brand,
    category_path: p.category_path || p.category,
    upc: p.upc,
    snap_eligible: p.snap_eligible,
    min_price_cents: p.price_cents,
    max_price_cents: p.reg_price_cents || p.price_cents,
    on_sale_stores: p.on_sale ? ['target-2868'] : [],
    dietary_tags: p.wellness || [],
    store_breakdown: [{
      store_id: 'target-2868',
      store_name: STORE_NAME,
      chain: 'target',
      price_cents: p.price_cents,
      on_sale: p.on_sale,
      last_seen_unix: Math.floor(Date.now() / 1000),
    }],
    nutrition: p.calories !== null ? {
      calories: p.calories,
      fat_g: p.fat_g,
      carbs_g: p.carbs_g,
      protein_g: p.protein_g,
      fiber_g: p.fiber_g,
      sugar_g: p.sugar_g,
      sodium_mg: p.sodium_mg,
      serving_size: p.serving_size,
      ingredients: p.ingredients,
    } : null,
    images: p.images,
    rating: p.rating,
    review_count: p.review_count,
    url: p.url,
    last_updated_unix: Math.floor(Date.now() / 1000),
  }));
  fs.writeFileSync(
    path.join(DATA_DIR, 'target_gp99_meili.json'),
    JSON.stringify(meiliDocs, null, 2)
  );

  console.log(`\nSaved:`);
  console.log(`  ${DATA_DIR}/target_gp99_catalog.json (${products.length} products)`);
  console.log(`  ${DATA_DIR}/target_gp99_catalog.csv`);
  console.log(`  ${DATA_DIR}/target_gp99_meili.json (Meilisearch-ready)`);

  return products;
}

function pct(subset, total) {
  return `${Math.round(subset.length / total.length * 100)}%`;
}

// ── MAIN ───────────────────────────────────────────────────────────────
const start = Date.now();
console.log('================================================================');
console.log('  TARGET GRAND PARKWAY 99 — DATA PROCESSOR');
console.log('  Store 2868: ' + STORE_ADDRESS);
console.log('================================================================\n');

// Ensure output directory exists
fs.mkdirSync(DATA_DIR, { recursive: true });

const productMap = await parseWaveFiles();

if (productMap.size === 0) {
  console.log('\nNo products found in wave files!');
  console.log('Run the Tallow scraper first:');
  console.log('  cargo run --features stealth-http -- run hackthecart/infra/scripts/target_gp99_scrape.tl');
  process.exit(1);
}

await fetchPDPDetails(productMap);
await enrichNutrition(productMap);
const products = buildCatalog(productMap);

const elapsed = ((Date.now() - start) / 1000).toFixed(1);
console.log(`\nTotal time: ${elapsed}s`);
console.log('================================================================');
console.log('  Next: Run target_gp99_encrypt.tl for 5-layer encryption');
console.log('  Then: Upload target_gp99_meili.json to Meilisearch');
console.log('================================================================');
