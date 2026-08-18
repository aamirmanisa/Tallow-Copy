// FULL MEILISEARCH REBUILD — All stores with complete product data
// Ensures every product has: store_id, department, dietary, image, nutrition,
// ingredients, quantity, weight, snap, on_sale, brand, store count, price
import fs from 'fs';

const MEILI_URL = 'http://127.0.0.1:7700';
const MEILI_KEY = 'c299deec78c7b31d3d0db75b5aa25c5c';
const DIR_HEB = 'hackthecart/infra/scripts/heb_data';
const DIR_TARGET = 'hackthecart/infra/scripts/target_data/gp99';

// ── STAPLE SCORE ───────────────────────────────────────────────────────
const STAPLES = {
  milk:{depts:["dairy","Dairy & Eggs"],anti:["chocolate","duds","bar","bone","bath","cookie","crunchie","shake","protein"],boost:["whole","2%","1%","skim","gallon","half","fat","lactose","organic","vitamin","reduced"]},
  eggs:{depts:["dairy","Dairy & Eggs"],anti:["beater","noodle","roll","nog","wash","plant","chair","crate","salad","sandwich","burrito"],boost:["large","dozen","cage","free range","grade a","brown","white","organic","farm","fresh"]},
  butter:{depts:["dairy","Dairy & Eggs"],anti:["lettuce","wine","sauvignon","peanut","almond","finger","cup","scotch","bean","pecan","crunch","cookie","bread","nutter","body"],boost:["salted","unsalted","stick","whipped","european","grass","kerrygold","challenge","sweet cream"]},
  bread:{depts:["bakery","Bakery & Bread","Bakery"],anti:["wine","crumb","pudding","butter","stick","pan","maker","knife","box","basket"],boost:["sliced","white","wheat","whole","loaf","sourdough","rye","sandwich","wonder","sara lee","natures own","pepperidge"]},
  flour:{depts:["pantry","Pantry","Grocery","Baking"],anti:["tortilla","noodle","stick","pancit","sack","corn"],boost:["all purpose","self rising","whole wheat","unbleached","king arthur","gold medal","pillsbury","bleached"]},
  sugar:{depts:["pantry","Pantry","Grocery","Baking"],anti:["zero","free","substitute","snap","drink","energy","water","soda","gum","cookie","cereal","candy","ghost"],boost:["granulated","brown","powdered","confectioner","cane","domino","c&h","imperial","pure","white","bag"]},
  salt:{depts:["pantry","Pantry","condiments","Grocery"],anti:["free","lick","water","lamp","caramel","vinegar","alternative","substitute","away","body","bath"],boost:["table","iodized","sea","kosher","morton","himalayan","fine","coarse","rock"]},
  rice:{depts:["pantry","Pantry","Grocery","grains"],anti:["roni","krispies","cake","treat","noodle","paper","vinegar","wine","milk","pudding","flour","cereal","crispy"],boost:["white","brown","long grain","jasmine","basmati","instant","minute","uncle","calrose","wild","enriched"]},
  pasta:{depts:["pantry","Pantry","Grocery","grains"],anti:["roni","sauce","salad","bake"],boost:["spaghetti","penne","rigatoni","rotini","fusilli","elbow","macaroni","linguine","fettuccine","barilla","ronzoni","angel hair","dry"]},
  cheese:{depts:["dairy","Dairy & Eggs","Dairy","Deli","deli"],anti:["crouton","cake","cloth","steak","burger","ball","puff","straw","whiz","nip","flavor","cracker"],boost:["shredded","sliced","block","cheddar","mozzarella","swiss","provolone","american","colby","pepper jack","parmesan","cream cheese","cottage","kraft","sargento"]},
  chicken:{depts:["meat","Meat & Seafood","Grocery"],anti:["of the sea","noodle","soup","broth","stock","gizzard","liver","heart","feet","alfredo","pot pie","salad","flavor","bouillon","ramen"],boost:["breast","thigh","drumstick","whole","boneless","skinless","organic","free range","fresh","raw","lb"]},
  coffee:{depts:["beverages","Beverages","Grocery","coffee","Coffee"],anti:["mate","creamer","table","filter","mug","maker","machine","weather","shirt","sweatshirt","cup","sleeve","book","syrup","candy","cake","yogurt"],boost:["ground","whole bean","roast","medium","dark","light","folgers","maxwell","starbucks","dunkin","keurig","pod","k-cup","espresso","decaf","cafe"]},
  water:{depts:["beverages","Beverages","Grocery"],anti:["cracker","melon","color","proof","gun","fall","slide","hose","heater","filter","purifier","softener","sport","park","flosser","resistant","tight"],boost:["spring","purified","distilled","drinking","mineral","sparkling","gallon","pack","dasani","aquafina","fiji","evian","essentia","smart","ozarka","bottle"]},
  soda:{depts:["beverages","Beverages","Grocery"],anti:["baking","bread","ash","stream","boot","shoe","jerk","fountain","maker"],boost:["cola","pepsi","coke","sprite","fanta","mountain dew","dr pepper","diet","zero","cherry","pack","liter","can"]},
  bacon:{depts:["meat","Meat & Seafood","Grocery"],anti:["bit","grease","flavored","seasoning","wrapped","ranch","burger","mac","salad","jerky"],boost:["thick","sliced","cut","hickory","smoked","applewood","oscar","hormel","wright","fresh","uncured","lb","strip"]},
};

