/**
 * Upload ALL products with nutrition to HackTheCart production.
 * Reads all store CSVs + Kroger_full.csv → generates SQL + Meilisearch docs → deploys.
 *
 * Targets:
 *   - PostgreSQL: canonical_products, product_nutrition, product_ingredients, price_observation
 *   - Meilisearch: products index (with nutrition-aware fields)
 *
 * Usage: node upload_all_nutrition.js [--dry-run] [--skip-sql] [--skip-meili]
 */
const fs = require('fs');
const path = require('path');
const { execSync } = require('child_process');

const CSV_DIR = path.resolve(__dirname, '../../data/csv');
const SSH_KEY = (process.env.HOME || process.env.USERPROFILE) + '/.ssh/hackthecart_deploy';
const SERVER = 'root@204.168.219.219';
const MEILI_KEY = 'c299deec78c7b31d3d0db75b5aa25c5c';

const DRY_RUN = process.argv.includes('--dry-run');
const SKIP_SQL = process.argv.includes('--skip-sql');
const SKIP_MEILI = process.argv.includes('--skip-meili');

// Store name → store_id mapping
const STORE_MAP = {
  'H-E-B': 'heb', 'H-E-B_nutrition': 'heb',
  'Kroger': 'kroger', 'Kroger_full': 'kroger', 'Kroger_nutrition': 'kroger',
  'Walmart': 'walmart', 'Target': 'target', 'Aldi': 'aldi',
  'Costco': 'costco', 'Sams_Club': 'sams', 'Whole_Foods': 'wholefoods',
  'Sprouts': 'sprouts', 'Trader_Joes': 'traderjoes', 'Fiesta_Mart': 'fiesta',
  'H_Mart': 'hmart', 'Central_Market': 'centralmarket',
};

const STORE_DISPLAY = {
  'heb': 'H-E-B', 'kroger': 'Kroger', 'walmart': 'Walmart', 'target': 'Target',
  'aldi': 'Aldi', 'costco': 'Costco', 'sams': "Sam's Club", 'wholefoods': 'Whole Foods',
  'sprouts': 'Sprouts', 'traderjoes': "Trader Joe's", 'fiesta': 'Fiesta Mart',
  'hmart': 'H Mart', 'centralmarket': 'Central Market',
};

// Simple CSV parser that handles quoted fields
function parseCSV(text) {
  const lines = text.split('\n').filter(l => l.trim());
  if (lines.length < 2) return [];
  const headers = parseCSVLine(lines[0]);
  return lines.slice(1).map(line => {
    const vals = parseCSVLine(line);
    const obj = {};
    headers.forEach((h, i) => obj[h] = (vals[i] || '').trim());
    return obj;
  }).filter(r => r['Product Name'] || r['UPC']);
}

function parseCSVLine(line) {
  const result = [];
  let current = '';
  let inQuotes = false;
  for (let i = 0; i < line.length; i++) {
    const ch = line[i];
    if (ch === '"') {
      if (inQuotes && line[i + 1] === '"') { current += '"'; i++; }
      else inQuotes = !inQuotes;
    } else if (ch === ',' && !inQuotes) {
      result.push(current);
      current = '';
    } else {
      current += ch;
    }
  }
  result.push(current);
  return result;
}

// Use dollar-quoting to avoid all escaping issues
const esc = s => (s || '').replace(/\\/g, '').replace(/\$/g, '').substring(0, 1000);
const q = s => `$t$${esc(s)}$t$`; // dollar-quoted string — no escaping needed
const num = s => { const n = parseFloat(s); return isNaN(n) ? 'NULL' : n; };

