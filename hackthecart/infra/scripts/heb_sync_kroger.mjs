/**
 * H-E-B ↔ Kroger UPC Sync
 *
 * Strategy: H-E-B's GraphQL API is blocked from local IP (Incapsula).
 * Instead, we use Kroger's 34K product UPCs to query H-E-B's product detail
 * endpoint (which works by UPC on the server), getting H-E-B prices for
 * products that exist at both stores.
 *
 * Alternative: Deploy this to Hetzner where Incapsula may not block.
 *
 * For now: Use the H-E-B search API via the server, or match by product name.
 *
 * Usage: node heb_sync_kroger.mjs [--limit N] [--method name|server]
 */
import { writeFileSync, readFileSync, existsSync } from 'fs';
import { parse } from 'csv-parse/sync';
import https from 'https';
import path from 'path';

const DATA_DIR = path.resolve(import.meta.dirname, '../../data/csv');
const KROGER_CSV = path.join(DATA_DIR, 'Kroger_full.csv');
const HEB_CSV = path.join(DATA_DIR, 'H-E-B.csv');
const OUT_FILE = path.join(DATA_DIR, 'HEB_synced.csv');
const CHECKPOINT = path.join(DATA_DIR, '.heb_sync_checkpoint.json');

// H-E-B GraphQL — runs on Hetzner server to bypass Incapsula
const HEB_GRAPHQL = 'https://api-edge.heb-ecom-api.hebdigital-prd.com/graphql';
const HEB_STORE = '680';

const args = process.argv.slice(2);
const limitIdx = args.indexOf('--limit');
const LIMIT = limitIdx >= 0 ? parseInt(args[limitIdx + 1]) : 500;
const CONCURRENCY = 5;
const DELAY_MS = 300;

function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }

function httpsPost(url, body) {
  return new Promise((resolve) => {
    const data = JSON.stringify(body);
    const u = new URL(url);
    const options = {
      hostname: u.hostname, path: u.pathname,
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'Content-Length': Buffer.byteLength(data),
        'User-Agent': 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36',
        'Accept': 'application/json',
      },
      timeout: 10000,
    };
    const req = https.request(options, res => {
      let buf = '';
      res.on('data', c => buf += c);
      res.on('end', () => { try { resolve(JSON.parse(buf)); } catch { resolve(null); } });
    });
    req.on('error', () => resolve(null));
    req.on('timeout', () => { req.destroy(); resolve(null); });
    req.write(data);
    req.end();
  });
}

async function searchHEB(query) {
  const body = [{
    operationName: 'SearchProducts',
    variables: { query, page: 1, pageSize: 5, storeId: HEB_STORE, shoppingContext: 'EXPLORE_MY_STORE' },
    query: `query SearchProducts($query: String!, $page: Int, $pageSize: Int, $storeId: String!, $shoppingContext: ShoppingContext) {
      searchProducts(query: $query, page: $page, pageSize: $pageSize, storeId: $storeId, shoppingContext: $shoppingContext) {
        products { id displayName brand { name } upc price { listPrice salePrice } size }
      }
    }`
  }];
  const resp = await httpsPost(HEB_GRAPHQL, body);
  return resp?.[0]?.data?.searchProducts?.products || null;
}

function escCSV(s) {
  s = (s || '').replace(/\r?\n/g, ' ').trim();
  return s.includes(',') || s.includes('"') ? `"${s.replace(/"/g, '""')}"` : s;
}

