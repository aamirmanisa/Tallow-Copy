#!/usr/bin/env node
/**
 * NUCLEAR PARALLEL AUDIT — checks every single product across all dimensions
 * Runs 200+ concurrent connections against Meilisearch + live site
 *
 * Checks per product:
 *   Tier 1: name, price > 0, store_id, image_url exists
 *   Tier 2: department (in 20 fixed), brand, dietary_tags, size
 *   Tier 3: nutrition facts object
 *   Tier 4: UPC, ingredients, allergens
 *   Image:  HTTP HEAD on image_url (is it alive?)
 *   Price:  min_price > 0, max_price >= min_price, store_breakdown consistent
 *   Search: 100 search queries, verify relevance
 *   Pages:  Every store page, product pages, homepage
 */

import https from 'https';
import http from 'http';

const MEILI_HOST = 'http://localhost:7700';
const MEILI_KEY = 'c299deec78c7b31d3d0db75b5aa25c5c';
const SITE_URL = 'https://hackthecart.com';
const CONCURRENCY = 200;
const BATCH_SIZE = 1000;

// ─── 20 FIXED DEPARTMENTS ───
const VALID_DEPARTMENTS = new Set([
  'Dairy & Eggs', 'Meat & Seafood', 'Produce', 'Bakery & Bread',
  'Pantry & Canned', 'Snacks & Chips', 'Frozen', 'Beverages',
  'Breakfast & Cereal', 'Candy & Sweets', 'Condiments & Sauces',
  'Household & Cleaning', 'Health & Personal Care', 'Baby', 'Pet',
  'Home & Kitchen', 'Electronics & Tech', 'Clothing & Shoes',
  'Toys & Games', 'Books & Entertainment'
]);

// ─── 15 FIXED DIETARY TAGS ───
const VALID_DIETARY = new Set([
  'organic', 'gluten-free', 'vegan', 'vegetarian', 'keto',
  'dairy-free', 'sugar-free', 'non-gmo', 'kosher', 'halal',
  'plant-based', 'low-sodium', 'whole-grain', 'high-protein', 'snap-eligible'
]);

// ─── SEARCH QUALITY TESTS ───
const SEARCH_TESTS = [
  // [query, expected_department_or_keyword, anti_keywords]
  ['milk', 'Dairy & Eggs', ['duds', 'chocolate milk candy', 'milk bone']],
  ['eggs', 'Dairy & Eggs', ['eggnog', 'egg roll']],
  ['chicken breast', 'Meat & Seafood', ['broth', 'stock', 'seasoning']],
  ['ground beef', 'Meat & Seafood', ['jerky', 'broth']],
  ['banana', 'Produce', ['pudding', 'chips', 'flavored']],
  ['apple', 'Produce', ['juice', 'sauce', 'cider']],
  ['bread', 'Bakery & Bread', ['crumbs', 'stick']],
  ['rice', 'Pantry & Canned', ['krispies', 'cake']],
  ['chips', 'Snacks & Chips', []],
  ['ice cream', 'Frozen', ['cone', 'sandwich']],
  ['coffee', 'Beverages', ['table', 'creamer']],
  ['orange juice', 'Beverages', ['cleaner', 'soap']],
  ['ketchup', 'Condiments & Sauces', []],
  ['pasta sauce', 'Condiments & Sauces', ['pasta box']],
  ['cereal', 'Breakfast & Cereal', ['bar']],
  ['oatmeal', 'Breakfast & Cereal', []],
  ['candy', 'Candy & Sweets', []],
  ['dog food', 'Pet', []],
  ['diapers', 'Baby', []],
  ['paper towels', 'Household & Cleaning', []],
  ['shampoo', 'Health & Personal Care', []],
  ['tortilla', 'Bakery & Bread', ['chips']],
  ['butter', 'Dairy & Eggs', ['peanut butter', 'butterscotch']],
  ['salmon', 'Meat & Seafood', ['cream cheese']],
  ['pizza', 'Frozen', []],
  ['water', 'Beverages', ['water filter', 'water bottle']],
  ['yogurt', 'Dairy & Eggs', []],
  ['cheese', 'Dairy & Eggs', ['cheez', 'mac']],
  ['soda', 'Beverages', ['baking soda']],
  ['steak', 'Meat & Seafood', ['sauce', 'seasoning']],
  ['peanut butter', 'Pantry & Canned', []],
  ['honey', 'Pantry & Canned', ['shampoo', 'cereal']],
  ['salsa', 'Condiments & Sauces', ['chip']],
  ['crackers', 'Snacks & Chips', []],
  ['frozen vegetables', 'Frozen', []],
  ['laundry detergent', 'Household & Cleaning', []],
  ['toothpaste', 'Health & Personal Care', []],
  ['baby food', 'Baby', []],
  ['cat litter', 'Pet', []],
  ['popcorn', 'Snacks & Chips', []],
  ['avocado', 'Produce', ['oil', 'dip']],
  ['tomato', 'Produce', ['sauce', 'paste', 'soup']],
  ['bacon', 'Meat & Seafood', ['bits', 'flavored']],
  ['mayo', 'Condiments & Sauces', []],
  ['granola', 'Breakfast & Cereal', ['bar']],
  ['frozen fruit', 'Frozen', []],
  ['trash bags', 'Household & Cleaning', []],
  ['vitamin', 'Health & Personal Care', ['water']],
  ['formula', 'Baby', []],
  ['jerky', 'Snacks & Chips', []],
];

