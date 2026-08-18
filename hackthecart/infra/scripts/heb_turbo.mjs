// H-E-B TURBO SCRAPER — Category browsing + batch-350 GraphQL
// Gets 51K+ products in ~2 minutes
//
// Usage:
//   node heb_turbo.mjs              # default (medium)
//   node heb_turbo.mjs --max        # fast
//   node heb_turbo.mjs --insane     # full blast

import fs from 'fs';

function mem() { return (process.memoryUsage().rss / 1024 / 1024).toFixed(0) + 'MB'; }

const PRESETS = {
  min:    { catBatch:  3, detailBatch: 100, label: 'MIN — 3 cat + 100 detail batch' },
  medium: { catBatch:  8, detailBatch: 200, label: 'MEDIUM — 8 cat + 200 detail batch' },
  max:    { catBatch: 15, detailBatch: 300, label: 'MAX — 15 cat + 300 detail batch' },
  insane: { catBatch: 25, detailBatch: 350, label: 'INSANE — 25 cat + 350 detail batch' },
};
const presetArg = process.argv.find(a => a.startsWith('--'))?.replace('--', '') || 'medium';
const SPEED = PRESETS[presetArg] || PRESETS.medium;

const API = 'https://api-edge.heb-ecom-api.hebdigital-prd.com/graphql';
const H = {
  'content-type': 'application/json',
  'user-agent': 'MyHEB/5.9.0.60733 (iOS 18.7.2; iPhone16,2) CFNetwork/1.0 Darwin/24.6.0',
};
const STORE = 744;
const SEARCH_HASH = 'a723225732e31edad1e7ab28f26177b57e7257c7f457b714d77951f56c85e63e';
const DETAIL_HASH = '33606eddd452a659bdca241515df51d516ac5ec2d3904a147701f804b3e39bc3';

// ─── ALL H-E-B CATEGORIES + SUBCATEGORIES ───
const CATEGORIES = [
  // Top-level → subcategories for full coverage
  'Dairy & eggs', 'Fruit & vegetables', 'Meat & seafood', 'Bakery & bread',
  'Pantry', 'Snacks & candy', 'Beverages', 'Frozen food',
  'Deli & prepared food', 'Health & beauty', 'Baby', 'Pet',
  'Everyday essentials',
  // Subcategories for large departments
  'Milk', 'Cheese', 'Yogurt', 'Butter & margarine', 'Eggs',
  'Cream cheese', 'Sour cream', 'Cottage cheese', 'Coffee creamer',
  'Fresh fruit', 'Fresh vegetables', 'Organic produce', 'Salad', 'Herbs',
  'Chicken', 'Beef', 'Pork', 'Ground meat', 'Sausage', 'Bacon', 'Turkey',
  'Seafood', 'Lunch meat', 'Hot dogs',
  'Bread', 'Tortillas', 'Rolls & buns', 'Bagels & muffins',
  'Canned goods', 'Pasta & rice', 'Baking', 'Cooking oils', 'Spices',
  'Soup & broth', 'Sauces & marinades', 'Condiments', 'Dressing',
  'Chips', 'Crackers', 'Cookies', 'Candy', 'Nuts & trail mix', 'Jerky',
  'Water', 'Soda & pop', 'Juice', 'Coffee', 'Tea', 'Energy drinks', 'Sports drinks',
  'Beer', 'Wine', 'Spirits', 'Hard seltzer',
  'Frozen meals', 'Ice cream', 'Frozen pizza', 'Frozen vegetables',
  'Frozen fruit', 'Frozen breakfast', 'Frozen chicken', 'Frozen seafood',
  'Vitamins', 'Pain relief', 'Digestive health', 'First aid',
  'Shampoo', 'Body wash', 'Deodorant', 'Toothpaste', 'Skin care',
  'Diapers', 'Baby food', 'Baby formula', 'Baby wipes',
  'Dog food', 'Cat food', 'Cat litter', 'Dog treats',
  'Paper towels', 'Toilet paper', 'Trash bags', 'Laundry', 'Dish soap',
  'Cleaning supplies', 'Aluminum foil', 'Plastic wrap',
  // H-E-B brands
  'H-E-B', 'Hill Country Fare', 'Central Market', 'Mi Tienda',
  // Dietary
  'organic', 'gluten free', 'vegan', 'keto', 'sugar free',
  // Additional search terms for edge coverage
  ...'abcdefghijklmnopqrstuvwxyz'.split('').map(c => c + c + c),
];

function extractProducts(data) {
  const products = [];
  const layout = data?.data?.productSearchPageV2?.layout;
  if (!layout?.visualComponents) return products;
  for (const comp of layout.visualComponents) {
    if (comp.__typename === 'SearchGridV2' && comp.items) {
      for (const item of comp.items) {
        if (item.__typename === 'Product' && item.productId) products.push(item);
      }
    }
  }
  return products;
}