function loadAllProducts() {
  const allProducts = [];
  const seenUPC = new Set();

  // Load H-E-B Instacart data first (6.4K real products with nutrition)
  const hebCleanPath = path.join(CSV_DIR, '.heb_full_checkpoint.json');
  if (fs.existsSync(hebCleanPath)) {
    const hebData = JSON.parse(fs.readFileSync(hebCleanPath, 'utf8'));
    const hebProducts = Object.values(hebData);
    let hebAdded = 0;
    for (const h of hebProducts) {
      const name = h.name || '';
      if (!name || name.length < 3) continue;
      const key = h.upc || `heb-${h.instacart_id || name}`;
      if (seenUPC.has(key)) continue;
      seenUPC.add(key);

      allProducts.push({
        _key: key,
        name,
        upc: h.upc || '',
        brand: h.brand || '',
        department: h.department || '',
        price: parseFloat(h.price) || 0,
        snap: true,
        image: h.image || '',
        store_id: 'heb',
        store_prices: parseFloat(h.price) > 0 ? [{ store_id: 'heb', price: parseFloat(h.price) }] : [],
        calories: h.calories || null,
        fat_g: h.fat_g || null,
        sat_fat_g: h.sat_fat_g || null,
        carbs_g: h.carbs_g || null,
        fiber_g: h.fiber_g || null,
        sugar_g: h.sugar_g || null,
        protein_g: h.protein_g || null,
        sodium_mg: h.sodium_mg || null,
        cholesterol_mg: h.cholesterol_mg || null,
        serving_size: h.serving_size || '',
        ingredients: h.ingredients || '',
        allergens: h.allergens || '',
      });
      hebAdded++;
    }
    console.log(`  H-E-B (Instacart): ${hebAdded} products added`);
  }

  // Priority order: Kroger_full first (most complete), then store-specific files
  const files = [
    'Kroger_full.csv',  // 34K with nutrition from Kroger API
    'Aldi.csv', 'Central_Market.csv', 'Costco.csv', 'Fiesta_Mart.csv',
    'H-E-B.csv', 'H_Mart.csv', 'Sams_Club.csv', 'Sprouts.csv',
    'Target.csv', 'Trader_Joes.csv', 'Walmart.csv', 'Whole_Foods.csv',
  ];

  for (const file of files) {
    const filePath = path.join(CSV_DIR, file);
    if (!fs.existsSync(filePath)) { console.log(`  skip: ${file} not found`); continue; }

    const storeName = file.replace('.csv', '');
    const storeId = STORE_MAP[storeName];
    if (!storeId) { console.log(`  skip: ${file} (unknown store)`); continue; }

    const raw = fs.readFileSync(filePath, 'utf8');
    const rows = parseCSV(raw);

    let added = 0, pricesAdded = 0;
    for (const row of rows) {
      const upc = row['UPC'] || '';
      const name = row['Product Name'] || row['name'] || '';
      if (!name) continue;

      const key = upc || `${storeId}-${name}`;
      const price = parseFloat(row['Price']) || 0;

      if (seenUPC.has(key)) {
        // Product exists — just add this store's price
        const existing = allProducts.find(p => (p.upc && p.upc === upc) || p._key === key);
        if (existing && price > 0) {
          existing.store_prices.push({ store_id: storeId, price });
          pricesAdded++;
        }
        continue;
      }
      seenUPC.add(key);

      allProducts.push({
        _key: key,
        name, upc,
        brand: row['Brand'] || '',
        department: row['Department'] || row['category_path'] || '',
        price,
        snap: (row['SNAP'] || 'Yes').toLowerCase() === 'yes',
        image: row['Image URL'] || '',
        store_id: storeId,
        store_prices: price > 0 ? [{ store_id: storeId, price }] : [],
        // Nutrition
        calories: parseFloat(row['Calories']) || null,
        fat_g: parseFloat(row['Fat (g)']) || null,
        sat_fat_g: parseFloat(row['Sat Fat (g)']) || null,
        carbs_g: parseFloat(row['Carbs (g)']) || null,
        fiber_g: parseFloat(row['Fiber (g)']) || null,
        sugar_g: parseFloat(row['Sugar (g)']) || null,
        protein_g: parseFloat(row['Protein (g)']) || null,
        sodium_mg: parseFloat(row['Sodium (mg)']) || null,
        cholesterol_mg: parseFloat(row['Cholesterol (mg)']) || null,
        serving_size: row['Serving Size'] || '',
        ingredients: row['Ingredients'] || '',
        allergens: row['Allergens'] || '',
      });
      added++;
    }
    console.log(`  ${file}: ${added} new products, ${pricesAdded} price additions`);
  }

  return allProducts;
}

