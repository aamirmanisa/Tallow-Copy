/**
 * AUTO-CATEGORIZE + DIETARY TAG ALL 79K PRODUCTS
 * Analyzes product name, department, ingredients to assign:
 *   - Category path (e.g., "dairy.milk.whole")
 *   - Dietary tags (vegan, vegetarian, gluten-free, organic, keto, etc.)
 *   - Allergens (milk, eggs, wheat, peanuts, tree nuts, soy, fish, shellfish, sesame)
 *
 * Updates Meilisearch index with new categories + filters.
 *
 * Usage: node categorize_products.mjs [--dry-run]
 */
import https from 'https';
import { readFileSync, writeFileSync } from 'fs';
import path from 'path';

const DRY_RUN = process.argv.includes('--dry-run');
const SSH_KEY = (process.env.HOME || process.env.USERPROFILE) + '/.ssh/hackthecart_deploy';
const SERVER = 'root@204.168.219.219';
const MEILI_KEY = 'c299deec78c7b31d3d0db75b5aa25c5c';
const MEILI_URL = 'http://127.0.0.1:7700';

// ============================================================
// CATEGORY RULES — keyword → category path
// ============================================================
const CATEGORY_RULES = [
  // DAIRY
  { match: /\b(whole milk|2% milk|1% milk|skim milk|fat free milk|lowfat milk|reduced fat milk)\b/i, cat: 'dairy.milk' },
  { match: /\b(oat milk|almond milk|soy milk|coconut milk|cashew milk|rice milk|flax milk)\b/i, cat: 'dairy.milk.plant-based' },
  { match: /\b(chocolate milk|strawberry milk|flavored milk)\b/i, cat: 'dairy.milk.flavored' },
  { match: /\bmilk\b/i, cat: 'dairy.milk' },
  { match: /\b(cheddar|mozzarella|parmesan|swiss|provolone|gouda|brie|colby|monterey|pepper jack|american cheese)\b/i, cat: 'dairy.cheese' },
  { match: /\b(shredded cheese|sliced cheese|block cheese|string cheese|cheese stick)\b/i, cat: 'dairy.cheese' },
  { match: /\b(cream cheese|cottage cheese|ricotta|feta|goat cheese|blue cheese|queso fresco)\b/i, cat: 'dairy.cheese' },
  { match: /\bcheese\b/i, cat: 'dairy.cheese' },
  { match: /\b(greek yogurt|yogurt|yoghurt|skyr|kefir)\b/i, cat: 'dairy.yogurt' },
  { match: /\b(butter|margarine|spread|ghee)\b/i, cat: 'dairy.butter' },
  { match: /\b(eggs?|egg whites|liquid egg)\b/i, cat: 'dairy.eggs' },
  { match: /\b(sour cream|heavy cream|whipping cream|half and half|half & half|coffee creamer|creamer)\b/i, cat: 'dairy.cream' },

  // PRODUCE - FRUIT
  { match: /\b(banana|apple|orange|strawberr|blueberr|raspberr|blackberr|grape|watermelon|cantaloupe|honeydew)\b/i, cat: 'produce.fruit' },
  { match: /\b(pineapple|mango|peach|pear|plum|nectarine|kiwi|cherry|pomegranate|fig|date|coconut)\b/i, cat: 'produce.fruit' },
  { match: /\b(avocado|lemon|lime|grapefruit)\b/i, cat: 'produce.fruit' },

  // PRODUCE - VEGETABLE
  { match: /\b(tomato|potato|sweet potato|onion|garlic|ginger|lettuce|spinach|kale|arugula)\b/i, cat: 'produce.vegetable' },
  { match: /\b(broccoli|cauliflower|carrot|celery|cucumber|zucchini|squash|eggplant)\b/i, cat: 'produce.vegetable' },
  { match: /\b(bell pepper|jalapeno|mushroom|corn|green bean|pea|asparagus|cabbage|radish)\b/i, cat: 'produce.vegetable' },
  { match: /\b(cilantro|basil|mint|parsley|rosemary|thyme|dill|herb)\b/i, cat: 'produce.herbs' },
  { match: /\b(salad kit|salad mix|spring mix|coleslaw)\b/i, cat: 'produce.salad' },

  // MEAT
  { match: /\b(chicken breast|chicken thigh|chicken wing|chicken drumstick|whole chicken|rotisserie|chicken tender|ground chicken)\b/i, cat: 'meat.poultry' },
  { match: /\b(ground beef|steak|ribeye|sirloin|filet|chuck|brisket|flank|skirt|ground round)\b/i, cat: 'meat.beef' },
  { match: /\b(pork chop|pork loin|pork tenderloin|pork shoulder|pulled pork|ground pork)\b/i, cat: 'meat.pork' },
  { match: /\b(bacon|turkey bacon|canadian bacon|pancetta|prosciutto)\b/i, cat: 'meat.pork' },
  { match: /\b(sausage|italian sausage|bratwurst|kielbasa|chorizo|hot dog|frankfurter)\b/i, cat: 'meat.sausage' },
  { match: /\b(ham|turkey breast|ground turkey|cornish hen|duck|lamb|veal|bison)\b/i, cat: 'meat.other' },
  { match: /\b(deli meat|lunch meat|salami|pepperoni|bologna|sliced turkey|sliced ham)\b/i, cat: 'deli.meat' },

  // SEAFOOD
  { match: /\b(salmon|tuna|shrimp|cod|tilapia|catfish|trout|mahi|swordfish|halibut|bass|snapper)\b/i, cat: 'seafood.fish' },
  { match: /\b(crab|lobster|scallop|clam|mussel|oyster|crawfish|camarones)\b/i, cat: 'seafood.shellfish' },
  { match: /\b(fish stick|breaded fish|fish fillet)\b/i, cat: 'seafood.prepared' },

  // BAKERY
  { match: /\b(white bread|wheat bread|whole grain|sourdough|rye bread|multigrain|gluten free bread)\b/i, cat: 'bakery.bread' },
  { match: /\bbread\b/i, cat: 'bakery.bread' },
  { match: /\b(tortilla|flour tortilla|corn tortilla|wrap|pita|naan|flatbread)\b/i, cat: 'bakery.tortillas' },
  { match: /\b(bagel|english muffin|bun|roll|croissant|biscuit)\b/i, cat: 'bakery.bread' },
  { match: /\b(muffin|donut|doughnut|pastry|danish|scone|cinnamon roll|pan dulce|concha)\b/i, cat: 'bakery.pastry' },
  { match: /\b(cake|cupcake|pie|cheesecake|brownie|cookie)\b/i, cat: 'bakery.dessert' },

  // PANTRY
  { match: /\b(white rice|brown rice|jasmine rice|basmati|wild rice|rice)\b/i, cat: 'pantry.grains' },
  { match: /\b(spaghetti|penne|rigatoni|fettuccine|linguine|rotini|macaroni|lasagna|pasta)\b/i, cat: 'pantry.pasta' },
  { match: /\b(ramen|udon|egg noodle|rice noodle|noodle)\b/i, cat: 'pantry.noodles' },
  { match: /\b(peanut butter|almond butter|jelly|jam|preserves|nutella|honey|maple syrup)\b/i, cat: 'pantry.spreads' },
  { match: /\b(olive oil|vegetable oil|canola oil|coconut oil|avocado oil|cooking oil|oil)\b/i, cat: 'pantry.oil' },
  { match: /\b(vinegar|balsamic|apple cider vinegar)\b/i, cat: 'pantry.vinegar' },
  { match: /\b(flour|sugar|brown sugar|powdered sugar|baking powder|baking soda|yeast|vanilla)\b/i, cat: 'pantry.baking' },
  { match: /\b(salt|pepper|seasoning|spice|cumin|paprika|cinnamon|garlic powder|onion powder|oregano)\b/i, cat: 'pantry.spices' },
  { match: /\b(tomato sauce|marinara|alfredo|pasta sauce|pesto)\b/i, cat: 'pantry.sauce' },
  { match: /\b(canned tomato|diced tomato|crushed tomato|tomato paste|salsa)\b/i, cat: 'pantry.canned' },
  { match: /\b(black bean|pinto bean|kidney bean|chickpea|lentil|refried bean)\b/i, cat: 'pantry.beans' },
  { match: /\b(chicken broth|beef broth|vegetable broth|stock|bouillon)\b/i, cat: 'pantry.broth' },
  { match: /\b(soup|chili|stew)\b/i, cat: 'pantry.soup' },
  { match: /\b(canned tuna|canned salmon|sardine|anchov)\b/i, cat: 'pantry.canned' },

  // BREAKFAST
  { match: /\b(cereal|cheerios|frosted flakes|corn flakes|raisin bran|granola)\b/i, cat: 'breakfast.cereal' },
  { match: /\b(oatmeal|instant oatmeal|cream of wheat|grits)\b/i, cat: 'breakfast.oatmeal' },
  { match: /\b(pancake|waffle|pancake mix|waffle mix|maple syrup)\b/i, cat: 'breakfast.pancake' },
  { match: /\b(pop tart|toaster strudel|breakfast bar|protein bar)\b/i, cat: 'breakfast.bars' },

  // SNACKS
  { match: /\b(potato chip|tortilla chip|pita chip|veggie chip|chip|doritos|lays|cheetos|fritos|pringles|ruffles|tostitos)\b/i, cat: 'snacks.chips' },
  { match: /\b(popcorn|microwave popcorn|kettle corn)\b/i, cat: 'snacks.popcorn' },
  { match: /\b(pretzel|cracker|goldfish|cheez.it|wheat thin|ritz)\b/i, cat: 'snacks.crackers' },
  { match: /\b(trail mix|mixed nuts|almond|cashew|peanut|walnut|pecan|pistachio|macadamia|sunflower seed)\b/i, cat: 'snacks.nuts' },
  { match: /\b(beef jerky|slim jim|meat stick)\b/i, cat: 'snacks.jerky' },
  { match: /\b(granola bar|protein bar|energy bar|kind bar|clif bar)\b/i, cat: 'snacks.bars' },
  { match: /\b(candy|chocolate|gummy|gum|mint|m&m|skittles|snickers|reese)\b/i, cat: 'snacks.candy' },
  { match: /\b(cookie|oreo|chips ahoy)\b/i, cat: 'snacks.cookies' },
  { match: /\b(hummus|guacamole|dip|salsa|queso)\b/i, cat: 'snacks.dips' },

  // FROZEN
  { match: /\b(frozen pizza|digiorno|totino|red baron|tombstone)\b/i, cat: 'frozen.pizza' },
  { match: /\b(ice cream|frozen yogurt|sherbet|sorbet|popsicle|blue bell|ben.*jerry|haagen)\b/i, cat: 'frozen.ice-cream' },
  { match: /\b(frozen vegetable|frozen broccoli|frozen corn|frozen pea)\b/i, cat: 'frozen.vegetables' },
  { match: /\b(frozen fruit|frozen strawberr|frozen blueberr|acai)\b/i, cat: 'frozen.fruit' },
  { match: /\b(frozen dinner|lean cuisine|healthy choice|stouffer|marie callender|tv dinner|pot pie)\b/i, cat: 'frozen.meals' },
  { match: /\b(chicken nugget|chicken strip|chicken patty|corn dog|fish stick)\b/i, cat: 'frozen.prepared' },
  { match: /\b(frozen waffle|frozen pancake|frozen french toast)\b/i, cat: 'frozen.breakfast' },
  { match: /\b(hot pocket|pizza roll|bagel bite|burrito|taquito|egg roll)\b/i, cat: 'frozen.snacks' },
  { match: /\b(frozen fries|tater tot|hash brown|onion ring|mozzarella stick)\b/i, cat: 'frozen.potatoes' },

  // BEVERAGES
  { match: /\b(water|spring water|purified water|distilled water)\b/i, cat: 'beverages.water' },
  { match: /\b(sparkling water|mineral water|seltzer|topo chico|la croix|perrier)\b/i, cat: 'beverages.sparkling-water' },
  { match: /\b(coca.cola|pepsi|sprite|dr.pepper|mountain dew|diet coke|coke zero|ginger ale|root beer|7up|soda|pop)\b/i, cat: 'beverages.soda' },
  { match: /\b(orange juice|apple juice|grape juice|cranberry juice|lemonade|fruit punch|juice)\b/i, cat: 'beverages.juice' },
  { match: /\b(coffee|ground coffee|coffee bean|instant coffee|k.cup|keurig|cold brew|espresso)\b/i, cat: 'beverages.coffee' },
  { match: /\b(tea|green tea|black tea|herbal tea|iced tea|chai)\b/i, cat: 'beverages.tea' },
  { match: /\b(energy drink|red bull|monster|celsius|bang|reign)\b/i, cat: 'beverages.energy' },
  { match: /\b(gatorade|powerade|body armor|sports drink|electrolyte)\b/i, cat: 'beverages.sports' },
  { match: /\b(protein shake|ensure|boost|slim fast)\b/i, cat: 'beverages.nutrition' },
  { match: /\b(kombucha|coconut water|aloe vera)\b/i, cat: 'beverages.specialty' },
  { match: /\b(beer|craft beer|ipa|lager|ale|stout|bud light|miller|modelo|corona|michelob)\b/i, cat: 'beverages.beer' },
  { match: /\b(wine|red wine|white wine|rose|champagne|prosecco|moscato|cabernet|chardonnay|merlot|pinot)\b/i, cat: 'beverages.wine' },
  { match: /\b(vodka|whiskey|bourbon|rum|tequila|gin|brandy|cognac|scotch|mezcal)\b/i, cat: 'beverages.spirits' },

  // CONDIMENTS
  { match: /\b(ketchup|catsup)\b/i, cat: 'condiments.sauce' },
  { match: /\b(mustard|dijon|yellow mustard|honey mustard)\b/i, cat: 'condiments.sauce' },
  { match: /\b(mayonnaise|mayo|miracle whip)\b/i, cat: 'condiments.sauce' },
  { match: /\b(hot sauce|sriracha|tabasco|cholula|frank.s)\b/i, cat: 'condiments.hot-sauce' },
  { match: /\b(soy sauce|teriyaki|oyster sauce|fish sauce|hoisin|worcestershire)\b/i, cat: 'condiments.asian-sauce' },
  { match: /\b(bbq sauce|steak sauce|a1)\b/i, cat: 'condiments.bbq' },
  { match: /\b(salad dressing|ranch|italian dressing|caesar|thousand island|vinaigrette)\b/i, cat: 'condiments.dressing' },
  { match: /\b(pickle|relish|olive|caper|pepperoncini)\b/i, cat: 'condiments.pickles' },

  // BABY
  { match: /\b(baby food|infant|toddler food|baby cereal|baby snack|gerber|beech.nut)\b/i, cat: 'baby.food' },
  { match: /\b(baby formula|infant formula|enfamil|similac)\b/i, cat: 'baby.formula' },
  { match: /\b(diaper|pull.up|huggies|pampers|luvs)\b/i, cat: 'baby.diapers' },
  { match: /\b(baby wipe|wipe)\b/i, cat: 'baby.wipes' },

  // HOUSEHOLD
  { match: /\b(paper towel|bounty|viva)\b/i, cat: 'household.paper' },
  { match: /\b(toilet paper|bathroom tissue|charmin|cottonelle|scott)\b/i, cat: 'household.paper' },
  { match: /\b(tissue|kleenex|puffs)\b/i, cat: 'household.paper' },
  { match: /\b(trash bag|garbage bag|glad|hefty)\b/i, cat: 'household.bags' },
  { match: /\b(aluminum foil|plastic wrap|parchment|zip.?lock|sandwich bag)\b/i, cat: 'household.wrap' },
  { match: /\b(laundry detergent|fabric softener|dryer sheet|bleach|stain remover|tide|gain|downy)\b/i, cat: 'household.laundry' },
  { match: /\b(dish soap|dishwasher|dawn|cascade|finish)\b/i, cat: 'household.dish' },
  { match: /\b(cleaner|disinfectant|lysol|clorox|windex|mr.clean|pine.sol)\b/i, cat: 'household.cleaning' },
  { match: /\b(air freshener|candle|febreze|glade)\b/i, cat: 'household.air' },

  // HEALTH & BEAUTY
  { match: /\b(shampoo|conditioner|head.shoulders|pantene|dove|tresemme)\b/i, cat: 'health.hair' },
  { match: /\b(body wash|bar soap|dove|irish spring|dial)\b/i, cat: 'health.body' },
  { match: /\b(deodorant|antiperspirant|old spice|secret|degree)\b/i, cat: 'health.deodorant' },
  { match: /\b(toothpaste|toothbrush|mouthwash|dental floss|crest|colgate|listerine)\b/i, cat: 'health.oral' },
  { match: /\b(lotion|moisturizer|sunscreen|lip balm|chapstick)\b/i, cat: 'health.skin' },
  { match: /\b(vitamin|multivitamin|vitamin d|vitamin c|fish oil|probiotic|supplement)\b/i, cat: 'health.vitamins' },
  { match: /\b(ibuprofen|acetaminophen|aspirin|tylenol|advil|aleve)\b/i, cat: 'health.pain' },
  { match: /\b(allergy|zyrtec|claritin|benadryl|allegra)\b/i, cat: 'health.allergy' },
  { match: /\b(cold medicine|cough|nyquil|dayquil|mucinex|robitussin)\b/i, cat: 'health.cold' },
  { match: /\b(band.aid|bandage|first aid|neosporin)\b/i, cat: 'health.first-aid' },

  // PET
  { match: /\b(dog food|puppy food|purina|pedigree|blue buffalo|iams|rachel ray)\b/i, cat: 'pet.dog-food' },
  { match: /\b(cat food|kitten food|friskies|fancy feast|meow mix)\b/i, cat: 'pet.cat-food' },
  { match: /\b(cat litter|kitty litter|tidy cat|fresh step)\b/i, cat: 'pet.litter' },
  { match: /\b(dog treat|milk.bone|beggin|greenies)\b/i, cat: 'pet.treats' },
  { match: /\b(cat treat|temptations)\b/i, cat: 'pet.treats' },
];

