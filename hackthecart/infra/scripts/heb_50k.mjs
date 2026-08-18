// H-E-B MOBILE API — 50K+ FULL CATALOG
// Strategy: 2-letter combos (676) + subcategory names + brand names
// Phase 1: Discovery via massive parallel search
// Phase 2: Full details for every product

import fs from 'fs';

const API = 'https://api-edge.heb-ecom-api.hebdigital-prd.com/graphql';
const H = {
  'content-type': 'application/json',
  'user-agent': 'MyHEB/5.9.0.60733 (iOS 18.7.2; iPhone16,2) CFNetwork/1.0 Darwin/24.6.0',
};
const STORE = 744;
const SEARCH_HASH = 'a723225732e31edad1e7ab28f26177b57e7257c7f457b714d77951f56c85e63e';
const DETAIL_HASH = '33606eddd452a659bdca241515df51d516ac5ec2d3904a147701f804b3e39bc3';
const CAT_HASH = 'bb5e592b7ec6fffc7d1119e161e372b2bc3f734451c67cd31681e1f3c2150b15';

function extract(data) {
  const p = [];
  const comps = data?.data?.productSearchPageV2?.layout?.visualComponents || [];
  for (const c of comps) {
    if (c.__typename === 'SearchGridV2' && c.items)
      for (const i of c.items) if (i.__typename === 'Product' && i.productId) p.push(i);
  }
  return p;
}

async function search(query) {
  const body = {
    operationName: 'ProductSearchPageV2',
    variables: {
      isAuthenticated: false,
      params: { doNotSuggestPhrase: false, pageSize: 50, query, shoppingContext: 'CURBSIDE_PICKUP', storeId: STORE },
      searchMode: 'MAIN_SEARCH', searchPageLayout: 'MOBILE_SEARCH_PAGE_LAYOUT',
      shoppingContext: 'CURBSIDE_PICKUP', storeId: STORE, storeIdID: String(STORE), storeIdString: String(STORE),
    },
    extensions: { persistedQuery: { version: 1, sha256Hash: SEARCH_HASH } },
  };
  const resp = await fetch(API, { method: 'POST', headers: H, body: JSON.stringify(body) });
  return resp.json();
}

async function getDetail(id) {
  const body = {
    operationName: 'ProductDetailsPage',
    variables: { id: String(id), isAuthenticated: false, shoppingContext: 'CURBSIDE_PICKUP', storeId: String(STORE), storeIdInt: STORE },
    extensions: { persistedQuery: { version: 1, sha256Hash: DETAIL_HASH } },
  };
  const resp = await fetch(API, { method: 'POST', headers: H, body: JSON.stringify(body) });
  return resp.json();
}

async function getCategories() {
  const body = {
    operationName: 'Categories',
    variables: { storeId: STORE, context: 'CURBSIDE_PICKUP' },
    extensions: { persistedQuery: { version: 1, sha256Hash: CAT_HASH } },
  };
  const resp = await fetch(API, { method: 'POST', headers: H, body: JSON.stringify(body) });
  return resp.json();
}

// ============ MAIN ============
const start = Date.now();
console.log('=== H-E-B 50K+ FULL CATALOG ===\n');

// Build search terms
const terms = new Set();

// 1. All 2-letter combos: aa, ab, ac... zz (676)
const letters = 'abcdefghijklmnopqrstuvwxyz';
for (const a of letters) for (const b of letters) terms.add(a + b);

// 2. All single letters
for (const a of letters) terms.add(a);

// 3. Single digits and common number prefixes
for (let i = 0; i <= 9; i++) terms.add(String(i));
terms.add('100'); terms.add('200');

// 4. Get category names as search terms
console.log('Fetching categories...');
const catData = await getCategories();
const cats = catData?.data?.nativeCategoryList || [];
console.log(`Found ${cats.length} categories`);
for (const c of cats) {
  terms.add(c.categoryName.toLowerCase());
  // Split multi-word categories
  c.categoryName.toLowerCase().split(/\s+/).forEach(w => { if (w.length > 2) terms.add(w); });
}