function computeStapleScore(name, dept) {
  name = (name||'').toLowerCase(); dept = (dept||'').toLowerCase();
  const wc = name.split(/[\s,\-]+/).filter(w=>w.length>0).length;
  let best = 0;
  for (const [s, c] of Object.entries(STAPLES)) {
    if (!name.includes(s)) continue;
    const dm = c.depts.some(d=>dept.includes(d.toLowerCase()));
    const ha = c.anti.some(a=>name.includes(a));
    const bc = c.boost.filter(b=>name.includes(b)).length;
    let sc = 0;
    if (ha && !dm) sc = 5;
    else if (ha && dm) sc = 100 + bc * 20;
    else if (dm && bc > 0 && wc <= 6) sc = 2000 + bc * 100 - wc * 10;
    else if (dm && bc > 0) sc = 1500 + bc * 50;
    else if (dm && wc <= 4) sc = 1800 - wc * 10;
    else if (dm) sc = 800;
    else if (bc > 0) sc = 50;
    else sc = 10;
    best = Math.max(best, sc);
  }
  return best;
}

// ── DIETARY TAG EXTRACTION ─────────────────────────────────────────────
function getDietaryTags(name, ingredients) {
  const n = (name||'').toLowerCase(); const ing = (ingredients||'').toLowerCase();
  const tags = [];
  if (/\borganic\b/.test(n)) tags.push('organic');
  if (/\bgluten.free\b/.test(n)) tags.push('gluten-free');
  if (/\bvegan\b/.test(n)) tags.push('vegan');
  if (/\bvegetarian\b/.test(n)) tags.push('vegetarian');
  if (/\bplant.based\b/.test(n)) tags.push('plant-based');
  if (/\bketo\b/.test(n)) tags.push('keto');
  if (/\bsugar.free\b/.test(n)) tags.push('sugar-free');
  if (/\bdairy.free\b/.test(n)) tags.push('dairy-free');
  if (/\blactose.free\b/.test(n)) tags.push('lactose-free');
  if (/\bnon.gmo\b/.test(n)) tags.push('non-gmo');
  if (/\bkosher\b/.test(n)) tags.push('kosher');
  if (/\bhalal\b/.test(n)) tags.push('halal');
  if (/\bwhole grain\b/.test(n)) tags.push('whole-grain');
  if (/\bhigh protein\b/.test(n)) tags.push('high-protein');
  if (/\blow sodium\b/.test(n)||/\breduced sodium\b/.test(n)) tags.push('low-sodium');
  if (/\blow fat\b/.test(n)||/\breduced fat\b/.test(n)||/\bfat.free\b/.test(n)) tags.push('low-fat');
  if (/\bnatural\b/.test(n)&&!/\bnatural flavor\b/.test(ing)) tags.push('natural');
  if (/\bgrass.fed\b/.test(n)) tags.push('grass-fed');
  if (/\bfree.range\b/.test(n)||/\bcage.free\b/.test(n)) tags.push('cage-free');
  if (/\bwild.caught\b/.test(n)) tags.push('wild-caught');
  if (/\bunsweetened\b/.test(n)) tags.push('unsweetened');
  return tags;
}

