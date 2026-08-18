/**
 * SCRIPT 2/4: Walmart GraphQL Nutrition Scraper
 * Hits Walmart's internal GraphQL API at walmart.com/orchestra/graphql.
 * Gets full nutrition, ingredients, and prices.
 *
 * Usage: node graphql_2_walmart.mjs [--limit N]
 */
import { writeFileSync, readFileSync, existsSync } from 'fs';
import https from 'https';
import path from 'path';

const GRAPHQL_URL = 'https://www.walmart.com/orchestra/graphql';
const STORE_ID = '2688'; // Houston area Walmart
const OUT_DIR = path.resolve(import.meta.dirname, '../../data/csv');
const OUT_FILE = path.join(OUT_DIR, 'Walmart_graphql.csv');
const CHECKPOINT = path.join(OUT_DIR, '.walmart_graphql_checkpoint.json');
const CONCURRENCY = 3; // Walmart is stricter
const DELAY_MS = 500;

const args = process.argv.slice(2);
const limitIdx = args.indexOf('--limit');
const LIMIT = limitIdx >= 0 ? parseInt(args[limitIdx + 1]) : Infinity;

const SEARCH_TERMS = [
  'milk', 'eggs', 'bread', 'butter', 'cheese', 'yogurt', 'chicken', 'beef', 'pork',
  'rice', 'pasta', 'cereal', 'oatmeal', 'flour', 'sugar', 'honey',
  'banana', 'apple', 'orange', 'strawberry', 'avocado', 'tomato', 'potato', 'onion',
  'lettuce', 'broccoli', 'carrot', 'spinach', 'corn', 'pepper', 'mushroom',
  'salmon', 'shrimp', 'tuna', 'bacon', 'sausage', 'ham', 'turkey', 'hot dog',
  'peanut butter', 'jelly', 'olive oil', 'ketchup', 'mustard', 'mayonnaise',
  'ranch dressing', 'bbq sauce', 'hot sauce', 'soy sauce', 'salsa',
  'chips', 'crackers', 'popcorn', 'cookies', 'granola bar', 'trail mix', 'nuts',
  'ice cream', 'frozen pizza', 'frozen vegetables', 'frozen dinner', 'burrito',
  'juice', 'soda', 'water', 'coffee', 'tea', 'gatorade', 'energy drink',
  'baby food', 'formula', 'paper towels', 'toilet paper', 'trash bags',
  'laundry detergent', 'dish soap', 'shampoo', 'toothpaste',
  'tortilla', 'salsa verde', 'queso', 'chorizo', 'beans', 'refried beans',
  'ramen', 'soup', 'canned tuna', 'canned chicken', 'spam',
  'great value milk', 'great value bread', 'great value cheese',
  'great value chicken', 'great value water', 'great value rice',
  'organic milk', 'organic eggs', 'organic chicken', 'organic produce',
  'whole wheat bread', 'sourdough', 'bagels', 'tortillas', 'rolls',
  'ground beef', 'ground turkey', 'chicken breast', 'chicken thigh', 'steak',
  'cream cheese', 'sour cream', 'cottage cheese', 'whipped cream',
  'cheddar cheese', 'mozzarella', 'parmesan', 'swiss cheese',
  'frozen fruit', 'frozen waffles', 'chicken nuggets', 'fish sticks',
  'pancake mix', 'maple syrup', 'jam', 'nutella',
  'almonds', 'cashews', 'peanuts', 'walnuts', 'mixed nuts',
  'beer', 'wine', 'sparkling water', 'kombucha', 'lemonade',
  'diaper', 'wipes', 'cat food', 'dog food',
];

