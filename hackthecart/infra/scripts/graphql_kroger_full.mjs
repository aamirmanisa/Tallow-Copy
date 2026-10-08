/**
 * KROGER FULL CATALOG SCRAPER WITH NUTRITION
 * Phase 1: Discover ALL products via exhaustive search terms (1000 max per term)
 * Phase 2: Fetch nutrition/ingredients/allergens for each via product detail API
 *
 * Kroger API limits: 10,000 calls/day, 50 results/page, 1000 max per search term.
 * Strategy: 500+ search terms × 20 pages × 50 = up to 500K product slots
 *           After dedup, expect 40-60K unique products.
 *
 * Usage: node graphql_kroger_full.mjs [--phase 1|2|both] [--limit N]
 */
import { writeFileSync, readFileSync, existsSync } from 'fs';
import https from 'https';
import path from 'path';

const OUT_DIR = path.resolve(import.meta.dirname, '../../data/csv');
const PRODUCTS_FILE = path.join(OUT_DIR, 'Kroger_all_products.json');
const OUT_FILE = path.join(OUT_DIR, 'Kroger_full.csv');
const CHECKPOINT = path.join(OUT_DIR, '.kroger_full_checkpoint.json');
const NUTR_CHECKPOINT = path.join(OUT_DIR, '.kroger_full_nutr_checkpoint.json');

const CLIENT_ID = process.env.KROGER_CLIENT_ID || "";
const CLIENT_SECRET = process.env.KROGER_CLIENT_SECRET || "";
const LOCATION_ID = '03400397';

const args = process.argv.slice(2);
const phaseArg = args.indexOf('--phase') >= 0 ? args[args.indexOf('--phase') + 1] : 'both';
const limitIdx = args.indexOf('--limit');
const LIMIT = limitIdx >= 0 ? parseInt(args[limitIdx + 1]) : Infinity;