// ── QUANTITY EXTRACTION ────────────────────────────────────────────────
function extractQuantity(name) {
  const patterns = [
    /(\d+\.?\d*)\s*(fl\.?\s*oz|fluid\s*oz)/i,
    /(\d+\.?\d*)\s*(oz|ounce|ounces)\b/i,
    /(\d+\.?\d*)\s*(lb|lbs|pound|pounds)\b/i,
    /(\d+\.?\d*)\s*(kg|kilogram)\b/i,
    /(\d+\.?\d*)\s*(g|gram|grams)\b(?!\s*old)/i,
    /(\d+\.?\d*)\s*(ml|milliliter)\b/i,
    /(\d+\.?\d*)\s*(l|liter|litre)\b/i,
    /(\d+\.?\d*)\s*(gal|gallon)\b/i,
    /(\d+\.?\d*)\s*(qt|quart)\b/i,
    /(\d+\.?\d*)\s*(ct|count)\b/i,
    /(\d+)\s*(pk|pack|pks)\b/i,
    /(\d+)\s*(sheets|rolls|loads|pods|cups|capsules|tablets|bars|slices|pieces)\b/i,
  ];
  for (const re of patterns) {
    const m = (name||'').match(re);
    if (m) {
      let unit = m[2].toLowerCase().replace(/\.$/, '').trim();
      if (unit === 'ounce' || unit === 'ounces') unit = 'oz';
      if (unit === 'pound' || unit === 'pounds' || unit === 'lbs') unit = 'lb';
      if (unit === 'count') unit = 'ct';
      if (unit === 'packs' || unit === 'pks') unit = 'pk';
      if (unit === 'gallon') unit = 'gal';
      if (unit.startsWith('fl')) unit = 'fl oz';
      return { value: parseFloat(m[1]), unit };
    }
  }
  return null;
}

// ── DEPARTMENT CLASSIFIER ──────────────────────────────────────────────
function getDepartment(name, existingDept) {
  if (existingDept && existingDept !== 'General' && existingDept !== 'Grocery') return existingDept;
  const n = (name||'').toLowerCase();
  if (/\b(milk|cheese|yogurt|butter|eggs?\b|cream|chicken|beef|pork|turkey|bacon|sausage|ham|steak|shrimp|salmon|fish|tuna|bread|tortilla|rice|pasta|cereal|oatmeal|flour|sugar|beans|soup|sauce|salsa|ketchup|mustard|mayo|honey|chips|crackers|cookies|candy|chocolate|nuts|popcorn|water|soda|juice|coffee|tea|beer|wine|vodka|whiskey|ice cream|frozen|waffle|granola|jerky|broth|olive oil|vinegar|syrup|jam|seasoning|spice|cinnamon|garlic|vanilla|baking|condensed milk|coconut milk|oat milk|almond milk|kombucha|lemonade|gatorade|energy drink|ranch|dressing|bbq|soy sauce|hot sauce|pickle|canned|tomato sauce|good.gather|market pantry|favorite day|cheerios|oreo|doritos|pepsi|coca.cola)\b/.test(n)) return 'Grocery';
  if (/\b(tv|television|laptop|chromebook|ipad|tablet|computer|monitor|printer|keyboard|mouse|webcam|usb|iphone|samsung galaxy|phone case|charger|cable|airpods|earbuds|headphone|speaker|echo|apple watch|smartwatch|gopro|camera|roku|xbox|playstation|nintendo|gaming|drone|wifi router)\b/.test(n)) return 'Electronics';
  if (/\b(shirt|polo|blouse|sweater|hoodie|jacket|coat|blazer|dress|jeans|pants|leggings|shorts|skirt|pajamas|underwear|bra|socks|swimsuit|sneakers|boots|sandals|slippers|nike|adidas|converse|crocs)\b/.test(n)) return 'Clothing & Shoes';
  if (/\b(sofa|couch|desk|chair|bookshelf|dresser|mattress|lamp|rug|curtain|pillow|blanket|comforter|towel|mirror|candle|vacuum|air purifier|blender|toaster|microwave|air fryer|kitchenaid)\b/.test(n)) return 'Home & Kitchen';
  if (/\b(lego|barbie|hot wheels|nerf|action figure|doll|plush|board game|puzzle|toy|pokemon|squishmallow|marvel|star wars|minecraft)\b/.test(n)) return 'Toys & Games';
  if (/\b(shampoo|conditioner|body wash|soap|toothpaste|deodorant|lotion|sunscreen|razor|mouthwash|vitamin|pain relief|allergy|tylenol|advil|bandage)\b/.test(n)) return 'Health & Personal Care';
  if (/\b(makeup|foundation|mascara|lipstick|nail polish|perfume|cologne|moisturizer|serum|cleanser|hair dye|curling iron)\b/.test(n)) return 'Beauty';
  if (/\b(baby food|diaper|formula|baby wipe|stroller|car seat|pacifier|sippy cup)\b/.test(n)) return 'Baby';
  if (/\b(dog food|cat food|cat litter|dog treat|pet toy)\b/.test(n)) return 'Pets';
  if (/\b(paper towel|toilet paper|trash bag|laundry detergent|dish soap|bleach|cleaning|sponge|aluminum foil|ziploc|lysol)\b/.test(n)) return 'Household';
  if (/\b(book|novel|paperback|hardcover|dvd|blu.ray|vinyl)\b/.test(n)) return 'Books & Entertainment';
  return existingDept || 'General';
}

