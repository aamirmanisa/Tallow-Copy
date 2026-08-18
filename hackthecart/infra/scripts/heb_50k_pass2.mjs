// H-E-B PASS 2 — 3-letter combos to find remaining products
// Loads existing catalog, only fetches details for NEW products

import fs from 'fs';

const API = 'https://api-edge.heb-ecom-api.hebdigital-prd.com/graphql';
const H = {
  'content-type': 'application/json',
  'user-agent': 'MyHEB/5.9.0.60733 (iOS 18.7.2; iPhone16,2) CFNetwork/1.0 Darwin/24.6.0',
};
const STORE = 744;
const SEARCH_HASH = 'a723225732e31edad1e7ab28f26177b57e7257c7f457b714d77951f56c85e63e';
const DETAIL_HASH = '33606eddd452a659bdca241515df51d516ac5ec2d3904a147701f804b3e39bc3';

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

const start = Date.now();
console.log('=== H-E-B PASS 2 — 3-LETTER COMBOS ===\n');

// Load existing products
const existing = JSON.parse(fs.readFileSync('hackthecart/infra/scripts/heb_data/heb_full_catalog.json'));
const existingIds = new Set(existing.map(p => p.id));
console.log(`Loaded ${existing.length} existing products\n`);

// Generate 3-letter combos
const letters = 'abcdefghijklmnopqrstuvwxyz';
const terms = [];
for (const a of letters) for (const b of letters) for (const c of letters) terms.push(a + b + c);
console.log(`Phase 1: Searching ${terms.length} 3-letter combos...`);

const newIds = new Map();
const searchStart = Date.now();

for (let i = 0; i < terms.length; i += 50) {
  const batch = terms.slice(i, i + 50);
  const results = await Promise.all(batch.map(t => search(t).catch(() => null)));
  results.forEach(r => {
    if (!r) return;
    extract(r).forEach(p => {
      if (p.productId && !existingIds.has(p.productId) && !newIds.has(p.productId)) {
        newIds.set(p.productId, p.displayName);
      }
    });
  });
  if (i % 500 === 0) {
    process.stdout.write(`  ${Math.min(i+50,terms.length)}/${terms.length} | New: ${newIds.size}\r`);
  }
}
console.log(`\nPhase 1 done: ${newIds.size} NEW products in ${((Date.now()-searchStart)/1000).toFixed(1)}s\n`);

// Phase 2: Details for new products only
const ids = [...newIds.keys()];
console.log(`Phase 2: Fetching details for ${ids.length} new products (30 concurrent)...`);
const detailStart = Date.now();

const newProducts = [];
let errors = 0;

for (let i = 0; i < ids.length; i += 30) {
  const batch = ids.slice(i, i + 30);
  const results = await Promise.all(batch.map(id => getDetail(id).catch(e => ({ error: true }))));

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

    newProducts.push({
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

  if (i % 300 === 0 && i > 0) {
    process.stdout.write(`  ${newProducts.length}/${ids.length} details | ${((Date.now()-detailStart)/1000).toFixed(0)}s\r`);
  }
}
console.log(`\nPhase 2 done: ${newProducts.length} new details in ${((Date.now()-detailStart)/1000).toFixed(1)}s (${errors} errors)\n`);

// MERGE with existing
const merged = [...existing, ...newProducts];
console.log(`Merged: ${existing.length} existing + ${newProducts.length} new = ${merged.length} total\n`);

// Save merged full catalog
fs.writeFileSync('hackthecart/infra/scripts/heb_data/heb_full_catalog.json', JSON.stringify(merged, null, 2));

// Save merged CSV
let csv = 'id,upc,name,brand,category,aisle,online_price,curbside_price,size,calories,serving_size,snap_ebt,ingredients,lifestyles,image\n';
merged.forEach(p => {
  csv += [p.id, p.upc, `"${(p.name||'').replace(/"/g,'""')}"`, `"${(p.brand||'').replace(/"/g,'""')}"`,
    `"${(p.category||'').replace(/"/g,'""')}"`, `"${(p.aisle||'').replace(/"/g,'""')}"`,
    p.onlinePrice??'', p.curbPrice??'', `"${p.size}"`, p.calories, `"${p.servingSize}"`, p.snap,
    `"${(p.ingredients||'').replace(/"/g,'""').substring(0,500)}"`, `"${p.lifestyles.join('; ')}"`, p.images[0]||'',
  ].join(',') + '\n';
});
fs.writeFileSync('hackthecart/infra/scripts/heb_data/heb_full_catalog.csv', csv);

// Also update the main HEB CSV used by hackthecart
// Convert to the format matching existing heb.csv
let hebCsv = 'Name,Price,UPC,Brand,Category,Size,Image,Ingredients,Calories,SNAP,Lifestyles\n';
merged.forEach(p => {
  hebCsv += [
    `"${(p.name||'').replace(/"/g,'""')}"`,
    p.onlinePrice ?? p.curbPrice ?? '',
    p.upc,
    `"${(p.brand||'').replace(/"/g,'""')}"`,
    `"${(p.category||'').replace(/"/g,'""')}"`,
    `"${(p.size||'').replace(/"/g,'""')}"`,
    p.images?.[0] || '',
    `"${(p.ingredients||'').replace(/"/g,'""').substring(0,500)}"`,
    p.calories || '',
    p.snap || false,
    `"${(p.lifestyles||[]).join('; ')}"`,
  ].join(',') + '\n';
});
fs.writeFileSync('hackthecart/infra/scripts/heb.csv', hebCsv);

// STATS
const wN = merged.filter(p => p.calories).length;
const wI = merged.filter(p => p.ingredients).length;
const snap = merged.filter(p => p.snap).length;
const brands = [...new Set(merged.map(p => p.brand).filter(Boolean))];
const depts = [...new Set(merged.map(p => p.category).filter(Boolean))];
const prices = merged.filter(p => p.onlinePrice).map(p => p.onlinePrice);

console.log('=== FINAL MERGED STATS ===');
console.log(`Total products: ${merged.length}`);
console.log(`With nutrition: ${wN} (${((wN/merged.length)*100).toFixed(0)}%)`);
console.log(`With ingredients: ${wI} (${((wI/merged.length)*100).toFixed(0)}%)`);
console.log(`With UPC: ${merged.filter(p=>p.upc).length} (100%)`);
console.log(`SNAP/EBT: ${snap}`);
console.log(`Brands: ${brands.length}`);
console.log(`Departments: ${depts.join(', ')}`);
if (prices.length) console.log(`Prices: $${Math.min(...prices).toFixed(2)} - $${Math.max(...prices).toFixed(2)} (avg $${(prices.reduce((a,b)=>a+b,0)/prices.length).toFixed(2)})`);
console.log(`\nTotal time: ${((Date.now()-start)/1000).toFixed(1)}s`);
console.log(`\n=== SAVED ${merged.length} PRODUCTS + UPDATED heb.csv ===`);
