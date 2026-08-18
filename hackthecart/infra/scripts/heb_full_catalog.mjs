// H-E-B MOBILE API — COMPLETE CATALOG WITH FULL DETAILS
// Phase 1: Search to discover all product IDs
// Phase 2: Fetch full details (nutrition, ingredients, UPC) for every product
// NO Incapsula. NO auth. NO browser. Pure HTTP.
//
// Usage:
//   node heb_full_catalog.mjs              # default (medium)
//   node heb_full_catalog.mjs --min        # gentle: 5 concurrent details
//   node heb_full_catalog.mjs --medium     # balanced: 20 concurrent details
//   node heb_full_catalog.mjs --max        # fast: 50 concurrent details
//   node heb_full_catalog.mjs --insane     # full blast: 100 concurrent details

import fs from 'fs';

// ─── SPEED PRESETS ───
const PRESETS = {
  min:    { searchBatch:  5, detailBatch:  5, searchDelay: 500, detailDelay: 200, label: 'MIN — gentle (5/5 concurrent, ~40 min)' },
  medium: { searchBatch: 10, detailBatch: 20, searchDelay: 200, detailDelay: 100, label: 'MEDIUM — balanced (10/20 concurrent, ~15 min)' },
  max:    { searchBatch: 20, detailBatch: 50, searchDelay: 100, detailDelay:  50, label: 'MAX — fast (20/50 concurrent, ~6 min)' },
  insane: { searchBatch: 30, detailBatch:100, searchDelay:   0, detailDelay:   0, label: 'INSANE — full blast (30/100 concurrent, ~3 min)' },
};

const presetArg = process.argv.find(a => a.startsWith('--'))?.replace('--', '') || 'medium';
const SPEED = PRESETS[presetArg] || PRESETS.medium;
console.log(`Speed preset: ${SPEED.label}\n`);

function mem() { return (process.memoryUsage().rss / 1024 / 1024).toFixed(0) + 'MB'; }

const API = 'https://api-edge.heb-ecom-api.hebdigital-prd.com/graphql';
const H = {
  'content-type': 'application/json',
  'user-agent': 'MyHEB/5.9.0.60733 (iOS 18.7.2; iPhone16,2) CFNetwork/1.0 Darwin/24.6.0',
};
const STORE = 744;
const SEARCH_HASH = 'a723225732e31edad1e7ab28f26177b57e7257c7f457b714d77951f56c85e63e';
const DETAIL_HASH = '33606eddd452a659bdca241515df51d516ac5ec2d3904a147701f804b3e39bc3';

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

