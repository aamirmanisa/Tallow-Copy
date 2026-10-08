// Match H-E-B products to Kroger prices via Kroger Product API
// Searches Kroger for each H-E-B national brand product by name

import fs from 'fs';
import https from 'https';

const CLIENT_ID = process.env.KROGER_CLIENT_ID || "";
const CLIENT_SECRET = process.env.KROGER_CLIENT_SECRET || "";
const LOCATION_ID = '03400397';

function httpsRequest(url, options, body) {
  return new Promise((resolve, reject) => {
    const req = https.request(url, options, (res) => {
      let data = '';
      res.on('data', (chunk) => data += chunk);
      res.on('end', () => resolve({ status: res.statusCode, body: data }));
    });
    req.on('error', reject);
    if (body) req.write(body);
    req.end();
  });
}

async function getToken() {
  const auth = Buffer.from(`${CLIENT_ID}:${CLIENT_SECRET}`).toString('base64');
  const resp = await httpsRequest('https://api.kroger.com/v1/connect/oauth2/token', {
    method: 'POST',
    headers: { 'Content-Type': 'application/x-www-form-urlencoded', 'Authorization': `Basic ${auth}` },
  }, 'grant_type=client_credentials&scope=product.compact');
  const data = JSON.parse(resp.body);
  return data.access_token;
}

async function searchKroger(token, query) {
  const url = `https://api.kroger.com/v1/products?filter.term=${encodeURIComponent(query)}&filter.locationId=${LOCATION_ID}&filter.limit=5`;
  const resp = await httpsRequest(url, {
    method: 'GET',
    headers: { 'Authorization': `Bearer ${token}`, 'Accept': 'application/json' },
  });
  if (resp.status === 429) return { rateLimit: true };
  if (resp.status !== 200) return { error: resp.status };
  return JSON.parse(resp.body);
}

const start = Date.now();
console.log('=== KROGER PRICE MATCHING FOR H-E-B PRODUCTS ===\n');

// Get token
let token = await getToken();
console.log('Kroger API token obtained\n');

// Load H-E-B products (national brands only)
const heb = JSON.parse(fs.readFileSync('hackthecart/infra/scripts/heb_data/heb_full_catalog.json'));
const national = heb.filter(p => !/(h-e-b|hill country|central market|mi tienda)/i.test(p.brand) && p.brand);

// Take unique brand+product combos, skip duplicates
const seen = new Set();
const toSearch = [];
for (const p of national) {
  const key = p.name.toLowerCase().substring(0, 40);
  if (!seen.has(key)) {
    seen.add(key);
    toSearch.push(p);
  }
}
console.log('National brand products to search:', toSearch.length);

// Search Kroger for each (rate limit: 10 req/min for product search)
let matched = 0;
let noMatch = 0;
let rateLimited = 0;
let errors = 0;
const matches = [];

// Process in batches with delay to respect rate limits
const BATCH_SIZE = 8;
const DELAY_MS = 6500; // ~8 req per 6.5s = ~74 req/min (API limit is ~100/min)

for (let i = 0; i < Math.min(toSearch.length, 5000); i += BATCH_SIZE) {
  const batch = toSearch.slice(i, i + BATCH_SIZE);

  const results = await Promise.all(batch.map(async (p) => {
    // Search by short product name (brand + key words)
    const query = p.name.substring(0, 50);
    try {
      const result = await searchKroger(token, query);
      if (result.rateLimit) return { product: p, rateLimit: true };
      if (result.error) return { product: p, error: result.error };
      return { product: p, data: result.data || [] };
    } catch (e) {
      return { product: p, error: e.message };
    }
  }));

  for (const r of results) {
    if (r.rateLimit) {
      rateLimited++;
      // Refresh token and wait
      if (rateLimited % 5 === 0) {
        token = await getToken();
        await new Promise(r => setTimeout(r, 10000));
      }
      continue;
    }
    if (r.error) { errors++; continue; }
    if (!r.data?.length) { noMatch++; continue; }

    // Find best price match
    const krogerProduct = r.data[0];
    const price = krogerProduct.items?.[0]?.price?.regular || krogerProduct.items?.[0]?.price?.promo || 0;
    if (price > 0) {
      matched++;
      matches.push({
        hebId: r.product.id,
        hebName: r.product.name,
        hebPrice: r.product.onlinePrice,
        krogerPrice: price,
        krogerUpc: krogerProduct.upc,
        krogerName: krogerProduct.description,
      });
    } else {
      noMatch++;
    }
  }

  if (i % 80 === 0) {
    const elapsed = ((Date.now() - start) / 1000).toFixed(0);
    process.stdout.write(`  ${i}/${Math.min(toSearch.length, 5000)} | Matched: ${matched} | NoMatch: ${noMatch} | RateLimit: ${rateLimited} | ${elapsed}s\r`);
  }

  // Rate limit delay
  if (rateLimited > 0) {
    await new Promise(r => setTimeout(r, 15000));
    rateLimited = 0;
    token = await getToken();
  } else {
    await new Promise(r => setTimeout(r, DELAY_MS));
  }
}

console.log(`\n\nResults:`);
console.log(`  Matched: ${matched}`);
console.log(`  No match: ${noMatch}`);
console.log(`  Rate limited: ${rateLimited}`);
console.log(`  Errors: ${errors}`);

// Save matches
fs.writeFileSync('hackthecart/infra/scripts/heb_data/kroger_matches.json', JSON.stringify(matches, null, 2));
console.log(`\nSaved ${matches.length} matches`);

// Price comparison
if (matches.length > 0) {
  const hebCheaper = matches.filter(m => m.hebPrice < m.krogerPrice).length;
  const krogerCheaper = matches.filter(m => m.krogerPrice < m.hebPrice).length;
  const tie = matches.filter(m => m.hebPrice === m.krogerPrice).length;
  console.log(`\nH-E-B cheaper: ${hebCheaper}`);
  console.log(`Kroger cheaper: ${krogerCheaper}`);
  console.log(`Tie: ${tie}`);
}

console.log(`\nTime: ${((Date.now() - start) / 1000).toFixed(1)}s`);