// 5. Common grocery terms and HEB-specific brands
const extra = [
  // HEB brands
  'h-e-b', 'heb', 'hill country fare', 'central market', 'mi tienda', 'primo pick',
  'h-e-b select ingredients', 'h-e-b organics', 'h-e-b baby',
  // Departments deep
  'produce', 'dairy', 'meat', 'seafood', 'deli', 'bakery', 'frozen', 'pantry',
  'snacks', 'beverages', 'alcohol', 'baby', 'pets', 'health', 'beauty', 'cleaning',
  'household', 'paper', 'pharmacy', 'vitamins', 'supplements',
  // Specific products
  'tortillas', 'salsa verde', 'queso', 'chorizo', 'carnitas', 'barbacoa',
  'tamales', 'menudo', 'pozole', 'chicharrones', 'pan dulce', 'conchas',
  'whataburger', 'creamy creations', 'meal simple', '1905',
  // Common grocery searches
  'organic milk', 'whole wheat', 'brown rice', 'black beans', 'pinto beans',
  'greek yogurt', 'string cheese', 'shredded cheese', 'sliced cheese',
  'ground turkey', 'chicken wings', 'pork chops', 'sirloin', 'brisket',
  'white bread', 'wheat bread', 'sourdough', 'english muffins',
  'orange juice', 'apple juice', 'grape juice', 'cranberry',
  'instant coffee', 'ground coffee', 'k-cups', 'cold brew',
  'sparkling water', 'mineral water', 'coconut water', 'kombucha',
  'potato chips', 'corn chips', 'tortilla chips', 'cheese puffs',
  'ice cream bars', 'frozen pizza', 'frozen burritos', 'frozen vegetables',
  'dish detergent', 'hand soap', 'body lotion', 'face wash', 'razor',
  'dog treats', 'cat treats', 'kitty litter', 'puppy food',
  'ibuprofen', 'acetaminophen', 'bandaids', 'thermometer',
  'trash bags', 'sandwich bags', 'storage bags', 'aluminum foil', 'plastic wrap',
  'candles', 'batteries', 'light bulbs', 'paper plates', 'solo cups',
];
extra.forEach(t => terms.add(t));

const allTerms = [...terms];
console.log(`Total search terms: ${allTerms.length}\n`);

// PHASE 1: Discovery — batch 50 at a time
console.log('Phase 1: Discovering products...');
const productMap = new Map();
const searchStart = Date.now();

for (let i = 0; i < allTerms.length; i += 50) {
  const batch = allTerms.slice(i, i + 50);
  const results = await Promise.all(batch.map(t => search(t).catch(() => null)));
  results.forEach(r => {
    if (!r) return;
    extract(r).forEach(p => {
      if (!productMap.has(p.productId)) productMap.set(p.productId, p.displayName);
    });
  });
  const pct = ((i + 50) / allTerms.length * 100).toFixed(0);
  process.stdout.write(`  Searched: ${Math.min(i+50, allTerms.length)}/${allTerms.length} (${pct}%) | Unique: ${productMap.size}\r`);
}

const searchSec = ((Date.now() - searchStart) / 1000).toFixed(1);
console.log(`\nPhase 1 done: ${productMap.size} unique products in ${searchSec}s\n`);

// Save discovery checkpoint
fs.mkdirSync('hackthecart/infra/scripts/heb_data', { recursive: true });
fs.writeFileSync('hackthecart/infra/scripts/heb_data/heb_product_ids.json',
  JSON.stringify([...productMap.entries()].map(([id, name]) => ({ id, name })), null, 2));
console.log('Saved product ID checkpoint\n');

// PHASE 2: Full details — 30 concurrent
const allIds = [...productMap.keys()];
console.log(`Phase 2: Fetching full details for ${allIds.length} products (30 concurrent)...`);
const detailStart = Date.now();

const fullProducts = [];
let errors = 0;

