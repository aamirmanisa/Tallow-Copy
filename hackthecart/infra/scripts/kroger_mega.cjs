/**
 * Kroger MEGA Catalog Scraper — 500+ search terms for 30-100K products
 * Full nutrition, ingredients, allergens from API
 *
 * Usage:
 *   node kroger_mega.cjs              # default (medium)
 *   node kroger_mega.cjs --min        # gentle: 100ms delay, 1 page at a time
 *   node kroger_mega.cjs --medium     # balanced: 100ms delay, sequential
 *   node kroger_mega.cjs --max        # fast: 50ms delay
 *   node kroger_mega.cjs --insane     # full blast: 20ms delay (risk 429s)
 */
const https = require('https');
const fs = require('fs');

// ─── SPEED PRESETS ───
const PRESETS = {
  min:    { batch:  1, delay: 200, maxPages: 3, label: 'MIN — gentle (1 concurrent, 200ms delay, ~30 min)' },
  medium: { batch:  3, delay: 100, maxPages: 5, label: 'MEDIUM — balanced (3 concurrent, 100ms delay, ~12 min)' },
  max:    { batch:  6, delay:  50, maxPages: 5, label: 'MAX — fast (6 concurrent, 50ms delay, ~5 min)' },
  insane: { batch: 15, delay:  10, maxPages: 5, label: 'INSANE — full blast (15 concurrent, 10ms delay, 5 proxies)' },
};

const presetArg = process.argv.find(a => a.startsWith('--'))?.replace('--', '') || 'medium';
const SPEED = PRESETS[presetArg] || PRESETS.medium;
console.log(`Speed preset: ${SPEED.label}\n`);

function mem() { return (process.memoryUsage().rss / 1024 / 1024).toFixed(0) + 'MB'; }

// ─── API MODE ───
// --proxy: Use Cloudflare Worker proxies (hides IP + creds, default)
// --direct: Use Kroger API directly (faster, exposes IP)
const USE_PROXY = !process.argv.includes('--direct');
const PROXY_URLS = [
  'https://kroger-proxy.aamir-manisa.workers.dev',
  'https://kroger-proxy-2.aamir-manisa.workers.dev',
  'https://kroger-proxy-3.aamir-manisa.workers.dev',
  'https://kroger-proxy-4.aamir-manisa.workers.dev',
  'https://kroger-proxy-5.aamir-manisa.workers.dev',
];
let proxyIdx = 0;
function nextProxy() { return PROXY_URLS[proxyIdx++ % PROXY_URLS.length]; }
const CLIENT_ID = process.env.KROGER_CLIENT_ID || "";
const CLIENT_SECRET = process.env.KROGER_CLIENT_SECRET || "";
const LOCATION_ID = '03400397';

if (USE_PROXY) console.log(`Mode: ${PROXY_URLS.length} Cloudflare Worker proxies (IP hidden, round-robin)\n`);
else console.log('Mode: Direct Kroger API (faster, IP exposed)\n');

// ─── SEARCH TERM MODES ───
// --allcombos: Generate ALL 17,576 three-letter combos (a-z × a-z × a-z)
//              Gets 60-80K products but uses ~50K API calls
// Default:     555 curated terms, gets ~40K products, ~2,800 API calls
const USE_ALL_COMBOS = process.argv.includes('--allcombos');