// ============================================================
// DIETARY TAG RULES
// ============================================================
function getDietaryTags(name, ingredients) {
  const n = (name || '').toLowerCase();
  const ing = (ingredients || '').toLowerCase();
  const tags = [];

  // Organic
  if (n.includes('organic') || n.includes('organics') || ing.includes('organic')) tags.push('organic');

  // Gluten-free
  if (n.includes('gluten free') || n.includes('gluten-free') || n.includes('gf ')) tags.push('gluten-free');

  // Vegan indicators
  if (n.includes('vegan') || n.includes('plant based') || n.includes('plant-based') || n.includes('meatless')) tags.push('vegan');

  // Vegetarian (no meat keywords)
  const meatWords = /\b(chicken|beef|pork|turkey|ham|bacon|sausage|steak|salmon|shrimp|fish|meat|lamb|veal|bison|jerky|pepperoni|salami)\b/i;
  if (!meatWords.test(n) && !meatWords.test(ing)) {
    // Check if it's a food product (not household/health)
    const foodWords = /\b(milk|cheese|yogurt|egg|cream|butter|bread|rice|pasta|cereal|chip|cookie|juice|tea|coffee|fruit|vegetable|bean|nut|sauce|oil|sugar|flour|honey)\b/i;
    if (foodWords.test(n)) tags.push('vegetarian');
  }

  // Keto
  if (n.includes('keto') || n.includes('low carb') || n.includes('zero sugar')) tags.push('keto');

  // Sugar-free
  if (n.includes('sugar free') || n.includes('sugar-free') || n.includes('zero sugar') || n.includes('no sugar')) tags.push('sugar-free');

  // Low sodium
  if (n.includes('low sodium') || n.includes('no salt') || n.includes('unsalted')) tags.push('low-sodium');

  // Non-GMO
  if (n.includes('non-gmo') || n.includes('non gmo')) tags.push('non-gmo');

  // Kosher
  if (n.includes('kosher')) tags.push('kosher');

  // Halal
  if (n.includes('halal')) tags.push('halal');

  // Dairy-free
  if (n.includes('dairy free') || n.includes('dairy-free') || n.includes('lactose free') || n.includes('lactose-free')) tags.push('dairy-free');

  // Whole grain
  if (n.includes('whole grain') || n.includes('whole wheat') || n.includes('multigrain')) tags.push('whole-grain');

  // SNAP eligible (most grocery items)
  // Already in data

  return [...new Set(tags)];
}

