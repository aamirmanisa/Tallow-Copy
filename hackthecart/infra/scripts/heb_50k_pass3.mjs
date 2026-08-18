// H-E-B PASS 3 — Search by brand names + numbers + special terms
// Uses all 4800+ brand names as search terms to find branded products missed by letter combos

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
console.log('=== H-E-B PASS 3 — BRAND NAMES + SPECIALS ===\n');

const existing = JSON.parse(fs.readFileSync('hackthecart/infra/scripts/heb_data/heb_full_catalog.json'));
const existingIds = new Set(existing.map(p => p.id));
console.log(`Loaded ${existing.length} existing products\n`);

// Build search terms from brand names
const brands = [...new Set(existing.map(p => p.brand).filter(b => b && b.length > 2))];
const terms = new Set(brands);

// Add number searches
for (let i = 0; i <= 99; i++) terms.add(String(i));
for (let i = 100; i <= 999; i += 10) terms.add(String(i));

// Add special product terms
const specials = [
  'whataburger', 'creamy creations', 'meal simple', '1905 collection',
  'taste of texas', 'texas toast', 'big red', 'dr pepper',
  'coca-cola', 'pepsi', 'sprite', 'fanta', 'mountain dew',
  'doritos', 'lays', 'cheetos', 'fritos', 'tostitos', 'ruffles',
  'oreo', 'chips ahoy', 'nutter butter', 'ritz', 'wheat thins',
  'kraft', 'oscar mayer', 'tyson', 'perdue', 'pilgrim',
  'blue bell', 'ben and jerry', 'haagen dazs', 'talenti',
  'tide', 'gain', 'downy', 'bounce', 'oxiclean', 'clorox',
  'charmin', 'bounty', 'scott', 'cottonelle', 'angel soft',
  'purina', 'iams', 'blue buffalo', 'rachel ray', 'fancy feast',
  'huggies', 'pampers', 'luvs', 'pull-ups', 'similac', 'enfamil',
  'advil', 'tylenol', 'benadryl', 'claritin', 'zyrtec', 'mucinex',
  'olay', 'dove', 'pantene', 'tresemme', 'garnier', 'loreal',
  'crest', 'colgate', 'listerine', 'scope', 'oral-b',
  'gillette', 'schick', 'venus', 'barbasol', 'nivea',
  'gatorade', 'powerade', 'body armor', 'prime', 'celsius',
  'red bull', 'monster', 'bang', 'reign',
  'folgers', 'maxwell house', 'starbucks', 'dunkin', 'peets',
  'budweiser', 'miller', 'coors', 'corona', 'modelo', 'heineken',
  'barefoot', 'yellow tail', 'josh cellars', 'cupcake', 'apothic',
  'jose cuervo', 'patron', 'titos', 'smirnoff', 'jack daniels',
  'similac', 'gerber', 'earth best', 'happy baby', 'plum organics',
  'reynolds', 'glad', 'hefty', 'ziploc', 'saran',
  'febreze', 'glade', 'air wick', 'yankee candle',
  'scrub daddy', 'mr clean', 'pine sol', 'lysol', 'windex',
  'kleenex', 'puffs', 'vicks', 'halls',
  'nature made', 'centrum', 'one a day', 'vitafusion', 'airborne',
  'la croix', 'topo chico', 'liquid death', 'fiji', 'essentia',
  'takis', 'hot cheetos', 'funyuns', 'combos', 'goldfish',
  'pop tarts', 'toaster strudel', 'eggo', 'nature valley',
  'lean cuisine', 'stouffers', 'marie callenders', 'hungry man',
  'birds eye', 'green giant', 'steamfresh', 'cascadian farms',
  'jimmy dean', 'bob evans', 'johnsonville', 'hillshire farm',
  'boars head', 'land o frost', 'buddig', 'columbus',
  'sara lee', 'daves killer bread', 'natures own', 'wonder',
  'mission', 'guerrero', 'la banderita', 'old el paso',
  'classico', 'ragu', 'bertolli', 'barilla', 'ronzoni',
  'campbells', 'progresso', 'pacific', 'amy',
  'jif', 'skippy', 'smuckers', 'nutella', 'bonne maman',
  'hidden valley', 'ken steakhouse', 'bolthouse', 'good foods',
  'chobani', 'fage', 'oikos', 'yoplait', 'dannon',
  'silk', 'califia', 'oatly', 'planet oat', 'almond breeze',
  'tillamook', 'cabot', 'sargento', 'borden', 'velveeta',
  'land o lakes', 'challenge', 'kerrygold', 'plugra',
  'egglands best', 'vital farms', 'pete and gerry', 'happy egg',
];
specials.forEach(t => terms.add(t));

const allTerms = [...terms];
console.log(`Search terms: ${allTerms.length} (${brands.length} brands + ${specials.length} specials + numbers)\n`);

// PHASE 1: Discovery
console.log('Phase 1: Discovering new products...');
const newIds = new Map();
const searchStart = Date.now();

