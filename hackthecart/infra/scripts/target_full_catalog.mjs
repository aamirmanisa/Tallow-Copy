// TARGET REDSKY API — FULL CATALOG SCRAPER
// Phase 1: Discover products via search (24 per query, parallel)
// Phase 2: Fetch full details (nutrition, ingredients, UPC) for each product
// NO auth needed. Static API key.
//
// Usage:
//   node target_full_catalog.mjs              # default (medium)
//   node target_full_catalog.mjs --min        # gentle: 5 search / 3 PDP concurrent
//   node target_full_catalog.mjs --medium     # balanced: 20 search / 10 PDP concurrent
//   node target_full_catalog.mjs --max        # nuclear: 50 search / 30 PDP concurrent
//   node target_full_catalog.mjs --insane     # full blast: 100 search / 50 PDP, no delays

import fs from 'fs';

// ─── SPEED PRESETS ───
const PRESETS = {
  min:    { searchBatch:  5, pdpBatch:  3, searchDelay: 1000, pdpDelay: 500, searchThrottle: 200, label: 'MIN — gentle (5/3 concurrent, ~45 min)' },
  medium: { searchBatch: 20, pdpBatch: 20, searchDelay:  500, pdpDelay: 200, searchThrottle: 100, label: 'MEDIUM — balanced (20/20 concurrent, ~10 min)' },
  max:    { searchBatch: 50, pdpBatch: 80, searchDelay:  200, pdpDelay: 100, searchThrottle:  50, label: 'MAX — aggressive (50/80 concurrent, ~4 min)' },
  insane: { searchBatch:100, pdpBatch:200, searchDelay:    0, pdpDelay:   0, searchThrottle:   0, label: 'INSANE — full blast (100/200 concurrent, ~2 min)' },
};

const presetArg = process.argv.find(a => a.startsWith('--'))?.replace('--', '') || 'medium';
const SPEED = PRESETS[presetArg] || PRESETS.medium;
console.log(`Speed preset: ${SPEED.label}\n`);

function mem() { return (process.memoryUsage().rss / 1024 / 1024).toFixed(0) + 'MB'; }

const KEY = 'ff457966e64d5e877fdbad070f276d18ecec4a01';
const STORE = '2868'; // Grand Parkway 99, Richmond TX
const UA = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36';
const H = { 'Accept': 'application/json', 'User-Agent': UA };

function vid() { return Math.random().toString(16).slice(2).padEnd(32, '0'); }

async function search(keyword, offset = 0) {
  const url = `https://redsky.target.com/redsky_aggregations/v1/web/plp_search_v2?key=${KEY}&channel=WEB&keyword=${encodeURIComponent(keyword)}&count=28&offset=${offset}&store_id=${STORE}&pricing_store_id=${STORE}&page=%2Fs%2F${encodeURIComponent(keyword)}&default_purchasability_filter=true&visitor_id=${vid()}`;
  const resp = await fetch(url, { headers: H });
  if (resp.status !== 200) return [];
  const data = await resp.json();
  return data?.data?.search?.products || [];
}

async function getDetail(tcin) {
  const url = `https://redsky.target.com/redsky_aggregations/v1/web/pdp_client_v1?key=${KEY}&tcin=${tcin}&store_id=${STORE}&pricing_store_id=${STORE}&channel=WEB&visitor_id=${vid()}`;
  const resp = await fetch(url, { headers: H });
  if (resp.status !== 200) return null;
  return resp.json();
}

const start = Date.now();
console.log('=== TARGET FULL CATALOG SCRAPER ===\n');