// ============================================================
// SEARCH TERMS: Exhaustive list to cover the entire store
// ============================================================
const SEARCH_TERMS = [
  // === SINGLE LETTERS (each returns up to 1000 unique products) ===
  ...'abcdefghijklmnopqrstuvwxyz'.split(''),

  // === DEPARTMENTS ===
  'dairy', 'produce', 'meat', 'seafood', 'bakery', 'deli', 'frozen',
  'pantry', 'snacks', 'beverages', 'breakfast', 'condiments', 'baby',
  'household', 'health', 'beauty', 'pet', 'pharmacy', 'floral', 'organic',
  'natural', 'international', 'wine', 'beer', 'spirits', 'tobacco',

  // === DAIRY ===
  'milk', 'whole milk', '2% milk', '1% milk', 'skim milk', 'chocolate milk',
  'oat milk', 'almond milk', 'soy milk', 'coconut milk', 'lactose free milk',
  'cream', 'heavy cream', 'half and half', 'whipping cream', 'coffee creamer',
  'cheese', 'shredded cheese', 'sliced cheese', 'block cheese', 'string cheese',
  'cheddar', 'mozzarella', 'parmesan', 'swiss', 'provolone', 'gouda', 'brie',
  'cream cheese', 'cottage cheese', 'ricotta', 'feta', 'goat cheese', 'blue cheese',
  'butter', 'margarine', 'spread', 'ghee',
  'yogurt', 'greek yogurt', 'kids yogurt', 'plant yogurt', 'skyr',
  'sour cream', 'dip', 'french onion dip',
  'eggs', 'cage free eggs', 'organic eggs', 'egg whites', 'liquid eggs',

  // === PRODUCE ===
  'apple', 'banana', 'orange', 'grape', 'strawberry', 'blueberry', 'raspberry',
  'blackberry', 'cherry', 'watermelon', 'cantaloupe', 'honeydew', 'pineapple',
  'mango', 'peach', 'pear', 'plum', 'nectarine', 'kiwi', 'pomegranate',
  'avocado', 'lemon', 'lime', 'grapefruit', 'coconut', 'fig', 'date',
  'tomato', 'potato', 'sweet potato', 'onion', 'garlic', 'ginger',
  'lettuce', 'spinach', 'kale', 'arugula', 'romaine', 'spring mix',
  'broccoli', 'cauliflower', 'carrot', 'celery', 'cucumber', 'zucchini',
  'squash', 'eggplant', 'bell pepper', 'jalapeno', 'mushroom', 'corn',
  'green beans', 'peas', 'asparagus', 'artichoke', 'brussels sprouts',
  'cabbage', 'radish', 'turnip', 'beet', 'parsnip', 'leek',
  'cilantro', 'basil', 'mint', 'parsley', 'rosemary', 'thyme', 'dill',
  'salad kit', 'coleslaw', 'stir fry vegetables', 'fresh fruit',

  // === MEAT ===
  'chicken breast', 'chicken thigh', 'chicken wing', 'chicken drumstick',
  'whole chicken', 'rotisserie chicken', 'chicken tender', 'ground chicken',
  'ground beef', 'ground turkey', 'ground pork', 'ground lamb',
  'steak', 'ribeye', 'sirloin', 'filet mignon', 'new york strip', 't bone',
  'chuck roast', 'brisket', 'short ribs', 'flank steak', 'skirt steak',
  'pork chop', 'pork loin', 'pork tenderloin', 'pork shoulder', 'pulled pork',
  'bacon', 'turkey bacon', 'canadian bacon', 'pancetta', 'prosciutto',
  'sausage', 'italian sausage', 'breakfast sausage', 'bratwurst', 'kielbasa',
  'hot dog', 'frankfurter',
  'ham', 'turkey breast', 'cornish hen', 'duck', 'lamb', 'veal', 'bison',
  'deli meat', 'lunch meat', 'salami', 'pepperoni', 'bologna',

  // === SEAFOOD ===
  'salmon', 'tuna', 'shrimp', 'cod', 'tilapia', 'catfish', 'trout',
  'mahi mahi', 'swordfish', 'halibut', 'bass', 'snapper', 'grouper',
  'crab', 'lobster', 'scallop', 'clam', 'mussel', 'oyster', 'crawfish',
  'fish stick', 'breaded fish', 'smoked salmon', 'sushi',
  'canned tuna', 'canned salmon', 'sardines', 'anchovies',

  // === BAKERY & BREAD ===
  'bread', 'white bread', 'wheat bread', 'whole grain bread', 'sourdough',
  'rye bread', 'pumpernickel', 'multigrain', 'gluten free bread',
  'buns', 'hamburger buns', 'hot dog buns', 'slider buns',
  'rolls', 'dinner rolls', 'kaiser rolls', 'ciabatta', 'french bread', 'baguette',
  'tortillas', 'flour tortillas', 'corn tortillas', 'wraps', 'pita', 'naan', 'flatbread',
  'bagels', 'english muffins', 'croissant', 'biscuits',
  'muffins', 'donuts', 'pastry', 'danish', 'scone', 'cinnamon roll',
  'cake', 'cupcake', 'pie', 'cheesecake', 'brownie', 'cookie',
  'bread crumbs', 'croutons', 'stuffing',

  // === PANTRY ===
  'rice', 'white rice', 'brown rice', 'jasmine rice', 'basmati rice', 'wild rice',
  'pasta', 'spaghetti', 'penne', 'rigatoni', 'fettuccine', 'linguine', 'rotini',
  'macaroni', 'lasagna', 'egg noodles', 'ramen', 'udon', 'rice noodles',
  'tomato sauce', 'marinara', 'alfredo sauce', 'pesto', 'pasta sauce',
  'canned tomatoes', 'diced tomatoes', 'crushed tomatoes', 'tomato paste',
  'beans', 'black beans', 'pinto beans', 'kidney beans', 'chickpeas', 'lentils',
  'canned corn', 'canned green beans', 'canned peas', 'mixed vegetables',
  'chicken broth', 'beef broth', 'vegetable broth', 'stock', 'bouillon',
  'soup', 'chicken noodle soup', 'tomato soup', 'chili',
  'peanut butter', 'almond butter', 'jelly', 'jam', 'preserves', 'nutella',
  'honey', 'maple syrup', 'agave', 'molasses',
  'flour', 'all purpose flour', 'bread flour', 'cake flour', 'almond flour',
  'sugar', 'brown sugar', 'powdered sugar', 'stevia', 'splenda',
  'oil', 'olive oil', 'vegetable oil', 'canola oil', 'coconut oil', 'avocado oil',
  'vinegar', 'balsamic vinegar', 'apple cider vinegar', 'red wine vinegar',
  'salt', 'pepper', 'seasoning', 'spice', 'garlic powder', 'onion powder',
  'cumin', 'paprika', 'chili powder', 'cinnamon', 'nutmeg', 'oregano', 'basil',
  'taco seasoning', 'ranch seasoning', 'italian seasoning',
  'baking powder', 'baking soda', 'yeast', 'vanilla extract', 'cocoa powder',
  'chocolate chips', 'cake mix', 'frosting', 'brownie mix', 'cookie mix',
  'cooking spray', 'shortening', 'lard',

  // === BREAKFAST ===
  'cereal', 'cheerios', 'frosted flakes', 'corn flakes', 'raisin bran',
  'granola', 'oatmeal', 'instant oatmeal', 'cream of wheat', 'grits',
  'pancake mix', 'waffle mix', 'pancake syrup',
  'pop tarts', 'toaster strudel', 'breakfast bar', 'protein bar',

  // === CONDIMENTS ===
  'ketchup', 'mustard', 'yellow mustard', 'dijon mustard', 'honey mustard',
  'mayonnaise', 'miracle whip', 'tartar sauce', 'horseradish',
  'hot sauce', 'sriracha', 'tabasco', 'frank red hot', 'cholula',
  'soy sauce', 'teriyaki sauce', 'oyster sauce', 'fish sauce', 'hoisin',
  'bbq sauce', 'steak sauce', 'worcestershire', 'a1 sauce',
  'salad dressing', 'ranch dressing', 'italian dressing', 'caesar dressing',
  'thousand island', 'blue cheese dressing', 'vinaigrette',
  'salsa', 'salsa verde', 'guacamole', 'queso', 'hummus',
  'pickle', 'relish', 'olive', 'caper', 'pepperoncini', 'roasted pepper',

  // === SNACKS ===
  'chips', 'potato chips', 'tortilla chips', 'pita chips', 'veggie chips',
  'doritos', 'lays', 'cheetos', 'fritos', 'pringles', 'ruffles', 'tostitos',
  'popcorn', 'microwave popcorn', 'kettle corn',
  'pretzels', 'crackers', 'goldfish', 'cheez it', 'wheat thins', 'ritz',
  'cookies', 'oreo', 'chips ahoy', 'nutter butter', 'fig newton',
  'trail mix', 'mixed nuts', 'almonds', 'cashews', 'peanuts', 'walnuts', 'pecans',
  'pistachios', 'macadamia', 'sunflower seeds', 'pumpkin seeds',
  'beef jerky', 'slim jim', 'meat stick',
  'granola bar', 'protein bar', 'energy bar', 'kind bar', 'clif bar',
  'fruit snacks', 'gummy bears', 'candy', 'chocolate', 'gum', 'mints',
  'rice cakes', 'dried fruit', 'banana chips', 'apple chips',

  // === FROZEN ===
  'frozen pizza', 'digiorno', 'totinos', 'red baron', 'tombstone',
  'frozen vegetables', 'frozen broccoli', 'frozen corn', 'frozen peas',
  'frozen fruit', 'frozen strawberries', 'frozen blueberries', 'acai',
  'frozen dinner', 'lean cuisine', 'healthy choice', 'stouffers', 'marie callender',
  'tv dinner', 'pot pie', 'frozen lasagna', 'frozen mac and cheese',
  'chicken nuggets', 'chicken strips', 'chicken patty', 'corn dog',
  'fish sticks', 'fish fillet', 'breaded shrimp',
  'frozen burrito', 'frozen taquito', 'egg rolls', 'spring rolls',
  'frozen waffles', 'frozen pancakes', 'frozen french toast',
  'hot pocket', 'pizza rolls', 'bagel bites',
  'ice cream', 'ice cream bar', 'popsicle', 'frozen yogurt', 'sherbet', 'sorbet',
  'ben and jerry', 'haagen dazs', 'blue bell', 'breyers',
  'frozen pie', 'frozen cake', 'frozen cookie dough',
  'frozen fries', 'tater tots', 'hash brown', 'onion rings', 'mozzarella sticks',

  // === BEVERAGES ===
  'water', 'spring water', 'purified water', 'sparkling water', 'mineral water',
  'soda', 'coca cola', 'pepsi', 'sprite', 'dr pepper', 'mountain dew',
  'diet coke', 'diet pepsi', 'coke zero', 'ginger ale', 'root beer', '7up',
  'juice', 'orange juice', 'apple juice', 'grape juice', 'cranberry juice',
  'lemonade', 'fruit punch', 'v8', 'tomato juice',
  'coffee', 'ground coffee', 'coffee beans', 'instant coffee', 'k cup', 'keurig',
  'cold brew', 'iced coffee', 'espresso',
  'tea', 'green tea', 'black tea', 'herbal tea', 'iced tea', 'chai',
  'energy drink', 'red bull', 'monster', 'celsius', 'bang', 'gatorade', 'powerade',
  'protein shake', 'ensure', 'boost', 'slim fast',
  'coconut water', 'kombucha', 'aloe vera drink',
  'beer', 'craft beer', 'ipa', 'lager', 'light beer', 'bud light', 'miller lite',
  'wine', 'red wine', 'white wine', 'rose', 'champagne', 'prosecco',
  'vodka', 'whiskey', 'bourbon', 'rum', 'tequila', 'gin', 'brandy',

  // === BABY ===
  'baby food', 'baby formula', 'infant formula', 'toddler food',
  'baby cereal', 'baby snack', 'baby juice', 'baby water',
  'diapers', 'baby wipes', 'diaper cream', 'baby lotion', 'baby shampoo',
  'sippy cup', 'bottle', 'pacifier', 'baby medicine',

  // === HOUSEHOLD ===
  'paper towels', 'toilet paper', 'tissues', 'napkins',
  'trash bags', 'garbage bags', 'zip lock', 'aluminum foil', 'plastic wrap', 'parchment',
  'laundry detergent', 'fabric softener', 'dryer sheets', 'bleach', 'stain remover',
  'dish soap', 'dishwasher detergent', 'sponge', 'scrub',
  'all purpose cleaner', 'glass cleaner', 'disinfectant', 'lysol', 'clorox',
  'broom', 'mop', 'vacuum bags', 'air freshener', 'candle',
  'light bulb', 'battery', 'tape', 'glue',

  // === HEALTH & BEAUTY ===
  'shampoo', 'conditioner', 'body wash', 'soap', 'deodorant', 'antiperspirant',
  'toothpaste', 'toothbrush', 'mouthwash', 'dental floss',
  'lotion', 'moisturizer', 'sunscreen', 'lip balm', 'hand cream',
  'razor', 'shaving cream', 'cotton balls', 'cotton swabs', 'band aid',
  'ibuprofen', 'acetaminophen', 'aspirin', 'allergy medicine', 'cold medicine',
  'vitamin', 'multivitamin', 'vitamin d', 'vitamin c', 'fish oil', 'probiotic',
  'protein powder', 'collagen', 'melatonin', 'zinc', 'magnesium',

  // === PET ===
  'dog food', 'cat food', 'dog treats', 'cat treats', 'cat litter',
  'pet food', 'puppy food', 'kitten food', 'fish food', 'bird seed',

  // === INTERNATIONAL ===
  'tortilla', 'taco shell', 'enchilada sauce', 'refried beans', 'mexican rice',
  'curry paste', 'coconut milk', 'rice vinegar', 'wasabi', 'sushi rice',
  'sriracha', 'sambal', 'gochujang', 'kimchi',
  'pasta sauce', 'pesto', 'bruschetta', 'polenta',
  'tahini', 'falafel', 'couscous', 'pita bread',
  'naan', 'paneer', 'tikka masala', 'basmati',
  'plantain', 'adobo', 'mojo', 'sofrito',

  // === KROGER BRANDS (often missed by generic terms) ===
  'kroger', 'simple truth', 'simple truth organic', 'private selection',
  'comforts', 'big k', 'psst', 'heritage farm', 'home chef',
  'kroger brand', 'kroger value',
];

