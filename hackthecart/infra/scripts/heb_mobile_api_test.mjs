// H-E-B Mobile API — FULL CATALOG SCRAPER
// Endpoint: api-edge.heb-ecom-api.hebdigital-prd.com/graphql
// NO Incapsula, NO auth, NO browser — pure HTTP

import fs from 'fs';

const API = 'https://api-edge.heb-ecom-api.hebdigital-prd.com/graphql';
const HEADERS = {
  'content-type': 'application/json',
  'user-agent': 'MyHEB/5.9.0.60733 (iOS 18.7.2; iPhone16,2) CFNetwork/1.0 Darwin/24.6.0',
};
const STORE_ID = 744;
const SEARCH_HASH = 'a723225732e31edad1e7ab28f26177b57e7257c7f457b714d77951f56c85e63e';

function extractProducts(data) {
  const products = [];
  const layout = data?.data?.productSearchPageV2?.layout;
  if (!layout?.visualComponents) return products;

  for (const comp of layout.visualComponents) {
    if (comp.__typename === 'SearchGridV2' && comp.items) {
      for (const item of comp.items) {
        if (item.__typename === 'Product') products.push(item);
      }
    }
    // Also check nested grids
    if (comp.items) {
      for (const item of comp.items) {
        if (item?.__typename === 'Product') {
          if (!products.find(p => p.productId === item.productId)) {
            products.push(item);
          }
        }
      }
    }
  }
  return products;
}

async function searchProducts(query, pageSize = 50) {
  const body = {
    operationName: 'ProductSearchPageV2',
    variables: {
      isAuthenticated: false,
      params: { doNotSuggestPhrase: false, pageSize, query, shoppingContext: 'CURBSIDE_PICKUP', storeId: STORE_ID },
      searchMode: 'MAIN_SEARCH',
      searchPageLayout: 'MOBILE_SEARCH_PAGE_LAYOUT',
      shoppingContext: 'CURBSIDE_PICKUP',
      storeId: STORE_ID, storeIdID: String(STORE_ID), storeIdString: String(STORE_ID),
    },
    extensions: { persistedQuery: { version: 1, sha256Hash: SEARCH_HASH } },
  };
  const resp = await fetch(API, { method: 'POST', headers: HEADERS, body: JSON.stringify(body) });
  return resp.json();
}

// ============ MAIN ============
const start = Date.now();
console.log('=== H-E-B MOBILE API — FULL CATALOG SCRAPER ===');
console.log('No Incapsula. No auth. No browser. Pure HTTP.\n');

// 200+ search terms to maximize product coverage
const searchTerms = [
  // Dairy
  'milk', 'cheese', 'yogurt', 'butter', 'cream', 'eggs', 'sour cream', 'cottage cheese',
  'cream cheese', 'whipped cream', 'half and half', 'oat milk', 'almond milk',
  // Meat
  'chicken', 'beef', 'pork', 'turkey', 'ground beef', 'steak', 'bacon', 'sausage', 'ham',
  'hot dogs', 'lunch meat', 'deli meat', 'chicken breast', 'chicken thigh', 'ribs',
  // Seafood
  'shrimp', 'salmon', 'fish', 'tuna', 'tilapia', 'crab', 'lobster', 'catfish',
  // Produce
  'apple', 'banana', 'orange', 'strawberry', 'blueberry', 'grape', 'watermelon', 'avocado',
  'tomato', 'potato', 'onion', 'lettuce', 'broccoli', 'carrots', 'celery', 'cucumber',
  'bell pepper', 'spinach', 'mushroom', 'corn', 'green beans', 'cabbage', 'garlic', 'lemon', 'lime',
  // Bakery
  'bread', 'tortilla', 'buns', 'rolls', 'bagels', 'croissant', 'muffins', 'donuts', 'cake',
  // Pantry
  'rice', 'pasta', 'cereal', 'oatmeal', 'flour', 'sugar', 'oil', 'vinegar', 'beans',
  'canned tomatoes', 'soup', 'broth', 'sauce', 'salsa', 'ketchup', 'mustard', 'mayo',
  'peanut butter', 'jelly', 'honey', 'syrup', 'pancake mix', 'mac and cheese',
  // Snacks
  'chips', 'crackers', 'cookies', 'candy', 'chocolate', 'granola bars', 'nuts', 'popcorn',
  'pretzels', 'trail mix', 'fruit snacks', 'jerky',
  // Beverages
  'water', 'soda', 'juice', 'coffee', 'tea', 'energy drink', 'sports drink', 'lemonade',
  'sparkling water', 'coconut water',
  // Alcohol
  'beer', 'wine', 'tequila', 'vodka', 'whiskey', 'rum', 'hard seltzer',
  // Frozen
  'frozen pizza', 'ice cream', 'frozen vegetables', 'frozen fruit', 'frozen meals',
  'frozen chicken', 'frozen shrimp', 'popsicles', 'frozen waffles',
  // Baby
  'baby food', 'baby formula', 'diapers', 'baby wipes', 'baby cereal',
  // Health & Beauty
  'shampoo', 'conditioner', 'body wash', 'soap', 'toothpaste', 'deodorant',
  'lotion', 'sunscreen', 'vitamins', 'pain relief', 'allergy medicine',
  // Household
  'paper towels', 'toilet paper', 'trash bags', 'laundry detergent', 'dish soap',
  'bleach', 'cleaning spray', 'sponge', 'aluminum foil', 'plastic wrap',
  // Pet
  'dog food', 'cat food', 'cat litter', 'dog treats',
  // HEB brands
  'H-E-B', 'Hill Country Fare', 'Central Market', 'Mi Tienda',
  // Dietary
  'organic', 'gluten free', 'vegan', 'keto', 'sugar free', 'low sodium',
  // Spices
  'salt', 'pepper', 'cumin', 'paprika', 'cinnamon', 'garlic powder',
  // Condiments
  'ranch', 'bbq sauce', 'hot sauce', 'soy sauce', 'olive oil',
  // Deli
  'rotisserie chicken', 'potato salad', 'hummus', 'guacamole',
];

