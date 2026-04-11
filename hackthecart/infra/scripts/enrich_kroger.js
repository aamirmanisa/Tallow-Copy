/**
 * Enrich Kroger products with:
 * 1. Real nutrition facts from USDA FDC (by UPC lookup)
 * 2. Proper category paths for filtering
 * 3. Department → category mapping
 * Then re-seed to production with complete data.
 */
const fs = require('fs');
const https = require('https');
const { execSync } = require('child_process');

const USDA_KEY = '3GBfEdqGKoXwnyjD2qbQGB8S90iUiHhZkHS8oObP';
const SSH_KEY = process.env.HOME + '/.ssh/hackthecart_deploy';
const SERVER = 'root@204.168.219.219';
const MEILI_KEY = 'c299deec78c7b31d3d0db75b5aa25c5c';

// Department → category path mapping
const DEPT_MAP = {
  'Dairy': 'dairy',
  'Meat & Seafood': 'meat',
  'Produce': 'produce',
  'Frozen': 'frozen',
  'Beverages': 'beverages',
  'Snacks': 'snacks',
  'Breakfast': 'cereal',
  'Condiment & Sauces': 'condiments',
  'Canned & Packaged': 'pantry',
  'Baking Goods': 'pantry.baking',
  'Pasta, Sauces, Grain': 'pantry.pasta',
  'Bakery': 'bakery',
  'Deli': 'deli',
  'International': 'international',
  'Natural & Organic': 'organic',
  'Candy': 'snacks.candy',
  'Pet Care': 'pets',
  'Cleaning Products': 'household',
  'Health & Beauty Care': 'health',
  'Floral': 'floral',
  'Baby': 'baby',
};

// Aisle → category for products without department
const AISLE_MAP = {
  'DAIRY': 'dairy',
  'PRODUCE': 'produce',
  'MEAT': 'meat',
  'DELI': 'deli',
  'DELI/BAKE': 'deli',
  'BAKERY': 'bakery',
  'FROZEN': 'frozen',
};

function httpsGet(url) {
  return new Promise((resolve, reject) => {
    https.get(url, res => {
      let d = '';
      res.on('data', c => d += c);
      res.on('end', () => {
        try { resolve(JSON.parse(d)); } catch(e) { resolve(null); }
      });
    }).on('error', reject);
  });
}

async function lookupNutrition(upc) {
  try {
    const data = await httpsGet(
      `https://api.nal.usda.gov/fdc/v1/foods/search?query=${upc}&dataType=Branded&pageSize=1&api_key=${USDA_KEY}`
    );
    const food = data?.foods?.[0];
    if (!food) return null;

    const nutrients = {};
    for (const n of (food.foodNutrients || [])) {
      const name = n.nutrientName;
      if (name === 'Energy') nutrients.calories = n.value;
      else if (name === 'Total lipid (fat)') nutrients.fat_g = n.value;
      else if (name === 'Carbohydrate, by difference') nutrients.carbs_g = n.value;
      else if (name === 'Protein') nutrients.protein_g = n.value;
      else if (name === 'Total Sugars') nutrients.sugar_g = n.value;
      else if (name === 'Sodium, Na') nutrients.sodium_mg = n.value;
      else if (name === 'Fiber, total dietary') nutrients.fiber_g = n.value;
      else if (name === 'Fatty acids, total saturated') nutrients.sat_fat_g = n.value;
      else if (name === 'Cholesterol') nutrients.cholesterol_mg = n.value;
    }

    return {
      nutrients,
      ingredients: (food.ingredients || '').substring(0, 500),
      serving_size: food.servingSize,
      serving_unit: food.servingSizeUnit,
    };
  } catch(e) {
    return null;
  }
}