// ── BRAND EXTRACTION ───────────────────────────────────────────────────
const TARGET_BRANDS = ['Good & Gather','Favorite Day','Market Pantry','Up & Up','Kindfull','Threshold','Room Essentials','Hearth & Hand','Casaluna','Opalhouse','All in Motion','Cat & Jack','A New Day','Universal Thread','Wild Fable','Mondo Llama','Spritz','Pillowfort','Cloud Island'];

function extractBrand(name, existingBrand) {
  if (existingBrand && existingBrand.length > 1) return existingBrand;
  const n = (name || '');
  for (const b of TARGET_BRANDS) {
    if (n.toLowerCase().includes(b.toLowerCase().replace(/[™®]/g, ''))) return b;
  }
  // Check if name starts with a brand-like pattern (capitalized words before a product description)
  const match = n.match(/^([A-Z][a-zA-Z&'.\-]+(?:\s+[A-Z][a-zA-Z&'.\-]+){0,2})(?:\s+[a-z]|\s+\d|®|™|©)/);
  if (match && match[1].length > 2 && match[1].length < 30) return match[1];
  return existingBrand || '';
}

// ── MAIN: LOAD ALL DATA AND REBUILD ────────────────────────────────────
console.log('=== FULL MEILISEARCH REBUILD ===\n');

// Load HEB data
let hebDocs = [];
if (fs.existsSync(DIR_HEB)) {
  for (const f of fs.readdirSync(DIR_HEB).filter(f => f.endsWith('.json'))) {
    try { const d = JSON.parse(fs.readFileSync(`${DIR_HEB}/${f}`)); if (Array.isArray(d)) hebDocs.push(...d); } catch {}
  }
}
console.log(`HEB: ${hebDocs.length} products loaded`);

// Load Target data
let targetDocs = [];
for (let i = 0; i < 5; i++) {
  const f = `${DIR_TARGET}/meili_batch_${i}.json`;
  if (fs.existsSync(f)) { try { targetDocs.push(...JSON.parse(fs.readFileSync(f))); } catch {} }
}
console.log(`Target: ${targetDocs.length} products loaded`);

// Load Kroger data (freshly scraped)
let krogerRaw = [];
const krogerFile = 'kroger_full_catalog.json';
if (fs.existsSync(krogerFile)) {
  try {
    const d = JSON.parse(fs.readFileSync(krogerFile));
    if (Array.isArray(d)) krogerRaw = d;
    else if (d.products) krogerRaw = typeof d.products === 'string' ? JSON.parse(d.products) : d.products;
  } catch {}
}
// Also load kroger meili format
const krogerMeili = 'kroger_meili.json';
if (krogerRaw.length === 0 && fs.existsSync(krogerMeili)) {
  try { krogerRaw = JSON.parse(fs.readFileSync(krogerMeili)); } catch {}
}
console.log(`Kroger: ${krogerRaw.length} products loaded`);

// ── PROCESS ALL PRODUCTS ───────────────────────────────────────────────
const allDocs = [];
const seen = new Set();