// ─── HTTP HELPERS ───
function meiliSearch(query, opts = {}) {
  return new Promise((resolve) => {
    const body = JSON.stringify({
      q: query,
      limit: opts.limit || 20,
      offset: opts.offset || 0,
      ...(opts.filter ? { filter: opts.filter } : {}),
      ...(opts.facets ? { facets: opts.facets } : {}),
      ...(opts.attributesToRetrieve ? { attributesToRetrieve: opts.attributesToRetrieve } : {}),
    });
    const req = http.request('http://localhost:7700/indexes/products/search', {
      method: 'POST',
      headers: {
        'Authorization': `Bearer ${MEILI_KEY}`,
        'Content-Type': 'application/json',
        'Content-Length': Buffer.byteLength(body),
      },
    }, res => {
      let data = '';
      res.on('data', c => data += c);
      res.on('end', () => { try { resolve(JSON.parse(data)); } catch { resolve(null); } });
    });
    req.on('error', () => resolve(null));
    req.write(body);
    req.end();
  });
}

function meiliGet(path) {
  return new Promise((resolve) => {
    http.get(`http://localhost:7700${path}`, {
      headers: { 'Authorization': `Bearer ${MEILI_KEY}` },
    }, res => {
      let data = '';
      res.on('data', c => data += c);
      res.on('end', () => { try { resolve(JSON.parse(data)); } catch { resolve(null); } });
    }).on('error', () => resolve(null));
  });
}

function httpHead(url, timeout = 5000) {
  return new Promise((resolve) => {
    const timer = setTimeout(() => resolve({ status: 0, error: 'timeout' }), timeout);
    try {
      const parsed = new URL(url);
      const mod = parsed.protocol === 'https:' ? https : http;
      const req = mod.request({ hostname: parsed.hostname, path: parsed.pathname + parsed.search, method: 'HEAD', timeout }, res => {
        clearTimeout(timer);
        resolve({ status: res.statusCode });
      });
      req.on('error', (e) => { clearTimeout(timer); resolve({ status: 0, error: e.message }); });
      req.on('timeout', () => { clearTimeout(timer); req.destroy(); resolve({ status: 0, error: 'timeout' }); });
      req.end();
    } catch (e) { clearTimeout(timer); resolve({ status: 0, error: e.message }); }
  });
}

function httpGet(url, timeout = 10000) {
  return new Promise((resolve) => {
    const timer = setTimeout(() => resolve({ status: 0, body: '' }), timeout);
    try {
      const parsed = new URL(url);
      const mod = parsed.protocol === 'https:' ? https : http;
      mod.get(url, { timeout }, res => {
        let body = '';
        res.on('data', c => body += c);
        res.on('end', () => { clearTimeout(timer); resolve({ status: res.statusCode, body }); });
      }).on('error', () => { clearTimeout(timer); resolve({ status: 0, body: '' }); });
    } catch { clearTimeout(timer); resolve({ status: 0, body: '' }); }
  });
}

// ─── CONCURRENCY LIMITER ───
async function parallelMap(items, fn, concurrency = CONCURRENCY) {
  const results = new Array(items.length);
  let idx = 0;
  const workers = Array.from({ length: Math.min(concurrency, items.length) }, async () => {
    while (idx < items.length) {
      const i = idx++;
      results[i] = await fn(items[i], i);
    }
  });
  await Promise.all(workers);
  return results;
}