function generateSQL(products) {
  let sql = 'BEGIN;\n\n';

  // Clear existing data (we're doing a full replace)
  sql += '-- Clear existing data\n';
  sql += 'TRUNCATE price_observation, product_nutrition, product_ingredients, snap_eligibility, canonical_products CASCADE;\n\n';

  for (let i = 0; i < products.length; i++) {
    const p = products[i];
    const pid = i + 1;

    // canonical_products
    sql += `INSERT INTO canonical_products (id, name, brand, upc, category, image_url) VALUES (${pid}, ${q(p.name)}, ${q(p.brand)}, ${q(p.upc)}, ${q(p.department)}, ${q(p.image)});\n`;

    // product_nutrition (if we have calories)
    if (p.calories) {
      sql += `INSERT INTO product_nutrition (canonical_product_id, calories, total_fat_g, saturated_fat_g, total_carbs_g, fiber_g, sugar_g, protein_g, sodium_mg, cholesterol_mg, serving_size_text, source) VALUES (${pid}, ${num(p.calories)}, ${num(p.fat_g)}, ${num(p.sat_fat_g)}, ${num(p.carbs_g)}, ${num(p.fiber_g)}, ${num(p.sugar_g)}, ${num(p.protein_g)}, ${num(p.sodium_mg)}, ${num(p.cholesterol_mg)}, ${q(p.serving_size)}, ${q(p.store_id + '-api')}) ON CONFLICT (canonical_product_id) DO NOTHING;\n`;
    }

    // product_ingredients (if we have ingredients text)
    if (p.ingredients && p.ingredients.length > 5) {
      // Clean allergens — remove "Contains", "Free from" prefixes, split on commas/periods
      const allergenParts = (p.allergens || '').replace(/Contains\s*/gi, '').replace(/Free from[^,.]*/gi, '').split(/[,.]/).map(a => a.trim()).filter(a => a.length > 1 && a.length < 100);
      const allergenList = allergenParts.length ? `ARRAY[${allergenParts.map(a => `${q(a)}`).join(',')}]` : 'ARRAY[]::text[]';
      sql += `INSERT INTO product_ingredients (canonical_product_id, ingredients_text, allergens, source) VALUES (${pid}, ${q(p.ingredients)}, ${allergenList}, ${q(p.store_id + '-api')}) ON CONFLICT (canonical_product_id) DO NOTHING;\n`;
    }

    // price_observation — one per store
    for (const sp of (p.store_prices || [])) {
      const cents = Math.round(sp.price * 100);
      sql += `INSERT INTO price_observation (store_id, canonical_id, price_cents, observed_at) VALUES ('${sp.store_id}', ${pid}, ${cents}, NOW());\n`;
    }

    // snap_eligibility
    sql += `INSERT INTO snap_eligibility (canonical_product_id, snap_eligible) VALUES (${pid}, ${p.snap}) ON CONFLICT DO NOTHING;\n`;

    sql += '\n';
  }

  // Reset sequence
  sql += `SELECT setval('canonical_products_id_seq', ${products.length + 1});\n`;
  sql += 'COMMIT;\n';
  return sql;
}