// Process HEB
for (const p of hebDocs) {
  const id = p.id || p.equivalence_group_id;
  if (!id || seen.has(id)) continue;
  seen.add(id);

  const dept = getDepartment(p.name, p.department);
  const qty = extractQuantity(p.name);
  const dietary = getDietaryTags(p.name, p.ingredients);
  const existingTags = p.dietary_tags || [];
  const allTags = [...new Set([...existingTags, ...dietary])];

  allDocs.push({
    id,
    equivalence_group_id: p.equivalence_group_id || id,
    name: p.name || '',
    brand: p.brand || extractBrand(p.name, ''),
    category_path: p.category_path || dept,
    department: dept,
    store_id: 'heb',
    min_price_cents: p.min_price_cents || 0,
    max_price_cents: p.max_price_cents || p.min_price_cents || 0,
    price_per_unit_cents: p.price_per_unit_cents || null,
    store_breakdown: p.store_breakdown || [{store_id:'heb',store_name:'H-E-B',price_cents:p.min_price_cents||0,on_sale:p.on_sale||false}],
    image_url: p.image_url || '',
    snap_eligible: p.snap_eligible || false,
    dietary_tags: allTags,
    allergens: p.allergens || [],
    nutrition: p.nutrition || null,
    ingredients: p.ingredients || '',
    description: p.description || '',
    upc: p.upc || '',
    size: p.size || (qty ? `${qty.value} ${qty.unit}` : ''),
    on_sale: p.on_sale || false,
    on_sale_stores: p.on_sale_stores || (p.on_sale ? ['heb'] : []),
    popularity_score: p.popularity_score || 50,
    trending_delta_7d: p.trending_delta_7d || 0,
    freshness_tier: p.freshness_tier || null,
    last_updated_unix: p.last_updated_unix || Math.floor(Date.now()/1000),
    staple_score: computeStapleScore(p.name, dept),
  });
}

// Process Target
for (const p of targetDocs) {
  const id = p.id || p.equivalence_group_id;
  if (!id || seen.has(id)) continue;
  seen.add(id);

  const dept = getDepartment(p.name, p.department);
  const qty = extractQuantity(p.name);
  const dietary = getDietaryTags(p.name, p.ingredients);
  const existingTags = p.dietary_tags || [];
  const allTags = [...new Set([...existingTags, ...dietary])];

  allDocs.push({
    id,
    equivalence_group_id: p.equivalence_group_id || id,
    name: p.name || '',
    brand: p.brand || extractBrand(p.name, ''),
    category_path: p.category_path || dept,
    department: dept,
    store_id: 'target',
    min_price_cents: p.min_price_cents || 0,
    max_price_cents: p.max_price_cents || p.min_price_cents || 0,
    price_per_unit_cents: p.price_per_unit_cents || null,
    store_breakdown: p.store_breakdown || [{store_id:'target',store_name:'Target',price_cents:p.min_price_cents||0,on_sale:p.on_sale||false}],
    image_url: p.image_url || '',
    snap_eligible: p.snap_eligible || false,
    dietary_tags: allTags,
    allergens: [],
    nutrition: p.nutrition || null,
    ingredients: p.ingredients || '',
    description: p.description || '',
    upc: p.upc || '',
    size: p.size || (qty ? `${qty.value} ${qty.unit}` : ''),
    on_sale: p.on_sale || false,
    on_sale_stores: p.on_sale_stores || (p.on_sale ? ['target'] : []),
    popularity_score: p.popularity_score || 1,
    trending_delta_7d: 0,
    freshness_tier: null,
    last_updated_unix: p.last_updated_unix || Math.floor(Date.now()/1000),
    staple_score: computeStapleScore(p.name, dept),
  });
}