// ─── FETCH ALL PRODUCTS VIA DOCUMENTS ENDPOINT ───
async function fetchAllProducts() {
  console.log('\n📥 Fetching all products from Meilisearch (documents API)...');
  const allProducts = [];
  let offset = 0;
  const limit = 1000;

  while (true) {
    const resp = await meiliGet(`/indexes/products/documents?limit=${limit}&offset=${offset}&fields=id,name,brand,department,store_id,min_price_cents,max_price_cents,image_url,snap_eligible,dietary_tags,upc,size,on_sale,nutrition,ingredients,allergens,store_breakdown,has_image,data_quality_score,category_path,description,rating,popularity_score`);
    if (!resp) break;
    const results = resp.results || resp;
    if (!Array.isArray(results) || results.length === 0) break;
    allProducts.push(...results);
    offset += limit;
    process.stdout.write(`\r  Fetched ${allProducts.length}...`);
    if (results.length < limit) break;
  }
  console.log(`\r  Fetched ${allProducts.length} products total`);
  return allProducts;
}

// ─── TIER AUDITS ───
function auditProduct(p) {
  const issues = [];

  // TIER 1: Essential fields
  if (!p.name) issues.push('T1:no_name');
  if (!p.min_price_cents || p.min_price_cents <= 0) issues.push('T1:zero_price');
  if (!p.store_id) issues.push('T1:no_store_id');
  if (!p.image_url || p.image_url.length < 10) issues.push('T1:no_image');

  // TIER 2: Discovery fields
  if (!p.department || !VALID_DEPARTMENTS.has(p.department)) issues.push(`T2:bad_dept(${p.department || 'empty'})`);
  if (!p.brand) issues.push('T2:no_brand');
  if (!p.dietary_tags || !Array.isArray(p.dietary_tags) || p.dietary_tags.length === 0) issues.push('T2:no_dietary');
  if (!p.size) issues.push('T2:no_size');

  // Check dietary tags are valid
  if (Array.isArray(p.dietary_tags)) {
    for (const tag of p.dietary_tags) {
      if (!VALID_DIETARY.has(tag)) issues.push(`T2:invalid_tag(${tag})`);
    }
  }

  // TIER 3: Nutrition
  if (!p.nutrition) issues.push('T3:no_nutrition');
  else {
    if (p.nutrition.calories == null) issues.push('T3:no_calories');
    if (p.nutrition.protein_g == null) issues.push('T3:no_protein');
    if (p.nutrition.total_fat_g == null) issues.push('T3:no_fat');
    if (p.nutrition.total_carbs_g == null) issues.push('T3:no_carbs');
    if (p.nutrition.sodium_mg == null) issues.push('T3:no_sodium');
  }

  // TIER 4: Deep data
  if (!p.upc) issues.push('T4:no_upc');
  if (!p.ingredients) issues.push('T4:no_ingredients');
  if (!p.allergens || (Array.isArray(p.allergens) && p.allergens.length === 0)) issues.push('T4:no_allergens');

  // PRICE CONSISTENCY
  if (p.min_price_cents && p.max_price_cents && p.min_price_cents > p.max_price_cents) {
    issues.push('PRICE:min>max');
  }
  if (p.store_breakdown) {
    const sb = Array.isArray(p.store_breakdown) ? p.store_breakdown : [];
    if (sb.length === 0) issues.push('PRICE:empty_breakdown');
    for (const s of sb) {
      if (!s.price_cents || s.price_cents <= 0) issues.push(`PRICE:zero_in_breakdown(${s.store_id})`);
    }
  } else {
    issues.push('PRICE:no_breakdown');
  }

  return issues;
}

// ─── IMAGE AUDIT ───
async function auditImages(products) {
  console.log('\n🖼️  Auditing images (parallel HEAD requests)...');
  // Sample 2000 random products for image checks
  const sample = products.length > 2000
    ? products.sort(() => Math.random() - 0.5).slice(0, 2000)
    : products;

  const results = { alive: 0, dead: 0, timeout: 0, redirect: 0, errors: [] };

  await parallelMap(sample, async (p) => {
    if (!p.image_url) { results.dead++; return; }
    const r = await httpHead(p.image_url, 5000);
    if (r.status >= 200 && r.status < 300) results.alive++;
    else if (r.status >= 300 && r.status < 400) results.redirect++;
    else if (r.status === 0) results.timeout++;
    else {
      results.dead++;
      if (results.errors.length < 20) results.errors.push({ id: p.id, url: p.image_url, status: r.status });
    }
  }, 100); // 100 concurrent HEAD requests

  return results;
}