function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }

function httpsRequest(url, options = {}) {
  return new Promise((resolve) => {
    const u = new URL(url);
    const opts = {
      hostname: u.hostname,
      path: u.pathname + u.search,
      method: options.method || 'GET',
      headers: { 'Accept': 'application/json', ...options.headers },
      timeout: 12000,
    };
    const req = https.request(opts, res => {
      let buf = '';
      res.on('data', c => buf += c);
      res.on('end', () => {
        try { resolve({ status: res.statusCode, data: JSON.parse(buf) }); }
        catch { resolve({ status: res.statusCode, data: null }); }
      });
    });
    req.on('error', () => resolve({ status: 0, data: null }));
    req.on('timeout', () => { req.destroy(); resolve({ status: 0, data: null }); });
    if (options.body) req.write(options.body);
    req.end();
  });
}

let token = null, tokenExpiry = 0;

async function getToken() {
  if (token && Date.now() < tokenExpiry) return token;
  const creds = Buffer.from(`${CLIENT_ID}:${CLIENT_SECRET}`).toString('base64');
  const resp = await httpsRequest('https://api.kroger.com/v1/connect/oauth2/token', {
    method: 'POST',
    headers: { 'Authorization': `Basic ${creds}`, 'Content-Type': 'application/x-www-form-urlencoded' },
    body: 'grant_type=client_credentials&scope=product.compact',
  });
  if (resp.data?.access_token) {
    token = resp.data.access_token;
    tokenExpiry = Date.now() + (resp.data.expires_in - 60) * 1000;
    return token;
  }
  throw new Error('Auth failed');
}

