/**
 * H-E-B FINAL SCRAPER — COMPLETE DATA VIA GRAPHQL PERSISTED QUERY
 * Gets: UPC, nutrition, ingredients, allergens, price, images, SNAP, category, size
 * Speed: 36,000+ products/min (no browser, no auth, no Incapsula)
 */
import { writeFileSync, readFileSync } from 'fs';
import https from 'https';

const CONCURRENCY = 20;
const STORE_ID = '680';
const HASH = '33606eddd452a659bdca241515df51d516ac5ec2d3904a147701f804b3e39bc3';

function gqlBatch(queries) {
  return new Promise(resolve => {
    const body = JSON.stringify(queries);
    const req = https.request({
      hostname: 'api-edge.heb-ecom-api.hebdigital-prd.com',
      path: '/graphql',
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'Content-Length': Buffer.byteLength(body), 'User-Agent': 'Mozilla/5.0' },
      timeout: 30000,
    }, res => {
      let d = '';
      res.on('data', c => d += c);
      res.on('end', () => { try { resolve(JSON.parse(d)); } catch { resolve(null); } });
    });
    req.on('error', () => resolve(null));
    req.on('timeout', () => { req.destroy(); resolve(null); });
    req.write(body);
    req.end();
  });
}

function buildQuery(productId) {
  return {
    operationName: 'ProductDetailsPage',
    variables: { id: productId, storeId: STORE_ID, storeIdInt: parseInt(STORE_ID), isAuthenticated: false, shoppingContext: 'EXPLORE_MY_STORE' },
    extensions: { persistedQuery: { version: 1, sha256Hash: HASH } },
  };
}

function extract(data) {
  const p = data?.data?.productDetailsPage?.product;
  if (!p) return null;

  const sku = p.skus?.[0] || {};
  const prices = sku.contextPrices || [];
  const inStorePrice = prices.find(pr => pr.context === 'IN_STORE') || prices[0] || {};

  const nutr = p.nutritionLabels?.[0] || {};
  const nutrients = {};
  for (const n of (nutr.nutrients || [])) {
    const title = (n.title || '').toLowerCase();
    const val = n.unit || '';
    if (title.includes('total fat')) nutrients.fat = val;
    else if (title.includes('sodium')) nutrients.sodium = val;
    else if (title.includes('total carb')) nutrients.carbs = val;
    else if (title.includes('protein')) nutrients.protein = val;
    else if (title.includes('cholesterol')) nutrients.cholesterol = val;

    for (const sub of (n.subItems || [])) {
      const st = (sub.title || '').toLowerCase();
      if (st.includes('dietary fiber') || st.includes('fiber')) nutrients.fiber = sub.unit || '';
      if (st.includes('total sugars') || st.includes('sugars')) nutrients.sugar = sub.unit || '';
    }
  }

  // Lifestyles → dietary tags
  const tags = [];
  for (const l of (p.lifestyles || [])) {
    const name = (l.description || '').toLowerCase();
    if (name.includes('snap') || name.includes('ebt')) tags.push('snap_eligible');
    if (name.includes('organic')) tags.push('organic');
    if (name.includes('gluten')) tags.push('gluten_free');
    if (name.includes('vegan')) tags.push('vegan');
    if (name.includes('kosher')) tags.push('kosher');
    if (name.includes('local')) tags.push('local');
    if (name.includes('non-gmo') || name.includes('non gmo')) tags.push('non_gmo');
  }

  return {
    id: p.productId,
    upc: sku.twelveDigitUPC || '',
    name: p.displayName || '',
    brand: p.brand?.name || '',
    category: p.productCategory?.name || '',
    size: sku.customerFriendlySize || '',
    snap: p.isEbtSnapProduct || false,
    price: inStorePrice?.listPrice?.amount || inStorePrice?.salePrice?.amount || '',
    salePrice: inStorePrice?.salePrice?.amount || '',
    onSale: inStorePrice?.isOnSale || false,
    image: p.carouselImageUrls?.[0] || '',
    images: (p.carouselImageUrls || []).length,
    ingredients: (p.ingredientStatement || '').replace(/\|/g, ' '),
    allergens: (p.safetyWarning || '').replace(/\|/g, ' '),
    description: (p.productDescription || '').replace(/\|/g, ' ').replace(/<[^>]+>/g, ' ').substring(0, 300),
    calories: nutr.calories || '',
    servingSize: nutr.servingSize || '',
    fat: nutrients.fat || '',
    sodium: nutrients.sodium || '',
    carbs: nutrients.carbs || '',
    sugar: nutrients.sugar || '',
    protein: nutrients.protein || '',
    fiber: nutrients.fiber || '',
    cholesterol: nutrients.cholesterol || '',
    tags: tags.join(','),
    inventory: p.inventory?.inventoryState || '',
    primoPick: p.isPrimoPick || false,
  };
}

