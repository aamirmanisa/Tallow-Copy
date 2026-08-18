/**
 * H-E-B via INSTACART — MAX SPEED SCRAPER
 *
 * Techniques:
 * 1. GraphQL response interception — structured data, no DOM parsing
 * 2. Resource blocking — no images/CSS/fonts/analytics
 * 3. 6 parallel browser contexts
 * 4. domcontentloaded — don't wait for full load
 * 5. Department deep crawl + alphabetical search
 *
 * Expected: 40-50K products in 2-3 hours
 *
 * Usage: node heb_instacart_max.mjs [--limit N] [--contexts N]
 */
import { chromium } from 'playwright';
import { writeFileSync, readFileSync, existsSync } from 'fs';
import { parse } from 'csv-parse/sync';
import path from 'path';

const DATA_DIR = path.resolve(import.meta.dirname, '../../data/csv');
const OUT_FILE = path.join(DATA_DIR, 'HEB_full.csv');
const CHECKPOINT = path.join(DATA_DIR, '.heb_instacart_checkpoint.json');

const args = process.argv.slice(2);
const limitIdx = args.indexOf('--limit');
const LIMIT = limitIdx >= 0 ? parseInt(args[limitIdx + 1]) : 50000;
const ctxIdx = args.indexOf('--contexts');
const NUM_CONTEXTS = ctxIdx >= 0 ? parseInt(args[ctxIdx + 1]) : 6;

function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }
function escCSV(s) {
  s = (s || '').replace(/\r?\n/g, ' ').trim();
  return s.includes(',') || s.includes('"') ? `"${s.replace(/"/g, '""')}"` : s;
}

// Shared product store (thread-safe enough for single-process async)
const seen = new Map();
let totalAPIProducts = 0;

// Block junk resources for speed
const BLOCK_PATTERNS = [
  '**/*.png', '**/*.jpg', '**/*.jpeg', '**/*.gif', '**/*.webp', '**/*.svg',
  '**/*.woff', '**/*.woff2', '**/*.ttf', '**/*.css',
  '**/analytics**', '**/sentry**', '**/segment**', '**/facebook**',
  '**/google-analytics**', '**/doubleclick**', '**/newrelic**', '**/braze**',
  '**/branch.io**', '**/optimizely**', '**/hotjar**', '**/fullstory**',
];

