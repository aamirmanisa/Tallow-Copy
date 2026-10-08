/**
 * Kroger FULL catalog scraper — paginates through ALL products.
 * Uses 10 calls/sec rate, ~700 calls total (well within 10K/day limit).
 */
const https = require('https');
const fs = require('fs');

const CLIENT_ID = process.env.KROGER_CLIENT_ID || "";
const CLIENT_SECRET = process.env.KROGER_CLIENT_SECRET || "";
const LOCATION_ID = '03400397'; // Kroger Marketplace Richmond TX

// Comprehensive category list covering entire store
const CATEGORIES = [
  // Dairy
  'milk', 'eggs', 'cheese', 'yogurt', 'butter', 'cream', 'sour cream', 'cottage cheese',
  'cream cheese', 'coffee creamer', 'whipped cream', 'eggnog',
  // Meat & Seafood
  'chicken', 'beef', 'pork', 'turkey', 'ground beef', 'ground turkey', 'steak',
  'bacon', 'sausage', 'hot dogs', 'salmon', 'shrimp', 'tilapia', 'crab', 'tuna',
  'deli meat', 'ham', 'lamb', 'veal',
  // Produce
  'banana', 'apple', 'orange', 'strawberry', 'blueberry', 'grape', 'watermelon',
  'avocado', 'lemon', 'lime', 'pineapple', 'mango', 'peach', 'pear', 'cherry',
  'broccoli', 'carrot', 'celery', 'onion', 'garlic', 'tomato', 'potato', 'lettuce',
  'spinach', 'bell pepper', 'cucumber', 'mushroom', 'corn', 'zucchini', 'sweet potato',
  'asparagus', 'green beans', 'cauliflower', 'cabbage', 'kale', 'herbs',
  // Bakery
  'bread', 'bagel', 'tortilla', 'buns', 'rolls', 'muffin', 'croissant', 'pita',
  'english muffin', 'cake', 'pie', 'donut', 'cookies bakery',
  // Pantry
  'pasta', 'rice', 'cereal', 'oatmeal', 'granola', 'pancake mix', 'flour', 'sugar',
  'baking powder', 'baking soda', 'vanilla extract', 'chocolate chips', 'cake mix',
  'canned beans', 'canned tomatoes', 'canned soup', 'canned vegetables', 'canned fruit',
  'broth', 'stock', 'olive oil', 'vegetable oil', 'canola oil', 'coconut oil',
  'peanut butter', 'jelly', 'jam', 'honey', 'maple syrup', 'nutella',
  'salsa', 'pasta sauce', 'tomato sauce', 'tomato paste', 'alfredo sauce',
  'vinegar', 'soy sauce', 'hot sauce', 'bbq sauce', 'worcestershire',
  // Condiments
  'ketchup', 'mustard', 'mayonnaise', 'ranch dressing', 'italian dressing',
  'caesar dressing', 'relish', 'pickles', 'olives', 'capers',
  // Snacks
  'chips', 'crackers', 'pretzels', 'popcorn', 'nuts', 'trail mix',
  'granola bars', 'protein bars', 'fruit snacks', 'dried fruit',
  'cookies', 'candy', 'chocolate', 'gummy', 'jerky', 'hummus', 'dip', 'salsa',
  // Beverages
  'water', 'soda', 'juice', 'orange juice', 'apple juice', 'coffee', 'tea',
  'sports drink', 'energy drink', 'sparkling water', 'coconut water',
  'wine', 'beer', 'kombucha', 'lemonade', 'milk alternative', 'oat milk', 'almond milk',
  // Frozen
  'ice cream', 'frozen pizza', 'frozen vegetables', 'frozen fruit', 'frozen meals',
  'frozen chicken', 'frozen fish', 'frozen breakfast', 'frozen fries', 'frozen waffles',
  'popsicles', 'frozen burritos', 'frozen appetizers', 'pot pies',
  // Breakfast
  'cereal', 'oatmeal', 'pancake', 'waffle', 'syrup', 'breakfast sausage',
  'breakfast bars', 'toaster pastries',
  // International
  'tortilla chips', 'taco shells', 'enchilada sauce', 'refried beans',
  'coconut milk', 'curry paste', 'sriracha', 'teriyaki', 'ramen', 'sushi',
  'kimchi', 'miso', 'tofu', 'edamame',
  // Baby & Pet
  'baby food', 'baby formula', 'diapers', 'dog food', 'cat food',
  // Household (grocery-adjacent)
  'paper towels', 'toilet paper', 'trash bags', 'dish soap', 'laundry detergent',
];

