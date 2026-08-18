// MEILISEARCH SETTINGS + SYNONYMS + SEMANTIC SEARCH PIPELINE
// Run ONCE after pipeline_process.mjs uploads products
// Configures: ranking rules, synonyms, typo tolerance, searchable attrs, staple_score

const MEILI_URL = process.env.MEILI_URL || 'http://127.0.0.1:7700';
const MEILI_KEY = process.env.MEILI_KEY || 'c299deec78c7b31d3d0db75b5aa25c5c';
const SSH_KEY = process.env.SSH_KEY || `${process.env.HOME}/.ssh/hackthecart_deploy`;
const SERVER = 'root@204.168.219.219';

import { execSync } from 'child_process';

function remoteMeili(method, path, body) {
  const bodyArg = body ? `--data-binary '${JSON.stringify(body).replace(/'/g, "'\\''")}'` : '';
  const cmd = `ssh -i "${SSH_KEY}" -o StrictHostKeyChecking=no ${SERVER} "curl -s -X ${method} '${MEILI_URL}/indexes/products/${path}' -H 'Authorization: Bearer ${MEILI_KEY}' -H 'Content-Type: application/json' ${bodyArg}"`;
  try {
    const result = execSync(cmd, { encoding: 'utf-8', maxBuffer: 10 * 1024 * 1024 });
    return JSON.parse(result || '{}');
  } catch (e) {
    console.log('  Error:', e.message?.substring(0, 100));
    return {};
  }
}

console.log('╔══════════════════════════════════════════════════════════════╗');
console.log('║  MEILISEARCH SETTINGS + SYNONYMS + SEMANTIC PIPELINE       ║');
console.log('╚══════════════════════════════════════════════════════════════╝\n');

// ── 1. RANKING RULES ───────────────────────────────────────────────────
console.log('1. Applying ranking rules...');
const settings = {
  searchableAttributes: [
    'name', 'name_es', 'brand', 'category_path', 'department', 'dietary_tags', 'upc'
  ],
  rankingRules: [
    'words', 'typo', 'staple_score:desc', 'exactness', 'proximity', 'attribute', 'sort', 'popularity_score:desc'
  ],
  sortableAttributes: [
    'min_price_cents', 'max_price_cents', 'price_per_unit_cents',
    'price_per_g_protein_cents', 'trending_delta_7d', 'popularity_score',
    'staple_score', 'name', '_geo'
  ],
  filterableAttributes: [
    'snap_eligible', 'on_sale_stores', 'dietary_tags', 'allergens',
    'min_price_cents', 'max_price_cents', 'price_per_unit_cents',
    'freshness_tier', 'category_path', 'brand', 'store_id', 'department',
    'on_sale', 'equivalence_group_id', 'id', '_geo', 'has_image', 'staple_score'
  ],
  displayedAttributes: ['*'],
  stopWords: [],
  proximityPrecision: 'byWord',
  typoTolerance: {
    enabled: true,
    minWordSizeForTypos: { oneTypo: 3, twoTypos: 6 },
    disableOnAttributes: ['category_path', 'department', 'upc'],
    disableOnWords: [
      'heb', 'h-e-b', 'aldi', 'kroger', 'costco', 'walmart', 'target', 'sams',
      'oz', 'lb', 'ct', 'pk', 'fl', 'gal', 'qt', 'pt', 'ml', 'kg'
    ]
  },
  faceting: { maxValuesPerFacet: 500, sortFacetValuesBy: { '*': 'count' } },
  pagination: { maxTotalHits: 5000 },

  // ── SYNONYMS — 120+ bidirectional English↔Spanish + grocery ──────
  synonyms: {
    // Dairy
    milk: ['leche', 'whole milk', '2% milk', 'skim milk', '1% milk'],
    leche: ['milk', 'whole milk'],
    eggs: ['huevos', 'egg', 'large eggs'],
    huevos: ['eggs', 'egg'],
    butter: ['mantequilla'],
    mantequilla: ['butter'],
    cheese: ['queso'],
    queso: ['cheese'],
    yogurt: ['yoghurt'],
    cream: ['crema'],
    crema: ['cream'],

    // Meat
    chicken: ['pollo'],
    pollo: ['chicken'],
    beef: ['carne', 'res', 'carne de res'],
    carne: ['beef', 'meat'],
    pork: ['cerdo', 'puerco'],
    cerdo: ['pork'],
    turkey: ['pavo'],
    pavo: ['turkey'],
    ham: ['jamon'],
    jamon: ['ham'],
    sausage: ['salchicha', 'chorizo'],
    salchicha: ['sausage'],
    bacon: ['tocino'],
    tocino: ['bacon'],
    shrimp: ['camaron', 'camarones'],
    camaron: ['shrimp'],
    fish: ['pescado'],
    pescado: ['fish'],

    // Produce
    onion: ['cebolla'],
    cebolla: ['onion'],
    tomato: ['tomate'],
    tomate: ['tomato'],
    garlic: ['ajo'],
    ajo: ['garlic'],
    lettuce: ['lechuga'],
    lechuga: ['lettuce'],
    avocado: ['aguacate'],
    aguacate: ['avocado'],
    potato: ['papa', 'patata'],
    papa: ['potato'],
    corn: ['maiz', 'elote'],
    maiz: ['corn'],
    carrot: ['zanahoria'],
    zanahoria: ['carrot'],
    cucumber: ['pepino'],
    pepino: ['cucumber'],
    pepper: ['pimiento', 'chile'],
    pimiento: ['pepper'],
    strawberry: ['fresa'],
    fresa: ['strawberry'],
    orange: ['naranja'],
    naranja: ['orange'],
    grape: ['uva'],
    uva: ['grape'],
    banana: ['platano'],
    platano: ['banana'],
    apple: ['manzana'],
    manzana: ['apple'],
    watermelon: ['sandia'],
    sandia: ['watermelon'],

    // Pantry
    bread: ['pan'],
    pan: ['bread'],
    rice: ['arroz'],
    arroz: ['rice'],
    beans: ['frijoles'],
    frijoles: ['beans'],
    flour: ['harina'],
    harina: ['flour'],
    sugar: ['azucar'],
    azucar: ['sugar'],
    salt: ['sal'],
    sal: ['salt'],
    oil: ['aceite'],
    aceite: ['oil'],
    vinegar: ['vinagre'],
    vinagre: ['vinegar'],
    soup: ['sopa', 'caldo'],
    sopa: ['soup'],
    pasta: ['noodles', 'spaghetti', 'penne', 'macaroni'],
    tortilla: ['tortillas'],
    honey: ['miel'],
    miel: ['honey'],

    // Beverages
    juice: ['jugo'],
    jugo: ['juice'],
    water: ['agua'],
    agua: ['water'],
    coffee: ['cafe'],
    cafe: ['coffee'],
    soda: ['pop', 'soft drink', 'refresco'],
    refresco: ['soda'],
    'ice cream': ['helado'],
    helado: ['ice cream'],
    candy: ['dulces'],
    dulces: ['candy'],
    cookie: ['galleta'],
    galleta: ['cookie'],
    cake: ['pastel'],
    pastel: ['cake'],

    // Household
    'paper towels': ['toallas de papel'],
    'toilet paper': ['papel de bano'],
    'laundry detergent': ['detergente'],
    'trash bags': ['bolsas de basura'],
    diaper: ['diapers', 'panales'],
    panales: ['diapers'],

    // Common grocery
    'ground beef': ['ground chuck', 'hamburger meat', 'carne molida'],
    'carne molida': ['ground beef'],
    'chicken breast': ['pechuga', 'pechuga de pollo'],
    pechuga: ['chicken breast'],
    cereal: ['breakfast cereal'],
    ketchup: ['catsup'],
    'soy sauce': ['salsa de soja'],
    bbq: ['barbecue', 'barbeque'],
    donut: ['doughnut'],
    jalapeno: ['jalapeño'],
    crawfish: ['crayfish', 'crawdads'],
    sub: ['hoagie', 'hero', 'grinder'],
  }
};