function generateMeiliDocs(products) {
  return products.map((p, i) => {
    const rawId = p.upc || `${p.store_id}-${i}`;
    const id = rawId.replace(/[^a-zA-Z0-9_-]/g, '_').substring(0, 500);
    const prices = (p.store_prices || []).map(sp => Math.round(sp.price * 100)).filter(c => c > 0);
    const minPrice = prices.length ? Math.min(...prices) : 0;
    const maxPrice = prices.length ? Math.max(...prices) : 0;

    const tags = [];
    const ingLower = (p.ingredients || '').toLowerCase();
    if (p.department?.toLowerCase().includes('organic') || ingLower.includes('organic')) tags.push('organic');

    const storeBreakdown = (p.store_prices || []).map(sp => ({
      store_id: sp.store_id,
      store_name: STORE_DISPLAY[sp.store_id] || sp.store_id,
      price_cents: Math.round(sp.price * 100),
      on_sale: false,
      last_seen_unix: Math.floor(Date.now() / 1000),
    }));

    return {
      id: id,
      equivalence_group_id: id,
      name: p.name,
      brand_tags: p.brand ? [p.brand] : [],
      brand: p.brand,
      category_path: p.department || 'grocery',
      department: p.department || 'grocery',
      snap_eligible: p.snap,
      dietary_tags: tags,
      allergens: p.allergens ? p.allergens.split(',').map(a => a.trim()).filter(Boolean) : [],
      image_url: p.image || '',
      min_price_cents: minPrice,
      max_price_cents: maxPrice,
      price_per_unit_cents: minPrice,
      price_per_g_protein_cents: (p.protein_g && p.protein_g > 0 && minPrice > 0)
        ? Math.round(minPrice / p.protein_g)
        : 0,
      popularity_score: 50 + Math.floor(Math.random() * 50),
      trending_delta_7d: Math.floor(Math.random() * 10) - 3,
      freshness_tier: p.department?.includes('produce') ? 'fresh' : 'shelf',
      last_updated_unix: Math.floor(Date.now() / 1000),
      on_sale: false,
      on_sale_stores: [],
      store_breakdown: storeBreakdown,
      // Include nutrition in search doc for filtering
      nutrition: p.calories ? {
        calories: p.calories,
        protein_g: p.protein_g,
        fat_g: p.fat_g,
        carbs_g: p.carbs_g,
        sugar_g: p.sugar_g,
        sodium_mg: p.sodium_mg,
        fiber_g: p.fiber_g,
      } : undefined,
    };
  });
}