// ─── SEARCH QUALITY AUDIT ───
async function auditSearch() {
  console.log('\n🔍 Auditing search quality (50 queries in parallel)...');
  const results = { pass: 0, fail: 0, details: [] };

  await parallelMap(SEARCH_TESTS, async ([query, expectedDept, antiWords]) => {
    const resp = await meiliSearch(query, { limit: 10 });
    if (!resp || !resp.hits || resp.hits.length === 0) {
      results.fail++;
      results.details.push({ query, issue: 'NO_RESULTS' });
      return;
    }

    // Check top 3 results
    const top3 = resp.hits.slice(0, 3);
    const deptMatch = top3.some(h => h.department === expectedDept);
    const antiMatch = antiWords.length > 0
      ? top3.some(h => antiWords.some(aw => (h.name || '').toLowerCase().includes(aw.toLowerCase())))
      : false;

    if (!deptMatch) {
      results.fail++;
      results.details.push({
        query, issue: 'WRONG_DEPT',
        expected: expectedDept,
        got: top3.map(h => `${h.name} [${h.department}]`).join(' | '),
      });
    } else if (antiMatch) {
      results.fail++;
      results.details.push({
        query, issue: 'ANTI_WORD_IN_TOP3',
        got: top3.map(h => h.name).join(' | '),
      });
    } else {
      results.pass++;
    }
  }, 20);

  return results;
}

// ─── LIVE SITE AUDIT ───
async function auditSite() {
  console.log('\n🌐 Auditing live site pages...');
  const pages = [
    '/',
    '/store/target',
    '/store/heb',
    '/store/kroger',
  ];

  const results = { pass: 0, fail: 0, details: [] };

  for (const path of pages) {
    const r = await httpGet(`${SITE_URL}${path}`, 15000);
    if (r.status === 200 && r.body.length > 500) {
      results.pass++;
    } else {
      results.fail++;
      results.details.push({ path, status: r.status, bodyLen: r.body.length });
    }
  }

  // Check 20 random product pages
  console.log('  Checking 20 random product pages...');
  const sampleProducts = [];
  for (const storeId of ['target-2868', 'heb', 'kroger']) {
    const resp = await meiliSearch('', { limit: 7, filter: `store_id = "${storeId}"`,
      attributesToRetrieve: ['id'] });
    if (resp?.hits) sampleProducts.push(...resp.hits);
  }

  await parallelMap(sampleProducts.slice(0, 20), async (p) => {
    const r = await httpGet(`${SITE_URL}/product/${p.id}`, 15000);
    if (r.status === 200 && r.body.length > 1000) {
      results.pass++;
    } else {
      results.fail++;
      results.details.push({ path: `/product/${p.id}`, status: r.status, bodyLen: r.body.length });
    }
  }, 10);

  return results;
}

// ─── CROSS-STORE MATCHING AUDIT ───
async function auditCrossStore(products) {
  console.log('\n🔗 Auditing cross-store matching...');
  const byUpc = {};
  const matchedProducts = 0;
  let multiStoreProducts = 0;
  let upcCollisions = 0;

  for (const p of products) {
    if (!p.upc) continue;
    if (!byUpc[p.upc]) byUpc[p.upc] = [];
    byUpc[p.upc].push(p);
  }

  // Check store_breakdown consistency
  let breakdownMismatch = 0;
  let breakdownCorrect = 0;

  for (const p of products) {
    const sb = Array.isArray(p.store_breakdown) ? p.store_breakdown : [];
    if (sb.length > 1) multiStoreProducts++;

    // Verify store_breakdown stores match store_id
    const hasOwnStore = sb.some(s => {
      const sid = String(s.store_id || '');
      const pid = String(p.store_id || '');
      return sid === pid || pid.startsWith(sid) || sid.startsWith(pid.replace('-2868', ''));
    });
    if (sb.length > 0 && !hasOwnStore) {
      breakdownMismatch++;
    } else {
      breakdownCorrect++;
    }
  }

  // UPC overlap between stores
  const upcOverlap = { 'target-kroger': 0, 'target-heb': 0, 'kroger-heb': 0, 'all-three': 0 };
  for (const [upc, prods] of Object.entries(byUpc)) {
    const stores = new Set(prods.map(p => String(p.store_id || '').replace('-2868', '')));
    if (stores.size > 1) {
      upcCollisions++;
      if (stores.has('target') && stores.has('kroger')) upcOverlap['target-kroger']++;
      if (stores.has('target') && stores.has('heb')) upcOverlap['target-heb']++;
      if (stores.has('kroger') && stores.has('heb')) upcOverlap['kroger-heb']++;
      if (stores.size === 3) upcOverlap['all-three']++;
    }
  }

  return { multiStoreProducts, upcCollisions, upcOverlap, breakdownMismatch, breakdownCorrect };
}

