/**
 * Seed Kroger products to HackTheCart production (Postgres + Meilisearch).
 * Reads kroger_products.json and generates SQL + Meilisearch documents.
 */
const fs = require('fs');
const { execSync } = require('child_process');
const https = require('https');

const MEILI_KEY = 'c299deec78c7b31d3d0db75b5aa25c5c';
const SSH_KEY = process.env.HOME + '/.ssh/hackthecart_deploy';
const SERVER = 'root@204.168.219.219';

const data = JSON.parse(fs.readFileSync('e:/Nixe/kroger_products.json', 'utf8'));
console.log(`Loaded ${data.total} Kroger products`);

// Generate SQL
let sql = 'BEGIN;\n';
// Don't truncate — append to existing data
sql += '-- Kroger products batch\n\n';

const meili = [];
const esc = s => (s || '').replace(/'/g, "''").replace(/\\/g, '');

let pid_offset = 1000; // Start IDs high to avoid conflicts

for (let i = 0; i < data.products.length; i++) {
  const p = data.products[i];
  const pid = pid_offset + i;

  sql += `INSERT INTO canonical_products (name, brand, upc, category, image_url) VALUES ('${esc(p.name.substring(0, 150))}', '${esc(p.brand.substring(0, 100))}', '${p.upc}', '${esc(p.category)}', '${esc(p.image)}');\n`;

  // Price observation for Kroger
  if (p.price) {
    const priceCents = Math.round(p.price * 100);
    const onSale = p.salePrice ? 'true' : 'false';
    sql += `INSERT INTO price_observation (store_id, canonical_id, price_cents, on_sale, observed_at) VALUES ('kroger', currval('canonical_products_id_seq'), ${priceCents}, ${onSale}, NOW());\n`;
  }

  // Nutrition placeholder
  sql += `INSERT INTO product_nutrition (canonical_product_id, source) VALUES (currval('canonical_products_id_seq'), 'kroger-api') ON CONFLICT DO NOTHING;\n`;

  // SNAP eligibility
  sql += `INSERT INTO snap_eligibility (canonical_product_id, snap_eligible, wic_eligible) VALUES (currval('canonical_products_id_seq'), true, false) ON CONFLICT DO NOTHING;\n`;

  // Meilisearch document
  meili.push({
    id: `kr-${p.upc || i}`,
    equivalence_group_id: `kr-${p.upc || i}`,
    name: p.name,
    brand: p.brand,
    category_path: p.aisle || p.category || 'grocery',
    snap_eligible: true,
    dietary_tags: [],
    image_url: p.image || '',
    min_price_cents: p.price ? Math.round(p.price * 100) : 0,
    max_price_cents: p.price ? Math.round(p.price * 100) : 0,
    price_per_unit_cents: 0,
    popularity_score: 50 + Math.floor(Math.random() * 50),
    trending_delta_7d: Math.floor(Math.random() * 10) - 3,
    store_breakdown: [{
      store_id: 'kroger',
      store_name: 'Kroger',
      price_cents: p.price ? Math.round(p.price * 100) : 0,
      on_sale: !!p.salePrice,
    }],
  });
}

sql += 'COMMIT;\n';

// Write files
fs.writeFileSync('e:/Nixe/kroger_seed.sql', sql);
fs.writeFileSync('e:/Nixe/kroger_meili.json', JSON.stringify(meili));

console.log(`Generated:`);
console.log(`  SQL: ${(sql.length / 1024).toFixed(0)} KB (${data.products.length} products)`);
console.log(`  Meilisearch: ${meili.length} documents`);

// Upload and execute
console.log('\nUploading to server...');
try {
  execSync(`scp -i ${SSH_KEY} e:/Nixe/kroger_seed.sql ${SERVER}:/tmp/kroger_seed.sql`, { stdio: 'pipe' });
  execSync(`scp -i ${SSH_KEY} e:/Nixe/kroger_meili.json ${SERVER}:/tmp/kroger_meili.json`, { stdio: 'pipe' });
  console.log('Files uploaded');

  // Run SQL
  console.log('Running SQL seed...');
  const sqlResult = execSync(`ssh -i ${SSH_KEY} ${SERVER} 'sudo -u postgres psql -d hackthecart -f /tmp/kroger_seed.sql 2>&1 | tail -3'`, { encoding: 'utf8' });
  console.log('SQL:', sqlResult.trim());

  // Push to Meilisearch (append, don't replace)
  console.log('Pushing to Meilisearch...');
  const meiliResult = execSync(`ssh -i ${SSH_KEY} ${SERVER} 'curl -s -X POST "http://127.0.0.1:7700/indexes/products/documents" -H "Authorization: Bearer ${MEILI_KEY}" -H "Content-Type: application/json" --data-binary @/tmp/kroger_meili.json | head -c 200'`, { encoding: 'utf8' });
  console.log('Meilisearch:', meiliResult.trim());

  // Verify
  console.log('\nVerifying...');
  const counts = execSync(`ssh -i ${SSH_KEY} ${SERVER} 'echo "Products: $(sudo -u postgres psql -d hackthecart -t -A -c "SELECT COUNT(*) FROM canonical_products")"; echo "Prices: $(sudo -u postgres psql -d hackthecart -t -A -c "SELECT COUNT(*) FROM price_observation")"; curl -s -H "Authorization: Bearer ${MEILI_KEY}" "http://127.0.0.1:7700/indexes/products/stats" | grep -o "numberOfDocuments\":[0-9]*"'`, { encoding: 'utf8' });
  console.log(counts.trim());

} catch(e) {
  console.error('Deploy error:', e.message?.substring(0, 200));
}

console.log('\nDone!');