async function searchProducts(term, start = 1) {
  const t = await getToken();
  const resp = await httpsRequest(
    `https://api.kroger.com/v1/products?filter.term=${encodeURIComponent(term)}&filter.locationId=${LOCATION_ID}&filter.limit=50&filter.start=${start}`,
    { headers: { 'Authorization': `Bearer ${t}` } }
  );
  if (resp.status === 429) { await sleep(5000); return { products: [], total: 0 }; }
  return {
    products: resp.data?.data || [],
    total: resp.data?.meta?.pagination?.total || 0,
  };
}

async function fetchProductDetail(upc) {
  const t = await getToken();
  const resp = await httpsRequest(
    `https://api.kroger.com/v1/products/${upc}?filter.locationId=${LOCATION_ID}`,
    { headers: { 'Authorization': `Bearer ${t}` } }
  );
  if (resp.status === 429) { await sleep(3000); return null; }
  return resp.data?.data || null;
}

function extractNutrition(product) {
  const ni = product.nutritionInformation?.[0];
  if (!ni) return null;
  const nutrients = {};
  for (const n of (ni.nutrients || [])) {
    const code = n.code || '';
    const qty = n.quantity ?? null;
    if (code.startsWith('ENER')) nutrients.calories = qty;
    else if (code === 'FAT') nutrients.fat_g = qty;
    else if (code === 'FASAT') nutrients.sat_fat_g = qty;
    else if (code === 'FATRN') nutrients.trans_fat_g = qty;
    else if (code === 'CHOL-') nutrients.cholesterol_mg = qty;
    else if (code === 'NA') nutrients.sodium_mg = qty;
    else if (code === 'CHO-' || code === 'CHOAVL') nutrients.carbs_g = qty;
    else if (code === 'FIBTSW' || code === 'FIBTG') nutrients.fiber_g = qty;
    else if (code === 'SUGAR') nutrients.sugar_g = qty;
    else if (code === 'SUGAD') nutrients.added_sugar_g = qty;
    else if (code === 'PRO-') nutrients.protein_g = qty;
    else if (code === 'CA') nutrients.calcium_mg = qty;
    else if (code === 'FE') nutrients.iron_mg = qty;
    else if (code === 'K') nutrients.potassium_mg = qty;
  }
  const servSize = ni.servingSize;
  return {
    ...nutrients,
    serving_size: servSize ? `${servSize.quantity || ''} ${servSize.unitOfMeasure?.abbreviation || ''}`.trim() : '',
    ingredients: (ni.ingredientStatement || '').replace(/\r?\n/g, ' '),
    allergens: (product.allergensDescription || '').replace(/\r?\n/g, ' '),
  };
}