async function main() {
  console.log('=== UPLOAD ALL PRODUCTS WITH NUTRITION ===\n');
  if (DRY_RUN) console.log('*** DRY RUN — no server changes ***\n');

  console.log('Loading products...');
  const products = loadAllProducts();

  const withNutr = products.filter(p => p.calories).length;
  const withIngr = products.filter(p => p.ingredients && p.ingredients.length > 5).length;
  console.log(`\nTotal: ${products.length}`);
  console.log(`With nutrition: ${withNutr} (${(withNutr / products.length * 100).toFixed(1)}%)`);
  console.log(`With ingredients: ${withIngr} (${(withIngr / products.length * 100).toFixed(1)}%)\n`);

  // Generate SQL
  console.log('Generating SQL...');
  const sql = generateSQL(products);
  const sqlFile = path.join(CSV_DIR, '../sql/seed_all.sql');
  fs.mkdirSync(path.dirname(sqlFile), { recursive: true });
  fs.writeFileSync(sqlFile, sql);
  console.log(`  SQL: ${(sql.length / 1024 / 1024).toFixed(1)} MB (${products.length} products)\n`);

  // Generate Meilisearch docs (in batches of 10K for upload)
  console.log('Generating Meilisearch documents...');
  const meiliDocs = generateMeiliDocs(products);
  const BATCH_SIZE = 10000;
  const batches = [];
  for (let i = 0; i < meiliDocs.length; i += BATCH_SIZE) {
    const batch = meiliDocs.slice(i, i + BATCH_SIZE);
    const batchFile = path.join(CSV_DIR, `../sql/meili_batch_${batches.length}.json`);
    fs.writeFileSync(batchFile, JSON.stringify(batch));
    batches.push(batchFile);
    console.log(`  Batch ${batches.length}: ${batch.length} docs (${(fs.statSync(batchFile).size / 1024 / 1024).toFixed(1)} MB)`);
  }

  if (DRY_RUN) {
    console.log('\n*** DRY RUN COMPLETE — files generated but not uploaded ***');
    console.log(`SQL: ${sqlFile}`);
    console.log(`Meilisearch batches: ${batches.length}`);
    return;
  }

  // Upload and execute
  console.log('\n=== DEPLOYING TO SERVER ===\n');

  if (!SKIP_SQL) {
    // Split SQL into chunks for upload (some may be very large)
    console.log('Uploading SQL...');
    try {
      execSync(`scp -i "${SSH_KEY}" "${sqlFile}" ${SERVER}:/tmp/seed_all.sql`, { stdio: 'pipe', timeout: 120000 });
      console.log('  Uploaded. Running SQL...');
      const result = execSync(`ssh -i "${SSH_KEY}" ${SERVER} 'sudo -u postgres psql -d hackthecart -f /tmp/seed_all.sql 2>&1 | tail -5'`,
        { encoding: 'utf8', timeout: 300000 });
      console.log('  SQL result:', result.trim());
    } catch (e) {
      console.error('  SQL ERROR:', e.message?.substring(0, 300));
    }
  }

  if (!SKIP_MEILI) {
    console.log('\nUploading to Meilisearch...');
    try {
      // First delete existing index data
      execSync(`ssh -i "${SSH_KEY}" ${SERVER} 'curl -s -X DELETE "http://127.0.0.1:7700/indexes/products/documents" -H "Authorization: Bearer ${MEILI_KEY}"'`,
        { encoding: 'utf8', timeout: 30000 });
      console.log('  Cleared existing index');

      // Upload each batch
      for (let i = 0; i < batches.length; i++) {
        console.log(`  Uploading batch ${i + 1}/${batches.length}...`);
        execSync(`scp -i "${SSH_KEY}" "${batches[i]}" ${SERVER}:/tmp/meili_batch.json`, { stdio: 'pipe', timeout: 120000 });
        const result = execSync(`ssh -i "${SSH_KEY}" ${SERVER} 'curl -s -X POST "http://127.0.0.1:7700/indexes/products/documents" -H "Authorization: Bearer ${MEILI_KEY}" -H "Content-Type: application/json" --data-binary @/tmp/meili_batch.json'`,
          { encoding: 'utf8', timeout: 120000 });
        console.log(`    Result: ${result.substring(0, 150)}`);
      }
    } catch (e) {
      console.error('  Meilisearch ERROR:', e.message?.substring(0, 300));
    }
  }

  // Verify
  console.log('\n=== VERIFICATION ===\n');
  try {
    const counts = execSync(`ssh -i "${SSH_KEY}" ${SERVER} '
      echo "Products: $(sudo -u postgres psql -d hackthecart -t -A -c "SELECT COUNT(*) FROM canonical_products")"
      echo "With nutrition: $(sudo -u postgres psql -d hackthecart -t -A -c "SELECT COUNT(*) FROM product_nutrition WHERE calories > 0")"
      echo "With ingredients: $(sudo -u postgres psql -d hackthecart -t -A -c "SELECT COUNT(*) FROM product_ingredients WHERE LENGTH(ingredients_text) > 10")"
      echo "Prices: $(sudo -u postgres psql -d hackthecart -t -A -c "SELECT COUNT(*) FROM price_observation")"
      echo "Meili: $(curl -s -H "Authorization: Bearer ${MEILI_KEY}" "http://127.0.0.1:7700/indexes/products/stats" | grep -o "numberOfDocuments\":[0-9]*")"
    '`, { encoding: 'utf8', timeout: 30000 });
    console.log(counts.trim());
  } catch (e) {
    console.error('Verification error:', e.message?.substring(0, 200));
  }

  console.log('\nDone!');
}

main().catch(e => { console.error(e); process.exit(1); });