// PHASE 1: Discover all product TCINs via massive parallel search
const searchTerms = [
  // Letters
  ...'abcdefghijklmnopqrstuvwxyz'.split(''),
  // 2-letter combos (most productive)
  ...(function() {
    const terms = [];
    const letters = 'abcdefghijklmnopqrstuvwxyz';
    for (const a of letters) for (const b of letters) terms.push(a + b);
    return terms;
  })(),
  // Grocery
  'milk', 'cheese', 'yogurt', 'butter', 'cream', 'eggs', 'sour cream',
  'chicken', 'beef', 'pork', 'turkey', 'bacon', 'sausage', 'ham', 'steak',
  'shrimp', 'salmon', 'fish', 'tuna',
  'apple', 'banana', 'orange', 'strawberry', 'avocado', 'tomato', 'potato',
  'onion', 'lettuce', 'broccoli', 'carrots', 'celery', 'cucumber', 'spinach',
  'bread', 'tortilla', 'rolls', 'bagels', 'muffins',
  'rice', 'pasta', 'cereal', 'oatmeal', 'flour', 'sugar', 'oil',
  'beans', 'soup', 'sauce', 'salsa', 'ketchup', 'mustard', 'mayo',
  'peanut butter', 'honey', 'jelly',
  'chips', 'crackers', 'cookies', 'candy', 'chocolate', 'nuts', 'popcorn',
  'water', 'soda', 'juice', 'coffee', 'tea', 'energy drink',
  'beer', 'wine', 'vodka', 'whiskey', 'tequila',
  'frozen pizza', 'ice cream', 'frozen meals', 'frozen vegetables',
  'baby food', 'diapers', 'formula', 'baby wipes',
  'shampoo', 'conditioner', 'body wash', 'soap', 'toothpaste', 'deodorant',
  'paper towels', 'toilet paper', 'trash bags', 'laundry detergent', 'dish soap',
  'dog food', 'cat food', 'cat litter',
  'vitamins', 'pain relief', 'allergy medicine',
  'organic', 'gluten free', 'vegan', 'keto',
  // Target brands
  'good & gather', 'market pantry', 'favorite day', 'up & up', 'kindfull',
  // National brands
  'coca-cola', 'pepsi', 'doritos', 'oreo', 'tide', 'bounty', 'charmin',
  'cheerios', 'kraft', 'heinz', 'oscar mayer', 'tyson', 'nestle',
];

console.log(`Phase 1: ${searchTerms.length} search terms...`);
const productMap = new Map();
const searchStart = Date.now();

// Fire SPEED.searchBatch at a time, with multi-page pagination (offset 0, 28, 56, 84)
const OFFSETS = [0, 28, 56, 84]; // 4 pages × 28 = 112 products per term max

function addProducts(prods) {
  prods.forEach(p => {
    if (p.tcin && !productMap.has(p.tcin)) {
      productMap.set(p.tcin, {
        tcin: p.tcin,
        name: p.item?.product_description?.title || '',
        brand: p.item?.primary_brand?.name || '',
        price: p.price?.current_retail || p.price?.reg_retail || 0,
        regPrice: p.price?.reg_retail || 0,
        unitPrice: p.price?.formatted_unit_price || '',
        image: p.item?.enrichment?.images?.primary_image_url || '',
        snap: p.item?.compliance?.is_snap_eligible || p.item?.eligibility_rules?.snap?.is_active || false,
        category: p.item?.product_classification?.product_type_name || '',
        wellness: (p.item?.wellness_merchandise_attributes || []).map(w => w.value_name || '').filter(Boolean),
      });
    }
  });
}

for (let i = 0; i < searchTerms.length; i += SPEED.searchBatch) {
  const batch = searchTerms.slice(i, i + SPEED.searchBatch);
  // Page 1 (offset 0) for all terms in batch
  const results = await Promise.all(batch.map(t => search(t, 0).catch(() => [])));
  results.forEach(prods => addProducts(prods));

  // Pages 2-4 for terms that returned a full page (28 results)
  const fullTerms = batch.filter((t, idx) => results[idx]?.length >= 28);
  if (fullTerms.length > 0) {
    for (const offset of OFFSETS.slice(1)) {
      const moreResults = await Promise.all(fullTerms.map(t => search(t, offset).catch(() => [])));
      moreResults.forEach(prods => addProducts(prods));
    }
  }

  const progress = Math.min(i + SPEED.searchBatch, searchTerms.length);
  const elapsed = ((Date.now() - searchStart) / 1000).toFixed(0);
  process.stdout.write(`  ${progress}/${searchTerms.length} | Products: ${productMap.size} | ${elapsed}s | RAM: ${mem()}\r`);
  if (SPEED.searchDelay > 0 && i % (SPEED.searchBatch * 10) === 0 && i > 0) await new Promise(r => setTimeout(r, SPEED.searchDelay));
  if (SPEED.searchThrottle > 0) await new Promise(r => setTimeout(r, SPEED.searchThrottle));
}

console.log(`\nPhase 1 done: ${productMap.size} products in ${((Date.now()-searchStart)/1000).toFixed(1)}s\n`);

// PHASE 2: Get full details (nutrition, ingredients, UPC) — 10 concurrent
const allTcins = [...productMap.keys()];
console.log(`Phase 2: Fetching details for ${allTcins.length} products (${SPEED.pdpBatch} concurrent)...`);
const detailStart = Date.now();

const fullProducts = [];
let errors = 0;