function generateTerms() {
  if (USE_ALL_COMBOS) {
    const terms = [];
    const letters = 'abcdefghijklmnopqrstuvwxyz';
    // All 17,576 three-letter combos
    for (const a of letters) for (const b of letters) for (const c of letters) terms.push(a + b + c);
    // Number prefixes (000-999)
    for (let i = 0; i <= 999; i++) terms.push(String(i).padStart(3, '0'));
    // Grocery terms for broader coverage
    terms.push(
      'milk','eggs','cheese','yogurt','butter','cream','chicken','beef','pork','turkey',
      'bacon','sausage','steak','shrimp','salmon','tuna','bread','tortilla','rice','pasta',
      'cereal','flour','sugar','coffee','water','soda','juice','beer','wine','chips',
      'cookies','candy','ice cream','frozen pizza','dog food','cat food','paper towels',
      'toilet paper','shampoo','toothpaste','diapers','vitamins','kroger','simple truth',
    );
    console.log(`Term mode: ALL COMBOS (${terms.length} terms — ~50K API calls)\n`);
    return terms;
  }

  // Default: curated 555 terms
  console.log('Term mode: CURATED (555 terms — ~2,800 API calls)\n');
  return [
    // 3-letter combos that return lots of results
    'aaa','abc','app','bab','bac','bag','bak','ban','bar','bea','bee','ber','bis','bla','ble','bon','bou','bre','bro','bru','buf','bur','but',
    'cab','cak','cam','can','cap','car','cas','cat','cel','cer','cha','che','chi','cho','cin','cla','clo','coc','cod','cof','col','con','coo','cor','cot','cra','cre','cri','cro','cru','cuc','cup','cur',
    'dai','dar','del','dew','die','dil','din','dip','dis','dog','don','dor','dou','dre','dri','dry','duc','dum',
    'egg','enc','eng','ess',
    'faj','fan','far','fat','fav','fer','fig','fil','fis','fla','flo','foo','fre','fri','fro','fru','fud',
    'gal','gar','gel','gin','gla','glu','gol','goo','gra','gre','gri','gro','gua','gum',
    'hal','ham','har','hea','her','hic','hil','hob','hon','hor','hot','hum',
    'ice','ins','int','ita',
    'jal','jam','jar','jel','jer','joi','jui','jum',
    'kal','ket','kid','kin','kit','kno','kol','koo','kos','kra','kro',
    'lam','lar','las','lav','lea','lem','len','let','lig','lim','lin','lit','lob','lon','lot','low','lun',
    'mac','man','map','mar','mas','may','mea','med','mel','met','mex','mil','min','mir','mis','mix','moi','mon','mou','moz','muf','mul','mus',
    'nac','nat','nes','new','noo','nor','nut',
    'oat','oil','old','oli','oni','ora','ore','org',
    'pac','pan','pap','par','pas','pea','pep','per','pes','pic','pie','pin','pit','piz','pla','plu','poc','pol','pop','por','pot','pou','pow','pre','pri','pro','pud','pum','pun','pur',
    'qui',
    'rai','ran','ras','raw','red','ref','rel','ric','rim','roa','roc','rol','rom','ros','rou','rub','rum','rus',
    'sac','sal','san','sar','sau','sca','sea','see','sel','sha','she','shi','sho','shr','sim','ski','sli','smo','sna','sno','sod','sop','sou','soy','spa','spe','spi','spr','squ','sta','ste','sto','str','stu','sub','sug','sun','sup','sur','sus','swe','swi','syr',
    'tac','tam','tan','tar','tea','ten','ter','tex','tha','thi','thr','til','toa','tof','tom','ton','too','tor','tot','tra','tri','tro','tub','tun','tur','tut',
    'unc','und','uni','uns','upc',
    'val','van','veg','vel','ven','ver','vin','vit','vod',
    'waf','wal','was','wat','whe','whi','who','wic','wil','win','wit','won','wor','wra',
    'yam','yel','yog','yor',
    'zer','zip','zuc',
    // Core grocery terms
    'milk','eggs','cheese','yogurt','butter','cream','sour cream','cottage cheese','cream cheese',
    'chicken','beef','pork','turkey','bacon','sausage','ground beef','steak','ham','lamb',
    'shrimp','salmon','tuna','tilapia','crab','lobster','fish sticks',
    'banana','apple','orange','strawberry','blueberry','grape','watermelon','avocado','lemon','lime',
    'tomato','potato','onion','garlic','lettuce','spinach','broccoli','carrot','celery','cucumber',
    'mushroom','corn','green beans','asparagus','sweet potato','cauliflower','cabbage','kale',
    'bread','tortilla','bagel','muffin','croissant','rolls','english muffin','pita',
    'rice','pasta','cereal','oatmeal','flour','sugar','baking powder','vanilla extract',
    'peanut butter','jelly','jam','honey','maple syrup','nutella',
    'salsa','pasta sauce','tomato sauce','hot sauce','bbq sauce','soy sauce',
    'ketchup','mustard','mayonnaise','ranch dressing','pickles','olives',
    'chips','crackers','pretzels','popcorn','nuts','trail mix','granola bars','protein bars',
    'cookies','candy','chocolate','gummy','jerky',
    'water','soda','juice','orange juice','coffee','tea','energy drink','sparkling water','kombucha',
    'wine','beer','hard seltzer','lemonade',
    'ice cream','frozen pizza','frozen vegetables','frozen meals','frozen fruit','frozen breakfast','popsicles',
    'dog food','cat food','cat litter','dog treats',
    'paper towels','toilet paper','trash bags','dish soap','laundry detergent',
    'shampoo','toothpaste','deodorant','body wash','lotion','sunscreen',
    'vitamins','pain relief','allergy medicine','band aid',
    'baby food','baby formula','diapers','baby wipes',
    'organic','gluten free','vegan','keto','plant based','sugar free','dairy free',
    // Kroger brands
    'kroger','simple truth','private selection','heritage farm','comforts','big k',
    // National brands
    'cheerios','doritos','coca cola','pepsi','gatorade','tide','bounty','charmin',
    'kraft','heinz','tyson','nestle','general mills','kellogg','campbell',
    'starbucks','folgers','maxwell house','dunkin',
    'chobani','fage','oikos','yoplait',
    'horizon','organic valley','silk','oatly','almond breeze',
    'barilla','ragu','prego','classico',
    'oreo','chips ahoy','ritz','goldfish','cheez it',
    'ben jerry','haagen dazs','talenti','blue bunny',
    'hershey','reese','snickers','skittles','starburst',
  ];
}

