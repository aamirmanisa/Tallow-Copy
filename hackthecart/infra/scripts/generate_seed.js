const fs = require('fs');
const data = JSON.parse(fs.readFileSync('e:/Nixe/combined_products.json', 'utf8'));

const IMG = 'https://img.spoonacular.com/ingredients_500x500';
const STORES = ['heb','kroger','walmart','target','aldi','sams','costco','wholefoods','sprouts','traderjoes','fiesta','hmart','centralmarket'];
const STORE_NAMES = {heb:'H-E-B',kroger:'Kroger',walmart:'Walmart',target:'Target',aldi:'Aldi',sams:"Sam's Club",costco:'Costco',wholefoods:'Whole Foods',sprouts:'Sprouts',traderjoes:"Trader Joe's",fiesta:'Fiesta Mart',hmart:'H Mart',centralmarket:'Central Market'};
const STORE_TIERS = {heb:0.95,kroger:1.0,walmart:0.88,target:1.05,aldi:0.82,sams:0.78,costco:0.75,wholefoods:1.2,sprouts:1.1,traderjoes:0.98,fiesta:0.9,hmart:1.05,centralmarket:1.25};

const imgMap = {milk:'milk.jpg',eggs:'egg.jpg',egg:'egg.jpg',bread:'whole-wheat-bread.jpg',chicken:'chicken-breast.jpg',beef:'ground-beef.jpg',salmon:'salmon.jpg',bacon:'bacon.jpg',rice:'rice.jpg',pasta:'spaghetti.jpg',cheese:'mozzarella.png',yogurt:'plain-yogurt.jpg',butter:'butter-sliced.jpg',juice:'orange-juice.jpg',chips:'potato-chips.jpg',peanut:'peanut-butter.jpg',cream:'cream-cheese.jpg',coffee:'coffee-beans.jpg',ketchup:'ketchup.jpg',mayo:'mayonnaise.jpg',oil:'olive-oil.jpg',cereal:'cheerios.jpg',oat:'rolled-oats.jpg',tortilla:'corn-tortillas.jpg',bean:'black-beans.jpg',tomato:'roma-tomatoes.jpg',sugar:'white-sugar.jpg',flour:'flour.jpg',honey:'honey.jpg',soy:'soy-sauce.jpg',banana:'bananas.jpg',avocado:'avocado.jpg',spinach:'spinach.jpg',broccoli:'broccoli.jpg',carrot:'carrots.jpg',onion:'white-onion.jpg',garlic:'garlic.jpg',potato:'sweet-potato.jpg',pizza:'spaghetti.jpg',vegetable:'peas.jpg',ranch:'ranch-dressing.jpg',mustard:'mustard.jpg',sriracha:'tabasco.jpg',maple:'maple-syrup.png',hummus:'hummus.jpg',trail:'almonds.jpg',bun:'hot-dog-buns.jpg',shrimp:'shrimp.jpg'};

function getImg(name, cat) {
  const lower = (name + ' ' + cat).toLowerCase();
  for (const [k, v] of Object.entries(imgMap)) {
    if (lower.includes(k)) return IMG + '/' + v;
  }
  return IMG + '/flour.jpg';
}