function httpsRequest(url, options = {}) {
  return new Promise((resolve, reject) => {
    const urlObj = new URL(url);
    const opts = {
      hostname: urlObj.hostname,
      path: urlObj.pathname + urlObj.search,
      method: options.method || 'GET',
      headers: options.headers || {},
    };
    const req = https.request(opts, res => {
      let data = '';
      res.on('data', chunk => data += chunk);
      res.on('end', () => {
        try { resolve({ status: res.statusCode, data: JSON.parse(data) }); }
        catch(e) { resolve({ status: res.statusCode, data }); }
      });
    });
    req.on('error', reject);
    if (options.body) req.write(options.body);
    req.end();
  });
}

async function getAccessToken() {
  const auth = Buffer.from(`${CLIENT_ID}:${CLIENT_SECRET}`).toString('base64');
  const resp = await httpsRequest('https://api.kroger.com/v1/connect/oauth2/token', {
    method: 'POST',
    headers: { 'Content-Type': 'application/x-www-form-urlencoded', 'Authorization': `Basic ${auth}` },
    body: 'grant_type=client_credentials&scope=product.compact',
    // Note: product.compact includes nutrition, allergens, ingredients
  });
  return resp.data.access_token;
}

function extractProduct(p) {
  const item = p.items?.[0] || {};
  const img = p.images?.find(i => i.perspective === 'front')?.sizes?.find(s => s.size === 'large')
    || p.images?.[0]?.sizes?.[0];
  const backImg = p.images?.find(i => i.perspective === 'back')?.sizes?.find(s => s.size === 'large');

  // Extract nutrition
  const nutr = p.nutritionInformation?.[0];
  const nutrients = nutr?.nutrients || [];
  const getNutrient = (code) => {
    const n = nutrients.find(x => x.code === code);
    return n?.quantity ?? null;
  };

  const nutrition = nutr ? {
    calories: getNutrient('ENER-'),
    total_fat_g: getNutrient('FAT'),
    saturated_fat_g: getNutrient('FASAT'),
    trans_fat_g: getNutrient('FATRN'),
    cholesterol_mg: getNutrient('CHOL-'),
    sodium_mg: getNutrient('NA'),
    total_carbs_g: getNutrient('CHO-'),
    dietary_fiber_g: getNutrient('FIBTSW'),
    total_sugars_g: getNutrient('SUGAR'),
    added_sugars_g: getNutrient('SUGAD'),
    protein_g: getNutrient('PRO-'),
    vitamin_d_mcg: getNutrient('VITD'),
    calcium_mg: getNutrient('CA'),
    iron_mg: getNutrient('FE'),
    potassium_mg: getNutrient('K'),
    serving_size: nutr.servingSize ? `${nutr.servingSize.quantity} ${nutr.servingSize.unitOfMeasure?.name || ''}`.trim() : '',
    servings_per_container: nutr.servingsPerPackage?.value || null,
  } : null;

  // Extract allergens
  const allergens = (p.allergens || []).map(a => a.name).filter(Boolean);
  const allergensDescription = p.allergensDescription || '';

  // Extract ingredients
  const ingredients = nutr?.ingredientStatement || '';

  // All images
  const allImages = (p.images || []).flatMap(img =>
    (img.sizes || []).filter(s => s.size === 'large').map(s => s.url)
  );

  return {
    name: p.description || '',
    brand: p.brand || '',
    upc: p.upc || '',
    productId: p.productId || '',
    size: item.size || '',
    price: item.price?.regular || null,
    salePrice: item.price?.promo || null,
    image: img?.url || '',
    images: allImages,
    aisle: p.aisleLocations?.[0]?.description || '',
    aisleNumber: p.aisleLocations?.[0]?.number || '',
    aisleDetail: p.aisleLocations?.[0] || null,
    department: p.categories?.[0] || '',
    temperature: p.temperature?.indicator || '',
    countryOrigin: p.countryOrigin || '',
    snapEligible: p.snapEligible || false,
    organic: p.organicClaimName === 'YES',
    nutrition: nutrition,
    ingredients: ingredients,
    allergens: allergens,
    allergensDescription: allergensDescription,
    rating: p.ratingsAndReviews?.averageOverallRating || null,
    reviewCount: p.ratingsAndReviews?.totalReviewCount || 0,
    stockLevel: item.inventory?.stockLevel || '',
    fulfillment: item.fulfillment || {},
    soldBy: item.soldBy || '',
    weight: p.itemInformation?.grossWeight || '',
    dimensions: p.itemInformation ? {
      depth: p.itemInformation.depth,
      height: p.itemInformation.height,
      width: p.itemInformation.width,
    } : null,
  };
}

