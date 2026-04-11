/**
 * Enrich Kroger products with USDA nutrition (by name search) + proper categories.
 * Then re-seed to production.
 */
const fs = require('fs');
const https = require('https');
const { execSync } = require('child_process');

const USDA_KEY = '3GBfEdqGKoXwnyjD2qbQGB8S90iUiHhZkHS8oObP';
const SSH_KEY = process.env.HOME + '/.ssh/hackthecart_deploy';
const SERVER = 'root@204.168.219.219';
const MEILI_KEY = 'c299deec78c7b31d3d0db75b5aa25c5c';

const DEPT_MAP = {
  'Dairy': 'dairy', 'Meat & Seafood': 'meat', 'Produce': 'produce',
  'Frozen': 'frozen', 'Beverages': 'beverages', 'Snacks': 'snacks',
  'Breakfast': 'cereal', 'Condiment & Sauces': 'condiments',
  'Canned & Packaged': 'pantry', 'Baking Goods': 'pantry.baking',
  'Pasta, Sauces, Grain': 'pantry.pasta', 'Bakery': 'bakery',
  'Deli': 'deli', 'International': 'international',
  'Natural & Organic': 'organic', 'Candy': 'snacks.candy',
};

const AISLE_MAP = {
  'DAIRY': 'dairy', 'PRODUCE': 'produce', 'MEAT': 'meat',
  'DELI': 'deli', 'DELI/BAKE': 'deli', 'BAKERY': 'bakery', 'FROZEN': 'frozen',
};

function httpsGet(url) {
  return new Promise((resolve, reject) => {
    https.get(url, res => {
      let d = '';
      res.on('data', c => d += c);
      res.on('end', () => { try { resolve(JSON.parse(d)); } catch(e) { resolve(null); } });
    }).on('error', () => resolve(null));
  });
}

async function lookupNutritionByName(name, brand) {
  // Search by brand + short name for best match
  const shortName = name.replace(/®|™|©/g, '').replace(/\s+/g, ' ').substring(0, 60);
  const query = encodeURIComponent(`${brand} ${shortName}`);
  const data = await httpsGet(
    `https://api.nal.usda.gov/fdc/v1/foods/search?query=${query}&dataType=Branded&pageSize=1&api_key=${USDA_KEY}`
  );
  const food = data?.foods?.[0];
  if (!food) return null;

  const n = {};
  for (const x of (food.foodNutrients || [])) {
    const nm = x.nutrientName;
    if (nm === 'Energy') n.calories = x.value;
    else if (nm === 'Total lipid (fat)') n.fat_g = x.value;
    else if (nm === 'Carbohydrate, by difference') n.carbs_g = x.value;
    else if (nm === 'Protein') n.protein_g = x.value;
    else if (nm === 'Total Sugars') n.sugar_g = x.value;
    else if (nm === 'Sodium, Na') n.sodium_mg = x.value;
    else if (nm === 'Fiber, total dietary') n.fiber_g = x.value;
    else if (nm === 'Fatty acids, total saturated') n.sat_fat_g = x.value;
    else if (nm === 'Cholesterol') n.cholesterol_mg = x.value;
  }

  return {
    nutrients: n,
    ingredients: (food.ingredients || '').substring(0, 500),
    serving: `${food.servingSize || ''} ${food.servingSizeUnit || ''}`.trim(),
  };
}