for (let i = 0; i < allTcins.length; i += SPEED.pdpBatch) {
  const batch = allTcins.slice(i, i + SPEED.pdpBatch);
  const results = await Promise.all(batch.map(tcin => getDetail(tcin).catch(() => null)));

  for (const result of results) {
    if (!result) { errors++; continue; }
    const prod = result?.data?.product;
    if (!prod) { errors++; continue; }

    // Try children first (variation products), then fall back to parent
    const child = prod.children?.[0] || prod;
    const searchData = productMap.get(prod.tcin || child.tcin);

    // Nutrition is at: children[].item.enrichment.nutrition_facts
    const nf = child.item?.enrichment?.nutrition_facts || prod.item?.enrichment?.nutrition_facts;
    const servingList = nf?.value_prepared_list || [];
    const serving0 = servingList[0] || {};
    const nutrientArr = serving0.nutrients || [];

    // Build structured nutrition from the nutrients array
    const getN = (name) => { const n = nutrientArr.find(x => x.name === name); return n?.quantity ?? null; };

    const nutrition = nutrientArr.length > 0 ? {
      calories: getN('Calories'),
      total_fat_g: getN('Total Fat'),
      saturated_fat_g: getN('Saturated Fat'),
      trans_fat_g: getN('Trans Fat'),
      cholesterol_mg: getN('Cholesterol'),
      sodium_mg: getN('Sodium'),
      total_carbs_g: getN('Total Carbohydrate'),
      dietary_fiber_g: getN('Dietary Fiber'),
      total_sugars_g: getN('Sugars'),
      added_sugars_g: getN('Added Sugars'),
      protein_g: getN('Protein'),
      vitamin_d_mcg: getN('Vitamin D'),
      calcium_mg: getN('Calcium'),
      iron_mg: getN('Iron'),
      potassium_mg: getN('Potassium'),
      serving_size: serving0.serving_size ? `${serving0.serving_size} ${serving0.serving_size_unit_of_measurement || ''}`.trim() : '',
      servings_per_container: serving0.servings_per_container || null,
    } : null;

    // Ingredients from nutrition_facts.ingredients (NOT from enrichment.ingredients)
    const ingredients = nf?.ingredients || '';

    // Allergens from nutrition_facts.warning ("CONTAINS: WHEAT, MILK.")
    const allergenWarning = nf?.warning || '';
    const allergens = allergenWarning
      .replace(/^CONTAINS:\s*/i, '').replace(/\.$/, '')
      .split(/,\s*/).map(a => a.trim()).filter(Boolean);

    // Brand: search data, PDP primary_brand, or child primary_brand
    const brand = searchData?.brand || prod.item?.primary_brand?.name || child.item?.primary_brand?.name || '';

    // Wellness attributes (dietary tags like Gluten Free, Organic, Non-GMO)
    const wellness = (prod.item?.wellness_merchandise_attributes || child.item?.wellness_merchandise_attributes || [])
      .map(w => w.value_name || w.wellness_attribute_name || '').filter(Boolean);

    // Category from PDP breadcrumbs or classification
    const breadcrumbs = prod.category?.breadcrumbs || [];
    const categoryPath = breadcrumbs.map(b => b.name).filter(n => n !== 'target').join(' > ');
    const classification = prod.item?.product_classification?.product_type_name
      || child.item?.product_classification?.product_type_name || searchData?.category || '';

    // SNAP from PDP compliance or search
    const snap = prod.item?.compliance?.is_snap_eligible || child.item?.compliance?.is_snap_eligible || searchData?.snap || false;

    // Bullet descriptions for extra info
    const bullets = (prod.item?.product_description?.bullet_descriptions || child.item?.product_description?.bullet_descriptions || []);
    // Extract dietary info from bullet descriptions
    const dietaryBullet = bullets.find(b => /Dietary Needs/i.test(b)) || '';
    const featuresBullet = bullets.find(b => /Features/i.test(b)) || '';

    // Size/weight from bullet descriptions or name
    const weightBullet = bullets.find(b => /Net weight/i.test(b)) || '';
    const sizeFromBullet = weightBullet.replace(/<[^>]+>/g, '').replace(/Net weight:\s*/i, '').trim();

    // Rating
    const rating = prod.ratings_and_reviews?.statistics?.rating?.average || null;
    const reviewCount = prod.ratings_and_reviews?.statistics?.rating?.count || 0;

    fullProducts.push({
      tcin: prod.tcin,
      name: searchData?.name || prod.item?.product_description?.title || child.item?.product_description?.title || '',
      brand,
      upc: child.item?.primary_barcode || '',
      dpci: child.item?.dpci || prod.item?.dpci || '',
      category: classification,
      category_path: categoryPath,
      price: searchData?.price || 0,
      regPrice: searchData?.regPrice || 0,
      unitPrice: searchData?.unitPrice || '',
      image: searchData?.image || prod.item?.enrichment?.images?.primary_image_url || '',
      snap,
      nutrition,
      ingredients,
      allergens,
      allergenWarning,
      wellness,
      dietaryBullet: dietaryBullet.replace(/<[^>]+>/g, ''),
      featuresBullet: featuresBullet.replace(/<[^>]+>/g, ''),
      size: sizeFromBullet || '',
      rating,
      reviewCount,
      description: (prod.item?.product_description?.downstream_description || '').substring(0, 1000),
      images: [
        prod.item?.enrichment?.images?.primary_image_url,
        ...(prod.item?.enrichment?.images?.alternate_image_urls || []),
      ].filter(Boolean),
    });
  }

  if (i % (SPEED.pdpBatch * 5) === 0 && i > 0) {
    const elapsed = ((Date.now() - detailStart) / 1000).toFixed(0);
    const rate = (fullProducts.length / (elapsed || 1)).toFixed(1);
    const eta = ((allTcins.length - i) / (rate || 1)).toFixed(0);
    process.stdout.write(`  ${fullProducts.length}/${allTcins.length} | ${elapsed}s | ${rate}/s | ETA ${eta}s | RAM: ${mem()}\r`);
  }
  if (SPEED.pdpDelay > 0 && i % (SPEED.pdpBatch * 20) === 0 && i > 0) await new Promise(r => setTimeout(r, SPEED.pdpDelay));
}

