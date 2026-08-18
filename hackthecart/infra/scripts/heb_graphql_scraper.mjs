/**
 * H-E-B GraphQL FAST SCRAPER — NO BROWSER NEEDED
 * Hits api-edge.heb-ecom-api.hebdigital-prd.com/graphql directly
 * Batches 20 products per request, 10 concurrent requests = 200 products/batch
 * NO Incapsula, NO Tor, NO cookies needed!
 */
import { writeFileSync, readFileSync, existsSync } from 'fs';
import https from 'https';

const GRAPHQL_URL = 'https://api-edge.heb-ecom-api.hebdigital-prd.com/graphql';
const STORE_ID = '680'; // Grand Parkway
const BATCH_SIZE = 20; // products per GraphQL request
const CONCURRENCY = 10; // parallel requests
const FIELDS = 'id displayName brand { name } ingredientStatement productDescription safetyWarning';

function graphqlFetch(queries) {
  return new Promise((resolve) => {
    const body = JSON.stringify(queries);
    const options = {
      hostname: 'api-edge.heb-ecom-api.hebdigital-prd.com',
      path: '/graphql',
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'Content-Length': Buffer.byteLength(body),
        'User-Agent': 'Mozilla/5.0',
        'Accept': 'application/json',
      },
      timeout: 30000,
    };
    const req = https.request(options, res => {
      let data = '';
      res.on('data', c => data += c);
      res.on('end', () => { try { resolve(JSON.parse(data)); } catch { resolve(null); } });
    });
    req.on('error', () => resolve(null));
    req.on('timeout', () => { req.destroy(); resolve(null); });
    req.write(body);
    req.end();
  });
}

async function main() {
  console.log('=== H-E-B GRAPHQL FAST SCRAPER ===');
  console.log(`${BATCH_SIZE} products/request × ${CONCURRENCY} concurrent = ${BATCH_SIZE * CONCURRENCY} products/batch\n`);

  // Load product IDs from CSV
  const csvPath = '../../import/data/heb_products.csv';
  const lines = readFileSync(csvPath, 'utf8').split('\n').slice(1).filter(l => l.trim());
  const products = lines.map(l => {
    const p = l.split('|');
    const heb_id = (p[4] || '').match(/\/(\d+)$/)?.[1] || '';
    return { name: p[0], price: p[1], url: p[4], heb_id };
  }).filter(p => p.heb_id);

  // Resume from existing
  const outFile = '../../import/data/heb_graphql.csv';
  const done = new Set();
  const existingResults = [];
  if (existsSync(outFile)) {
    for (const line of readFileSync(outFile, 'utf8').split('\n').slice(1)) {
      const id = line.split('|')[0]; if (id) { done.add(id); existingResults.push(line); }
    }
  }
  const todo = products.filter(p => !done.has(p.heb_id));
  console.log(`Total: ${products.length}, done: ${done.size}, remaining: ${todo.length}\n`);

  const results = [...existingResults];
  const startTime = Date.now();
  let enriched = 0;
  let lastSave = Date.now();

  // Process in mega-batches of BATCH_SIZE * CONCURRENCY
  for (let i = 0; i < todo.length; i += BATCH_SIZE * CONCURRENCY) {
    const megaBatch = todo.slice(i, i + BATCH_SIZE * CONCURRENCY);

    // Split into CONCURRENCY groups, each with BATCH_SIZE products
    const groups = [];
    for (let g = 0; g < megaBatch.length; g += BATCH_SIZE) {
      groups.push(megaBatch.slice(g, g + BATCH_SIZE));
    }

    // Build batch GraphQL requests (one array of queries per group)
    const fetchPromises = groups.map(group => {
      const queries = group.map(p => ({
        query: `query { getProduct(id: "${p.heb_id}", storeId: "${STORE_ID}", shoppingContext: EXPLORE_MY_STORE) { ${FIELDS} } }`
      }));
      return graphqlFetch(queries);
    });

    const responses = await Promise.all(fetchPromises);

    // Process responses
    let batchEnriched = 0;
    let groupIdx = 0;
    for (const resp of responses) {
      const group = groups[groupIdx++];
      if (!resp || !Array.isArray(resp)) {
        // Failed — add empty results
        for (const p of group) {
          results.push(`${p.heb_id}||${p.name}|${p.price}||||`);
        }
        continue;
      }

      for (let j = 0; j < group.length; j++) {
        const p = group[j];
        const r = resp[j];
        const prod = r?.data?.getProduct;

        if (prod) {
          const name = prod.displayName || p.name;
          const brand = prod.brand?.name || '';
          const ingredients = (prod.ingredientStatement || '').replace(/\|/g, ' ');
          const allergens = (prod.safetyWarning || '').replace(/\|/g, ' ');
          const description = (prod.productDescription || '').replace(/\|/g, ' ').replace(/<[^>]+>/g, ' ').substring(0, 300);
          results.push(`${p.heb_id}|${name}|${brand}|${p.price}|${ingredients}|${allergens}|${description}`);
          if (ingredients || allergens) batchEnriched++;
        } else {
          results.push(`${p.heb_id}|${p.name}||${p.price}|||`);
        }
      }
    }

    enriched += batchEnriched;
    const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
    const rate = ((i + megaBatch.length) / ((Date.now() - startTime) / 60000)).toFixed(0);
    console.log(`[${i + megaBatch.length}/${todo.length}] enriched: ${batchEnriched}/${megaBatch.length} | total: ${enriched} | ${elapsed}m | ${rate}/min`);

    // Save every 30 seconds
    if (Date.now() - lastSave > 30000) {
      const header = 'heb_id|name|brand|price|ingredients|allergens|description';
      writeFileSync(outFile, [header, ...results].join('\n'));
      console.log(`  [SAVED ${results.length}]`);
      lastSave = Date.now();
    }
  }

  // Final save
  const header = 'heb_id|name|brand|price|ingredients|allergens|description';
  writeFileSync(outFile, [header, ...results].join('\n'));
  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  console.log(`\n=== COMPLETE: ${results.length} products in ${elapsed}m ===`);
  console.log(`  Enriched: ${enriched}`);
  console.log(`  Rate: ${(results.length / parseFloat(elapsed)).toFixed(0)} products/min`);
}

main().catch(e => { console.error(e); process.exit(1); });
