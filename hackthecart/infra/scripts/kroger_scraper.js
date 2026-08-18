/**
 * Kroger API Product Scraper
 * Pulls the full Houston Kroger product catalog via their official API.
 * Free tier: 10,000 calls/day — enough for ~5,000 products per run.
 */
const https = require('https');
const fs = require('fs');

const CLIENT_ID = process.env.KROGER_CLIENT_ID;
const CLIENT_SECRET = process.env.KROGER_CLIENT_SECRET;
if (!CLIENT_ID || !CLIENT_SECRET) {
  throw new Error('KROGER_CLIENT_ID and KROGER_CLIENT_SECRET must be set');
}
const HOUSTON_ZIP = '77406';
const LOCATION_ID = '03400397'; // Kroger Marketplace Richmond TX

const CATEGORIES = [
  'milk', 'eggs', 'bread', 'chicken breast', 'ground beef', 'ground turkey',
  'rice', 'pasta', 'spaghetti', 'cheese cheddar', 'cheese mozzarella', 'cream cheese',
  'yogurt', 'greek yogurt', 'butter', 'sour cream', 'heavy cream', 'cottage cheese',
  'orange juice', 'apple juice', 'coffee', 'tea', 'water', 'soda',
  'chips', 'crackers', 'cookies', 'trail mix', 'nuts', 'hummus',
  'cereal', 'oatmeal', 'granola', 'pancake mix', 'maple syrup',
  'banana', 'avocado', 'strawberries', 'blueberries', 'apples', 'grapes', 'oranges', 'lemons',
  'broccoli', 'carrots', 'celery', 'onion', 'garlic', 'tomatoes', 'potatoes', 'sweet potatoes',
  'spinach', 'lettuce', 'bell pepper', 'cucumber', 'corn', 'mushrooms', 'zucchini',
  'bacon', 'salmon', 'shrimp', 'sausage', 'pork', 'ham',
  'tortilla', 'bagels', 'hamburger buns', 'hot dog buns', 'sourdough',
  'peanut butter', 'jelly', 'honey', 'olive oil', 'canola oil', 'vegetable oil',
  'black beans', 'pinto beans', 'diced tomatoes', 'tomato sauce', 'chicken broth', 'beef broth',
  'flour', 'sugar', 'brown sugar', 'baking powder', 'vanilla extract',
  'ketchup', 'mustard', 'mayonnaise', 'ranch dressing', 'hot sauce', 'soy sauce', 'bbq sauce',
  'ice cream', 'frozen pizza', 'frozen vegetables', 'frozen fruit', 'chicken nuggets', 'french fries',
  'turkey deli', 'rotisserie chicken', 'sliced cheese',
  'almond milk', 'oat milk',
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
    headers: {
      'Content-Type': 'application/x-www-form-urlencoded',
      'Authorization': `Basic ${auth}`,
    },
    body: 'grant_type=client_credentials&scope=product.compact',
  });
  return resp.data.access_token;
}

async function searchProducts(token, term, start = 1) {
  const url = `https://api.kroger.com/v1/products?filter.term=${encodeURIComponent(term)}&filter.locationId=${LOCATION_ID}&filter.limit=50&filter.start=${start}`;
  const resp = await httpsRequest(url, {
    headers: {
      'Authorization': `Bearer ${token}`,
      'Accept': 'application/json',
    },
  });

  if (resp.status === 401) {
    return { expired: true };
  }
  if (resp.status !== 200) {
    return { error: resp.status, data: [] };
  }
  return resp.data;
}

function extractProduct(p) {
  const item = p.items?.[0] || {};
  const largeImg = p.images?.find(i => i.perspective === 'front')?.sizes?.find(s => s.size === 'large');
  const medImg = p.images?.find(i => i.perspective === 'front')?.sizes?.find(s => s.size === 'medium');
  const img = largeImg || medImg || p.images?.[0]?.sizes?.[0];

  return {
    name: p.description || '',
    brand: p.brand || '',
    upc: p.upc || '',
    productId: p.productId || '',
    size: item.size || '',
    price: item.price?.regular || null,
    salePrice: item.price?.promo || null,
    image: img?.url || '',
    aisle: p.aisleLocations?.[0]?.description || '',
    aisleNumber: p.aisleLocations?.[0]?.number || '',
    department: p.categories?.[0] || '',
    temperature: p.temperature?.indicator || '',
    snap: true, // Kroger accepts SNAP for eligible items
  };
}

async function main() {
  console.log('=== Kroger Product Scraper ===');
  console.log(`Store: ${LOCATION_ID} (Houston area)`);
  console.log(`Categories: ${CATEGORIES.length}\n`);

  let token = await getAccessToken();
  console.log(`Token obtained (${token.length} chars)\n`);

  const allProducts = [];
  const seen = new Set();
  let apiCalls = 0;

  for (let i = 0; i < CATEGORIES.length; i++) {
    const cat = CATEGORIES[i];
    process.stdout.write(`[${i + 1}/${CATEGORIES.length}] ${cat}...`);

    let result = await searchProducts(token, cat);
    apiCalls++;

    // Handle token expiry
    if (result.expired) {
      token = await getAccessToken();
      apiCalls++;
      result = await searchProducts(token, cat);
      apiCalls++;
    }

    const products = result.data || [];
    let newCount = 0;

    for (const p of products) {
      const key = p.upc || p.productId;
      if (!key || seen.has(key)) continue;
      seen.add(key);
      allProducts.push({ ...extractProduct(p), category: cat });
      newCount++;
    }

    console.log(` ${products.length} found, ${newCount} new (total: ${allProducts.length})`);

    // Rate limit: ~2 req/sec
    await new Promise(r => setTimeout(r, 500));
  }

  // Save results
  const output = {
    store: 'kroger',
    store_name: 'Kroger',
    location_id: LOCATION_ID,
    scraped_at: new Date().toISOString(),
    api_calls: apiCalls,
    total: allProducts.length,
    with_images: allProducts.filter(p => p.image).length,
    with_prices: allProducts.filter(p => p.price).length,
    with_upc: allProducts.filter(p => p.upc).length,
    products: allProducts,
  };

  fs.writeFileSync('e:/Nixe/kroger_products.json', JSON.stringify(output, null, 2));

  console.log(`\n=== DONE ===`);
  console.log(`Total products: ${allProducts.length}`);
  console.log(`With images: ${output.with_images}`);
  console.log(`With prices: ${output.with_prices}`);
  console.log(`With UPC: ${output.with_upc}`);
  console.log(`API calls used: ${apiCalls}`);
  console.log(`Saved to e:/Nixe/kroger_products.json`);

  // Print samples
  console.log('\nSample products:');
  allProducts.slice(0, 5).forEach(p => {
    console.log(`  ${p.name} | ${p.brand} | $${p.price} | ${p.size} | ${p.aisle}`);
  });
}

main().catch(e => { console.error('FATAL:', e.message); process.exit(1); });