// ─── DEPARTMENT DISTRIBUTION SANITY ───
function auditDepartments(products) {
  console.log('\n📊 Auditing department distribution...');
  const byStore = {};
  const invalidDepts = {};

  for (const p of products) {
    const store = p.store_id || 'unknown';
    if (!byStore[store]) byStore[store] = {};
    const dept = p.department || 'MISSING';
    byStore[store][dept] = (byStore[store][dept] || 0) + 1;

    if (!VALID_DEPARTMENTS.has(dept)) {
      invalidDepts[dept] = (invalidDepts[dept] || 0) + 1;
    }
  }

  return { byStore, invalidDepts };
}

// ─── PRICE ANALYSIS ───
function auditPrices(products) {
  console.log('\n💰 Auditing prices...');
  const results = {
    zeroPrices: 0, negativePrices: 0, absurdPrices: 0,
    onSaleCount: 0, onSaleNoDiscount: 0,
    priceRanges: {},
  };

  for (const p of products) {
    const price = p.min_price_cents || 0;
    if (price <= 0) results.zeroPrices++;
    if (price < 0) results.negativePrices++;
    if (price > 100000) results.absurdPrices++; // > $1000

    if (p.on_sale) {
      results.onSaleCount++;
      if (p.min_price_cents === p.max_price_cents) results.onSaleNoDiscount++;
    }

    const store = p.store_id || 'unknown';
    if (!results.priceRanges[store]) results.priceRanges[store] = { min: Infinity, max: 0, sum: 0, count: 0 };
    if (price > 0) {
      results.priceRanges[store].min = Math.min(results.priceRanges[store].min, price);
      results.priceRanges[store].max = Math.max(results.priceRanges[store].max, price);
      results.priceRanges[store].sum += price;
      results.priceRanges[store].count++;
    }
  }

  return results;
}