for (let i = 0; i < allIds.length; i += 30) {
  const batch = allIds.slice(i, i + 30);
  const results = await Promise.all(batch.map(id => getDetail(id).catch(e => ({ error: e.message }))));

  results.forEach(result => {
    if (result.error) { errors++; return; }
    const p = result?.data?.productDetailsPage?.product;
    if (!p) { errors++; return; }

    const sku = p.skus?.[0];
    const online = sku?.contextPrices?.find(c => c.context === 'ONLINE');
    const curb = sku?.contextPrices?.find(c => c.context === 'CURBSIDE');
    const nutr = p.nutritionLabels?.[0];
    const nutrients = {};
    if (nutr?.nutrients) {
      nutr.nutrients.forEach(n => {
        nutrients[n.title] = { amount: n.unit, dv: n.percentage };
        if (n.subItems) n.subItems.forEach(s => { nutrients[s.title] = { amount: s.unit, dv: s.percentage }; });
      });
    }

    fullProducts.push({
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
      servingSize: nutr?.servingSize || '', servings: nutr?.servingsPerContainer || '',
      calories: nutr?.calories || '', nutrients,
      ingredients: p.ingredientStatement || '', description: p.productDescription || '',
      safety: p.safetyWarning || '', prep: p.preparationInstructions || '',
      lifestyles: (p.lifestyles || []).map(l => l.formattedName),
      snap: p.isEbtSnapProduct || false, primo: p.isPrimoPick || false,
      isNew: p.isNew || false, onAd: p.onAd || false,
      minQty: p.minimumOrderQuantity || 1, maxQty: p.maximumOrderQuantity || 99,
    });
  });

  if (i % 300 === 0) {
    const elapsed = ((Date.now() - detailStart) / 1000).toFixed(0);
    const rate = (fullProducts.length / (elapsed || 1)).toFixed(0);
    process.stdout.write(`  ${fullProducts.length}/${allIds.length} details (${errors} err) | ${elapsed}s | ${rate}/s\r`);
  }
}

const detailSec = ((Date.now() - detailStart) / 1000).toFixed(1);
console.log(`\nPhase 2 done: ${fullProducts.length} in ${detailSec}s (${errors} errors)\n`);

// SAVE
fs.writeFileSync('hackthecart/infra/scripts/heb_data/heb_full_catalog.json', JSON.stringify(fullProducts, null, 2));

let csv = 'id,upc,name,brand,category,aisle,online_price,curbside_price,size,calories,serving_size,snap_ebt,ingredients,lifestyles,image\n';
fullProducts.forEach(p => {
  csv += [p.id, p.upc, `"${(p.name||'').replace(/"/g,'""')}"`, `"${(p.brand||'').replace(/"/g,'""')}"`,
    `"${(p.category||'').replace(/"/g,'""')}"`, `"${(p.aisle||'').replace(/"/g,'""')}"`,
    p.onlinePrice??'', p.curbPrice??'', `"${p.size}"`, p.calories, `"${p.servingSize}"`, p.snap,
    `"${(p.ingredients||'').replace(/"/g,'""').substring(0,500)}"`, `"${p.lifestyles.join('; ')}"`, p.images[0]||'',
  ].join(',') + '\n';
});
fs.writeFileSync('hackthecart/infra/scripts/heb_data/heb_full_catalog.csv', csv);

// STATS
const wN = fullProducts.filter(p => p.calories).length;
const wI = fullProducts.filter(p => p.ingredients).length;
const wU = fullProducts.filter(p => p.upc).length;
const snap = fullProducts.filter(p => p.snap).length;
const brands = [...new Set(fullProducts.map(p => p.brand).filter(Boolean))];
const depts = [...new Set(fullProducts.map(p => p.category).filter(Boolean))];
const badges = new Set(); fullProducts.forEach(p => p.lifestyles.forEach(l => badges.add(l)));
const prices = fullProducts.filter(p => p.onlinePrice).map(p => p.onlinePrice);

console.log('=== FINAL STATS ===');
console.log(`Total products: ${fullProducts.length}`);
console.log(`With nutrition: ${wN} (${((wN/fullProducts.length)*100).toFixed(0)}%)`);
console.log(`With ingredients: ${wI} (${((wI/fullProducts.length)*100).toFixed(0)}%)`);
console.log(`With UPC: ${wU} (${((wU/fullProducts.length)*100).toFixed(0)}%)`);
console.log(`SNAP/EBT: ${snap}`);
console.log(`Brands: ${brands.length}`);
console.log(`Departments: ${depts.length} — ${depts.join(', ')}`);
console.log(`Badges: ${[...badges].join(', ')}`);
if (prices.length) console.log(`Prices: $${Math.min(...prices).toFixed(2)} - $${Math.max(...prices).toFixed(2)} (avg $${(prices.reduce((a,b)=>a+b,0)/prices.length).toFixed(2)})`);
console.log(`\nTotal time: ${((Date.now()-start)/1000).toFixed(1)}s`);
console.log(`=== SAVED ${fullProducts.length} COMPLETE PRODUCTS ===`);
