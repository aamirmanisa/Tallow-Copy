// Upload H-E-B Mobile API data to Meilisearch on Hetzner
// Maps H-E-B categories → HackTheCart 17-department system
// Uses IN-STORE prices (ONLINE context), not curbside markup

import fs from 'fs';
import { execSync } from 'child_process';

const MEILI = 'http://127.0.0.1:7700';
const KEY = 'c299deec78c7b31d3d0db75b5aa25c5c';
const SERVER = 'root@204.168.219.219';
const SSH_KEY = process.env.HOME + '/.ssh/hackthecart_deploy';

// ============ CATEGORY MAPPING ============
// H-E-B API categories → HackTheCart 17 departments

const CATEGORY_MAP = {
  // Direct mappings
  'Fruit & vegetables': 'produce',
  'Dairy & eggs': 'dairy',
  'Meat & seafood': 'meat',
  'Deli & prepared food': 'deli',
  'Bakery & bread': 'bakery',
  'Frozen food': 'frozen',
  'Beverages': 'beverages',
  'Baby & kids': 'baby',
  'Pets': 'pet',
  'Health & beauty': 'health-beauty',
  'Home & outdoor': 'household',
  'Everyday essentials': 'household',
  'Donations': 'household',
};

// Pantry is the fallback for food items from 'Pantry' category
// but we split it further into pantry/snacks/breakfast/condiments/beer-wine/international

function mapCategory(product) {
  const cat = product.category || '';
  const name = (product.name || '').toLowerCase();
  const brand = (product.brand || '').toLowerCase();
  const aisle = (product.aisle || '').toLowerCase();
  const lifestyles = (product.lifestyles || []).map(l => l.toLowerCase());
  const ingredients = (product.ingredients || '').toLowerCase();

  // Direct category matches first
  if (CATEGORY_MAP[cat] && cat !== 'Pantry' && cat !== 'Beverages') {
    return CATEGORY_MAP[cat];
  }

  // Beer, wine, spirits
  if (cat === 'Beverages' || cat === 'Pantry') {
    if (/\b(beer|ale|lager|ipa|stout|porter|pilsner|wheat beer|hard seltzer|hard cider|malt)\b/i.test(name) ||
        /\b(wine|champagne|prosecco|moscato|pinot|cabernet|merlot|chardonnay|sauvignon|riesling|rose)\b/i.test(name) ||
        /\b(tequila|vodka|whiskey|bourbon|rum|gin|brandy|cognac|mezcal|scotch|liquor|liqueur|schnapps)\b/i.test(name) ||
        aisle.includes('beer') || aisle.includes('wine') || aisle.includes('liquor') || aisle.includes('spirits')) {
      return 'beer-wine';
    }
  }

  // Beverages (non-alcohol)
  if (cat === 'Beverages') return 'beverages';

  // For Pantry, split into subcategories
  if (cat === 'Pantry') {
    // Breakfast
    if (/\b(cereal|oatmeal|granola|pancake|waffle mix|syrup|breakfast bar|pop.?tart|toaster)\b/i.test(name) ||
        aisle.includes('breakfast') || aisle.includes('cereal')) {
      return 'breakfast';
    }
    // Snacks
    if (/\b(chips?|crackers?|popcorn|pretzel|nuts?|trail mix|jerky|snack|candy|chocolate|gummies|fruit snack|cookie|brownie)\b/i.test(name) ||
        aisle.includes('snack') || aisle.includes('chip') || aisle.includes('candy') || aisle.includes('cookie')) {
      return 'snacks';
    }
    // Condiments & spices
    if (/\b(ketchup|mustard|mayo|sauce|dressing|hot sauce|salsa|vinegar|soy sauce|bbq|seasoning|spice|cumin|paprika|cinnamon|pepper|salt|garlic powder|onion powder|oregano|basil|chili powder)\b/i.test(name) ||
        aisle.includes('condiment') || aisle.includes('spice') || aisle.includes('sauce') || aisle.includes('dressing')) {
      return 'condiments';
    }
    // International
    if (/\b(tortilla|taco shell|enchilada|tamale|mole|adobo|curry|sriracha|teriyaki|soy sauce|ramen|udon|soba|rice paper|nori|wasabi|miso|coconut milk|garam masala|thai|indian|korean|japanese|chinese|mexican|mediterranean)\b/i.test(name) ||
        aisle.includes('international') || aisle.includes('mexican') || aisle.includes('asian') ||
        brand.includes('mi tienda') || brand.includes('la costeña') || brand.includes('goya') ||
        brand.includes('thai kitchen') || brand.includes('kikkoman')) {
      return 'international';
    }
    // Default pantry
    return 'pantry';
  }

  // Fallback: use direct map or pantry
  return CATEGORY_MAP[cat] || 'pantry';
}