// ============================================================
// ALLERGEN DETECTION
// ============================================================
function getAllergens(name, ingredients) {
  const text = ((name || '') + ' ' + (ingredients || '')).toLowerCase();
  const allergens = [];

  if (/\b(milk|dairy|cream|cheese|butter|yogurt|whey|casein|lactose)\b/.test(text)) allergens.push('milk');
  if (/\b(egg|eggs|albumin|lysozyme|mayonnaise)\b/.test(text)) allergens.push('eggs');
  if (/\b(wheat|flour|bread|pasta|gluten|semolina|spelt|farro)\b/.test(text)) allergens.push('wheat');
  if (/\b(peanut|peanuts)\b/.test(text)) allergens.push('peanuts');
  if (/\b(almond|cashew|walnut|pecan|pistachio|macadamia|hazelnut|tree nut|brazil nut)\b/.test(text)) allergens.push('tree-nuts');
  if (/\b(soy|soybean|tofu|edamame|soya)\b/.test(text)) allergens.push('soy');
  if (/\b(salmon|tuna|cod|tilapia|halibut|bass|trout|catfish|anchov|sardine|fish)\b/.test(text)) allergens.push('fish');
  if (/\b(shrimp|crab|lobster|clam|mussel|oyster|scallop|crawfish|shellfish)\b/.test(text)) allergens.push('shellfish');
  if (/\b(sesame|tahini)\b/.test(text)) allergens.push('sesame');

  return [...new Set(allergens)];
}

