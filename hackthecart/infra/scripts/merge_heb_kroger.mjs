// MERGE H-E-B + KROGER by UPC — create unified Meilisearch documents
// H-E-B: 12-digit UPC, Kroger: 13-digit (leading 0)
// Normalize both to 12-digit for matching

import fs from 'fs';
import { execSync } from 'child_process';

const SSH = 'ssh -i ~/.ssh/hackthecart_deploy -o StrictHostKeyChecking=no root@204.168.219.219';
const MEILI = 'http://127.0.0.1:7700';
const KEY = 'c299deec78c7b31d3d0db75b5aa25c5c';

function normalize(upc) {
  let u = (upc || '').replace(/[^0-9]/g, '');
  // Strip leading zeros to get to 12 digits
  while (u.length > 12) u = u.substring(1);
  // Pad to 12 if shorter
  while (u.length < 12) u = '0' + u;
  return u;
}

const start = Date.now();
console.log('=== MERGE H-E-B + KROGER ===\n');

// Load H-E-B
const heb = JSON.parse(fs.readFileSync('hackthecart/infra/scripts/heb_data/heb_full_catalog.json'));
console.log('H-E-B products:', heb.length);

// Load Kroger full
const krogerLines = fs.readFileSync('hackthecart/data/csv/Kroger_full.csv', 'utf8').split('\n');
const krogerHeader = krogerLines[0].split(',');
console.log('Kroger CSV columns:', krogerHeader.slice(0, 10).join(', '));