// All URLs to crawl
function buildURLQueue() {
  const urls = [];

  // Department collection pages
  const DEPTS = [
    'produce', 'fresh-fruits', 'fresh-vegetables', 'herbs',
    '3095-prepared-foods', 'meat-and-seafood', 'frozen', 'beverages',
    'dairy', '3089-deli', 'baked-goods', 'household',
    'canned-goods', 'pets', 'personal-care', 'dry-goods-pasta',
    'condiments-sauces', 'oils-vinegars-spices', 'snacks-and-candy',
    'health-care', 'kitchen-supplies', 'baking-essentials',
    'breakfast-foods', 'baby', '857-miscellaneous-grocery',
    'party-gifts', 'office-craft', '41367-floral',
  ];
  for (const d of DEPTS) {
    urls.push({ url: `https://www.instacart.com/store/h-e-b/collections/${d}`, label: `dept:${d}`, type: 'dept' });
  }

  // Search terms (comprehensive)
  const SEARCHES = [
    'milk', 'whole milk', '2% milk', 'oat milk', 'almond milk', 'soy milk', 'chocolate milk',
    'cheese', 'cheddar', 'mozzarella', 'parmesan', 'swiss', 'cream cheese', 'gouda', 'brie',
    'cottage cheese', 'ricotta', 'feta', 'goat cheese', 'string cheese', 'shredded cheese',
    'yogurt', 'greek yogurt', 'butter', 'margarine', 'eggs', 'cage free eggs',
    'sour cream', 'heavy cream', 'half and half', 'coffee creamer', 'whipped cream',
    'banana', 'apple', 'orange', 'strawberry', 'blueberry', 'raspberry', 'grape',
    'watermelon', 'cantaloupe', 'pineapple', 'mango', 'peach', 'pear', 'kiwi',
    'avocado', 'lemon', 'lime', 'grapefruit', 'cherry', 'coconut',
    'tomato', 'potato', 'sweet potato', 'onion', 'garlic', 'ginger',
    'lettuce', 'spinach', 'kale', 'arugula', 'romaine', 'spring mix',
    'broccoli', 'cauliflower', 'carrot', 'celery', 'cucumber', 'zucchini',
    'squash', 'eggplant', 'bell pepper', 'jalapeno', 'mushroom', 'corn',
    'green beans', 'peas', 'asparagus', 'brussels sprouts', 'cabbage',
    'cilantro', 'basil', 'mint', 'parsley', 'rosemary',
    'chicken breast', 'chicken thigh', 'chicken wing', 'whole chicken', 'ground chicken',
    'ground beef', 'ground turkey', 'steak', 'ribeye', 'sirloin', 'filet mignon',
    'pork chop', 'pork tenderloin', 'bacon', 'turkey bacon',
    'sausage', 'italian sausage', 'bratwurst', 'hot dog',
    'ham', 'turkey breast', 'deli meat', 'salami', 'pepperoni',
    'salmon', 'shrimp', 'tilapia', 'cod', 'tuna', 'crab', 'catfish',
    'bread', 'wheat bread', 'sourdough', 'rye', 'gluten free bread',
    'tortillas', 'flour tortillas', 'corn tortillas', 'wraps', 'pita', 'naan',
    'bagels', 'english muffins', 'buns', 'rolls', 'croissant', 'biscuits',
    'muffin', 'donut', 'cake', 'pie', 'cookie', 'brownie',
    'rice', 'brown rice', 'jasmine rice', 'basmati', 'wild rice',
    'pasta', 'spaghetti', 'penne', 'fettuccine', 'macaroni', 'lasagna',
    'ramen', 'udon', 'egg noodles', 'rice noodles',
    'peanut butter', 'almond butter', 'jelly', 'jam', 'nutella',
    'honey', 'maple syrup', 'flour', 'sugar', 'brown sugar',
    'olive oil', 'vegetable oil', 'coconut oil', 'avocado oil',
    'vinegar', 'balsamic', 'apple cider vinegar',
    'salt', 'pepper', 'seasoning', 'garlic powder', 'cumin', 'paprika', 'cinnamon',
    'canned tomatoes', 'tomato sauce', 'tomato paste', 'marinara', 'alfredo',
    'black beans', 'pinto beans', 'kidney beans', 'chickpeas', 'lentils',
    'chicken broth', 'beef broth', 'soup', 'chili',
    'canned tuna', 'canned chicken', 'sardines',
    'cereal', 'cheerios', 'oatmeal', 'granola', 'pancake mix',
    'chips', 'doritos', 'lays', 'cheetos', 'popcorn', 'pretzels', 'crackers',
    'goldfish', 'cheez it', 'ritz', 'wheat thins',
    'trail mix', 'almonds', 'cashews', 'peanuts', 'walnuts', 'pecans', 'pistachios',
    'granola bar', 'protein bar', 'beef jerky',
    'candy', 'chocolate', 'gummy', 'gum', 'mints',
    'frozen pizza', 'digiorno', 'totinos',
    'ice cream', 'blue bell', 'ben jerry',
    'frozen vegetables', 'frozen fruit', 'frozen dinner',
    'chicken nuggets', 'fish sticks', 'corn dog', 'hot pocket', 'pizza rolls',
    'frozen waffles', 'frozen fries', 'tater tots', 'mozzarella sticks',
    'water', 'sparkling water', 'topo chico',
    'juice', 'orange juice', 'apple juice', 'cranberry juice', 'lemonade',
    'coffee', 'ground coffee', 'k cup', 'cold brew', 'espresso',
    'tea', 'green tea', 'herbal tea', 'iced tea',
    'soda', 'coca cola', 'pepsi', 'sprite', 'dr pepper', 'mountain dew', 'ginger ale',
    'gatorade', 'energy drink', 'red bull', 'monster', 'celsius',
    'beer', 'craft beer', 'ipa', 'light beer', 'bud light', 'modelo', 'corona',
    'wine', 'red wine', 'white wine', 'rose', 'champagne',
    'vodka', 'tequila', 'whiskey', 'bourbon', 'rum', 'gin',
    'ketchup', 'mustard', 'mayonnaise', 'ranch', 'hot sauce', 'sriracha',
    'soy sauce', 'bbq sauce', 'salad dressing', 'italian dressing',
    'salsa', 'salsa verde', 'guacamole', 'queso', 'hummus',
    'pickle', 'olive', 'relish',
    'tortilla chips', 'tostitos', 'salsa con queso',
    'chorizo', 'tamale', 'masa', 'mole', 'adobo',
    'pan dulce', 'conchas', 'horchata', 'tamarindo', 'jamaica',
    'h-e-b', 'hill country fare', 'central market', 'h-e-b organics',
    'h-e-b select', 'mi tienda', 'h-e-b creamy creations',
    'baby food', 'infant formula', 'diapers', 'baby wipes',
    'paper towels', 'toilet paper', 'trash bags', 'aluminum foil',
    'laundry detergent', 'dish soap', 'bleach', 'lysol', 'clorox',
    'shampoo', 'conditioner', 'body wash', 'deodorant', 'toothpaste',
    'vitamin', 'ibuprofen', 'allergy medicine', 'melatonin',
    'dog food', 'cat food', 'cat litter', 'dog treats',
    'protein powder', 'protein shake', 'collagen',
    'organic', 'gluten free', 'vegan', 'keto', 'sugar free', 'low sodium',
  ];
  for (const s of SEARCHES) {
    urls.push({ url: `https://www.instacart.com/store/h-e-b/s?k=${encodeURIComponent(s)}`, label: `search:${s}`, type: 'search' });
  }

  // 2-letter alphabetical (fills gaps)
  for (const c1 of 'abcdefghijklmnopqrstuvwxyz') {
    for (const c2 of 'aeiourstnlcdpmhgbfywkvxjqz'.split('')) { // common second letters first
      urls.push({ url: `https://www.instacart.com/store/h-e-b/s?k=${c1}${c2}`, label: `alpha:${c1}${c2}`, type: 'alpha' });
    }
  }

  return urls;
}