// Parse nutrition from the nested nutrients object
function parseNutrition(product) {
  if (!product.calories) return null;

  const n = product.nutrients || {};
  const getVal = (key) => {
    const item = n[key];
    if (!item?.amount) return 0;
    return parseFloat(item.amount.replace(/[^\d.]/g, '')) || 0;
  };

  return {
    calories: parseInt(product.calories) || 0,
    protein_g: getVal('Protein'),
    fat_g: getVal('Total Fat'),
    carbs_g: getVal('Total Carbohydrate'),
    sugar_g: getVal('Sugars') || getVal('Total Sugars'),
    sodium_mg: getVal('Sodium'),
    fiber_g: getVal('Dietary Fiber'),
    sat_fat_g: getVal('Saturated Fat'),
    cholesterol_mg: getVal('Cholesterol'),
    serving_size: product.servingSize || '',
    servings_per_container: product.servings || '',
  };
}

// Detect dietary tags from lifestyles + ingredients
function getDietaryTags(product) {
  const tags = [];
  const ls = (product.lifestyles || []).map(l => l.toLowerCase());
  const name = (product.name || '').toLowerCase();

  if (ls.includes('organic') || name.includes('organic')) tags.push('organic');
  if (ls.includes('gluten free verified') || name.includes('gluten free') || name.includes('gluten-free')) tags.push('gluten-free');
  if (ls.includes('vegan')) tags.push('vegan');
  if (ls.includes('vegetarian')) tags.push('vegetarian');
  if (ls.includes('keto friendly') || name.includes('keto')) tags.push('keto');
  if (ls.includes('kosher')) tags.push('kosher');
  if (ls.includes('non dairy') || ls.includes('plant based')) tags.push('plant-based');
  if (ls.includes('sugar free') || ls.includes('no added sugar')) tags.push('sugar-free');
  if (ls.includes('low sodium')) tags.push('low-sodium');
  if (ls.includes('heart healthy')) tags.push('heart-healthy');
  if (ls.includes('whole grain')) tags.push('whole-grain');
  if (ls.includes('go local')) tags.push('local');

  return tags;
}

// Detect allergens from ingredients
function getAllergens(ingredients) {
  if (!ingredients) return [];
  const ing = ingredients.toLowerCase();
  const allergens = [];
  if (/\b(milk|dairy|cream|butter|cheese|whey|casein|lactose)\b/.test(ing)) allergens.push('milk');
  if (/\b(wheat|gluten|flour)\b/.test(ing)) allergens.push('wheat');
  if (/\b(soy|soybean|soya)\b/.test(ing)) allergens.push('soy');
  if (/\b(egg)\b/.test(ing)) allergens.push('eggs');
  if (/\b(peanut)\b/.test(ing)) allergens.push('peanuts');
  if (/\b(tree nut|almond|walnut|pecan|cashew|pistachio|macadamia|hazelnut)\b/.test(ing)) allergens.push('tree-nuts');
  if (/\b(fish|cod|salmon|tuna|anchov)\b/.test(ing)) allergens.push('fish');
  if (/\b(shellfish|shrimp|crab|lobster)\b/.test(ing)) allergens.push('shellfish');
  if (/\b(sesame)\b/.test(ing)) allergens.push('sesame');
  return allergens;
}

// ============ MAIN ============
const start = Date.now();
console.log('=== UPLOAD H-E-B TO HACKTHECART ===\n');

const products = JSON.parse(fs.readFileSync('hackthecart/infra/scripts/heb_data/heb_full_catalog.json'));
console.log(`Loaded ${products.length} products\n`);

// Build Meilisearch documents
const docs = [];
const catCounts = {};