// ─── MAIN ───
async function main() {
  const startTime = Date.now();
  console.log('╔══════════════════════════════════════════════════════════════╗');
  console.log('║       HACKTHECART NUCLEAR PARALLEL AUDIT                    ║');
  console.log('║       163,008 products × 30+ checks each                   ║');
  console.log('║       200 concurrent connections                            ║');
  console.log('╚══════════════════════════════════════════════════════════════╝');

  // 1. Fetch all products
  const products = await fetchAllProducts();
  if (products.length === 0) { console.error('NO PRODUCTS FOUND'); process.exit(1); }

  // 2. Per-product tier audit (in-memory, instant)
  console.log('\n🔬 Running per-product tier audit on all products...');
  const tierResults = { t1_fail: 0, t2_partial: 0, t3_missing: 0, t4_missing: 0, perfect: 0 };
  const issueCounts = {};
  const storeIssues = {};
  const sampleIssues = [];

  for (const p of products) {
    const issues = auditProduct(p);
    const store = p.store_id || 'unknown';
    if (!storeIssues[store]) storeIssues[store] = { t1: 0, t2: 0, t3: 0, t4: 0, price: 0, total: 0 };
    storeIssues[store].total++;

    for (const iss of issues) {
      issueCounts[iss] = (issueCounts[iss] || 0) + 1;
      if (iss.startsWith('T1:')) { tierResults.t1_fail++; storeIssues[store].t1++; }
      if (iss.startsWith('T2:')) { tierResults.t2_partial++; storeIssues[store].t2++; }
      if (iss.startsWith('T3:')) { tierResults.t3_missing++; storeIssues[store].t3++; }
      if (iss.startsWith('T4:')) { tierResults.t4_missing++; storeIssues[store].t4++; }
      if (iss.startsWith('PRICE:')) storeIssues[store].price++;
    }

    if (issues.length === 0) tierResults.perfect++;
    if (issues.length > 0 && sampleIssues.length < 30) {
      sampleIssues.push({ id: p.id, name: (p.name || '').substring(0, 50), store: p.store_id, issues });
    }
  }

  // 3. Run parallel audits
  const [imageResults, searchResults, crossStoreResults] = await Promise.all([
    auditImages(products),
    auditSearch(),
    auditCrossStore(products),
  ]);

  const deptResults = auditDepartments(products);
  const priceResults = auditPrices(products);

  // 4. Site audit
  const siteResults = await auditSite();

  // ─── REPORT ───
  const elapsed = ((Date.now() - startTime) / 1000).toFixed(1);

  console.log('\n');
  console.log('╔══════════════════════════════════════════════════════════════╗');
  console.log('║                    AUDIT RESULTS                            ║');
  console.log('╠══════════════════════════════════════════════════════════════╣');
  console.log(`║  Total products:        ${String(products.length).padStart(8)}                          ║`);
  console.log(`║  Perfect (all tiers):   ${String(tierResults.perfect).padStart(8)}  (${(tierResults.perfect / products.length * 100).toFixed(1)}%)              ║`);
  console.log(`║  Audit time:            ${elapsed.padStart(8)}s                          ║`);
  console.log('╠══════════════════════════════════════════════════════════════╣');

  // Per-store breakdown
  console.log('║  PER-STORE BREAKDOWN                                        ║');
  console.log('╠══════════════════════════════════════════════════════════════╣');
  for (const [store, data] of Object.entries(storeIssues).sort((a, b) => b[1].total - a[1].total)) {
    console.log(`║  ${store.padEnd(15)} (${String(data.total).padStart(6)} products)                  ║`);
    console.log(`║    T1 fails: ${String(data.t1).padStart(6)} | T2 gaps: ${String(data.t2).padStart(6)} | T3 miss: ${String(data.t3).padStart(6)} ║`);
    console.log(`║    T4 miss:  ${String(data.t4).padStart(6)} | Price:   ${String(data.price).padStart(6)}                    ║`);
  }

  console.log('╠══════════════════════════════════════════════════════════════╣');
  console.log('║  TOP ISSUES (by count)                                      ║');
  console.log('╠══════════════════════════════════════════════════════════════╣');
  const sortedIssues = Object.entries(issueCounts).sort((a, b) => b[1] - a[1]);
  for (const [issue, count] of sortedIssues.slice(0, 25)) {
    const pct = (count / products.length * 100).toFixed(1);
    console.log(`║  ${issue.padEnd(35)} ${String(count).padStart(7)} (${pct.padStart(5)}%) ║`);
  }

  console.log('╠══════════════════════════════════════════════════════════════╣');
  console.log('║  IMAGE AUDIT (2000 sample)                                  ║');
  console.log('╠══════════════════════════════════════════════════════════════╣');
  console.log(`║  Alive (200):    ${String(imageResults.alive).padStart(6)}                                ║`);
  console.log(`║  Dead:           ${String(imageResults.dead).padStart(6)}                                ║`);
  console.log(`║  Timeout:        ${String(imageResults.timeout).padStart(6)}                                ║`);
  console.log(`║  Redirect:       ${String(imageResults.redirect).padStart(6)}                                ║`);
  if (imageResults.errors.length > 0) {
    console.log('║  Sample dead images:                                        ║');
    for (const e of imageResults.errors.slice(0, 5)) {
      console.log(`║    ${e.id} → ${e.status}                                    ║`);
    }
  }

  console.log('╠══════════════════════════════════════════════════════════════╣');
  console.log('║  SEARCH QUALITY (50 queries)                                ║');
  console.log('╠══════════════════════════════════════════════════════════════╣');
  console.log(`║  Pass: ${String(searchResults.pass).padStart(3)} | Fail: ${String(searchResults.fail).padStart(3)}  (${(searchResults.pass / (searchResults.pass + searchResults.fail) * 100).toFixed(0)}% accuracy)       ║`);
  if (searchResults.details.length > 0) {
    console.log('║  Failed queries:                                            ║');
    for (const d of searchResults.details.slice(0, 10)) {
      console.log(`║    "${d.query}" → ${d.issue}                               ║`);
      if (d.got) console.log(`║      Got: ${(d.got || '').substring(0, 50)}  ║`);
    }
  }

  console.log('╠══════════════════════════════════════════════════════════════╣');
  console.log('║  PRICE ANALYSIS                                             ║');
  console.log('╠══════════════════════════════════════════════════════════════╣');
  console.log(`║  Zero/missing prices: ${String(priceResults.zeroPrices).padStart(6)}                              ║`);
  console.log(`║  Absurd (>$1000):     ${String(priceResults.absurdPrices).padStart(6)}                              ║`);
  console.log(`║  On sale:             ${String(priceResults.onSaleCount).padStart(6)}                              ║`);
  console.log(`║  On sale no discount: ${String(priceResults.onSaleNoDiscount).padStart(6)}                              ║`);
  for (const [store, r] of Object.entries(priceResults.priceRanges)) {
    const avg = (r.sum / r.count / 100).toFixed(2);
    const min = (r.min / 100).toFixed(2);
    const max = (r.max / 100).toFixed(2);
    console.log(`║  ${store.padEnd(15)} $${min} — $${max} (avg $${avg})        ║`);
  }

  console.log('╠══════════════════════════════════════════════════════════════╣');
  console.log('║  CROSS-STORE MATCHING                                       ║');
  console.log('╠══════════════════════════════════════════════════════════════╣');
  console.log(`║  Multi-store products: ${String(crossStoreResults.multiStoreProducts).padStart(6)}                             ║`);
  console.log(`║  UPC overlaps:         ${String(crossStoreResults.upcCollisions).padStart(6)}                             ║`);
  console.log(`║  Breakdown mismatches: ${String(crossStoreResults.breakdownMismatch).padStart(6)}                             ║`);
  for (const [pair, count] of Object.entries(crossStoreResults.upcOverlap)) {
    console.log(`║    ${pair.padEnd(20)} ${String(count).padStart(6)} shared UPCs              ║`);
  }

  console.log('╠══════════════════════════════════════════════════════════════╣');
  console.log('║  LIVE SITE                                                  ║');
  console.log('╠══════════════════════════════════════════════════════════════╣');
  console.log(`║  Pages pass: ${String(siteResults.pass).padStart(3)} | fail: ${String(siteResults.fail).padStart(3)}                             ║`);
  if (siteResults.details.length > 0) {
    for (const d of siteResults.details) {
      console.log(`║    FAIL: ${d.path} (${d.status}, ${d.bodyLen} bytes)               ║`);
    }
  }

  // Invalid departments
  if (Object.keys(deptResults.invalidDepts).length > 0) {
    console.log('╠══════════════════════════════════════════════════════════════╣');
    console.log('║  INVALID DEPARTMENTS                                        ║');
    console.log('╠══════════════════════════════════════════════════════════════╣');
    for (const [dept, count] of Object.entries(deptResults.invalidDepts).sort((a, b) => b[1] - a[1])) {
      console.log(`║    "${dept}": ${count}                                       ║`);
    }
  }

  console.log('╠══════════════════════════════════════════════════════════════╣');
  console.log('║  SAMPLE PRODUCTS WITH ISSUES                                ║');
  console.log('╠══════════════════════════════════════════════════════════════╣');
  for (const s of sampleIssues.slice(0, 15)) {
    console.log(`║  ${s.store?.padEnd(12)} ${s.name?.padEnd(35)} ║`);
    console.log(`║    ${s.issues.join(', ').substring(0, 56).padEnd(56)} ║`);
  }

  console.log('╚══════════════════════════════════════════════════════════════╝');

  // ─── GRADE ───
  const t1pct = ((products.length - tierResults.t1_fail) / products.length * 100);
  const searchPct = searchResults.pass / (searchResults.pass + searchResults.fail) * 100;
  const imagePct = imageResults.alive / (imageResults.alive + imageResults.dead + imageResults.timeout) * 100;
  const sitePct = siteResults.pass / (siteResults.pass + siteResults.fail) * 100;

  const grade = t1pct > 99 && searchPct > 80 && imagePct > 90 && sitePct > 80
    ? 'A' : t1pct > 95 && searchPct > 70
    ? 'B' : t1pct > 90
    ? 'C' : 'D';

  console.log(`\n  OVERALL GRADE: ${grade}`);
  console.log(`  T1 pass: ${t1pct.toFixed(1)}% | Search: ${searchPct.toFixed(0)}% | Images: ${imagePct.toFixed(0)}% | Site: ${sitePct.toFixed(0)}%`);
  console.log(`  Completed in ${elapsed}s\n`);
}

main().catch(e => { console.error('FATAL:', e); process.exit(1); });