for (let i = 0; i < allTerms.length; i += 50) {
  const batch = allTerms.slice(i, i + 50);
  const results = await Promise.all(batch.map(t => search(t).catch(() => null)));
  results.forEach(r => {
    if (!r) return;
    extract(r).forEach(p => {
      if (p.productId && !existingIds.has(p.productId) && !newIds.has(p.productId))
        newIds.set(p.productId, p.displayName);
    });
  });
  if (i % 500 === 0) process.stdout.write(`  ${Math.min(i+50,allTerms.length)}/${allTerms.length} | New: ${newIds.size}\r`);
}
console.log(`\nPhase 1 done: ${newIds.size} NEW products in ${((Date.now()-searchStart)/1000).toFixed(1)}s\n`);

if (newIds.size === 0) {
  console.log('No new products found. Catalog is complete!');
  console.log(`Total: ${existing.length} products`);
  process.exit(0);
}

// PHASE 2: Details
const ids = [...newIds.keys()];
console.log(`Phase 2: Fetching details for ${ids.length} new products...`);
const detailStart = Date.now();
const newProducts = [];
let errors = 0;

for (let i = 0; i < ids.length; i += 30) {
  const batch = ids.slice(i, i + 30);
  const results = await Promise.all(batch.map(id => getDetail(id).catch(() => ({ error: true }))));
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
      size: sku?.customerFriendlySize || '', availability: (sku?.productAvailability || []).join(', '),
      inventory: p.inventory?.inventoryState || '', images: p.carouselImageUrls || [],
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
  if (i % 300 === 0 && i > 0) process.stdout.write(`  ${newProducts.length}/${ids.length} | ${((Date.now()-detailStart)/1000).toFixed(0)}s\r`);
}
console.log(`\nPhase 2 done: ${newProducts.length} in ${((Date.now()-detailStart)/1000).toFixed(1)}s (${errors} errors)\n`);

// MERGE
const merged = [...existing, ...newProducts];
fs.writeFileSync('hackthecart/infra/scripts/heb_data/heb_full_catalog.json', JSON.stringify(merged, null, 2));

let csv = 'id,upc,name,brand,category,aisle,online_price,curbside_price,size,calories,serving_size,snap_ebt,ingredients,lifestyles,image\n';
merged.forEach(p => {
  csv += [p.id, p.upc, `"${(p.name||'').replace(/"/g,'""')}"`, `"${(p.brand||'').replace(/"/g,'""')}"`,
    `"${(p.category||'').replace(/"/g,'""')}"`, `"${(p.aisle||'').replace(/"/g,'""')}"`,
    p.onlinePrice??'', p.curbPrice??'', `"${p.size}"`, p.calories, `"${p.servingSize}"`, p.snap,
    `"${(p.ingredients||'').replace(/"/g,'""').substring(0,500)}"`, `"${p.lifestyles.join('; ')}"`, p.images[0]||'',
  ].join(',') + '\n';
});
fs.writeFileSync('hackthecart/infra/scripts/heb_data/heb_full_catalog.csv', csv);

// Update main heb.csv
let hebCsv = 'Name,Price,UPC,Brand,Category,Size,Image,Ingredients,Calories,SNAP,Lifestyles\n';
merged.forEach(p => {
  hebCsv += [
    `"${(p.name||'').replace(/"/g,'""')}"`, p.onlinePrice ?? p.curbPrice ?? '', p.upc,
    `"${(p.brand||'').replace(/"/g,'""')}"`, `"${(p.category||'').replace(/"/g,'""')}"`,
    `"${(p.size||'').replace(/"/g,'""')}"`, p.images?.[0] || '',
    `"${(p.ingredients||'').replace(/"/g,'""').substring(0,500)}"`, p.calories || '',
    p.snap || false, `"${(p.lifestyles||[]).join('; ')}"`,
  ].join(',') + '\n';
});
fs.writeFileSync('hackthecart/infra/scripts/heb.csv', hebCsv);

const wN = merged.filter(p => p.calories).length;
const wI = merged.filter(p => p.ingredients).length;
const snap = merged.filter(p => p.snap).length;
const brnds = [...new Set(merged.map(p => p.brand).filter(Boolean))];
const prices = merged.filter(p => p.onlinePrice).map(p => p.onlinePrice);

console.log('=== FINAL STATS ===');
console.log(`TOTAL PRODUCTS: ${merged.length}`);
console.log(`With nutrition: ${wN} (${((wN/merged.length)*100).toFixed(0)}%)`);
console.log(`With ingredients: ${wI} (${((wI/merged.length)*100).toFixed(0)}%)`);
console.log(`SNAP/EBT: ${snap}`);
console.log(`Brands: ${brnds.length}`);
if (prices.length) console.log(`Prices: $${Math.min(...prices).toFixed(2)} - $${Math.max(...prices).toFixed(2)} (avg $${(prices.reduce((a,b)=>a+b,0)/prices.length).toFixed(2)})`);
console.log(`\nTotal time: ${((Date.now()-start)/1000).toFixed(1)}s`);
console.log(`=== SAVED ${merged.length} PRODUCTS + UPDATED heb.csv ===`);