console.log(`Searching ${searchTerms.length} terms in parallel...\n`);

const bulkStart = Date.now();

// Fire ALL searches simultaneously
const allResults = await Promise.all(
  searchTerms.map(term => searchProducts(term, 50).catch(e => ({ error: e.message })))
);

const allProducts = new Map();
let totalHits = 0;
let errors = 0;

allResults.forEach((result, i) => {
  if (result.error) { errors++; return; }
  const prods = extractProducts(result);
  totalHits += prods.length;

  prods.forEach(p => {
    if (p.productId && !allProducts.has(p.productId)) {
      const sku = p.skus?.[0];
      const curbPrice = sku?.contextPrices?.find(cp => cp.contextType === 'CURBSIDE_PICKUP');
      const onlinePrice = sku?.contextPrices?.find(cp => cp.contextType === 'ONLINE');
      const price = curbPrice || onlinePrice || sku?.contextPrices?.[0];

      allProducts.set(p.productId, {
        id: p.productId,
        name: p.displayName || '',
        brand: p.brand?.name || '',
        category: p.productCategory?.name || '',
        price: price?.listPrice?.amount || null,
        salePrice: price?.salePrice?.amount || null,
        unitPrice: price?.unitPrice?.price?.amount || null,
        unitSize: price?.unitPrice?.size || '',
        size: sku?.customerFriendlySize || '',
        snap_ebt: sku?.isEbtSnapProduct || false,
        image: (p.carouselImageUrls || [])[0] || '',
        available: sku?.productAvailability?.available || false,
        upc: sku?.upc || sku?.id || '',
      });
    }
  });
});

const bulkMs = Date.now() - bulkStart;
console.log(`${searchTerms.length} parallel searches completed in ${bulkMs}ms (${(bulkMs/1000).toFixed(1)}s)`);
console.log(`Total search hits: ${totalHits}`);
console.log(`Unique products: ${allProducts.size}`);
console.log(`Errors: ${errors}`);

// Save JSON
const output = [...allProducts.values()];
fs.mkdirSync('hackthecart/infra/scripts/heb_data', { recursive: true });
fs.writeFileSync('hackthecart/infra/scripts/heb_data/heb_mobile_products.json',
  JSON.stringify(output, null, 2));

// Save CSV
let csv = 'id,name,brand,category,price,sale_price,unit_price,size,snap_ebt,available,upc,image\n';
output.forEach(p => {
  csv += [
    p.id,
    `"${(p.name||'').replace(/"/g, '""')}"`,
    `"${(p.brand||'').replace(/"/g, '""')}"`,
    `"${(p.category||'').replace(/"/g, '""')}"`,
    p.price ?? '',
    p.salePrice ?? '',
    p.unitPrice ?? '',
    `"${p.size}"`,
    p.snap_ebt,
    p.available,
    p.upc,
    p.image,
  ].join(',') + '\n';
});
fs.writeFileSync('hackthecart/infra/scripts/heb_data/heb_mobile_products.csv', csv);

// Stats
const prices = output.filter(p => p.price).map(p => p.price);
const snapCount = output.filter(p => p.snap_ebt).length;
const saleCount = output.filter(p => p.salePrice).length;
const brands = [...new Set(output.map(p => p.brand).filter(Boolean))];
const categories = [...new Set(output.map(p => p.category).filter(Boolean))];

console.log(`\n=== STATS ===`);
console.log(`Price range: $${Math.min(...prices).toFixed(2)} - $${Math.max(...prices).toFixed(2)}`);
console.log(`Average price: $${(prices.reduce((a,b)=>a+b,0)/prices.length).toFixed(2)}`);
console.log(`SNAP/EBT eligible: ${snapCount}`);
console.log(`On sale: ${saleCount}`);
console.log(`Brands: ${brands.length}`);
console.log(`Categories: ${categories.length}`);

const totalMs = Date.now() - start;
console.log(`\nTotal time: ${totalMs}ms (${(totalMs/1000).toFixed(1)}s)`);
console.log(`\n=== SAVED ${output.length} PRODUCTS TO heb_data/ ===`);