async function main() {
  console.log('=== H-E-B ↔ KROGER UPC SYNC ===\n');

  // Load Kroger products (with nutrition from Kroger API)
  const krogerRaw = readFileSync(KROGER_CSV, 'utf8');
  const kroger = parse(krogerRaw, { columns: true, skip_empty_lines: true, relax_quotes: true, relax_column_count: true });
  console.log(`Kroger products: ${kroger.length}`);

  // Filter to food items with nutrition (most likely to exist at H-E-B)
  const krogerFood = kroger.filter(r => parseFloat(r['Calories']) > 0);
  console.log(`Kroger food items (with nutrition): ${krogerFood.length}`);

  // Test if H-E-B GraphQL is accessible from here
  console.log('\nTesting H-E-B GraphQL access...');
  const test = await searchHEB('milk');
  if (!test) {
    console.log('H-E-B GraphQL BLOCKED (Incapsula). Falling back to name-based matching.\n');
    console.log('To run with GraphQL, deploy this script to your Hetzner server:');
    console.log('  scp heb_sync_kroger.mjs root@204.168.219.219:/tmp/');
    console.log('  ssh root@204.168.219.219 "cd /tmp && node heb_sync_kroger.mjs"\n');

    // Name-based matching: search H-E-B by product name via server SSH
    await nameBasedSync(krogerFood);
    return;
  }

  console.log(`H-E-B GraphQL accessible! Found ${test.length} results for "milk"\n`);

  // Load checkpoint
  const done = new Map();
  if (existsSync(CHECKPOINT)) {
    const cp = JSON.parse(readFileSync(CHECKPOINT, 'utf8'));
    for (const [k, v] of Object.entries(cp)) done.set(k, v);
    console.log(`Resuming: ${done.size} already checked\n`);
  }

  const todo = krogerFood.filter(r => !done.has(r['UPC'])).slice(0, LIMIT);
  console.log(`To check: ${todo.length}\n`);

  let matched = 0, notFound = 0;
  const startTime = Date.now();

  for (let i = 0; i < todo.length; i += CONCURRENCY) {
    const batch = todo.slice(i, i + CONCURRENCY);
    const results = await Promise.all(batch.map(async (krogerProduct) => {
      // Search H-E-B by UPC first, then by name
      let hebProducts = await searchHEB(krogerProduct['UPC']);
      if (!hebProducts?.length) {
        const shortName = (krogerProduct['Product Name'] || '').substring(0, 40);
        hebProducts = await searchHEB(shortName);
      }

      // Find best match by UPC or name similarity
      if (hebProducts?.length) {
        const upcMatch = hebProducts.find(h => h.upc === krogerProduct['UPC']);
        const nameMatch = hebProducts[0]; // best search result
        const match = upcMatch || nameMatch;
        return {
          kroger_upc: krogerProduct['UPC'],
          heb_id: match.id,
          heb_name: match.displayName,
          heb_upc: match.upc,
          heb_price: match.price?.listPrice,
          heb_sale: match.price?.salePrice,
          heb_brand: match.brand?.name,
          matched_by: upcMatch ? 'upc' : 'name',
        };
      }
      return null;
    }));

    for (let j = 0; j < batch.length; j++) {
      const krogerUPC = batch[j]['UPC'];
      done.set(krogerUPC, results[j]);
      if (results[j]) matched++;
      else notFound++;
    }

    const total = Math.min(i + CONCURRENCY, todo.length);
    process.stdout.write(`\r  [${total}/${todo.length}] matched: ${matched} not_found: ${notFound}`);

    if (total % 100 === 0) writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(done)));
    await sleep(DELAY_MS);
  }

  writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(done)));

  // Generate synced output
  const header = 'Kroger UPC,Kroger Name,Kroger Price,H-E-B Name,H-E-B Price,H-E-B Sale,Match Type,Savings';
  const rows = [...done.entries()].filter(([_, v]) => v).map(([upc, heb]) => {
    const kr = kroger.find(r => r['UPC'] === upc);
    const krPrice = parseFloat(kr?.['Price']) || 0;
    const hebPrice = heb.heb_price || 0;
    const savings = krPrice && hebPrice ? (krPrice - hebPrice).toFixed(2) : '';
    return [upc, escCSV(kr?.['Product Name']), krPrice, escCSV(heb.heb_name), hebPrice, heb.heb_sale || '', heb.matched_by, savings].join(',');
  });
  writeFileSync(OUT_FILE, [header, ...rows].join('\n') + '\n');

  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  console.log(`\n\n=== COMPLETE ===`);
  console.log(`Checked: ${todo.length} | Matched: ${matched} | Not found: ${notFound}`);
  console.log(`Time: ${elapsed}m | Output: ${OUT_FILE}`);
}

async function nameBasedSync(krogerFood) {
  // Generate a server-side script that queries H-E-B GraphQL from Hetzner
  console.log('Generating server-side sync script...\n');

  // Take top 500 popular food items to match
  const topItems = krogerFood.slice(0, 500);
  const searchTerms = [...new Set(topItems.map(r => {
    // Extract key product name (first 3 words)
    return (r['Product Name'] || '').split(/\s+/).slice(0, 3).join(' ').substring(0, 40);
  }))].filter(t => t.length > 3);

  console.log(`Generated ${searchTerms.length} search terms from Kroger product names`);
  console.log('Deploy to server to run H-E-B GraphQL queries.\n');

  // Write search terms for server use
  const termsFile = path.join(DATA_DIR, 'heb_search_terms.json');
  writeFileSync(termsFile, JSON.stringify(searchTerms, null, 2));
  console.log(`Search terms: ${termsFile}`);
}

main().catch(e => { console.error(e); process.exit(1); });