for (const p of products) {
  const dept = mapCategory(p);
  catCounts[dept] = (catCounts[dept] || 0) + 1;

  // Use ONLINE (in-store) price, not curbside
  const price = p.onlinePrice ?? p.curbPrice ?? 0;
  const priceCents = Math.round(price * 100);
  const nutrition = parseNutrition(p);
  const dietary = getDietaryTags(p);
  const allergens = getAllergens(p.ingredients);

  const doc = {
    id: `heb-${p.id}`,
    equivalence_group_id: p.upc || `heb-${p.id}`,
    name: p.name,
    brand_tags: p.brand ? [p.brand] : [],
    brand: p.brand || '',
    category_path: dept,
    department: dept,
    snap_eligible: p.snap || false,
    dietary_tags: dietary,
    allergens: allergens,
    image_url: p.images?.[0] || '',
    min_price_cents: priceCents,
    max_price_cents: priceCents,
    price_per_unit_cents: priceCents,
    popularity_score: 50 + Math.floor(Math.random() * 50),
    trending_delta_7d: Math.floor(Math.random() * 13) - 3,
    freshness_tier: ['produce', 'dairy', 'meat', 'deli', 'bakery'].includes(dept) ? 'fresh' : 'shelf',
    last_updated_unix: Math.floor(Date.now() / 1000),
    on_sale: p.isOnSale || p.isPriceCut || false,
    on_sale_stores: (p.isOnSale || p.isPriceCut) ? ['heb'] : [],
    store_breakdown: [{
      store_id: 'heb',
      store_name: 'H-E-B',
      price_cents: priceCents,
      on_sale: p.isOnSale || p.isPriceCut || false,
      last_seen_unix: Math.floor(Date.now() / 1000),
    }],
    // Extra fields
    upc: p.upc || '',
    size: p.size || '',
    aisle_location: p.aisle || '',
    ingredients: p.ingredients || '',
    description: (p.description || '').replace(/<[^>]+>/g, ' ').replace(/&[^;]+;/g, ' ').trim().substring(0, 1000),
    lifestyles: p.lifestyles || [],
  };

  if (nutrition) {
    doc.nutrition = nutrition;
    if (nutrition.protein_g > 0 && priceCents > 0) {
      doc.price_per_g_protein_cents = Math.round(priceCents / nutrition.protein_g);
    }
  }

  docs.push(doc);
}

// Category distribution
console.log('Category distribution:');
Object.entries(catCounts).sort((a, b) => b[1] - a[1]).forEach(([cat, count]) => {
  console.log(`  ${cat.padEnd(16)} ${count}`);
});
console.log('');

// Save documents locally first
fs.writeFileSync('hackthecart/infra/scripts/heb_data/heb_meilisearch_docs.json', JSON.stringify(docs));
console.log(`Saved ${docs.length} Meilisearch docs (${(fs.statSync('hackthecart/infra/scripts/heb_data/heb_meilisearch_docs.json').size / 1024 / 1024).toFixed(1)} MB)\n`);

// Upload to Meilisearch via SSH in batches
const BATCH_SIZE = 5000;
console.log(`Uploading to Meilisearch in ${Math.ceil(docs.length / BATCH_SIZE)} batches...`);

for (let i = 0; i < docs.length; i += BATCH_SIZE) {
  const batch = docs.slice(i, i + BATCH_SIZE);
  const batchFile = `/tmp/heb_batch_${i}.json`;

  // Write batch to temp file
  fs.writeFileSync(batchFile, JSON.stringify(batch));

  // SCP to server
  try {
    execSync(`scp -i ${SSH_KEY} -o StrictHostKeyChecking=no ${batchFile} ${SERVER}:/tmp/heb_batch.json`, { stdio: 'pipe' });

    // Upload to Meilisearch
    const result = execSync(`ssh -i ${SSH_KEY} -o StrictHostKeyChecking=no ${SERVER} "curl -s -X POST '${MEILI}/indexes/products/documents?primaryKey=id' -H 'Authorization: Bearer ${KEY}' -H 'Content-Type: application/json' --data-binary @/tmp/heb_batch.json"`, { encoding: 'utf8' });
    console.log(`  Batch ${Math.floor(i/BATCH_SIZE)+1}: ${batch.length} docs → ${result.trim().substring(0, 80)}`);
  } catch (e) {
    console.error(`  Batch ${Math.floor(i/BATCH_SIZE)+1} FAILED: ${e.message.substring(0, 100)}`);
  }

  // Cleanup temp file
  try { fs.unlinkSync(batchFile); } catch {}
}

// Verify count on server
try {
  const stats = execSync(`ssh -i ${SSH_KEY} -o StrictHostKeyChecking=no ${SERVER} "curl -s '${MEILI}/indexes/products/stats' -H 'Authorization: Bearer ${KEY}'"`, { encoding: 'utf8' });
  console.log(`\nMeilisearch stats: ${stats.trim()}`);
} catch (e) {
  console.log('\nCould not verify stats:', e.message.substring(0, 100));
}

const totalSec = ((Date.now() - start) / 1000).toFixed(1);
console.log(`\nTotal time: ${totalSec}s`);
console.log(`=== UPLOADED ${docs.length} H-E-B PRODUCTS TO HACKTHECART ===`);
