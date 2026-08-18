// H-E-B — Fill missing nutrition + ingredients for ALL products
// Re-fetches ProductDetailsPage for every product missing data

import fs from 'fs';

const API = 'https://api-edge.heb-ecom-api.hebdigital-prd.com/graphql';
const H = {
  'content-type': 'application/json',
  'user-agent': 'MyHEB/5.9.0.60733 (iOS 18.7.2; iPhone16,2) CFNetwork/1.0 Darwin/24.6.0',
};
const STORE = 744;
const DETAIL_HASH = '33606eddd452a659bdca241515df51d516ac5ec2d3904a147701f804b3e39bc3';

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
console.log('=== H-E-B FILL MISSING NUTRITION + INGREDIENTS ===\n');

const catalog = JSON.parse(fs.readFileSync('hackthecart/infra/scripts/heb_data/heb_full_catalog.json'));
console.log(`Total products: ${catalog.length}`);

// Find products missing nutrition OR ingredients
const missing = catalog.filter(p => !p.calories || !p.ingredients);
console.log(`Missing nutrition or ingredients: ${missing.length}\n`);

// Build lookup map by id
const byId = new Map();
catalog.forEach((p, i) => byId.set(p.id, i));

// Fetch details in batches of 30
let updated = 0;
let newNutrition = 0;
let newIngredients = 0;
let errors = 0;

for (let i = 0; i < missing.length; i += 30) {
  const batch = missing.slice(i, i + 30);
  const results = await Promise.all(batch.map(p => getDetail(p.id).catch(() => ({ error: true }))));

  results.forEach((result, j) => {
    if (result.error) { errors++; return; }
    const p = result?.data?.productDetailsPage?.product;
    if (!p) { errors++; return; }

    const idx = byId.get(batch[j].id);
    if (idx === undefined) return;

    const existing = catalog[idx];
    let changed = false;

    // Update ingredients if missing
    if (!existing.ingredients && p.ingredientStatement) {
      existing.ingredients = p.ingredientStatement;
      newIngredients++;
      changed = true;
    }

    // Update nutrition if missing
    if (!existing.calories && p.nutritionLabels?.[0]) {
      const nutr = p.nutritionLabels[0];
      existing.calories = nutr.calories || '';
      existing.servingSize = nutr.servingSize || '';
      existing.servings = nutr.servingsPerContainer || '';
      const nutrients = {};
      if (nutr.nutrients) {
        nutr.nutrients.forEach(n => {
          nutrients[n.title] = { amount: n.unit, dv: n.percentage };
          if (n.subItems) n.subItems.forEach(s => { nutrients[s.title] = { amount: s.unit, dv: s.percentage }; });
        });
      }
      existing.nutrients = nutrients;
      newNutrition++;
      changed = true;
    }

    // Update description if empty
    if (!existing.description && p.productDescription) {
      existing.description = p.productDescription;
      changed = true;
    }

    // Update safety/prep if empty
    if (!existing.safety && p.safetyWarning) existing.safety = p.safetyWarning;
    if (!existing.prep && p.preparationInstructions) existing.prep = p.preparationInstructions;

    // Update lifestyles if empty
    if ((!existing.lifestyles || existing.lifestyles.length === 0) && p.lifestyles?.length > 0) {
      existing.lifestyles = p.lifestyles.map(l => l.formattedName);
    }

    // Update SNAP
    if (p.isEbtSnapProduct && !existing.snap) {
      existing.snap = true;
    }

    if (changed) updated++;
  });

  if (i % 300 === 0) {
    const pct = Math.round((i / missing.length) * 100);
    const elapsed = ((Date.now() - start) / 1000).toFixed(0);
    process.stdout.write(`  ${i}/${missing.length} (${pct}%) | +${newNutrition} nutr, +${newIngredients} ingr | ${elapsed}s\r`);
  }
}

console.log(`\n\nDone: ${updated} products updated`);
console.log(`  New nutrition: +${newNutrition}`);
console.log(`  New ingredients: +${newIngredients}`);
console.log(`  Errors: ${errors}`);

// Save updated catalog
fs.writeFileSync('hackthecart/infra/scripts/heb_data/heb_full_catalog.json', JSON.stringify(catalog, null, 2));

// Stats
const nowNutr = catalog.filter(p => p.calories).length;
const nowIngr = catalog.filter(p => p.ingredients).length;
console.log(`\nAfter fill:`);
console.log(`  Nutrition: ${nowNutr}/${catalog.length} (${Math.round(nowNutr/catalog.length*100)}%)`);
console.log(`  Ingredients: ${nowIngr}/${catalog.length} (${Math.round(nowIngr/catalog.length*100)}%)`);
console.log(`\nTime: ${((Date.now() - start) / 1000).toFixed(1)}s`);