async function searchPage(query, pageSize = 100) {
  const body = {
    operationName: 'ProductSearchPageV2',
    variables: {
      isAuthenticated: false,
      params: { doNotSuggestPhrase: false, pageSize, query, shoppingContext: 'CURBSIDE_PICKUP', storeId: STORE },
      searchMode: 'MAIN_SEARCH', searchPageLayout: 'MOBILE_SEARCH_PAGE_LAYOUT',
      shoppingContext: 'CURBSIDE_PICKUP', storeId: STORE, storeIdID: String(STORE), storeIdString: String(STORE),
    },
    extensions: { persistedQuery: { version: 1, sha256Hash: SEARCH_HASH } },
  };
  const resp = await fetch(API, { method: 'POST', headers: H, body: JSON.stringify(body) });
  return resp.json();
}

async function getDetailBatch(productIds) {
  // GraphQL array batching — send multiple operations in one request
  const ops = productIds.map(id => ({
    operationName: 'ProductDetailsPage',
    variables: {
      id: String(id), isAuthenticated: false,
      shoppingContext: 'CURBSIDE_PICKUP', storeId: String(STORE), storeIdInt: STORE,
    },
    extensions: { persistedQuery: { version: 1, sha256Hash: DETAIL_HASH } },
  }));
  const resp = await fetch(API, { method: 'POST', headers: H, body: JSON.stringify(ops) });
  return resp.json();
}

function parseDetail(result) {
  const p = result?.data?.productDetailsPage?.product;
  if (!p) return null;

  const sku = p.skus?.[0];
  const online = sku?.contextPrices?.find(c => c.context === 'ONLINE');
  const curb = sku?.contextPrices?.find(c => c.context === 'CURBSIDE');
  const nutrition = p.nutritionLabels?.[0];
  const nutrients = {};
  if (nutrition?.nutrients) {
    nutrition.nutrients.forEach(n => {
      nutrients[n.title] = { amount: n.unit, dv: n.percentage };
      if (n.subItems) n.subItems.forEach(s => { nutrients[s.title] = { amount: s.unit, dv: s.percentage }; });
    });
  }

  return {
    id: p.productId, name: p.displayName, brand: p.brand?.name || '',
    isOwnBrand: p.brand?.isOwnBrand || false, upc: sku?.twelveDigitUPC || '', sku_id: sku?.id || '',
    category: p.productCategory?.name || '', aisle: p.productLocation?.location || '',
    onlinePrice: online?.listPrice?.amount ?? null, onlineSale: online?.salePrice?.amount ?? null,
    onlineUnit: online?.unitListPrice?.amount ?? null, onlineUnitPer: online?.unitListPrice?.unit || '',
    curbPrice: curb?.listPrice?.amount ?? null, curbSale: curb?.salePrice?.amount ?? null,
    isPriceCut: online?.isPriceCut || curb?.isPriceCut || false,
    isOnSale: online?.isOnSale || curb?.isOnSale || false,
    size: sku?.customerFriendlySize || '',
    availability: (sku?.productAvailability || []).join(', '),
    inventory: p.inventory?.inventoryState || '',
    images: p.carouselImageUrls || [],
    servingSize: nutrition?.servingSize || '', servings: nutrition?.servingsPerContainer || '',
    calories: nutrition?.calories || '', nutrients,
    ingredients: p.ingredientStatement || '', description: p.productDescription || '',
    safety: p.safetyWarning || '', prep: p.preparationInstructions || '',
    lifestyles: (p.lifestyles || []).map(l => l.formattedName),
    snap: p.isEbtSnapProduct || false, primo: p.isPrimoPick || false,
    isNew: p.isNew || false, onAd: p.onAd || false,
    minQty: p.minimumOrderQuantity || 1, maxQty: p.maximumOrderQuantity || 99,
  };
}

// ─── MAIN ───
const start = Date.now();
console.log('╔══════════════════════════════════════════════════════════╗');
console.log('║  H-E-B TURBO SCRAPER — Category + Batch-350 GraphQL    ║');
console.log(`║  Speed: ${SPEED.label.padEnd(47)}║`);
console.log('╚══════════════════════════════════════════════════════════╝\n');

// ═══ PHASE 1: Discover all product IDs via category/search sweep ═══
console.log(`Phase 1: Discovering products (${CATEGORIES.length} categories, pageSize=100)...`);
const p1Start = Date.now();
const productMap = new Map();

// Also add single-letter and 2-letter search terms for max coverage
const extraTerms = [
  ...'abcdefghijklmnopqrstuvwxyz'.split(''),
  // 2-letter combos (most productive for discovery)
  ...(function() {
    const t = [];
    const L = 'abcdefghijklmnopqrstuvwxyz';
    for (const a of L) for (const b of L) t.push(a + b);
    return t;
  })(),
];

const allSearchTerms = [...CATEGORIES, ...extraTerms];

for (let i = 0; i < allSearchTerms.length; i += SPEED.catBatch) {
  const batch = allSearchTerms.slice(i, i + SPEED.catBatch);
  const results = await Promise.all(batch.map(q => searchPage(q, 100).catch(() => null)));
  results.forEach(r => {
    if (!r) return;
    extractProducts(r).forEach(p => {
      if (!productMap.has(p.productId)) productMap.set(p.productId, p.displayName);
    });
  });
  const elapsed = ((Date.now() - p1Start) / 1000).toFixed(0);
  process.stdout.write(`  ${Math.min(i + SPEED.catBatch, allSearchTerms.length)}/${allSearchTerms.length} | Products: ${productMap.size} | ${elapsed}s | RAM: ${mem()}\r`);
}