function httpsPost(url, body, headers = {}) {
  return new Promise((resolve) => {
    const data = JSON.stringify(body);
    const u = new URL(url);
    const options = {
      hostname: u.hostname,
      path: u.pathname,
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'Content-Length': Buffer.byteLength(data),
        'User-Agent': 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36',
        'Accept': 'application/json',
        'Origin': 'https://www.walmart.com',
        'Referer': 'https://www.walmart.com/',
        'X-O-CORRELATION-ID': `${Date.now()}-${Math.random().toString(36).slice(2, 10)}`,
        'X-O-SEGMENT': 'oaoh',
        'X-O-GQL-QUERY': 'query SearchStore',
        'X-APOLLO-OPERATION-NAME': 'SearchStore',
        ...headers,
      },
      timeout: 15000,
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

function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }

async function searchWalmart(query, page = 1) {
  // Walmart's search GraphQL query
  const body = {
    query: `query SearchStore($query: String!, $page: Int, $storeId: String!, $prg: String!) {
      searchResult: search(
        query: $query
        page: $page
        storeId: $storeId
        prg: $prg
        ps: 40
        fetchMarquee: false
        fetchSkyline: false
        fetchGallery: false
      ) {
        itemStacks {
          items {
            id
            usItemId
            name
            brand
            type
            imageInfo { thumbnailUrl allImages { url } }
            priceInfo { currentPrice { price priceString } wasPrice { price } unitPrice { price priceString } }
            fulfillmentBadge
            availabilityStatusV2 { value }
            snapEligible
            upc
            gtin
            shortDescription
            classType
            departmentName
            salesUnit
          }
          count
        }
        count
        requestContext { vertical }
      }
    }`,
    variables: {
      query,
      page,
      storeId: STORE_ID,
      prg: 'desktop',
    },
  };

  return await httpsPost(GRAPHQL_URL, body);
}

async function getProductNutrition(usItemId) {
  // Walmart product detail GraphQL — includes nutrition
  const body = {
    query: `query ProductDetail($itemId: String!) {
      product(itemId: $itemId) {
        usItemId
        upc
        gtin13
        name
        brand
        shortDescription
        imageInfo { thumbnailUrl }
        priceInfo { currentPrice { price } unitPrice { price priceString } }
        departmentName
        snapEligible
        nutritionFacts {
          servingSize
          servingsPerContainer
          caloriesPerServing
          nutrients {
            name
            amount
            unit
            percentDailyValue
          }
        }
        ingredientsList
        warnings
        salesUnit
      }
    }`,
    variables: { itemId: usItemId },
  };

  const resp = await httpsPost(GRAPHQL_URL, body);
  return resp?.data?.product || null;
}

function extractNutrition(nf) {
  if (!nf?.nutrients) return { calories: nf?.caloriesPerServing || '' };
  const n = { calories: nf.caloriesPerServing || '' };
  for (const nutrient of nf.nutrients) {
    const name = (nutrient.name || '').toLowerCase();
    const amt = nutrient.amount || '';
    if (name.includes('total fat')) n.fat_g = parseFloat(amt) || '';
    else if (name.includes('total carb')) n.carbs_g = parseFloat(amt) || '';
    else if (name.includes('protein')) n.protein_g = parseFloat(amt) || '';
    else if (name === 'sugars' || name === 'total sugars') n.sugar_g = parseFloat(amt) || '';
    else if (name.includes('sodium')) n.sodium_mg = parseFloat(amt) || '';
    else if (name.includes('dietary fiber') || name === 'fiber') n.fiber_g = parseFloat(amt) || '';
    else if (name.includes('saturated fat')) n.sat_fat_g = parseFloat(amt) || '';
    else if (name.includes('cholesterol')) n.cholesterol_mg = parseFloat(amt) || '';
  }
  return n;
}

function escCSV(s) {
  s = (s || '').replace(/\r?\n/g, ' ').trim();
  return s.includes(',') || s.includes('"') ? `"${s.replace(/"/g, '""')}"` : s;
}

async function main() {
  console.log('=== WALMART GRAPHQL NUTRITION SCRAPER (Script 2/4) ===');
  console.log(`${SEARCH_TERMS.length} search terms, ${CONCURRENCY} concurrent\n`);

  const seen = new Map();
  if (existsSync(CHECKPOINT)) {
    const cp = JSON.parse(readFileSync(CHECKPOINT, 'utf8'));
    for (const [k, v] of Object.entries(cp)) seen.set(k, v);
    console.log(`Resuming: ${seen.size} products\n`);
  }

  const startTime = Date.now();
  let termsProcessed = 0;

  // Phase 1: Discover products via search
  console.log('Phase 1: Discovering products via search...\n');
  for (let i = 0; i < SEARCH_TERMS.length; i += CONCURRENCY) {
    if (seen.size >= LIMIT) break;

    const batch = SEARCH_TERMS.slice(i, i + CONCURRENCY);
    const results = await Promise.all(batch.map(async (term) => {
      const items = [];
      for (let p = 1; p <= 3; p++) { // 3 pages × 40 = 120 per term
        const resp = await searchWalmart(term, p);
        const stacks = resp?.data?.searchResult?.itemStacks || [];
        for (const stack of stacks) {
          if (stack?.items) items.push(...stack.items.filter(i => i?.usItemId));
        }
        if (items.length >= 80) break; // enough for this term
        await sleep(100);
      }
      return items;
    }));

    let batchNew = 0;
    for (const items of results) {
      for (const item of (items || [])) {
        if (!item.usItemId || seen.has(item.usItemId)) continue;
        seen.set(item.usItemId, {
          id: item.usItemId,
          name: item.name || '',
          brand: item.brand || '',
          upc: item.upc || item.gtin || '',
          department: item.departmentName || '',
          price: item.priceInfo?.currentPrice?.price || '',
          snap: item.snapEligible ? 'Yes' : 'No',
          image: item.imageInfo?.thumbnailUrl || '',
          size: item.salesUnit || '',
          // Nutrition will be filled in Phase 2
          calories: '', fat_g: '', carbs_g: '', protein_g: '', sugar_g: '',
          sodium_mg: '', fiber_g: '', serving_size: '', ingredients: '', allergens: '',
        });
        batchNew++;
      }
    }

    termsProcessed += batch.length;
    console.log(`[${termsProcessed}/${SEARCH_TERMS.length}] +${batchNew} new | total: ${seen.size}`);
    await sleep(DELAY_MS);
  }

  console.log(`\nPhase 1 complete: ${seen.size} products discovered\n`);

  // Phase 2: Get nutrition details
  console.log('Phase 2: Fetching nutrition facts...\n');
  const products = [...seen.values()].filter(p => !p.calories);
  let enriched = 0;

  for (let i = 0; i < products.length; i += CONCURRENCY) {
    if (enriched >= LIMIT) break;
    const batch = products.slice(i, i + CONCURRENCY);
    const details = await Promise.all(batch.map(p => getProductNutrition(p.id)));

    for (let j = 0; j < batch.length; j++) {
      const detail = details[j];
      if (detail?.nutritionFacts) {
        const nutr = extractNutrition(detail.nutritionFacts);
        Object.assign(batch[j], {
          calories: nutr.calories,
          fat_g: nutr.fat_g || '',
          carbs_g: nutr.carbs_g || '',
          protein_g: nutr.protein_g || '',
          sugar_g: nutr.sugar_g || '',
          sodium_mg: nutr.sodium_mg || '',
          fiber_g: nutr.fiber_g || '',
          serving_size: detail.nutritionFacts.servingSize || '',
          ingredients: (detail.ingredientsList || '').substring(0, 1000),
          allergens: (detail.warnings || '').substring(0, 500),
        });
        seen.set(batch[j].id, batch[j]);
        enriched++;
      }
    }

    process.stdout.write(`\r  [${Math.min(i + CONCURRENCY, products.length)}/${products.length}] enriched: ${enriched}`);

    if (enriched % 100 === 0) {
      writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));
    }
    await sleep(DELAY_MS);
  }

  console.log(`\n\nPhase 2 complete: ${enriched} products enriched\n`);

  // Write CSV
  const header = 'Product ID,Product Name,Brand,UPC,Department,Price,SNAP,Calories,Fat (g),Carbs (g),Protein (g),Sugar (g),Sodium (mg),Fiber (g),Serving Size,Ingredients,Allergens,Image URL';
  const rows = [...seen.values()].map(p =>
    [p.id, escCSV(p.name), escCSV(p.brand), p.upc, escCSV(p.department),
     p.price, p.snap, p.calories, p.fat_g, p.carbs_g, p.protein_g, p.sugar_g,
     p.sodium_mg, p.fiber_g, escCSV(p.serving_size),
     escCSV(p.ingredients), escCSV(p.allergens), p.image
    ].join(',')
  );
  writeFileSync(OUT_FILE, [header, ...rows].join('\n') + '\n');
  writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));

  const withNutr = [...seen.values()].filter(p => p.calories).length;
  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  console.log(`=== COMPLETE ===`);
  console.log(`Total: ${seen.size} | With nutrition: ${withNutr} | Time: ${elapsed}m`);
  console.log(`Output: ${OUT_FILE}`);
}

main().catch(e => { console.error(e); process.exit(1); });