async function setupContext(browser, id) {
  const ctx = await browser.newContext({
    userAgent: `Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/${131 + id}.0.${6778 + id}.${100 + id} Safari/537.36`,
    viewport: { width: 1280 + id * 80, height: 900 + id * 30 },
  });

  // Block junk resources
  await ctx.route('**/*', (route) => {
    const req = route.request();
    const type = req.resourceType();
    const url = req.url();

    if (['image', 'stylesheet', 'font', 'media'].includes(type)) return route.abort();
    if (url.includes('analytics') || url.includes('sentry') || url.includes('segment') ||
        url.includes('facebook') || url.includes('google-analytics') || url.includes('doubleclick') ||
        url.includes('newrelic') || url.includes('braze') || url.includes('branch.io') ||
        url.includes('optimizely') || url.includes('hotjar') || url.includes('fullstory') ||
        url.includes('.png') || url.includes('.jpg') || url.includes('.woff')) {
      return route.abort();
    }
    route.continue();
  });

  return ctx;
}

async function worker(id, ctx, urlQueue) {
  const page = await ctx.newPage();

  // Intercept GraphQL responses for structured data
  page.on('response', async (resp) => {
    try {
      const url = resp.url();
      if (!url.includes('graphql') && !url.includes('/v3/')) return;
      if (resp.status() !== 200) return;

      const json = await resp.json().catch(() => null);
      if (!json) return;

      // Extract products from GraphQL response
      const extractFromObj = (obj) => {
        if (!obj || typeof obj !== 'object') return;
        if (Array.isArray(obj)) { obj.forEach(extractFromObj); return; }

        // Product-like object detection
        if (obj.name && (obj.id || obj.product_id) && typeof obj.name === 'string') {
          const key = String(obj.id || obj.product_id);
          if (!seen.has(key) && obj.name.length > 2) {
            seen.set(key, {
              instacart_id: key,
              name: obj.name,
              brand: obj.brand?.name || obj.brand || '',
              upc: obj.upc || obj.barcode || '',
              price: obj.price?.amount || obj.pricing?.price?.amount || '',
              image: obj.image_url || obj.image?.url || '',
              size: obj.size || obj.unit_size || '',
              department: obj.department || obj.aisle || '',
              // Nutrition if present
              calories: obj.nutrition?.calories || obj.nutritional_info?.calories || '',
              protein_g: obj.nutrition?.protein || '',
              fat_g: obj.nutrition?.total_fat || '',
              carbs_g: obj.nutrition?.total_carbohydrate || '',
            });
            totalAPIProducts++;
          }
        }

        // Recurse into nested objects
        for (const val of Object.values(obj)) {
          if (val && typeof val === 'object') extractFromObj(val);
        }
      };

      extractFromObj(json);
    } catch {}
  });

  while (urlQueue.length > 0 && seen.size < LIMIT) {
    const item = urlQueue.shift();
    if (!item) break;

    try {
      await page.goto(item.url, { waitUntil: 'domcontentloaded', timeout: 12000 });
      await sleep(1500);

      // Scroll to trigger more GraphQL fetches
      for (let i = 0; i < 8; i++) {
        await page.evaluate(() => window.scrollBy(0, window.innerHeight * 1.5));
        await sleep(800);
      }

      // Also extract from DOM as fallback
      const domProducts = await page.evaluate(() => {
        const items = [];
        document.querySelectorAll('a[href*="/products/"]').forEach(link => {
          const href = link.href;
          const idMatch = href.match(/\/products\/(\d+)/);
          if (!idMatch) return;
          const card = link.closest('li, [class*="item"]') || link.parentElement;
          const text = card?.textContent || '';
          const priceMatch = text.match(/\$([\d]+\.[\d]{2})/);

          let name = '';
          const parts = text.split(/\$\d+\.\d+/).filter(p => p.length > 5);
          for (const p of parts) {
            const clean = p.replace(/^\d+|Best seller|Store choice|Current price|Many in stock|Likely out|Low stock|SNAP EBT|Add to cart|Add$/gi, '').trim();
            if (clean.length > 5 && clean.length < 150) { name = clean.split('\n')[0].trim(); break; }
          }

          if (name) items.push({ instacart_id: idMatch[1], name, price: priceMatch?.[1] || '' });
        });
        return items;
      }).catch(() => []);

      let newFromDOM = 0;
      for (const p of domProducts) {
        if (!seen.has(p.instacart_id)) {
          seen.set(p.instacart_id, p);
          newFromDOM++;
        }
      }

    } catch {}

    // Log progress periodically
    if (urlQueue.length % 50 === 0 || seen.size % 500 < NUM_CONTEXTS) {
      console.log(`[W${id}] queue: ${urlQueue.length} | products: ${seen.size} (${totalAPIProducts} from API)`);
    }

    await sleep(1200 + Math.random() * 500); // 1.2-1.7s between requests
  }

  await page.close();
}