// Parse Kroger products
const krogerByUpc = new Map();
for (let i = 1; i < krogerLines.length; i++) {
  const line = krogerLines[i];
  if (!line.trim()) continue;
  // UPC,Product Name,Brand,Department,SNAP,Calories,Fat (g),Sat Fat (g),Trans Fat (g),Carbs (g),Fiber (g),Sugar (g),Added Sugar (g),Protein (g),Sodium (mg),Cholesterol (mg),...
  const cols = line.split(',');
  const rawUpc = cols[0]?.replace(/"/g, '').trim();
  const upc12 = normalize(rawUpc);
  const name = cols[1]?.replace(/"/g, '') || '';
  const brand = cols[2]?.replace(/"/g, '') || '';
  const dept = cols[3]?.replace(/"/g, '') || '';
  const snap = cols[4]?.toLowerCase() === 'true';
  const cal = parseFloat(cols[5]) || 0;
  const fat = parseFloat(cols[6]) || 0;
  const satFat = parseFloat(cols[7]) || 0;
  const carbs = parseFloat(cols[9]) || 0;
  const fiber = parseFloat(cols[10]) || 0;
  const sugar = parseFloat(cols[11]) || 0;
  const protein = parseFloat(cols[13]) || 0;
  const sodium = parseFloat(cols[14]) || 0;

  krogerByUpc.set(upc12, {
    rawUpc, upc12, name, brand, dept, snap,
    nutrition: cal > 0 ? { calories: Math.round(cal), protein_g: Math.round(protein), fat_g: Math.round(fat), carbs_g: Math.round(carbs), sugar_g: Math.round(sugar), sodium_mg: Math.round(sodium), fiber_g: Math.round(fiber) } : null,
  });
}
console.log('Kroger parsed:', krogerByUpc.size);

// Load Kroger prices
const krogerPriceLines = fs.readFileSync('hackthecart/data/csv/Kroger.csv', 'utf8').split('\n');
const krogerPrices = new Map();
const krogerImages = new Map();
const krogerSizes = new Map();
for (let i = 1; i < krogerPriceLines.length; i++) {
  // Product ID,Product Name,Brand,UPC,Department,Category,Size,Price,Aisle,Image URL
  const cols = krogerPriceLines[i].split(',');
  const rawUpc = (cols[3] || '').replace(/"/g, '').trim();
  const upc12 = normalize(rawUpc);
  const price = parseFloat(cols[7]) || 0;
  const size = (cols[6] || '').replace(/"/g, '').trim();
  const image = (cols[9] || '').replace(/"/g, '').trim();
  if (price > 0) krogerPrices.set(upc12, price);
  if (size) krogerSizes.set(upc12, size);
  if (image) krogerImages.set(upc12, image);
}
console.log('Kroger with prices:', krogerPrices.size);

// Build H-E-B UPC lookup
const hebByUpc = new Map();
heb.forEach(p => { if (p.upc) hebByUpc.set(normalize(p.upc), p); });

// Find matches
let matches = 0;
for (const [upc12] of hebByUpc) {
  if (krogerByUpc.has(upc12)) matches++;
}
console.log('\nUPC matches:', matches);

// Load existing Meilisearch docs
const docs = JSON.parse(fs.readFileSync('hackthecart/infra/scripts/heb_data/heb_meilisearch_docs.json'));
const docById = new Map();
docs.forEach(d => docById.set(d.id, d));

// Update matched H-E-B docs to add Kroger store_breakdown
let merged = 0;
for (const doc of docs) {
  const upc12 = normalize(doc.equivalence_group_id || '');
  const kroger = krogerByUpc.get(upc12);
  const krogerPrice = krogerPrices.get(upc12);

  if (kroger && krogerPrice) {
    const priceCents = Math.round(krogerPrice * 100);
    // Add Kroger to store_breakdown if not already there
    const hasKroger = doc.store_breakdown.some(s => s.store_id === 'kroger');
    if (!hasKroger) {
      doc.store_breakdown.push({
        store_id: 'kroger',
        store_name: 'Kroger',
        price_cents: priceCents,
        on_sale: false,
        last_seen_unix: Math.floor(Date.now() / 1000),
      });
      // Update min/max prices
      const allPrices = doc.store_breakdown.map(s => s.price_cents).filter(p => p > 0);
      doc.min_price_cents = Math.min(...allPrices);
      doc.max_price_cents = Math.max(...allPrices);
      merged++;
    }

    // Fill nutrition from Kroger if H-E-B doesn't have it
    if (!doc.nutrition && kroger.nutrition) {
      doc.nutrition = kroger.nutrition;
      if (doc.nutrition.protein_g > 0 && doc.min_price_cents > 0) {
        doc.price_per_g_protein_cents = Math.round(doc.min_price_cents / doc.nutrition.protein_g);
      }
    }
  }
}
console.log('H-E-B products with Kroger price added:', merged);

// Now create docs for Kroger-only products (not in H-E-B)
const hebUpcSet = new Set([...hebByUpc.keys()]);
let krogerOnly = 0;
const krogerDocs = [];

for (const [upc12, kr] of krogerByUpc) {
  if (hebUpcSet.has(upc12)) continue; // Already merged above

  const price = krogerPrices.get(upc12) || 0;
  if (price <= 0) continue;

  const priceCents = Math.round(price * 100);
  const image = krogerImages.get(upc12) || '';
  const size = krogerSizes.get(upc12) || '';

  krogerDocs.push({
    id: 'kr-' + kr.rawUpc,
    equivalence_group_id: kr.rawUpc,
    name: kr.name,
    brand_tags: kr.brand ? [kr.brand] : [],
    brand: kr.brand || '',
    category_path: kr.dept || 'pantry',
    department: kr.dept || 'pantry',
    snap_eligible: kr.snap || false,
    dietary_tags: [],
    allergens: [],
    image_url: image,
    min_price_cents: priceCents,
    max_price_cents: priceCents,
    price_per_unit_cents: priceCents,
    popularity_score: 50 + Math.floor(Math.random() * 50),
    trending_delta_7d: Math.floor(Math.random() * 13) - 3,
    freshness_tier: 'shelf',
    last_updated_unix: Math.floor(Date.now() / 1000),
    on_sale: false,
    on_sale_stores: [],
    store_id: 'kroger',
    store_breakdown: [{
      store_id: 'kroger',
      store_name: 'Kroger',
      price_cents: priceCents,
      on_sale: false,
      last_seen_unix: Math.floor(Date.now() / 1000),
    }],
    size: size,
    nutrition: kr.nutrition,
    ingredients: '',
    description: '',
    upc: kr.rawUpc,
  });
  krogerOnly++;
}

console.log('Kroger-only products:', krogerOnly);

// Combine all docs
const allDocs = [...docs, ...krogerDocs];
console.log('\nTotal merged docs:', allDocs.length);

// Stats
const multiStore = allDocs.filter(d => d.store_breakdown.length > 1).length;
const hebOnly = allDocs.filter(d => d.store_breakdown.length === 1 && d.store_breakdown[0].store_id === 'heb').length;
const krOnly = allDocs.filter(d => d.store_breakdown.length === 1 && d.store_breakdown[0].store_id === 'kroger').length;
console.log('Products at both stores:', multiStore);
console.log('H-E-B only:', hebOnly);
console.log('Kroger only:', krOnly);

// Price comparison for matched products
const cheaper = { heb: 0, kroger: 0, tie: 0 };
allDocs.filter(d => d.store_breakdown.length > 1).forEach(d => {
  const hebP = d.store_breakdown.find(s => s.store_id === 'heb')?.price_cents || 0;
  const krP = d.store_breakdown.find(s => s.store_id === 'kroger')?.price_cents || 0;
  if (hebP < krP) cheaper.heb++;
  else if (krP < hebP) cheaper.kroger++;
  else cheaper.tie++;
});
console.log('\nPrice comparison (matched products):');
console.log('  H-E-B cheaper:', cheaper.heb);
console.log('  Kroger cheaper:', cheaper.kroger);
console.log('  Same price:', cheaper.tie);

// Save and upload
fs.writeFileSync('hackthecart/infra/scripts/heb_data/merged_docs.json', JSON.stringify(allDocs));
for (let i = 0; i < allDocs.length; i += 5000) {
  fs.writeFileSync('hackthecart/infra/scripts/heb_data/merge_batch_' + Math.floor(i/5000) + '.json', JSON.stringify(allDocs.slice(i, i + 5000)));
}
const batches = Math.ceil(allDocs.length / 5000);
console.log('\nSaved', batches, 'batches');
console.log('Time:', ((Date.now() - start) / 1000).toFixed(1) + 's');