console.log(`\nPhase 1 done: ${productMap.size} products in ${((Date.now() - p1Start) / 1000).toFixed(1)}s\n`);

// ═══ PHASE 2: Batch detail enrichment (350 per request) ═══
const allIds = [...productMap.keys()];
const totalBatches = Math.ceil(allIds.length / SPEED.detailBatch);
console.log(`Phase 2: Fetching details — ${allIds.length} products in ${totalBatches} batches of ${SPEED.detailBatch}...`);
const p2Start = Date.now();

const fullProducts = [];
let errors = 0;

for (let i = 0; i < allIds.length; i += SPEED.detailBatch) {
  const batchIds = allIds.slice(i, i + SPEED.detailBatch);

  try {
    const results = await getDetailBatch(batchIds);
    const arr = Array.isArray(results) ? results : [results];

    for (const result of arr) {
      const parsed = parseDetail(result);
      if (parsed) fullProducts.push(parsed);
      else errors++;
    }
  } catch (e) {
    // Fallback: if batch fails, try smaller batches
    console.log(`\n  Batch ${i} failed (${e.message}), retrying in chunks of 50...`);
    for (let j = 0; j < batchIds.length; j += 50) {
      const smallBatch = batchIds.slice(j, j + 50);
      try {
        const results = await getDetailBatch(smallBatch);
        const arr = Array.isArray(results) ? results : [results];
        for (const result of arr) {
          const parsed = parseDetail(result);
          if (parsed) fullProducts.push(parsed);
          else errors++;
        }
      } catch { errors += smallBatch.length; }
    }
  }

  const elapsed = ((Date.now() - p2Start) / 1000).toFixed(0);
  const rate = (fullProducts.length / (elapsed || 1)).toFixed(0);
  const eta = ((allIds.length - i - SPEED.detailBatch) / (rate || 1)).toFixed(0);
  const batchNum = Math.floor(i / SPEED.detailBatch) + 1;
  process.stdout.write(`  Batch ${batchNum}/${totalBatches} | ${fullProducts.length}/${allIds.length} | ${rate}/s | ETA ${eta}s | RAM: ${mem()}\r`);
}

console.log(`\nPhase 2 done: ${fullProducts.length} products in ${((Date.now() - p2Start) / 1000).toFixed(1)}s (${errors} errors)\n`);

// ═══ SAVE ═══
fs.mkdirSync('hackthecart/infra/scripts/heb_data', { recursive: true });

const output = { products: fullProducts, scraped_at: new Date().toISOString(), total: fullProducts.length };
fs.writeFileSync('hackthecart/infra/scripts/heb_data/heb_full_catalog.json', JSON.stringify(fullProducts, null, 2));

const sizeMB = (fs.statSync('hackthecart/infra/scripts/heb_data/heb_full_catalog.json').size / 1024 / 1024).toFixed(1);

// ═══ STATS ═══
const totalTime = ((Date.now() - start) / 1000).toFixed(1);
const wN = fullProducts.filter(p => p.calories).length;
const wI = fullProducts.filter(p => p.ingredients).length;
const wS = fullProducts.filter(p => p.safety).length;
const wL = fullProducts.filter(p => p.lifestyles?.length > 0).length;
const wU = fullProducts.filter(p => p.upc).length;
const wSnap = fullProducts.filter(p => p.snap).length;

console.log('╔══════════════════════════════════════════════════════════╗');
console.log('║  H-E-B RESULTS                                         ║');
console.log('╠══════════════════════════════════════════════════════════╣');
console.log(`║  Total products:    ${String(fullProducts.length).padStart(6)}                              ║`);
console.log(`║  With nutrition:    ${String(wN).padStart(6)} (${(wN/fullProducts.length*100).toFixed(0)}%)                          ║`);
console.log(`║  With ingredients:  ${String(wI).padStart(6)} (${(wI/fullProducts.length*100).toFixed(0)}%)                          ║`);
console.log(`║  With allergens:    ${String(wS).padStart(6)} (${(wS/fullProducts.length*100).toFixed(0)}%)                          ║`);
console.log(`║  With lifestyles:   ${String(wL).padStart(6)} (${(wL/fullProducts.length*100).toFixed(0)}%)                          ║`);
console.log(`║  With UPC:          ${String(wU).padStart(6)} (${(wU/fullProducts.length*100).toFixed(0)}%)                          ║`);
console.log(`║  SNAP eligible:     ${String(wSnap).padStart(6)}                              ║`);
console.log(`║  File size:         ${sizeMB.padStart(6)} MB                            ║`);
console.log(`║  Total time:        ${totalTime.padStart(6)}s                             ║`);
console.log(`║  RAM peak:          ${mem().padStart(6)}                              ║`);
console.log('╚══════════════════════════════════════════════════════════╝');