async function search(query, pageSize = 50) {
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

async function getDetail(productId) {
  const body = {
    operationName: 'ProductDetailsPage',
    variables: {
      id: String(productId), isAuthenticated: false,
      shoppingContext: 'CURBSIDE_PICKUP', storeId: String(STORE), storeIdInt: STORE,
    },
    extensions: { persistedQuery: { version: 1, sha256Hash: DETAIL_HASH } },
  };
  const resp = await fetch(API, { method: 'POST', headers: H, body: JSON.stringify(body) });
  return resp.json();
}

async function batchDetails(ids, concurrency) {
  concurrency = concurrency || SPEED.detailBatch;
  const results = [];
  const start = Date.now();
  for (let i = 0; i < ids.length; i += concurrency) {
    const batch = ids.slice(i, i + concurrency);
    const batchResults = await Promise.all(batch.map(id => getDetail(id).catch(e => ({ error: e.message, id }))));
    results.push(...batchResults);
    if (i % (concurrency * 3) === 0 && i > 0) {
      const elapsed = ((Date.now() - start) / 1000).toFixed(0);
      const rate = (results.length / (elapsed || 1)).toFixed(1);
      const eta = ((ids.length - i) / (rate || 1)).toFixed(0);
      process.stdout.write(`  Details: ${i}/${ids.length} (${((i/ids.length)*100).toFixed(0)}%) | ${rate}/s | ETA ${eta}s | RAM: ${mem()}\r`);
    }
    if (SPEED.detailDelay > 0) await new Promise(r => setTimeout(r, SPEED.detailDelay));
  }
  return results;
}

// ============ MAIN ============
const start = Date.now();
console.log('=== H-E-B FULL CATALOG — EVERY FIELD ===\n');

const searchTerms = [
  'a','b','c','d','e','f','g','h','i','j','k','l','m',
  'n','o','p','q','r','s','t','u','v','w','x','y','z',
  'milk','cheese','yogurt','butter','cream','eggs','sour cream',
  'cream cheese','oat milk','almond milk','cottage cheese',
  'chicken','beef','pork','turkey','ground beef','steak','bacon',
  'sausage','ham','hot dogs','lunch meat','chicken breast','ribs',
  'shrimp','salmon','fish','tuna','tilapia','crab','catfish',
  'apple','banana','orange','strawberry','blueberry','grape',
  'watermelon','avocado','mango','pineapple','peach','pear',
  'tomato','potato','onion','lettuce','broccoli','carrots',
  'celery','cucumber','bell pepper','spinach','mushroom','corn',
  'green beans','cabbage','garlic','lemon','lime','jalapeno',
  'bread','tortilla','buns','rolls','bagels','muffins','cake',
  'rice','pasta','cereal','oatmeal','flour','sugar','oil',
  'beans','soup','broth','sauce','salsa','ketchup','mustard',
  'peanut butter','jelly','honey','syrup','mac and cheese',
  'chips','crackers','cookies','candy','chocolate','granola',
  'nuts','popcorn','pretzels','trail mix','jerky',
  'water','soda','juice','coffee','tea','energy drink','gatorade',
  'beer','wine','tequila','vodka','whiskey','rum','seltzer',
  'frozen pizza','ice cream','frozen vegetables','frozen fruit',
  'frozen meals','frozen chicken','popsicles','frozen waffles',
  'baby food','baby formula','diapers','baby wipes',
  'shampoo','conditioner','body wash','soap','toothpaste',
  'deodorant','lotion','sunscreen','vitamins','pain relief',
  'paper towels','toilet paper','trash bags','laundry detergent',
  'dish soap','bleach','cleaning','aluminum foil',
  'dog food','cat food','cat litter','dog treats','pet',
  'H-E-B','Hill Country Fare','Central Market','Mi Tienda',
  'organic','gluten free','vegan','keto','sugar free','low sodium',
  'salt','pepper','cumin','paprika','cinnamon','garlic powder',
  'ranch','bbq sauce','hot sauce','soy sauce','olive oil',
  'hummus','guacamole','salad','dressing','vinegar','mayo',
  'pizza','burrito','taco','enchilada','tamale','fajita',
  'protein bar','protein shake','supplement',
  'diaper','formula','medicine','allergy',
  'charcoal','plates','cups','napkins','utensils',
];

console.log(`Phase 1: Searching ${searchTerms.length} terms...`);
const searchStart = Date.now();

const productMap = new Map();
for (let i = 0; i < searchTerms.length; i += SPEED.searchBatch) {
  const batch = searchTerms.slice(i, i + SPEED.searchBatch);
  const results = await Promise.all(batch.map(t => search(t, 50).catch(() => null)));
  results.forEach(r => {
    if (!r) return;
    extractProducts(r).forEach(p => {
      if (!productMap.has(p.productId)) productMap.set(p.productId, p.displayName);
    });
  });
  const elapsed = ((Date.now() - searchStart) / 1000).toFixed(0);
  process.stdout.write(`  Searched: ${Math.min(i+SPEED.searchBatch, searchTerms.length)}/${searchTerms.length} | Products: ${productMap.size} | ${elapsed}s | RAM: ${mem()}\r`);
  if (SPEED.searchDelay > 0) await new Promise(r => setTimeout(r, SPEED.searchDelay));
}
console.log(`\nPhase 1 done: ${productMap.size} products in ${((Date.now()-searchStart)/1000).toFixed(1)}s\n`);

// PHASE 2: Full details
const allIds = [...productMap.keys()];
console.log(`Phase 2: Fetching full details for ${allIds.length} products (${SPEED.detailBatch} concurrent)...`);
const detailStart = Date.now();
const detailResults = await batchDetails(allIds);

const fullProducts = [];
let errors = 0;

detailResults.forEach(result => {
  if (result.error) { errors++; return; }
  const p = result?.data?.productDetailsPage?.product;
  if (!p) { errors++; return; }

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

  fullProducts.push({
    id: p.productId, name: p.displayName, brand: p.brand?.name || '',
    isOwnBrand: p.brand?.isOwnBrand || false, upc: sku?.twelveDigitUPC || '', sku_id: sku?.id || '',
    category: p.productCategory?.name || '', aisle: p.productLocation?.location || '',
    onlinePrice: online?.listPrice?.amount ?? null, onlineSalePrice: online?.salePrice?.amount ?? null,
    onlineUnitPrice: online?.unitListPrice?.amount ?? null, onlineUnitPer: online?.unitListPrice?.unit || '',
    curbsidePrice: curb?.listPrice?.amount ?? null, curbsideSalePrice: curb?.salePrice?.amount ?? null,
    isPriceCut: online?.isPriceCut || curb?.isPriceCut || false,
    isOnSale: online?.isOnSale || curb?.isOnSale || false,
    size: sku?.customerFriendlySize || '',
    availability: (sku?.productAvailability || []).join(', '),
    inventoryState: p.inventory?.inventoryState || '',
    images: p.carouselImageUrls || [],
    servingSize: nutrition?.servingSize || '', servingsPerContainer: nutrition?.servingsPerContainer || '',
    calories: nutrition?.calories || '', nutrients,
    ingredients: p.ingredientStatement || '', description: p.productDescription || '',
    safetyWarning: p.safetyWarning || '', prepInstructions: p.preparationInstructions || '',
    lifestyles: (p.lifestyles || []).map(l => l.formattedName),
    isEbtSnap: p.isEbtSnapProduct || false, isPrimoPick: p.isPrimoPick || false,
    isNew: p.isNew || false, onAd: p.onAd || false,
    minQty: p.minimumOrderQuantity || 1, maxQty: p.maximumOrderQuantity || 99,
  });
});

console.log(`\nPhase 2 done: ${fullProducts.length} complete in ${((Date.now()-detailStart)/1000).toFixed(1)}s (${errors} errors)\n`);

// SAVE
fs.mkdirSync('hackthecart/infra/scripts/heb_data', { recursive: true });
fs.writeFileSync('hackthecart/infra/scripts/heb_data/heb_full_catalog.json', JSON.stringify(fullProducts, null, 2));

let csv = 'id,upc,name,brand,category,aisle,online_price,curbside_price,size,calories,serving_size,snap_ebt,ingredients,lifestyles,image\n';
fullProducts.forEach(p => {
  csv += [p.id, p.upc, `"${(p.name||'').replace(/"/g,'""')}"`, `"${(p.brand||'').replace(/"/g,'""')}"`,
    `"${(p.category||'').replace(/"/g,'""')}"`, `"${(p.aisle||'').replace(/"/g,'""')}"`,
    p.onlinePrice??'', p.curbsidePrice??'', `"${p.size}"`, p.calories, `"${p.servingSize}"`, p.isEbtSnap,
    `"${(p.ingredients||'').replace(/"/g,'""').substring(0,500)}"`, `"${p.lifestyles.join('; ')}"`, p.images[0]||'',
  ].join(',') + '\n';
});
fs.writeFileSync('hackthecart/infra/scripts/heb_data/heb_full_catalog.csv', csv);

// STATS
const wN = fullProducts.filter(p => p.calories).length;
const wI = fullProducts.filter(p => p.ingredients).length;
const wU = fullProducts.filter(p => p.upc).length;
const snap = fullProducts.filter(p => p.isEbtSnap).length;
const brands = [...new Set(fullProducts.map(p => p.brand).filter(Boolean))];
const cats = [...new Set(fullProducts.map(p => p.category).filter(Boolean))];
const badges = new Set(); fullProducts.forEach(p => p.lifestyles.forEach(l => badges.add(l)));
const prices = fullProducts.filter(p => p.onlinePrice).map(p => p.onlinePrice);

console.log('=== FINAL STATS ===');
console.log(`Total products: ${fullProducts.length}`);
console.log(`With nutrition: ${wN} (${((wN/fullProducts.length)*100).toFixed(0)}%)`);
console.log(`With ingredients: ${wI} (${((wI/fullProducts.length)*100).toFixed(0)}%)`);
console.log(`With UPC: ${wU} (${((wU/fullProducts.length)*100).toFixed(0)}%)`);
console.log(`SNAP/EBT: ${snap}`);
console.log(`Brands: ${brands.length}`);
console.log(`Categories: ${cats.length} — ${cats.join(', ')}`);
console.log(`Badges: ${[...badges].join(', ')}`);
if (prices.length) console.log(`Prices: $${Math.min(...prices).toFixed(2)} - $${Math.max(...prices).toFixed(2)} (avg $${(prices.reduce((a,b)=>a+b,0)/prices.length).toFixed(2)})`);
console.log(`\nTotal time: ${((Date.now()-start)/1000).toFixed(1)}s`);
console.log(`=== SAVED ${fullProducts.length} COMPLETE PRODUCTS ===`);