// Process Kroger
for (const p of krogerRaw) {
  const id = p.id || p.equivalence_group_id || `kr-${p.upc || p.productId || Math.random().toString(36).slice(2)}`;
  if (seen.has(id)) continue;
  seen.add(id);

  const dept = getDepartment(p.name, p.department || p.category_path);
  const qty = extractQuantity(p.name);
  const dietary = getDietaryTags(p.name, p.ingredients);
  const existingTags = p.dietary_tags || [];
  const allTags = [...new Set([...existingTags, ...dietary])];
  const price = p.min_price_cents || p.price_cents || (p.price ? Math.round(p.price * 100) : 0);

  allDocs.push({
    id,
    equivalence_group_id: p.equivalence_group_id || id,
    name: p.name || '',
    brand: p.brand || extractBrand(p.name, ''),
    category_path: p.category_path || dept,
    department: dept,
    store_id: 'kroger',
    min_price_cents: price,
    max_price_cents: p.max_price_cents || price,
    price_per_unit_cents: p.price_per_unit_cents || null,
    store_breakdown: p.store_breakdown || [{store_id:'kroger',store_name:'Kroger',price_cents:price,on_sale:p.on_sale||false}],
    image_url: p.image_url || p.image || '',
    snap_eligible: p.snap_eligible || false,
    dietary_tags: allTags,
    allergens: p.allergens || [],
    nutrition: p.nutrition || null,
    ingredients: p.ingredients || '',
    description: p.description || '',
    upc: p.upc || '',
    size: p.size || (qty ? `${qty.value} ${qty.unit}` : ''),
    on_sale: p.on_sale || false,
    on_sale_stores: p.on_sale_stores || (p.on_sale ? ['kroger'] : []),
    popularity_score: p.popularity_score || 50,
    trending_delta_7d: p.trending_delta_7d || 0,
    freshness_tier: p.freshness_tier || null,
    last_updated_unix: Math.floor(Date.now()/1000),
    staple_score: computeStapleScore(p.name, dept),
  });
}

// Filter out $0 products
const validDocs = allDocs.filter(d => d.min_price_cents > 0);
console.log(`\nTotal valid products: ${validDocs.length} (filtered ${allDocs.length - validDocs.length} with $0 price)`);

// Stats
const stores = {};
const depts = {};
const withImage = validDocs.filter(d => d.image_url).length;
const withNutr = validDocs.filter(d => d.nutrition).length;
const withIngr = validDocs.filter(d => d.ingredients).length;
const withSnap = validDocs.filter(d => d.snap_eligible).length;
const withBrand = validDocs.filter(d => d.brand).length;
const withSize = validDocs.filter(d => d.size).length;
const withDiet = validDocs.filter(d => d.dietary_tags?.length > 0).length;
const onSale = validDocs.filter(d => d.on_sale).length;
const withStaple = validDocs.filter(d => d.staple_score > 0).length;

for (const d of validDocs) {
  stores[d.store_id] = (stores[d.store_id] || 0) + 1;
  depts[d.department] = (depts[d.department] || 0) + 1;
}

console.log('\n=== PRODUCT STATS ===');
console.log('Stores:', JSON.stringify(stores));
console.log('With image:', withImage, `(${Math.round(withImage/validDocs.length*100)}%)`);
console.log('With nutrition:', withNutr, `(${Math.round(withNutr/validDocs.length*100)}%)`);
console.log('With ingredients:', withIngr, `(${Math.round(withIngr/validDocs.length*100)}%)`);
console.log('With brand:', withBrand, `(${Math.round(withBrand/validDocs.length*100)}%)`);
console.log('With size:', withSize, `(${Math.round(withSize/validDocs.length*100)}%)`);
console.log('With dietary tags:', withDiet, `(${Math.round(withDiet/validDocs.length*100)}%)`);
console.log('SNAP eligible:', withSnap);
console.log('On sale:', onSale);
console.log('With staple_score:', withStaple);
console.log('\nDepartments:');
for (const [d,n] of Object.entries(depts).sort((a,b) => b[1]-a[1]).slice(0, 15))
  console.log(`  ${String(n).padStart(6)}  ${d}`);

// Save batches
const BATCH_SIZE = 10000;
console.log(`\nSaving ${Math.ceil(validDocs.length/BATCH_SIZE)} batches...`);
for (let i = 0; i < validDocs.length; i += BATCH_SIZE) {
  const batch = validDocs.slice(i, i + BATCH_SIZE);
  fs.writeFileSync(`hackthecart/infra/scripts/target_data/gp99/rebuild_batch_${Math.floor(i/BATCH_SIZE)}.json`, JSON.stringify(batch));
}
console.log(`Saved ${Math.ceil(validDocs.length/BATCH_SIZE)} batch files to /tmp/`);
console.log('Total products:', validDocs.length);