console.log(`\nPhase 2 done: ${fullProducts.length} in ${((Date.now()-detailStart)/1000).toFixed(1)}s (${errors} errors)\n`);

// SAVE
fs.mkdirSync('hackthecart/infra/scripts/target_data', { recursive: true });
fs.writeFileSync('hackthecart/infra/scripts/target_data/target_full_catalog.json', JSON.stringify(fullProducts, null, 2));

let csv = 'tcin,upc,name,brand,category,price,reg_price,unit_price,calories,serving_size,snap,ingredients,wellness,image\n';
fullProducts.forEach(p => {
  csv += [p.tcin, p.upc, `"${(p.name||'').replace(/"/g,'""')}"`, `"${(p.brand||'').replace(/"/g,'""')}"`,
    `"${p.category}"`, p.price, p.regPrice, `"${p.unitPrice}"`, p.calories, `"${p.servingSize}"`, p.snap,
    `"${(p.ingredients||'').replace(/"/g,'""').substring(0,500)}"`, `"${p.wellness.join('; ')}"`, p.image,
  ].join(',') + '\n';
});
fs.writeFileSync('hackthecart/infra/scripts/target_data/target_full_catalog.csv', csv);

// STATS
const withNutr = fullProducts.filter(p => p.nutrition).length;
const withIngr = fullProducts.filter(p => p.ingredients).length;
const withAllergens = fullProducts.filter(p => p.allergens?.length > 0).length;
const withUpc = fullProducts.filter(p => p.upc).length;
const snapCount = fullProducts.filter(p => p.snap).length;
const brands = [...new Set(fullProducts.map(p => p.brand).filter(Boolean))];
const prices = fullProducts.filter(p => p.price > 0).map(p => p.price);

console.log('=== TARGET STATS ===');
console.log(`Total products: ${fullProducts.length}`);
console.log(`With nutrition: ${withNutr} (${Math.round(withNutr/fullProducts.length*100)}%)`);
console.log(`With ingredients: ${withIngr} (${Math.round(withIngr/fullProducts.length*100)}%)`);
console.log(`With allergens: ${withAllergens} (${Math.round(withAllergens/fullProducts.length*100)}%)`);
console.log(`With UPC: ${withUpc} (${Math.round(withUpc/fullProducts.length*100)}%)`);
console.log(`SNAP eligible: ${snapCount}`);
console.log(`Brands: ${brands.length}`);
if (prices.length) console.log(`Prices: $${Math.min(...prices).toFixed(2)} - $${Math.max(...prices).toFixed(2)} (avg $${(prices.reduce((a,b)=>a+b,0)/prices.length).toFixed(2)})`);
console.log(`\nTotal time: ${((Date.now()-start)/1000).toFixed(1)}s`);
console.log(`=== SAVED ${fullProducts.length} TARGET PRODUCTS ===`);