const TERMS = generateTerms();

function httpsRequest(url, opts = {}) {
  return new Promise((resolve) => {
    const parsed = new URL(url);
    const req = https.request({ hostname: parsed.hostname, path: parsed.pathname + parsed.search, method: opts.method || 'GET', headers: opts.headers || {} }, res => {
      let body = ''; res.on('data', c => body += c);
      res.on('end', () => { try { resolve({ status: res.statusCode, data: JSON.parse(body) }); } catch { resolve({ status: res.statusCode, data: {} }); } });
    });
    req.on('error', () => resolve({ status: 0, data: {} }));
    if (opts.body) req.write(opts.body);
    req.end();
  });
}

function extractProduct(p) {
  const item = p.items?.[0] || {};
  const img = p.images?.find(i => i.perspective === 'front')?.sizes?.find(s => s.size === 'large') || p.images?.[0]?.sizes?.[0];
  const backImg = p.images?.find(i => i.perspective === 'back')?.sizes?.find(s => s.size === 'large');
  const nutr = p.nutritionInformation?.[0];
  const nutrients = nutr?.nutrients || [];
  const getNutrient = (code) => { const n = nutrients.find(x => x.code === code); return n?.quantity ?? null; };

  const nutrition = nutr ? {
    calories: getNutrient('ENER-'), total_fat_g: getNutrient('FAT'), saturated_fat_g: getNutrient('FASAT'),
    trans_fat_g: getNutrient('FATRN'), cholesterol_mg: getNutrient('CHOL-'), sodium_mg: getNutrient('NA'),
    total_carbs_g: getNutrient('CHO-'), dietary_fiber_g: getNutrient('FIBTSW'), total_sugars_g: getNutrient('SUGAR'),
    added_sugars_g: getNutrient('SUGAD'), protein_g: getNutrient('PRO-'), vitamin_d_mcg: getNutrient('VITD'),
    calcium_mg: getNutrient('CA'), iron_mg: getNutrient('FE'), potassium_mg: getNutrient('K'),
    serving_size: nutr.servingSize ? `${nutr.servingSize.quantity} ${nutr.servingSize.unitOfMeasure?.name || ''}`.trim() : '',
    servings_per_container: nutr.servingsPerPackage?.value || null,
  } : null;

  return {
    name: p.description || '', brand: p.brand || '', upc: p.upc || '', productId: p.productId || '',
    size: item.size || '', price: item.price?.regular || null, salePrice: item.price?.promo || null,
    image: img?.url || '', images: (p.images || []).flatMap(i => (i.sizes || []).filter(s => s.size === 'large').map(s => s.url)),
    aisle: p.aisleLocations?.[0]?.description || '', aisleNumber: p.aisleLocations?.[0]?.number || '',
    department: p.categories?.[0] || '', temperature: p.temperature?.indicator || '',
    countryOrigin: p.countryOrigin || '', snapEligible: p.snapEligible || false,
    organic: p.organicClaimName === 'YES', nutrition, ingredients: nutr?.ingredientStatement || '',
    allergens: (p.allergens || []).map(a => a.name).filter(Boolean), allergensDescription: p.allergensDescription || '',
    rating: p.ratingsAndReviews?.averageOverallRating || null, reviewCount: p.ratingsAndReviews?.totalReviewCount || 0,
    stockLevel: item.inventory?.stockLevel || '', weight: p.itemInformation?.grossWeight || '',
  };
}

