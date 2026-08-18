// TARGET GRAND PARKWAY 99 — ULTIMATE CATALOG SCRAPER
// Store 2868: 10241 W Grand Pkwy S, Richmond, TX 77407
// 2-Layer IP Rotation: CF Workers (Layer 1) + rotating fingerprints (Layer 2)
// Strategy: Keyword search (paginated) → PDP detail (nutrition+UPC+ingredients) → CSV

import fs from 'fs';

const KEY = 'ff457966e64d5e877fdbad070f276d18ecec4a01';
const STORE = '2868';
const DATA_DIR = 'hackthecart/infra/scripts/target_data/gp99';
const CONCURRENT = 15;
const CF_WORKER = process.env.CF_WORKER_URL || '';
const sleep = ms => new Promise(r => setTimeout(r, ms));
function vid() { return Math.random().toString(16).slice(2).padEnd(32, '0'); }

// Layer 2: Rotating User-Agent fingerprints
const UAS = [
  'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36',
  'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36',
  'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/135.0.0.0 Safari/537.36',
  'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36',
  'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/135.0.0.0 Safari/537.36',
];
let uaIdx = 0;
function rotateUA() { return UAS[uaIdx++ % UAS.length]; }

function decodeEntities(s) {
  return (s || '').replace(/&#(\d+);/g, (_, c) => String.fromCharCode(+c))
    .replace(/&amp;/g, '&').replace(/&lt;/g, '<').replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"').replace(/&#8482;/g, '\u2122').replace(/&#160;/g, ' ');
}

async function smartFetch(url) {
  try {
    const finalUrl = CF_WORKER ? `${CF_WORKER}?url=${encodeURIComponent(url)}` : url;
    const resp = await fetch(finalUrl, {
      headers: { 'Accept': 'application/json', 'User-Agent': rotateUA() },
      signal: AbortSignal.timeout(20000),
    });
    if (!resp.ok) return null;
    const data = await resp.json();
    if (CF_WORKER && data.body) { try { return JSON.parse(data.body); } catch { return null; } }
    return data;
  } catch { return null; }
}

// 370+ search terms for maximum coverage
const SEARCH_TERMS = [
  ...'abcdefghijklmnopqrstuvwxyz'.split(''),
  'ab','ac','al','am','an','ap','ar','av','ba','be','bi','bl','bo','br','bu',
  'ca','ce','ch','ci','cl','co','cr','cu','da','de','di','do','dr',
  'eg','en','fa','fi','fl','fo','fr','fu','ga','gl','go','gr','gu',
  'ha','he','hi','ho','hu','ic','in','ja','je','ju','ke','ki','ko',
  'la','le','li','lo','lu','ma','me','mi','mo','mu','na','ne','no','nu',
  'oa','ol','on','or','pa','pe','pi','pl','po','pr','pu',
  'ra','re','ri','ro','ru','sa','sc','se','sh','si','sk','sl','sm','sn','so','sp','sq','st','su','sw',
  'ta','te','th','ti','to','tr','tu','un','va','ve','vi','wa','wh','wi','yo','ze',
  'milk','cheese','yogurt','butter','cream','eggs','sour cream','cream cheese',
  'chicken','beef','pork','turkey','bacon','sausage','ham','steak','ground beef',
  'shrimp','salmon','fish','tuna','tilapia',
  'apple','banana','orange','strawberry','avocado','tomato','potato','onion',
  'lettuce','broccoli','carrots','celery','cucumber','spinach','grapes','corn',
  'bread','tortilla','rolls','bagels','rice','pasta','cereal','oatmeal','flour','sugar','oil',
  'beans','soup','sauce','salsa','ketchup','mustard','mayo','honey','jelly',
  'peanut butter','broth','hot sauce','soy sauce','bbq sauce',
  'chips','crackers','cookies','candy','chocolate','nuts','popcorn','pretzels',
  'granola bar','protein bar','trail mix','jerky',
  'water','soda','juice','coffee','tea','energy drink','sparkling water',
  'beer','wine','vodka','whiskey','tequila','hard seltzer',
  'frozen pizza','ice cream','frozen meals','frozen vegetables','waffles',
  'baby food','diapers','formula','shampoo','toothpaste','deodorant','lotion',
  'paper towels','toilet paper','trash bags','laundry detergent','dish soap',
  'dog food','cat food','cat litter','vitamins','pain relief','allergy medicine',
  'good gather','market pantry','favorite day','up up',
  'organic','gluten free','vegan','keto','plant based',
  'kraft','heinz','tyson','nestle','cheerios','tide','bounty','charmin',
  'coca cola','pepsi','doritos','oreo','gatorade',
  'ranch','salad dressing','olive oil','vinegar','syrup','jam',
  'cottage cheese','parmesan','mozzarella','cheddar','almond milk','oat milk',
  'protein shake','kombucha','lemonade','iced tea',
  'taco seasoning','garlic powder','cinnamon','cumin',
  'cake mix','brownie mix','frosting','chocolate chips','vanilla extract',
  'napkins','aluminum foil','ziploc','sunscreen','mouthwash',
  'protein powder','tylenol','advil','tums',
  'deli meat','hummus','guacamole','pizza','burrito','ramen','mac cheese',
  'orange juice','apple juice','ipa','lager','champagne','red wine','white wine',
];

// ── PHASE 1: Keyword Discovery with pagination ─────────────────────────
async function discoverProducts() {
  console.log(`\n=== PHASE 1: DISCOVER ALL PRODUCTS ===`);
  console.log(`Terms: ${SEARCH_TERMS.length} | Concurrent: ${CONCURRENT}\n`);

  const productMap = new Map();
  let reqs = 0, errors = 0;

  for (let i = 0; i < SEARCH_TERMS.length; i += CONCURRENT) {
    const batch = SEARCH_TERMS.slice(i, i + CONCURRENT);
    const results = await Promise.all(batch.map(term => {
      const url = `https://redsky.target.com/redsky_aggregations/v1/web/plp_search_v2?key=${KEY}&channel=WEB&keyword=${encodeURIComponent(term)}&count=24&offset=0&store_id=${STORE}&pricing_store_id=${STORE}&page=%2Fs%2F${encodeURIComponent(term)}&default_purchasability_filter=true&visitor_id=${vid()}`;
      reqs++;
      return smartFetch(url).then(d => ({ term, data: d }));
    }));

    // Pagination queue for terms with >24 results
    const paginateQueue = [];

    for (const { term, data } of results) {
      if (!data) { errors++; continue; }
      const products = data?.data?.search?.products || [];
      for (const p of products) {
        if (!p?.tcin || productMap.has(p.tcin)) continue;
        productMap.set(p.tcin, extractProduct(p));
      }
      const total = data?.data?.search?.search_response?.metadata?.total_results || 0;
      if (total > 24) {
        for (let pg = 1; pg < Math.min(Math.ceil(total / 24), 8); pg++) {
          paginateQueue.push({ term, offset: pg * 24 });
        }
      }
    }

    // Fetch extra pages (3 at a time to not overwhelm)
    for (let pi = 0; pi < paginateQueue.length; pi += 3) {
      const pgBatch = paginateQueue.slice(pi, pi + 3);
      const pgResults = await Promise.all(pgBatch.map(({ term, offset }) => {
        reqs++;
        return smartFetch(`https://redsky.target.com/redsky_aggregations/v1/web/plp_search_v2?key=${KEY}&channel=WEB&keyword=${encodeURIComponent(term)}&count=24&offset=${offset}&store_id=${STORE}&pricing_store_id=${STORE}&page=%2Fs%2F${encodeURIComponent(term)}&default_purchasability_filter=true&visitor_id=${vid()}`);
      }));
      for (const d of pgResults) {
        if (!d) continue;
        for (const p of (d?.data?.search?.products || [])) {
          if (!p?.tcin || productMap.has(p.tcin)) continue;
          productMap.set(p.tcin, extractProduct(p));
        }
      }
    }

    process.stdout.write(`  [${Math.min(i+CONCURRENT, SEARCH_TERMS.length)}/${SEARCH_TERMS.length}] Products: ${productMap.size} | Reqs: ${reqs} | Err: ${errors}\r`);
    if (i % 60 === 0 && i > 0) await sleep(100);
  }

  console.log(`\nPhase 1: ${productMap.size} unique products (${reqs} requests, ${errors} errors)`);
  fs.writeFileSync(`${DATA_DIR}/phase1_products.json`, JSON.stringify([...productMap.values()].slice(0, 5), null, 2));
  return productMap;
}

function extractProduct(p) {
  return {
    tcin: p.tcin, dpci: p.item?.dpci || '',
    name: decodeEntities(p.item?.product_description?.title),
    brand: p.item?.product_brand?.brand || '',
    price_cents: Math.round((p.price?.current_retail || p.price?.reg_retail || 0) * 100),
    reg_price_cents: Math.round((p.price?.reg_retail || 0) * 100),
    on_sale: (p.price?.current_retail || 0) < (p.price?.reg_retail || 0),
    unit_price: p.price?.unit_price?.price || '',
    image: p.item?.enrichment?.images?.primary_image_url || '',
    images: [p.item?.enrichment?.images?.primary_image_url, ...(p.item?.enrichment?.images?.alternate_image_urls || [])].filter(Boolean),
    snap_eligible: p.item?.eligibility_rules?.snap?.is_snap_eligible || false,
    category: p.item?.product_classification?.product_type_name || '',
    rating: p.ratings_and_reviews?.statistics?.rating?.average || 0,
    review_count: p.ratings_and_reviews?.statistics?.rating?.count || 0,
    url: p.item?.enrichment?.buy_url || `https://www.target.com/p/-/A-${p.tcin}`,
    upc: '', calories: null, fat_g: null, carbs_g: null, protein_g: null,
    fiber_g: null, sugar_g: null, sodium_mg: null, ingredients: '',
    serving_size: '', wellness: [], category_path: '',
  };
}

// ── PHASE 2: PDP Details (UPC + Nutrition + Ingredients) ───────────────
async function fetchDetails(productMap) {
  const tcins = [...productMap.keys()];
  console.log(`\n=== PHASE 2: PDP DETAILS (UPC + Nutrition + Ingredients) ===`);
  console.log(`Products: ${tcins.length} | Concurrent: ${CONCURRENT}\n`);

  let enriched = 0, withNutrition = 0, withUpc = 0, errors = 0;

  for (let i = 0; i < tcins.length; i += CONCURRENT) {
    const batch = tcins.slice(i, i + CONCURRENT);
    const results = await Promise.all(batch.map(tcin =>
      smartFetch(`https://redsky.target.com/redsky_aggregations/v1/web/pdp_client_v1?key=${KEY}&tcin=${tcin}&store_id=${STORE}&pricing_store_id=${STORE}&has_pricing_store_id=true&channel=WEB&visitor_id=${vid()}`)
    ));

    for (const result of results) {
      if (!result?.data?.product) { errors++; continue; }
      const prod = result.data.product;
      const child = prod.children?.[0] || prod;
      const p = productMap.get(prod.tcin);
      if (!p) continue;

      if (child.item?.primary_barcode) { p.upc = child.item.primary_barcode; withUpc++; }
      if (prod.item?.category?.breadcrumbs) p.category_path = prod.item.category.breadcrumbs.map(b => b.name).join(' > ');
      p.wellness = (prod.item?.wellness_attributes || []).map(w => w.wellness_attribute_name);

      const nf = child.item?.enrichment?.nutrition_facts;
      if (nf) {
        p.ingredients = nf.ingredients || '';
        p.serving_size = nf.serving_size || '';
        for (const n of (nf.value_prepared_list?.[0]?.nutrients || nf.value_prepared_list || [])) {
          const nm = (n.name || '').toLowerCase(), qty = n.quantity || 0;
          if (nm === 'calories') p.calories = qty;
          else if (nm === 'total fat') p.fat_g = qty;
          else if (nm === 'total carbohydrate') p.carbs_g = qty;
          else if (nm === 'protein') p.protein_g = qty;
          else if (nm === 'dietary fiber') p.fiber_g = qty;
          else if (nm.includes('sugar') && !nm.includes('added')) p.sugar_g = qty;
          else if (nm === 'sodium') p.sodium_mg = qty;
        }
        if (p.calories !== null) withNutrition++;
      }
      enriched++;
    }

    if (i % (CONCURRENT * 5) === 0)
      process.stdout.write(`  ${enriched}/${tcins.length} | UPC: ${withUpc} | Nutrition: ${withNutrition} | Err: ${errors}\r`);
    if (i % 300 === 0 && i > 0) await sleep(100);
  }

  console.log(`\nPhase 2: ${enriched} enriched | UPC: ${withUpc} | Nutrition: ${withNutrition} | Errors: ${errors}`);
}

// ── PHASE 3: Generate CSV + JSON ───────────────────────────────────────
function generateOutput(productMap) {
  const products = [...productMap.values()].filter(p => p.price_cents > 0);
  const stats = {
    total: products.length,
    upc: products.filter(p => p.upc).length,
    nutrition: products.filter(p => p.calories !== null).length,
    ingredients: products.filter(p => p.ingredients).length,
    snap: products.filter(p => p.snap_eligible).length,
    sale: products.filter(p => p.on_sale).length,
    brands: [...new Set(products.map(p => p.brand).filter(Boolean))].length,
  };

  console.log(`\n╔══════════════════════════════════════════════╗`);
  console.log(`║  TARGET GRAND PARKWAY 99 — FINAL CATALOG     ║`);
  console.log(`╠══════════════════════════════════════════════╣`);
  console.log(`║  Total:       ${String(stats.total).padStart(6)}                        ║`);
  console.log(`║  UPC:         ${String(stats.upc).padStart(6)}                        ║`);
  console.log(`║  Nutrition:   ${String(stats.nutrition).padStart(6)}                        ║`);
  console.log(`║  Ingredients: ${String(stats.ingredients).padStart(6)}                        ║`);
  console.log(`║  SNAP:        ${String(stats.snap).padStart(6)}                        ║`);
  console.log(`║  On sale:     ${String(stats.sale).padStart(6)}                        ║`);
  console.log(`║  Brands:      ${String(stats.brands).padStart(6)}                        ║`);
  console.log(`╚══════════════════════════════════════════════╝`);

  fs.writeFileSync(`${DATA_DIR}/target_gp99_catalog.json`, JSON.stringify(products, null, 2));

  const esc = s => `"${(s || '').replace(/"/g, '""').replace(/\n/g, ' ').substring(0, 500)}"`;
  let csv = 'tcin,upc,dpci,name,brand,category,category_path,price_cents,reg_price_cents,on_sale,unit_price,snap_eligible,calories,fat_g,carbs_g,protein_g,fiber_g,sugar_g,sodium_mg,serving_size,rating,review_count,image,ingredients,wellness,url\n';
  for (const p of products) {
    csv += [p.tcin, p.upc, p.dpci, esc(p.name), esc(p.brand), esc(p.category), esc(p.category_path),
      p.price_cents, p.reg_price_cents, p.on_sale, esc(p.unit_price), p.snap_eligible,
      p.calories ?? '', p.fat_g ?? '', p.carbs_g ?? '', p.protein_g ?? '',
      p.fiber_g ?? '', p.sugar_g ?? '', p.sodium_mg ?? '', esc(p.serving_size),
      p.rating, p.review_count, p.image, esc(p.ingredients), esc((p.wellness || []).join('; ')), p.url
    ].join(',') + '\n';
  }
  fs.writeFileSync(`${DATA_DIR}/target_gp99_catalog.csv`, csv);
  console.log(`Saved: ${DATA_DIR}/target_gp99_catalog.json + .csv`);
  return products;
}

// ── MAIN ───────────────────────────────────────────────────────────────
const start = Date.now();
console.log('╔══════════════════════════════════════════════════════════╗');
console.log('║  TARGET GRAND PARKWAY 99 — ULTIMATE CATALOG SCRAPER     ║');
console.log('║  Store 2868: 10241 W Grand Pkwy S, Richmond, TX 77407   ║');
console.log('║  2-Layer IP: ' + (CF_WORKER ? 'CF Workers + ' : '') + 'Rotating fingerprints              ║');
console.log('╚══════════════════════════════════════════════════════════╝');

fs.mkdirSync(DATA_DIR, { recursive: true });
const productMap = await discoverProducts();
if (productMap.size > 0) {
  await fetchDetails(productMap);
  generateOutput(productMap);
}
console.log(`\nTotal: ${productMap.size} products in ${((Date.now()-start)/1000).toFixed(1)}s`);