async function main() {
  console.log('=== H-E-B FINAL SCRAPER — EVERYTHING VIA GRAPHQL ===');
  console.log(`Store: ${STORE_ID} (Grand Parkway), Concurrency: ${CONCURRENCY}\n`);

  // Load product IDs
  const csvPath = '../../import/data/heb_products.csv';
  const lines = readFileSync(csvPath, 'utf8').split('\n').slice(1).filter(l => l.trim());
  const productIds = lines.map(l => {
    const url = l.split('|')[4] || '';
    return url.match(/\/(\d+)$/)?.[1] || '';
  }).filter(Boolean);

  // Deduplicate
  const uniqueIds = [...new Set(productIds)];
  console.log(`Products to scrape: ${uniqueIds.length}\n`);

  const results = [];
  const startTime = Date.now();
  const BATCH = 10; // products per GraphQL batch request

  for (let i = 0; i < uniqueIds.length; i += BATCH * CONCURRENCY) {
    const megaBatch = uniqueIds.slice(i, i + BATCH * CONCURRENCY);
    const groups = [];
    for (let g = 0; g < megaBatch.length; g += BATCH) {
      groups.push(megaBatch.slice(g, g + BATCH));
    }

    const fetchPromises = groups.map(group => gqlBatch(group.map(buildQuery)));
    const responses = await Promise.all(fetchPromises);

    let batchUPCs = 0;
    let batchNutrition = 0;
    for (let g = 0; g < groups.length; g++) {
      const resp = responses[g];
      if (!resp || !Array.isArray(resp)) continue;
      for (let j = 0; j < groups[g].length; j++) {
        const d = extract(resp[j]);
        if (d) {
          results.push(d);
          if (d.upc) batchUPCs++;
          if (d.calories) batchNutrition++;
        }
      }
    }

    const elapsed = ((Date.now() - startTime) / 60000).toFixed(2);
    const rate = Math.round(results.length / Math.max(parseFloat(elapsed), 0.01));
    if (i % (BATCH * CONCURRENCY * 5) === 0 || i + BATCH * CONCURRENCY >= uniqueIds.length) {
      console.log(`[${Math.min(i + megaBatch.length, uniqueIds.length)}/${uniqueIds.length}] UPCs: ${batchUPCs} | nutrition: ${batchNutrition} | total: ${results.length} | ${elapsed}m | ${rate}/min`);
    }
  }

  // Save
  const header = 'heb_id|upc|name|brand|category|size|snap|price|sale_price|on_sale|image|ingredients|allergens|calories|serving_size|fat|sodium|carbs|sugar|protein|fiber|cholesterol|tags|inventory|description';
  const csvLines = results.map(r =>
    `${r.id}|${r.upc}|${r.name}|${r.brand}|${r.category}|${r.size}|${r.snap}|${r.price}|${r.salePrice}|${r.onSale}|${r.image}|${r.ingredients}|${r.allergens}|${r.calories}|${r.servingSize}|${r.fat}|${r.sodium}|${r.carbs}|${r.sugar}|${r.protein}|${r.fiber}|${r.cholesterol}|${r.tags}|${r.inventory}|${r.description}`
  );
  writeFileSync('../../import/data/heb_complete.csv', [header, ...csvLines].join('\n'));

  const elapsed = ((Date.now() - startTime) / 1000).toFixed(1);
  const withUPC = results.filter(r => r.upc).length;
  const withNutrition = results.filter(r => r.calories).length;
  const withIngredients = results.filter(r => r.ingredients).length;
  const withPrice = results.filter(r => r.price).length;

  console.log(`\n=== COMPLETE: ${results.length} products in ${elapsed}s ===`);
  console.log(`  UPCs: ${withUPC} (${(withUPC*100/results.length).toFixed(0)}%)`);
  console.log(`  Nutrition: ${withNutrition} (${(withNutrition*100/results.length).toFixed(0)}%)`);
  console.log(`  Ingredients: ${withIngredients} (${(withIngredients*100/results.length).toFixed(0)}%)`);
  console.log(`  Prices: ${withPrice} (${(withPrice*100/results.length).toFixed(0)}%)`);
  console.log(`  Rate: ${Math.round(results.length / parseFloat(elapsed) * 60)}/min`);
}

main().catch(e => { console.error(e); process.exit(1); });