function escCSV(s) {
  s = (s || '').replace(/\r?\n/g, ' ').trim();
  return s.includes(',') || s.includes('"') ? `"${s.replace(/"/g, '""')}"` : s;
}

// ============================================================
// PHASE 1: DISCOVER ALL PRODUCTS
// ============================================================
async function phase1() {
  console.log('=== PHASE 1: PRODUCT DISCOVERY ===\n');

  const seen = new Map(); // upc -> basic product data
  if (existsSync(CHECKPOINT)) {
    const cp = JSON.parse(readFileSync(CHECKPOINT, 'utf8'));
    for (const [k, v] of Object.entries(cp)) seen.set(k, v);
    console.log(`Resuming: ${seen.size} products discovered\n`);
  }

  const startTime = Date.now();
  let apiCalls = 0;

  for (let i = 0; i < SEARCH_TERMS.length; i++) {
    const term = SEARCH_TERMS[i];
    let termNew = 0;

    // First page
    const page1 = await searchProducts(term, 1);
    apiCalls++;
    const total = Math.min(page1.total, 1000); // API caps at 1000

    for (const p of page1.products) {
      if (p.upc && !seen.has(p.upc)) {
        seen.set(p.upc, {
          upc: p.upc, name: p.description || '', brand: p.brand || '',
          categories: (p.categories || []).join(' > '),
          snap: p.snapEligible ? 'Yes' : 'No',
          image: p.images?.[0]?.sizes?.find(s => s.size === 'large')?.url || '',
          temp: p.temperature?.indicator || '',
        });
        termNew++;
      }
    }

    // Get remaining pages (up to 20 pages = 1000 products per term)
    const maxPages = Math.min(20, Math.ceil(total / 50));
    for (let page = 2; page <= maxPages; page++) {
      const pageN = await searchProducts(term, (page - 1) * 50 + 1);
      apiCalls++;
      for (const p of pageN.products) {
        if (p.upc && !seen.has(p.upc)) {
          seen.set(p.upc, {
            upc: p.upc, name: p.description || '', brand: p.brand || '',
            categories: (p.categories || []).join(' > '),
            snap: p.snapEligible ? 'Yes' : 'No',
            image: p.images?.[0]?.sizes?.find(s => s.size === 'large')?.url || '',
            temp: p.temperature?.indicator || '',
          });
          termNew++;
        }
      }
      await sleep(50);
    }

    const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
    if (termNew > 0 || i % 20 === 0) {
      console.log(`[${i + 1}/${SEARCH_TERMS.length}] "${term}" → ${total} results, +${termNew} new | total: ${seen.size} | ${apiCalls} calls | ${elapsed}m`);
    }

    // Checkpoint every 50 terms
    if (i % 50 === 0) {
      writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));
    }

    await sleep(80);
  }

  writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));
  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  console.log(`\n=== PHASE 1 COMPLETE: ${seen.size} unique products, ${apiCalls} API calls, ${elapsed}m ===\n`);
  return seen;
}