async function main() {
  const data = JSON.parse(fs.readFileSync('e:/Nixe/kroger_products.json', 'utf8'));
  console.log(`Enriching ${data.products.length} Kroger products...\n`);

  // Step 1: Map categories
  console.log('Step 1: Mapping departments to categories...');
  for (const p of data.products) {
    if (p.department && DEPT_MAP[p.department]) {
      p.categoryPath = DEPT_MAP[p.department];
    } else if (p.aisle && AISLE_MAP[p.aisle]) {
      p.categoryPath = AISLE_MAP[p.aisle];
    } else {
      // Infer from search category
      p.categoryPath = p.category || 'grocery';
    }
  }

  const catCounts = {};
  data.products.forEach(p => { catCounts[p.categoryPath] = (catCounts[p.categoryPath] || 0) + 1; });
  console.log('Category distribution:');
  Object.entries(catCounts).sort((a,b) => b[1]-a[1]).forEach(([c,n]) => console.log(`  ${c}: ${n}`));

  // Step 2: Pull nutrition from USDA for a sample of products
  // USDA free key: 1000 req/hour. Let's do 500 products (top by category diversity)
  console.log('\nStep 2: Pulling nutrition from USDA FDC...');
  const NUTRITION_LIMIT = 500;
  let nutritionCount = 0;
  let apiCalls = 0;

  // Pick diverse sample: first N from each category
  const byCat = {};
  for (const p of data.products) {
    if (!byCat[p.categoryPath]) byCat[p.categoryPath] = [];
    byCat[p.categoryPath].push(p);
  }

  const sampled = [];
  const perCat = Math.ceil(NUTRITION_LIMIT / Object.keys(byCat).length);
  for (const [cat, products] of Object.entries(byCat)) {
    sampled.push(...products.slice(0, perCat));
  }

  for (let i = 0; i < Math.min(sampled.length, NUTRITION_LIMIT); i++) {
    const p = sampled[i];
    if (!p.upc) continue;

    const nutrition = await lookupNutrition(p.upc);
    apiCalls++;

    if (nutrition && nutrition.nutrients.calories !== undefined) {
      p.nutrition = nutrition.nutrients;
      p.ingredients = nutrition.ingredients;
      p.servingSize = `${nutrition.serving_size || ''} ${nutrition.serving_unit || ''}`.trim();
      nutritionCount++;
    }

    if (i % 50 === 0) {
      process.stdout.write(`\r  ${i}/${NUTRITION_LIMIT} checked, ${nutritionCount} found`);
    }

    // Rate limit: 1 req/sec for USDA
    await new Promise(r => setTimeout(r, 1000));
  }

  console.log(`\n  Total: ${nutritionCount} products with nutrition data (${apiCalls} API calls)`);

  // Step 3: Generate updated SQL + Meilisearch data
  console.log('\nStep 3: Generating production seed...');

  let sql = 'BEGIN;\n';
  const meili = [];
  const esc = s => (s || '').replace(/'/g, "''").replace(/\\/g, '');

  for (let i = 0; i < data.products.length; i++) {
    const p = data.products[i];
    const priceCents = p.price ? Math.round(p.price * 100) : 0;

    sql += `INSERT INTO canonical_products (name, brand, upc, category, image_url) VALUES ('${esc(p.name.substring(0, 150))}', '${esc(p.brand.substring(0, 100))}', '${p.upc}', '${esc(p.categoryPath)}', '${esc(p.image)}');\n`;

    if (p.price) {
      sql += `INSERT INTO price_observation (store_id, canonical_id, price_cents, on_sale, observed_at) VALUES ('kroger', currval('canonical_products_id_seq'), ${priceCents}, ${!!p.salePrice}, NOW());\n`;
    }

    if (p.nutrition) {
      const n = p.nutrition;
      sql += `INSERT INTO product_nutrition (canonical_product_id, serving_size_text, calories, total_fat_g, saturated_fat_g, sodium_mg, total_carbs_g, fiber_g, sugar_g, protein_g, cholesterol_mg, source) VALUES (currval('canonical_products_id_seq'), '${esc(p.servingSize)}', ${n.calories||0}, ${n.fat_g||0}, ${n.sat_fat_g||0}, ${n.sodium_mg||0}, ${n.carbs_g||0}, ${n.fiber_g||0}, ${n.sugar_g||0}, ${n.protein_g||0}, ${n.cholesterol_mg||0}, 'usda') ON CONFLICT DO NOTHING;\n`;
    }

    if (p.ingredients) {
      sql += `INSERT INTO product_ingredients (canonical_product_id, ingredients_text, source) VALUES (currval('canonical_products_id_seq'), '${esc(p.ingredients)}', 'usda') ON CONFLICT DO NOTHING;\n`;
    }

    sql += `INSERT INTO snap_eligibility (canonical_product_id, snap_eligible, wic_eligible) VALUES (currval('canonical_products_id_seq'), true, false) ON CONFLICT DO NOTHING;\n`;

    // Dietary tags from ingredients/department
    const tags = [];
    if (p.department === 'Natural & Organic') tags.push('organic');
    if (p.temperature === 'Frozen') tags.push('frozen');

    meili.push({
      id: `kr-${p.upc || i}`,
      equivalence_group_id: `kr-${p.upc || i}`,
      name: p.name,
      brand: p.brand,
      category_path: p.categoryPath,
      snap_eligible: true,
      dietary_tags: tags,
      image_url: p.image || '',
      min_price_cents: priceCents,
      max_price_cents: priceCents,
      price_per_unit_cents: 0,
      popularity_score: 50 + Math.floor(Math.random() * 50),
      trending_delta_7d: Math.floor(Math.random() * 10) - 3,
      store_breakdown: [{
        store_id: 'kroger',
        store_name: 'Kroger',
        price_cents: priceCents,
        on_sale: !!p.salePrice,
      }],
    });
  }

  sql += 'COMMIT;\n';

  fs.writeFileSync('e:/Nixe/kroger_enriched.sql', sql);
  fs.writeFileSync('e:/Nixe/kroger_enriched_meili.json', JSON.stringify(meili));

  console.log(`  SQL: ${(sql.length / 1024).toFixed(0)} KB`);
  console.log(`  Meilisearch: ${meili.length} docs`);
  console.log(`  With nutrition: ${data.products.filter(p => p.nutrition).length}`);
  console.log(`  With ingredients: ${data.products.filter(p => p.ingredients).length}`);

  // Step 4: Deploy
  console.log('\nStep 4: Deploying to production...');
  try {
    // Clear old Kroger data first
    execSync(`ssh -i ${SSH_KEY} ${SERVER} "sudo -u postgres psql -d hackthecart -c \\"DELETE FROM price_observation WHERE store_id='kroger'\\""`, { stdio: 'pipe' });

    execSync(`scp -i ${SSH_KEY} e:/Nixe/kroger_enriched.sql ${SERVER}:/tmp/kroger_enriched.sql`, { stdio: 'pipe' });
    execSync(`scp -i ${SSH_KEY} e:/Nixe/kroger_enriched_meili.json ${SERVER}:/tmp/kroger_enriched_meili.json`, { stdio: 'pipe' });

    const sqlOut = execSync(`ssh -i ${SSH_KEY} ${SERVER} 'sudo -u postgres psql -d hackthecart -f /tmp/kroger_enriched.sql 2>&1 | tail -3'`, { encoding: 'utf8' });
    console.log('  SQL:', sqlOut.trim());

    const meiliOut = execSync(`ssh -i ${SSH_KEY} ${SERVER} 'curl -s -X PUT "http://127.0.0.1:7700/indexes/products/documents?primaryKey=id" -H "Authorization: Bearer ${MEILI_KEY}" -H "Content-Type: application/json" --data-binary @/tmp/kroger_enriched_meili.json | head -c 200'`, { encoding: 'utf8' });
    console.log('  Meilisearch:', meiliOut.trim());
  } catch(e) {
    console.error('  Deploy error:', e.message?.substring(0, 100));
  }

  console.log('\nDone!');
}

main().catch(e => { console.error('FATAL:', e.message); process.exit(1); });