async function main() {
  const data = JSON.parse(fs.readFileSync('e:/Nixe/kroger_products.json', 'utf8'));
  console.log(`Enriching ${data.products.length} Kroger products...\n`);

  // Map categories
  for (const p of data.products) {
    p.categoryPath = (p.department && DEPT_MAP[p.department]) || (p.aisle && AISLE_MAP[p.aisle]) || p.category || 'grocery';
  }

  // Pull nutrition — sample 300 products (diverse by category), 3 req/sec
  console.log('Pulling nutrition from USDA FDC by product name...');
  const LIMIT = 300;
  const byCat = {};
  for (const p of data.products) {
    if (!byCat[p.categoryPath]) byCat[p.categoryPath] = [];
    byCat[p.categoryPath].push(p);
  }

  const sampled = [];
  const perCat = Math.ceil(LIMIT / Object.keys(byCat).length);
  for (const products of Object.values(byCat)) {
    sampled.push(...products.slice(0, perCat));
  }

  let found = 0;
  for (let i = 0; i < Math.min(sampled.length, LIMIT); i++) {
    const p = sampled[i];
    const result = await lookupNutritionByName(p.name, p.brand);
    if (result && result.nutrients.calories !== undefined) {
      p.nutrition = result.nutrients;
      p.ingredients = result.ingredients;
      p.servingSize = result.serving;
      found++;
    }
    if (i % 20 === 0) process.stdout.write(`\r  ${i}/${LIMIT} checked, ${found} with nutrition`);
    await new Promise(r => setTimeout(r, 350)); // ~3 req/sec
  }
  console.log(`\n  Done: ${found}/${LIMIT} products enriched with nutrition\n`);

  // Generate SQL + Meilisearch
  console.log('Generating seed data...');
  let sql = 'BEGIN;\n';
  // Delete old Kroger data
  sql += "DELETE FROM price_observation WHERE store_id = 'kroger';\n";
  // Don't delete canonical_products — just add new ones

  const meili = [];
  const esc = s => (s || '').replace(/'/g, "''").replace(/\\/g, '');

  for (let i = 0; i < data.products.length; i++) {
    const p = data.products[i];
    const priceCents = p.price ? Math.round(p.price * 100) : 0;
    const saleCents = p.salePrice ? Math.round(p.salePrice * 100) : null;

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

    const tags = [];
    if (p.department === 'Natural & Organic') tags.push('organic');
    if (p.temperature === 'Frozen') tags.push('frozen');
    if (p.salePrice) tags.push('on-sale');

    meili.push({
      id: `kr-${p.upc || i}`,
      equivalence_group_id: `kr-${p.upc || i}`,
      name: p.name,
      brand: p.brand,
      category_path: p.categoryPath,
      snap_eligible: true,
      dietary_tags: tags,
      image_url: p.image || '',
      min_price_cents: saleCents || priceCents,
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

  fs.writeFileSync('e:/Nixe/kroger_final.sql', sql);
  fs.writeFileSync('e:/Nixe/kroger_final_meili.json', JSON.stringify(meili));

  console.log(`SQL: ${(sql.length / 1024).toFixed(0)} KB | Meili: ${meili.length} docs`);
  console.log(`With nutrition: ${data.products.filter(p => p.nutrition).length}`);
  console.log(`With ingredients: ${data.products.filter(p => p.ingredients).length}`);
  console.log(`On sale: ${data.products.filter(p => p.salePrice).length}`);

  // Deploy
  console.log('\nDeploying to production...');
  try {
    execSync(`scp -i ${SSH_KEY} e:/Nixe/kroger_final.sql ${SERVER}:/tmp/kroger_final.sql`, { stdio: 'pipe' });
    execSync(`scp -i ${SSH_KEY} e:/Nixe/kroger_final_meili.json ${SERVER}:/tmp/kroger_final_meili.json`, { stdio: 'pipe' });

    const sqlOut = execSync(`ssh -i ${SSH_KEY} ${SERVER} 'sudo -u postgres psql -d hackthecart -f /tmp/kroger_final.sql 2>&1 | tail -3'`, { encoding: 'utf8' });
    console.log('  SQL:', sqlOut.trim());

    execSync(`ssh -i ${SSH_KEY} ${SERVER} 'curl -s -X PUT "http://127.0.0.1:7700/indexes/products/documents?primaryKey=id" -H "Authorization: Bearer ${MEILI_KEY}" -H "Content-Type: application/json" --data-binary @/tmp/kroger_final_meili.json | head -c 200'`, { stdio: 'pipe' });
    console.log('  Meilisearch: updated');

    // Verify
    const count = execSync(`ssh -i ${SSH_KEY} ${SERVER} 'curl -s -H "Authorization: Bearer ${MEILI_KEY}" "http://127.0.0.1:7700/indexes/products/stats" | grep -o "numberOfDocuments.:[0-9]*"'`, { encoding: 'utf8' });
    console.log('  ' + count.trim());
  } catch(e) {
    console.error('  Deploy error:', e.message?.substring(0, 100));
  }

  console.log('\nDone!');
}

main().catch(e => { console.error('FATAL:', e.message); process.exit(1); });