// ============================================================
// PHASE 2: FETCH NUTRITION FOR ALL PRODUCTS
// ============================================================
async function phase2(products) {
  console.log('=== PHASE 2: NUTRITION ENRICHMENT ===\n');

  const nutr = new Map();
  if (existsSync(NUTR_CHECKPOINT)) {
    const cp = JSON.parse(readFileSync(NUTR_CHECKPOINT, 'utf8'));
    for (const [k, v] of Object.entries(cp)) nutr.set(k, v);
    console.log(`Resuming: ${nutr.size} already enriched`);
    const withCal = [...nutr.values()].filter(v => v?.calories).length;
    console.log(`  ${withCal} with nutrition\n`);
  }

  const todo = [...products.keys()].filter(upc => !nutr.has(upc));
  const limited = todo.slice(0, Math.min(LIMIT, todo.length));
  console.log(`To process: ${limited.length}\n`);

  const CONCURRENCY = 10;
  const startTime = Date.now();
  let enriched = 0, failed = 0;

  for (let i = 0; i < limited.length; i += CONCURRENCY) {
    const batch = limited.slice(i, i + CONCURRENCY);
    const results = await Promise.all(batch.map(async (upc) => {
      const detail = await fetchProductDetail(upc);
      return { upc, detail };
    }));

    for (const { upc, detail } of results) {
      if (detail) {
        const n = extractNutrition(detail);
        nutr.set(upc, n);
        if (n?.calories) enriched++;
        else failed++;
      } else {
        nutr.set(upc, null);
        failed++;
      }
    }

    const total = Math.min(i + CONCURRENCY, limited.length);
    const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
    const rate = (total / ((Date.now() - startTime) / 60000)).toFixed(0);
    process.stdout.write(`\r  [${total}/${limited.length}] enriched: ${enriched} failed: ${failed} | ${elapsed}m | ${rate}/min`);

    if (total % 500 === 0) {
      writeFileSync(NUTR_CHECKPOINT, JSON.stringify(Object.fromEntries(nutr)));
    }
    await sleep(100);
  }

  writeFileSync(NUTR_CHECKPOINT, JSON.stringify(Object.fromEntries(nutr)));
  console.log('\n');

  // Write final CSV
  const header = 'UPC,Product Name,Brand,Department,SNAP,Calories,Fat (g),Sat Fat (g),Trans Fat (g),Carbs (g),Fiber (g),Sugar (g),Added Sugar (g),Protein (g),Sodium (mg),Cholesterol (mg),Calcium (mg),Iron (mg),Potassium (mg),Serving Size,Ingredients,Allergens,Image URL';
  const rows = [...products.entries()].map(([upc, prod]) => {
    const n = nutr.get(upc);
    return [
      upc, escCSV(prod.name), escCSV(prod.brand), escCSV(prod.categories), prod.snap,
      n?.calories ?? '', n?.fat_g ?? '', n?.sat_fat_g ?? '', n?.trans_fat_g ?? '',
      n?.carbs_g ?? '', n?.fiber_g ?? '', n?.sugar_g ?? '', n?.added_sugar_g ?? '',
      n?.protein_g ?? '', n?.sodium_mg ?? '', n?.cholesterol_mg ?? '',
      n?.calcium_mg ?? '', n?.iron_mg ?? '', n?.potassium_mg ?? '',
      escCSV(n?.serving_size || ''), escCSV(n?.ingredients || ''), escCSV(n?.allergens || ''),
      prod.image
    ].join(',');
  });
  writeFileSync(OUT_FILE, [header, ...rows].join('\n') + '\n');

  const totalWithNutr = [...nutr.values()].filter(v => v?.calories).length;
  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  console.log(`=== PHASE 2 COMPLETE ===`);
  console.log(`With nutrition: ${totalWithNutr} / ${products.size} (${(totalWithNutr / products.size * 100).toFixed(1)}%)`);
  console.log(`Time: ${elapsed}m | Output: ${OUT_FILE}`);
}

async function main() {
  console.log('=== KROGER FULL CATALOG + NUTRITION SCRAPER ===');
  console.log(`${SEARCH_TERMS.length} search terms | Phase: ${phaseArg}\n`);

  await getToken();
  console.log('Authenticated\n');

  let products;
  if (phaseArg === '1' || phaseArg === 'both') {
    products = await phase1();
  }

  if (phaseArg === '2' || phaseArg === 'both') {
    if (!products) {
      // Load from checkpoint
      if (existsSync(CHECKPOINT)) {
        const cp = JSON.parse(readFileSync(CHECKPOINT, 'utf8'));
        products = new Map(Object.entries(cp));
        console.log(`Loaded ${products.size} products from checkpoint\n`);
      } else {
        console.log('No products found. Run phase 1 first.');
        return;
      }
    }
    await phase2(products);
  }

  console.log('\nDone!');
}

main().catch(e => { console.error(e); process.exit(1); });