async function main() {
  console.log(`=== H-E-B INSTACART MAX SPEED SCRAPER ===`);
  console.log(`Contexts: ${NUM_CONTEXTS} | Limit: ${LIMIT}\n`);

  // Load checkpoint
  if (existsSync(CHECKPOINT)) {
    const cp = JSON.parse(readFileSync(CHECKPOINT, 'utf8'));
    for (const [k, v] of Object.entries(cp)) seen.set(k, v);
    console.log(`Resuming: ${seen.size} products\n`);
  }

  const browser = await chromium.launch({
    headless: false,
    args: [
      '--disable-blink-features=AutomationControlled',
      '--disable-gpu',
      '--disable-dev-shm-usage',
      '--no-sandbox',
      '--disable-background-timer-throttling',
    ],
  });

  const urlQueue = buildURLQueue();
  console.log(`URL queue: ${urlQueue.length} (${urlQueue.filter(u=>u.type==='dept').length} depts, ${urlQueue.filter(u=>u.type==='search').length} searches, ${urlQueue.filter(u=>u.type==='alpha').length} alpha)\n`);

  const startTime = Date.now();

  // Create parallel contexts
  const contexts = [];
  for (let i = 0; i < NUM_CONTEXTS; i++) {
    contexts.push(await setupContext(browser, i));
  }

  // Checkpoint saver (every 30s)
  const checkpointInterval = setInterval(() => {
    writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));
    const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
    const rate = (seen.size / parseFloat(elapsed)).toFixed(0);
    console.log(`[CHECKPOINT] ${seen.size} products | ${elapsed}m | ${rate}/min | queue: ${urlQueue.length}`);
  }, 30000);

  // Launch workers
  console.log(`Launching ${NUM_CONTEXTS} workers...\n`);
  await Promise.all(contexts.map((ctx, i) => worker(i, ctx, urlQueue)));

  clearInterval(checkpointInterval);

  // Final save
  writeFileSync(CHECKPOINT, JSON.stringify(Object.fromEntries(seen)));

  // Kroger UPC sync
  console.log('\n=== KROGER UPC SYNC ===\n');
  const krogerFile = path.join(DATA_DIR, 'Kroger_full.csv');
  let krogerMatches = 0;
  if (existsSync(krogerFile)) {
    const krogerRaw = readFileSync(krogerFile, 'utf8');
    const kroger = parse(krogerRaw, { columns: true, relax_quotes: true, relax_column_count: true });
    const krogerByUPC = new Map();
    for (const r of kroger) if (r.UPC) krogerByUPC.set(r.UPC, r);

    for (const [key, product] of seen) {
      if (product.upc && krogerByUPC.has(product.upc)) {
        const kr = krogerByUPC.get(product.upc);
        product.kroger_price = kr['Price'] || '';
        if (!product.calories && kr['Calories']) {
          product.calories = kr['Calories'];
          product.fat_g = kr['Fat (g)']; product.carbs_g = kr['Carbs (g)'];
          product.protein_g = kr['Protein (g)']; product.sugar_g = kr['Sugar (g)'];
          product.sodium_mg = kr['Sodium (mg)']; product.fiber_g = kr['Fiber (g)'];
          product.ingredients = kr['Ingredients'];
        }
        krogerMatches++;
      }
    }
    console.log(`Kroger matches: ${krogerMatches}`);
  }

  // Write CSV
  const header = 'Instacart ID,Name,Brand,UPC,Department,H-E-B Price,Kroger Price,Size,Calories,Fat (g),Carbs (g),Protein (g),Sugar (g),Sodium (mg),Fiber (g),Serving Size,Ingredients,Image URL';
  const rows = [...seen.values()].map(p =>
    [p.instacart_id || '', escCSV(p.name || ''), escCSV(p.brand || ''), p.upc || '',
     escCSV(p.department || ''), p.price || '', p.kroger_price || '', escCSV(p.size || ''),
     p.calories || '', p.fat_g || '', p.carbs_g || '', p.protein_g || '',
     p.sugar_g || '', p.sodium_mg || '', p.fiber_g || '', escCSV(p.serving_size || ''),
     escCSV(p.ingredients || ''), p.image || ''
    ].join(',')
  );
  writeFileSync(OUT_FILE, [header, ...rows].join('\n') + '\n');

  await browser.close();

  const elapsed = ((Date.now() - startTime) / 60000).toFixed(1);
  const withNutr = [...seen.values()].filter(p => p.calories).length;
  const withUPC = [...seen.values()].filter(p => p.upc).length;
  console.log(`\n=== COMPLETE ===`);
  console.log(`Products: ${seen.size} | API-extracted: ${totalAPIProducts}`);
  console.log(`With UPC: ${withUPC} | With nutrition: ${withNutr}`);
  console.log(`Kroger matches: ${krogerMatches} | Time: ${elapsed}m`);
  console.log(`Output: ${OUT_FILE}`);
}

main().catch(e => { console.error(e); process.exit(1); });