async function main() {
  console.log('=== Kroger MEGA Catalog Scraper ===');
  console.log(`Terms: ${TERMS.length}`);
  console.log(`Location: ${LOCATION_ID}\n`);

  // Direct mode: manage token ourselves. Proxy mode: Worker handles auth.
  const auth = Buffer.from(`${CLIENT_ID}:${CLIENT_SECRET}`).toString('base64');
  let token = '';
  let tokenAge = 0;
  let apiCalls = 0;

  if (!USE_PROXY) {
    const tokenResp = await httpsRequest('https://api.kroger.com/v1/connect/oauth2/token', {
      method: 'POST', headers: { 'Content-Type': 'application/x-www-form-urlencoded', 'Authorization': `Basic ${auth}` },
      body: 'grant_type=client_credentials&scope=product.compact',
    });
    token = tokenResp.data.access_token;
    tokenAge = Date.now();
    apiCalls = 1;
  }

  async function refreshToken() {
    if (USE_PROXY) return; // Worker handles tokens
    const tokenResp = await httpsRequest('https://api.kroger.com/v1/connect/oauth2/token', {
      method: 'POST', headers: { 'Content-Type': 'application/x-www-form-urlencoded', 'Authorization': `Basic ${auth}` },
      body: 'grant_type=client_credentials&scope=product.compact',
    });
    token = tokenResp.data.access_token;
    tokenAge = Date.now();
    apiCalls++;
  }

  const allProducts = new Map();
  const start = Date.now();

  // Fetch products for a single search term (all pages)
  async function scrapeTerm(term) {
    let pageStart = 1;
    let termCount = 0;
    const maxStart = SPEED.maxPages * 50 + 1;
    while (pageStart <= Math.min(maxStart, 251)) {
      let url, resp;
      if (USE_PROXY) {
        url = `${nextProxy()}/products?filter.term=${encodeURIComponent(term)}&filter.locationId=${LOCATION_ID}&filter.limit=50&filter.start=${pageStart}`;
        resp = await httpsRequest(url, { headers: { 'Accept': 'application/json' } });
      } else {
        url = `https://api.kroger.com/v1/products?filter.term=${encodeURIComponent(term)}&filter.locationId=${LOCATION_ID}&filter.limit=50&filter.start=${pageStart}`;
        resp = await httpsRequest(url, { headers: { 'Authorization': `Bearer ${token}`, 'Accept': 'application/json' } });
      }
      apiCalls++;

      if (resp.status === 401 && !USE_PROXY) {
        await refreshToken();
        continue;
      }

      if (resp.status === 429 || resp.status === 503) {
        // Rate limited — back off and retry
        await new Promise(r => setTimeout(r, 2000));
        continue;
      }

      const products = resp.data?.data || [];
      if (products.length === 0) break;

      for (const p of products) {
        const key = p.upc || p.productId;
        if (key && !allProducts.has(key)) {
          allProducts.set(key, extractProduct(p));
          termCount++;
        }
      }

      pageStart += 50;
      if (SPEED.delay > 0) await new Promise(r => setTimeout(r, SPEED.delay));
    }
    return termCount;
  }

  // Process terms in parallel batches of SPEED.batch
  for (let i = 0; i < TERMS.length; i += SPEED.batch) {
    // Direct mode: refresh token every 25 min
    if (!USE_PROXY && Date.now() - tokenAge > 25 * 60 * 1000) {
      await refreshToken();
    }

    const batch = TERMS.slice(i, i + SPEED.batch);
    const counts = await Promise.all(batch.map(term => scrapeTerm(term).catch(() => 0)));
    const batchNew = counts.reduce((a, b) => a + b, 0);

    const progress = Math.min(i + SPEED.batch, TERMS.length);
    if (progress % 10 === 0 || progress === TERMS.length) {
      const elapsed = ((Date.now() - start) / 1000).toFixed(0);
      const rate = (allProducts.size / (elapsed || 1)).toFixed(0);
      console.log(`[${progress}/${TERMS.length}] +${batchNew} new | Total: ${allProducts.size} unique | API: ${apiCalls} | ${elapsed}s | ${rate}/s | RAM: ${mem()}`);
    }
  }

  // Save
  const products = [...allProducts.values()];
  const output = {
    store: 'Kroger Marketplace',
    store_name: 'Kroger',
    location_id: LOCATION_ID,
    scraped_at: new Date().toISOString(),
    api_calls: apiCalls,
    total: products.length,
    with_nutrition: products.filter(p => p.nutrition).length,
    with_ingredients: products.filter(p => p.ingredients).length,
    with_allergens: products.filter(p => p.allergens.length > 0).length,
    with_images: products.filter(p => p.image).length,
    with_prices: products.filter(p => p.price > 0).length,
    products,
  };

  fs.writeFileSync('kroger_full_catalog.json', JSON.stringify(output));
  const sizeMB = (fs.statSync('kroger_full_catalog.json').size / 1024 / 1024).toFixed(1);
  console.log(`\nSaved: kroger_full_catalog.json (${sizeMB} MB)`);
  console.log(`Total unique products: ${products.length}`);
  console.log(`With nutrition: ${output.with_nutrition} (${Math.round(output.with_nutrition / products.length * 100)}%)`);
  console.log(`With ingredients: ${output.with_ingredients} (${Math.round(output.with_ingredients / products.length * 100)}%)`);
  console.log(`With allergens: ${output.with_allergens} (${Math.round(output.with_allergens / products.length * 100)}%)`);
  console.log(`API calls: ${apiCalls}`);

  // Department breakdown
  const depts = {};
  for (const p of products) depts[p.department] = (depts[p.department] || 0) + 1;
  console.log('\nDepartments:');
  for (const [d, n] of Object.entries(depts).sort((a, b) => b[1] - a[1])) {
    console.log(`  ${d}: ${n}`);
  }
}

main().catch(e => { console.error('FATAL:', e.message); process.exit(1); });