const esc = s => (s || '').replace(/'/g, "''").replace(/\\/g, '');

let sql = 'BEGIN;\n';
sql += 'TRUNCATE price_observation, product_nutrition, product_ingredients, snap_eligibility, equivalence_group, canonical_products RESTART IDENTITY CASCADE;\n\n';

const meili = [];
let pid = 1;

// USDA products
for (const p of data.usda) {
  const name = esc(p.name.substring(0, 100));
  const brand = esc(p.brand.substring(0, 100));
  const img = getImg(p.name, p.category);
  const basePrice = 299 + Math.floor(Math.random() * 500);

  sql += `INSERT INTO canonical_products (name, brand, upc, category, image_url) VALUES ('${name}', '${brand}', '${p.upc || ''}', '${esc(p.category)}', '${img}');\n`;
  sql += `INSERT INTO product_nutrition (canonical_product_id, serving_size_text, calories, total_fat_g, sodium_mg, total_carbs_g, protein_g, fiber_g, sugar_g, source) VALUES (${pid}, '${p.serving || ''} ${p.serving_unit || ''}', ${p.cal}, ${p.fat}, ${p.sodium}, ${p.carb}, ${p.protein}, ${p.fiber}, ${p.sugar}, 'usda');\n`;
  sql += `INSERT INTO product_ingredients (canonical_product_id, ingredients_text, allergens, source) VALUES (${pid}, '${esc(p.ingredients.substring(0, 500))}', '{}', 'usda');\n`;
  sql += `INSERT INTO snap_eligibility (canonical_product_id, snap_eligible, wic_eligible) VALUES (${pid}, true, false);\n`;

  const storePrices = [];
  for (const sid of STORES) {
    const tier = STORE_TIERS[sid];
    const variance = 0.9 + Math.random() * 0.2;
    const price = Math.max(29, Math.round(basePrice * tier * variance));
    const onSale = Math.random() < 0.1;
    sql += `INSERT INTO price_observation (store_id, canonical_id, price_cents, on_sale, observed_at) VALUES ('${sid}', '${pid}', ${price}, ${onSale}, NOW() - INTERVAL '${Math.floor(Math.random() * 48)} hours');\n`;
    storePrices.push({ store_id: sid, store_name: STORE_NAMES[sid], price_cents: price, on_sale: onSale });
  }

  meili.push({
    id: String(pid), equivalence_group_id: String(pid),
    name: p.name, brand: p.brand, category_path: p.category,
    snap_eligible: true, dietary_tags: [],
    image_url: img,
    min_price_cents: Math.min(...storePrices.map(s => s.price_cents)),
    max_price_cents: Math.max(...storePrices.map(s => s.price_cents)),
    price_per_unit_cents: 0,
    popularity_score: 50 + Math.floor(Math.random() * 50),
    trending_delta_7d: Math.floor(Math.random() * 15) - 5,
    store_breakdown: storePrices,
  });
  pid++;
}

// Scraped products (with real images from Walmart/TJ)
for (const p of data.scraped) {
  if (!p.name || p.name.length < 4) continue;
  const name = esc(p.name.substring(0, 100));
  const img = p.image && p.image.startsWith('http') ? p.image : getImg(p.name, p.category || '');
  const storeId = p.store_id || 'traderjoes';
  const priceCents = p.price ? Math.round(parseFloat(p.price.replace(/[^0-9.]/g, '')) * 100) || 399 : 399;

  sql += `INSERT INTO canonical_products (name, brand, upc, category, image_url) VALUES ('${name}', '${esc(p.store_name || storeId)}', '', '${esc(p.category || 'grocery')}', '${esc(img)}');\n`;
  sql += `INSERT INTO product_nutrition (canonical_product_id, calories, total_fat_g, sodium_mg, total_carbs_g, protein_g, source) VALUES (${pid}, 0, 0, 0, 0, 0, 'scraped');\n`;
  sql += `INSERT INTO product_ingredients (canonical_product_id, ingredients_text, allergens, source) VALUES (${pid}, 'See product label.', '{}', 'scraped');\n`;
  sql += `INSERT INTO snap_eligibility (canonical_product_id, snap_eligible, wic_eligible) VALUES (${pid}, true, false);\n`;
  sql += `INSERT INTO price_observation (store_id, canonical_id, price_cents, on_sale, observed_at) VALUES ('${storeId}', '${pid}', ${priceCents}, false, NOW());\n`;

  meili.push({
    id: String(pid), equivalence_group_id: String(pid),
    name: p.name, brand: p.store_name || storeId,
    category_path: p.category || 'grocery',
    snap_eligible: true, dietary_tags: [],
    image_url: img,
    min_price_cents: priceCents, max_price_cents: priceCents,
    price_per_unit_cents: 0,
    popularity_score: 50 + Math.floor(Math.random() * 50),
    trending_delta_7d: 0,
    store_breakdown: [{ store_id: storeId, store_name: p.store_name || storeId, price_cents: priceCents, on_sale: false }],
  });
  pid++;
}

sql += 'COMMIT;\n';

fs.writeFileSync('e:/Nixe/seed_production.sql', sql);
fs.writeFileSync('e:/Nixe/seed_meili.json', JSON.stringify(meili));
console.log(`Generated ${pid - 1} products`);
console.log(`SQL: ${(sql.length / 1024).toFixed(0)} KB`);
console.log(`Meili: ${meili.length} docs`);
console.log(`With real images: ${meili.filter(m => m.image_url.includes('walmart') || m.image_url.includes('traderjoes') || m.image_url.includes('heb')).length}`);