const result = remoteMeili('PATCH', 'settings', settings);
console.log('  Task:', result.taskUid || 'submitted');

// ── 2. EMBEDDER CONFIG ─────────────────────────────────────────────────
console.log('\n2. Configuring embedder (userProvided, 384 dims)...');
const embedderResult = remoteMeili('PATCH', 'settings', {
  embedders: {
    default: {
      source: 'userProvided',
      dimensions: 384
    }
  }
});
console.log('  Task:', embedderResult.taskUid || 'submitted');

// ── 3. VERIFY ──────────────────────────────────────────────────────────
console.log('\n3. Waiting 30s for settings to apply...');
await new Promise(r => setTimeout(r, 30000));

console.log('\n4. Verification:');
const rankRules = remoteMeili('GET', 'settings/ranking-rules');
console.log('  Ranking rules:', JSON.stringify(rankRules));

const synonymCount = Object.keys(remoteMeili('GET', 'settings/synonyms') || {}).length;
console.log('  Synonyms:', synonymCount, 'groups');

const typo = remoteMeili('GET', 'settings/typo-tolerance');
console.log('  Typo: 1 typo @', typo?.minWordSizeForTypos?.oneTypo, 'chars, 2 typos @', typo?.minWordSizeForTypos?.twoTypos, 'chars');

const searchable = remoteMeili('GET', 'settings/searchable-attributes');
console.log('  Searchable:', JSON.stringify(searchable));

// ── 4. SEARCH QUALITY TEST ─────────────────────────────────────────────
console.log('\n5. Search quality test:');
const tests = ['milk', 'eggs', 'butter', 'bread', 'flour', 'sugar', 'salt', 'chicken breast', 'coffee', 'water', 'leche', 'huevos', 'cherios', 'brocoli'];
for (const term of tests) {
  const r = remoteMeili('POST', 'search', { q: term, limit: 1, attributesToRetrieve: ['name', 'department', 'store_id', 'min_price_cents', 'staple_score'] });
  const hit = r.hits?.[0];
  const name = (hit?.name || '').substring(0, 45);
  const dept = hit?.department || '';
  const store = hit?.store_id || '';
  const price = hit?.min_price_cents || 0;
  const score = hit?.staple_score || 0;
  console.log(`  ${term.padEnd(16)} → ${name.padEnd(47)} $${(price/100).toFixed(2)} ${store} [${dept}] s:${score}`);
}

// ── 5. FACET DISTRIBUTION TEST ─────────────────────────────────────────
console.log('\n6. Facet distribution test:');
const facetTest = remoteMeili('POST', 'search', {
  q: 'milk', limit: 0,
  facets: ['department', 'dietary_tags', 'brand', 'store_id']
});
console.log('  Departments:', Object.keys(facetTest.facetDistribution?.department || {}).length);
console.log('  Brands:', Object.keys(facetTest.facetDistribution?.brand || {}).length);
console.log('  Dietary tags:', Object.keys(facetTest.facetDistribution?.dietary_tags || {}).length);
console.log('  Stores:', Object.keys(facetTest.facetDistribution?.store_id || {}).length);

console.log('\n╔══════════════════════════════════════════════════════════════╗');
console.log('║  MEILISEARCH SETUP COMPLETE                                ║');
console.log('╚══════════════════════════════════════════════════════════════╝');