async function main() {
  console.log('=== Kroger FULL Catalog Scraper ===');
  console.log(`Categories: ${CATEGORIES.length}`);
  console.log(`Location: ${LOCATION_ID}\n`);

  let token = await getAccessToken();
  let tokenAge = Date.now();
  let apiCalls = 1;

  const allProducts = new Map(); // UPC → product (dedup)

  for (let i = 0; i < CATEGORIES.length; i++) {
    const cat = CATEGORIES[i];

    // Refresh token every 25 minutes (expires in 30)
    if (Date.now() - tokenAge > 25 * 60 * 1000) {
      token = await getAccessToken();
      tokenAge = Date.now();
      apiCalls++;
    }

    // Paginate: fetch up to 250 products per category (5 pages of 50)
    let start = 1;
    let catTotal = 0;

    while (start <= 201) { // max 5 pages
      const url = `https://api.kroger.com/v1/products?filter.term=${encodeURIComponent(cat)}&filter.locationId=${LOCATION_ID}&filter.limit=50&filter.start=${start}`;
      const resp = await httpsRequest(url, {
        headers: { 'Authorization': `Bearer ${token}`, 'Accept': 'application/json' },
      });
      apiCalls++;

      if (resp.status === 401) {
        token = await getAccessToken();
        tokenAge = Date.now();
        apiCalls++;
        continue;
      }

      const products = resp.data?.data || [];
      if (products.length === 0) break;

      for (const p of products) {
        const key = p.upc || p.productId;
        if (key && !allProducts.has(key)) {
          allProducts.set(key, { ...extractProduct(p), category: cat });
        }
      }

      catTotal += products.length;
      start += 50;

      // If we got less than 50, no more pages
      if (products.length < 50) break;

      // Rate limit: 100ms between calls (10/sec)
      await new Promise(r => setTimeout(r, 100));
    }

    process.stdout.write(`\r[${i + 1}/${CATEGORIES.length}] ${cat.padEnd(25)} ${catTotal} results | Total: ${allProducts.size} unique | API: ${apiCalls}`);
  }

  // Save
  const products = Array.from(allProducts.values());
  const output = {
    store: 'kroger',
    store_name: 'Kroger',
    location_id: LOCATION_ID,
    scraped_at: new Date().toISOString(),
    api_calls: apiCalls,
    total: products.length,
    with_images: products.filter(p => p.image).length,
    with_prices: products.filter(p => p.price).length,
    products,
  };

  fs.writeFileSync('e:/Nixe/kroger_full_catalog.json', JSON.stringify(output, null, 2));

  console.log(`\n\n=== DONE ===`);
  console.log(`Total unique products: ${products.length}`);
  console.log(`With images: ${output.with_images}`);
  console.log(`With prices: ${output.with_prices}`);
  console.log(`API calls used: ${apiCalls} / 10,000`);

  // Department breakdown
  const depts = {};
  products.forEach(p => { const d = p.department || p.category; depts[d] = (depts[d] || 0) + 1; });
  console.log('\nTop departments:');
  Object.entries(depts).sort((a, b) => b[1] - a[1]).slice(0, 20)
    .forEach(([d, n]) => console.log(`  ${d}: ${n}`));
}

main().catch(e => { console.error('FATAL:', e.message); process.exit(1); });