// ============================================================
// CATEGORIZE A PRODUCT
// ============================================================
function categorize(name) {
  const n = (name || '').toLowerCase();
  for (const rule of CATEGORY_RULES) {
    if (rule.match.test(n)) return rule.cat;
  }
  return 'grocery'; // fallback
}

// ============================================================
// MAIN
// ============================================================
async function main() {
  console.log('=== CATEGORIZE + TAG ALL PRODUCTS ===\n');

  // Fetch all products from Meilisearch
  console.log('Fetching products from Meilisearch...');

  // We'll update via batched document updates
  // First, get all product IDs and names from the server
  const { execSync } = await import('child_process');

  // Get products from Postgres (faster than Meilisearch for bulk)
  const pgResult = execSync(
    `ssh -i "${SSH_KEY}" ${SERVER} 'sudo -u postgres psql -d hackthecart -t -A -c "SELECT id, name, brand FROM canonical_products LIMIT 80000"'`,
    { encoding: 'utf8', timeout: 30000 }
  );

  const products = pgResult.trim().split('\n').map(line => {
    const [id, name, brand] = line.split('|');
    return { id: parseInt(id), name: name || '', brand: brand || '' };
  }).filter(p => p.id && p.name);

  console.log(`Products loaded: ${products.length}\n`);

  // Get ingredients for allergen detection
  const ingrResult = execSync(
    `ssh -i "${SSH_KEY}" ${SERVER} 'sudo -u postgres psql -d hackthecart -t -A -c "SELECT canonical_product_id, ingredients_text FROM product_ingredients WHERE LENGTH(ingredients_text) > 5 LIMIT 80000"'`,
    { encoding: 'utf8', timeout: 30000 }
  );

  const ingredients = new Map();
  for (const line of ingrResult.trim().split('\n')) {
    const [id, text] = line.split('|');
    if (id && text) ingredients.set(parseInt(id), text);
  }
  console.log(`Ingredients loaded: ${ingredients.size}\n`);

  // Categorize everything
  console.log('Categorizing...');
  const updates = [];
  const catCounts = {};
  const tagCounts = {};

  for (const p of products) {
    const ing = ingredients.get(p.id) || '';
    const category = categorize(p.name);
    const dietary = getDietaryTags(p.name, ing);
    const allergens = getAllergens(p.name, ing);

    catCounts[category] = (catCounts[category] || 0) + 1;
    for (const t of dietary) tagCounts[t] = (tagCounts[t] || 0) + 1;

    updates.push({
      id: p.id,
      category_path: category,
      dietary_tags: dietary,
      allergens: allergens,
    });
  }

  // Print stats
  console.log('\n=== CATEGORY DISTRIBUTION ===');
  const sorted = Object.entries(catCounts).sort((a, b) => b[1] - a[1]);
  for (const [cat, count] of sorted.slice(0, 30)) {
    console.log(`  ${cat}: ${count}`);
  }

  console.log('\n=== DIETARY TAG DISTRIBUTION ===');
  const tagSorted = Object.entries(tagCounts).sort((a, b) => b[1] - a[1]);
  for (const [tag, count] of tagSorted) {
    console.log(`  ${tag}: ${count}`);
  }

  if (DRY_RUN) {
    console.log('\n*** DRY RUN — no changes applied ***');
    return;
  }

  // Update Postgres
  console.log('\nUpdating Postgres categories...');
  const sqlStatements = updates.map(u =>
    `UPDATE canonical_products SET category = $t$${u.category_path}$t$ WHERE id = ${u.id};`
  ).join('\n');

  const sqlFile = '/tmp/categorize.sql';
  execSync(`ssh -i "${SSH_KEY}" ${SERVER} 'cat > ${sqlFile}' << 'SQLDONE'\nBEGIN;\n${sqlStatements}\nCOMMIT;\nSQLDONE`, { timeout: 60000 });
  execSync(`ssh -i "${SSH_KEY}" ${SERVER} 'sudo -u postgres psql -d hackthecart -f ${sqlFile} 2>&1 | tail -3'`, { encoding: 'utf8', timeout: 120000 });
  console.log('  Postgres updated');

  // Update Meilisearch (batched)
  console.log('Updating Meilisearch categories + tags...');
  const BATCH = 10000;
  for (let i = 0; i < updates.length; i += BATCH) {
    const batch = updates.slice(i, i + BATCH).map(u => ({
      id: String(u.id),
      category_path: u.category_path,
      dietary_tags: u.dietary_tags,
      allergens: u.allergens,
    }));

    const batchJson = JSON.stringify(batch);
    execSync(
      `ssh -i "${SSH_KEY}" ${SERVER} 'curl -s -X PUT "${MEILI_URL}/indexes/products/documents" -H "Authorization: Bearer ${MEILI_KEY}" -H "Content-Type: application/json" --data-binary @- << EOF\n${batchJson}\nEOF'`,
      { timeout: 30000 }
    );
    console.log(`  Batch ${Math.floor(i / BATCH) + 1}/${Math.ceil(updates.length / BATCH)} uploaded`);
  }

  console.log('\n=== COMPLETE ===');
  console.log(`Categorized: ${updates.length} products`);
  console.log(`Categories: ${Object.keys(catCounts).length} unique`);
  console.log(`Dietary tags: ${Object.keys(tagCounts).length} unique`);
}

main().catch(e => { console.error(e); process.exit(1); });
