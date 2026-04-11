/**
 * Bulk USDA nutrition + ingredients enrichment for ALL Kroger products.
 * Runs on server — queries Postgres for products missing nutrition,
 * looks up each via USDA FDC by name, updates in place.
 *
 * Run on Hetzner: node /tmp/bulk_nutrition.js
 */
const https = require('https');
const { execSync } = require('child_process');

const USDA_KEY = '3GBfEdqGKoXwnyjD2qbQGB8S90iUiHhZkHS8oObP';

function httpsGet(url) {
  return new Promise((resolve, reject) => {
    https.get(url, res => {
      let d = '';
      res.on('data', c => d += c);
      res.on('end', () => { try { resolve(JSON.parse(d)); } catch(e) { resolve(null); } });
    }).on('error', () => resolve(null));
  });
}

function psql(sql) {
  try {
    return execSync(`sudo -u postgres psql -d hackthecart -t -A -c "${sql.replace(/"/g, '\\"')}"`,
      { encoding: 'utf8', timeout: 10000 }).trim();
  } catch(e) { return ''; }
}

async function lookupUSDA(name, brand) {
  const query = encodeURIComponent(`${brand} ${name}`.substring(0, 80).replace(/[®™©]/g, ''));
  const data = await httpsGet(
    `https://api.nal.usda.gov/fdc/v1/foods/search?query=${query}&dataType=Branded&pageSize=1&api_key=${USDA_KEY}`
  );
  const food = data?.foods?.[0];
  if (!food) return null;

  const n = {};
  for (const x of (food.foodNutrients || [])) {
    const nm = x.nutrientName;
    if (nm === 'Energy') n.cal = x.value;
    else if (nm === 'Total lipid (fat)') n.fat = x.value;
    else if (nm === 'Carbohydrate, by difference') n.carb = x.value;
    else if (nm === 'Protein') n.prot = x.value;
    else if (nm === 'Total Sugars') n.sugar = x.value;
    else if (nm === 'Sodium, Na') n.sodium = x.value;
    else if (nm === 'Fiber, total dietary') n.fiber = x.value;
  }

  return {
    n,
    ingredients: (food.ingredients || '').substring(0, 500),
    serving: `${food.servingSize || ''} ${food.servingSizeUnit || ''}`.trim(),
  };
}

async function main() {
  // Get products missing nutrition
  const rows = psql(
    "SELECT cp.id, cp.name, cp.brand FROM canonical_products cp " +
    "LEFT JOIN product_nutrition pn ON pn.canonical_product_id = cp.id AND pn.calories > 0 " +
    "WHERE pn.canonical_product_id IS NULL " +
    "ORDER BY cp.id LIMIT 2000"
  );

  const products = rows.split('\n').filter(Boolean).map(row => {
    const [id, name, brand] = row.split('|');
    return { id, name, brand };
  });

  console.log(`Found ${products.length} products missing nutrition`);

  let enriched = 0;
  let failed = 0;

  for (let i = 0; i < products.length; i++) {
    const p = products[i];
    const result = await lookupUSDA(p.name, p.brand);

    if (result && result.n.cal !== undefined) {
      const n = result.n;
      const esc = s => (s || '').replace(/'/g, "''");

      // Upsert nutrition
      psql(`INSERT INTO product_nutrition (canonical_product_id, serving_size_text, calories, total_fat_g, sodium_mg, total_carbs_g, fiber_g, sugar_g, protein_g, source) VALUES (${p.id}, '${esc(result.serving)}', ${n.cal||0}, ${n.fat||0}, ${n.sodium||0}, ${n.carb||0}, ${n.fiber||0}, ${n.sugar||0}, ${n.prot||0}, 'usda') ON CONFLICT (canonical_product_id) DO UPDATE SET calories=EXCLUDED.calories, total_fat_g=EXCLUDED.total_fat_g, protein_g=EXCLUDED.protein_g, source='usda'`);

      // Upsert ingredients
      if (result.ingredients) {
        psql(`INSERT INTO product_ingredients (canonical_product_id, ingredients_text, source) VALUES (${p.id}, '${esc(result.ingredients)}', 'usda') ON CONFLICT (canonical_product_id) DO UPDATE SET ingredients_text=EXCLUDED.ingredients_text`);
      }

      enriched++;
    } else {
      failed++;
    }

    if (i % 25 === 0) {
      process.stdout.write(`\r  ${i}/${products.length} | enriched: ${enriched} | failed: ${failed}`);
    }

    // Rate limit: ~3 req/sec for USDA
    await new Promise(r => setTimeout(r, 350));
  }

  console.log(`\n\nDone! Enriched ${enriched} / ${products.length} products`);
  console.log(`Failed (no USDA match): ${failed}`);

  // Final counts
  const nutCount = psql("SELECT COUNT(*) FROM product_nutrition WHERE calories > 0");
  const ingrCount = psql("SELECT COUNT(*) FROM product_ingredients WHERE ingredients_text != 'See product label.' AND LENGTH(ingredients_text) > 10");
  console.log(`\nTotal with nutrition: ${nutCount}`);
  console.log(`Total with ingredients: ${ingrCount}`);
}

main().catch(e => { console.error('FATAL:', e.message); process.exit(1); });
