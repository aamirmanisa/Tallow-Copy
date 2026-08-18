// Unified Department System — runs on Hetzner server
// Creates top-level departments + subcategories for all 79K products
// Usage: node unified_departments.js (run on server)

const http = require("http");
const MEILI_KEY = "c299deec78c7b31d3d0db75b5aa25c5c";

function meili(method, path, body) {
  return new Promise((resolve) => {
    const req = http.request({hostname:"127.0.0.1",port:7700,path,method,headers:{"Authorization":"Bearer "+MEILI_KEY,"Content-Type":"application/json"}}, res => {let d="";res.on("data",c=>d+=c);res.on("end",()=>{try{resolve(JSON.parse(d))}catch{resolve(d)}});});
    if(body) req.write(typeof body==="string"?body:JSON.stringify(body));
    req.end();
  });
}

// Top departments + subcategories
const RULES = [
  // Produce
  [/banana|apple|orange|strawberr|blueberr|grape|watermelon|mango|peach|pear|avocado|lemon|lime|cherry|pineapple|kiwi|pomegranate|raspberry|blackberry|cantaloupe|honeydew|plum|nectarine|coconut|fig|date|grapefruit/i, "Produce", "Fresh Fruits"],
  [/tomato|potato|sweet potato|onion|garlic|ginger|lettuce|spinach|kale|arugula|broccoli|cauliflower|carrot|celery|cucumber|zucchini|squash|eggplant|pepper|mushroom|corn|asparagus|cabbage|radish|turnip|beet/i, "Produce", "Fresh Vegetables"],
  [/cilantro|basil|mint|parsley|rosemary|thyme|dill|oregano|sage|chive/i, "Produce", "Fresh Herbs"],
  [/salad kit|salad mix|spring mix|coleslaw|stir fry/i, "Produce", "Prepared Salads"],

  // Dairy & Eggs
  [/whole milk|2% milk|1% milk|skim milk|fat free milk|lowfat milk|reduced fat milk|chocolate milk|strawberry milk/i, "Dairy & Eggs", "Milk"],
  [/oat milk|almond milk|soy milk|coconut milk|cashew milk|rice milk|flax milk|plant.?based milk/i, "Dairy & Eggs", "Plant-Based Milk"],
  [/cheddar|mozzarella|parmesan|swiss|provolone|gouda|brie|colby|monterey|pepper jack|american cheese|shredded cheese|sliced cheese|block cheese|string cheese|cream cheese|cottage cheese|ricotta|feta|goat cheese|blue cheese|queso fresco/i, "Dairy & Eggs", "Cheese"],
  [/greek yogurt|yogurt|yoghurt|skyr|kefir/i, "Dairy & Eggs", "Yogurt"],
  [/butter|margarine|spread|ghee/i, "Dairy & Eggs", "Butter & Spreads"],
  [/\begg\b|\beggs\b|egg white|liquid egg/i, "Dairy & Eggs", "Eggs"],
  [/sour cream|heavy cream|whipping cream|half and half|half & half|coffee creamer|creamer/i, "Dairy & Eggs", "Cream & Creamers"],
  [/milk\b/i, "Dairy & Eggs", "Milk"],

  // Meat & Seafood
  [/chicken breast|chicken thigh|chicken wing|chicken drumstick|whole chicken|rotisserie|chicken tender|ground chicken/i, "Meat & Seafood", "Chicken"],
  [/ground beef|steak|ribeye|sirloin|filet|chuck|brisket|flank|skirt|round roast/i, "Meat & Seafood", "Beef"],
  [/pork chop|pork loin|pork tenderloin|pork shoulder|pulled pork|ground pork/i, "Meat & Seafood", "Pork"],
  [/bacon|turkey bacon|canadian bacon|pancetta|prosciutto/i, "Meat & Seafood", "Bacon"],
  [/sausage|italian sausage|bratwurst|kielbasa|chorizo|hot dog|frankfurter/i, "Meat & Seafood", "Sausage & Hot Dogs"],
  [/ham\b|turkey breast|ground turkey|duck\b|lamb\b|veal\b|bison\b/i, "Meat & Seafood", "Other Meats"],
  [/salmon|tuna|cod\b|tilapia|catfish|trout|mahi|swordfish|halibut|bass\b|snapper|grouper/i, "Meat & Seafood", "Fresh Fish"],
  [/shrimp|crab\b|lobster|scallop|clam\b|mussel|oyster|crawfish/i, "Meat & Seafood", "Shellfish"],

  // Deli
  [/deli meat|lunch meat|salami|pepperoni|bologna|sliced turkey|sliced ham/i, "Deli", "Deli Meats"],
  [/rotisserie|prepared meal|meal kit/i, "Deli", "Prepared Foods"],

  // Bakery
  [/white bread|wheat bread|whole grain bread|sourdough|rye bread|multigrain|gluten free bread/i, "Bakery", "Bread"],
  [/tortilla|flour tortilla|corn tortilla|wrap\b|pita\b|naan\b|flatbread/i, "Bakery", "Tortillas & Flatbreads"],
  [/bagel|english muffin|hamburger bun|hot dog bun|roll\b|croissant|biscuit/i, "Bakery", "Rolls & Buns"],
  [/muffin|donut|doughnut|pastry|danish|scone|cinnamon roll|pan dulce|concha/i, "Bakery", "Pastries & Donuts"],
  [/\bcake\b|cupcake|\bpie\b|cheesecake|brownie/i, "Bakery", "Cakes & Pies"],

  // Pantry
  [/white rice|brown rice|jasmine rice|basmati|wild rice|quinoa/i, "Pantry", "Rice & Grains"],
  [/spaghetti|penne|rigatoni|fettuccine|linguine|rotini|macaroni|lasagna|\bpasta\b/i, "Pantry", "Pasta"],
  [/ramen|udon|egg noodle|rice noodle|noodle/i, "Pantry", "Noodles"],
  [/peanut butter|almond butter|jelly|jam\b|preserves|nutella/i, "Pantry", "Nut Butters & Jelly"],
  [/honey\b|maple syrup|agave|molasses/i, "Pantry", "Honey & Syrups"],
  [/olive oil|vegetable oil|canola oil|coconut oil|avocado oil|cooking oil|cooking spray/i, "Pantry", "Cooking Oils"],
  [/vinegar|balsamic|apple cider vinegar/i, "Pantry", "Vinegar"],
  [/flour\b|sugar\b|brown sugar|powdered sugar|baking powder|baking soda|yeast|vanilla|cocoa|chocolate chip|cake mix|frosting/i, "Pantry", "Baking"],
  [/salt\b|pepper\b|seasoning|spice|cumin|paprika|cinnamon|garlic powder|onion powder|oregano|taco seasoning|italian seasoning/i, "Pantry", "Spices & Seasonings"],
  [/tomato sauce|marinara|alfredo|pasta sauce|pesto/i, "Pantry", "Pasta Sauce"],
  [/canned tomato|diced tomato|crushed tomato|tomato paste|salsa\b/i, "Pantry", "Canned Tomatoes"],
  [/black bean|pinto bean|kidney bean|chickpea|lentil|refried bean/i, "Pantry", "Beans & Legumes"],
  [/chicken broth|beef broth|vegetable broth|stock\b|bouillon/i, "Pantry", "Broth & Stock"],
  [/\bsoup\b|chili\b|stew\b/i, "Pantry", "Soup"],
  [/canned tuna|canned salmon|sardine|anchov/i, "Pantry", "Canned Seafood"],
  [/\bsauce\b/i, "Pantry", "Sauces"],

  // Breakfast
  [/cereal|cheerios|frosted flakes|corn flakes|raisin bran/i, "Breakfast", "Cereal"],
  [/granola\b/i, "Breakfast", "Granola"],
  [/oatmeal|instant oatmeal|cream of wheat|grits/i, "Breakfast", "Oatmeal & Hot Cereal"],
  [/pancake|waffle|pancake mix/i, "Breakfast", "Pancakes & Waffles"],
  [/pop tart|toaster strudel|breakfast bar/i, "Breakfast", "Breakfast Bars"],

  // Snacks
  [/potato chip|tortilla chip|pita chip|doritos|lays|cheetos|fritos|pringles|ruffles|tostitos/i, "Snacks", "Chips"],
  [/popcorn|microwave popcorn|kettle corn/i, "Snacks", "Popcorn"],
  [/pretzel|cracker|goldfish|cheez.it|wheat thin|ritz/i, "Snacks", "Crackers & Pretzels"],
  [/trail mix|mixed nuts|\balmond\b|\bcashew\b|\bwalnut\b|\bpecan\b|\bpistachio\b/i, "Snacks", "Nuts & Trail Mix"],
  [/beef jerky|slim jim|meat stick/i, "Snacks", "Jerky"],
  [/granola bar|protein bar|energy bar|kind bar|clif bar/i, "Snacks", "Bars"],
  [/\bcandy\b|chocolate\b|gummy|gum\b|\bmint\b|m&m|skittles|snickers|reese/i, "Snacks", "Candy & Chocolate"],
  [/hummus|guacamole|\bdip\b|queso/i, "Snacks", "Dips & Spreads"],
  [/cookie|oreo|chips ahoy/i, "Snacks", "Cookies"],

  // Frozen
  [/frozen pizza|digiorno|totino|red baron|tombstone/i, "Frozen", "Pizza"],
  [/ice cream|frozen yogurt|sherbet|sorbet|popsicle|blue bell|ben.*jerry|haagen/i, "Frozen", "Ice Cream & Desserts"],
  [/frozen vegetable|frozen broccoli|frozen corn|frozen pea|frozen green bean/i, "Frozen", "Frozen Vegetables"],
  [/frozen fruit|frozen strawberr|frozen blueberr|acai/i, "Frozen", "Frozen Fruit"],
  [/frozen dinner|lean cuisine|healthy choice|stouffer|marie callender|tv dinner|pot pie/i, "Frozen", "Frozen Meals"],
  [/chicken nugget|chicken strip|corn dog|fish stick/i, "Frozen", "Frozen Snacks"],
  [/frozen waffle|frozen pancake|frozen french toast/i, "Frozen", "Frozen Breakfast"],
  [/hot pocket|pizza roll|bagel bite|burrito|taquito|egg roll/i, "Frozen", "Frozen Appetizers"],
  [/frozen fries|tater tot|hash brown|onion ring/i, "Frozen", "Frozen Potatoes"],

  // Beverages
  [/spring water|purified water|distilled water|bottled water/i, "Beverages", "Water"],
  [/sparkling water|mineral water|seltzer|topo chico|la croix|perrier/i, "Beverages", "Sparkling Water"],
  [/coca.cola|pepsi|sprite|dr.pepper|mountain dew|diet coke|coke zero|ginger ale|root beer|7up|fanta|\bsoda\b/i, "Beverages", "Soda"],
  [/orange juice|apple juice|grape juice|cranberry juice|lemonade|fruit punch|\bjuice\b/i, "Beverages", "Juice"],
  [/coffee|ground coffee|coffee bean|k.cup|keurig|cold brew|espresso/i, "Beverages", "Coffee"],
  [/\btea\b|green tea|black tea|herbal tea|iced tea|chai/i, "Beverages", "Tea"],
  [/energy drink|red bull|monster|celsius|bang|reign/i, "Beverages", "Energy Drinks"],
  [/gatorade|powerade|body armor|sports drink|electrolyte/i, "Beverages", "Sports Drinks"],
  [/protein shake|ensure|boost|slim fast/i, "Beverages", "Nutrition Drinks"],
  [/kombucha|coconut water|aloe vera/i, "Beverages", "Specialty Drinks"],

  // Beer, Wine & Spirits
  [/\bbeer\b|craft beer|\bipa\b|\blager\b|\bale\b|\bstout\b|bud light|miller|modelo|corona|michelob/i, "Beer, Wine & Spirits", "Beer"],
  [/\bwine\b|red wine|white wine|rose\b|champagne|prosecco|moscato|cabernet|chardonnay|merlot|pinot/i, "Beer, Wine & Spirits", "Wine"],
  [/vodka|whiskey|bourbon|\brum\b|tequila|\bgin\b|brandy|cognac|scotch|mezcal/i, "Beer, Wine & Spirits", "Spirits"],

  // Condiments
  [/ketchup|catsup/i, "Condiments", "Ketchup & Mustard"],
  [/mustard|dijon/i, "Condiments", "Ketchup & Mustard"],
  [/mayonnaise|mayo|miracle whip/i, "Condiments", "Mayonnaise"],
  [/hot sauce|sriracha|tabasco|cholula/i, "Condiments", "Hot Sauce"],
  [/soy sauce|teriyaki|oyster sauce|fish sauce|hoisin|worcestershire/i, "Condiments", "Asian Sauces"],
  [/bbq sauce|steak sauce/i, "Condiments", "BBQ Sauce"],
  [/salad dressing|ranch dressing|italian dressing|caesar|vinaigrette/i, "Condiments", "Salad Dressing"],
  [/pickle|relish|olive\b|caper/i, "Condiments", "Pickles & Olives"],

  // Baby
  [/baby food|infant food|toddler food|gerber|beech.nut/i, "Baby", "Baby Food"],
  [/baby formula|infant formula|enfamil|similac/i, "Baby", "Formula"],
  [/diaper|pull.up|huggies|pampers|luvs/i, "Baby", "Diapers"],
  [/baby wipe/i, "Baby", "Wipes"],

  // Household
  [/paper towel|toilet paper|tissue|napkin/i, "Household", "Paper Products"],
  [/trash bag|garbage bag/i, "Household", "Trash Bags"],
  [/aluminum foil|plastic wrap|parchment|zip.?lock|sandwich bag/i, "Household", "Food Storage"],
  [/laundry detergent|fabric softener|dryer sheet|bleach|stain remover/i, "Household", "Laundry"],
  [/dish soap|dishwasher/i, "Household", "Dish Care"],
  [/cleaner|disinfectant|lysol|clorox|windex/i, "Household", "Cleaning"],
  [/air freshener|candle|febreze|glade/i, "Household", "Air Fresheners"],

  // Health & Beauty
  [/shampoo|conditioner/i, "Health & Beauty", "Hair Care"],
  [/body wash|bar soap/i, "Health & Beauty", "Body Care"],
  [/deodorant|antiperspirant/i, "Health & Beauty", "Deodorant"],
  [/toothpaste|toothbrush|mouthwash|dental floss/i, "Health & Beauty", "Oral Care"],
  [/lotion|moisturizer|sunscreen|lip balm/i, "Health & Beauty", "Skin Care"],
  [/vitamin|multivitamin|supplement|fish oil|probiotic/i, "Health & Beauty", "Vitamins & Supplements"],
  [/ibuprofen|acetaminophen|aspirin|tylenol|advil|aleve/i, "Health & Beauty", "Pain Relief"],
  [/allergy|zyrtec|claritin|benadryl/i, "Health & Beauty", "Allergy"],

  // Pet
  [/dog food|puppy food/i, "Pet", "Dog Food"],
  [/cat food|kitten food/i, "Pet", "Cat Food"],
  [/cat litter|kitty litter/i, "Pet", "Cat Litter"],
  [/dog treat|milk.bone|beggin/i, "Pet", "Dog Treats"],
  [/cat treat|temptations/i, "Pet", "Cat Treats"],
];

function categorize(name) {
  const n = (name || "").toLowerCase();
  for (const [re, dept, sub] of RULES) {
    if (re.test(n)) return { department: dept, category_path: dept + " > " + sub };
  }
  return { department: "General Grocery", category_path: "General Grocery" };
}

async function main() {
  let offset = 0, total = 0;
  const deptCounts = {};
  const subCounts = {};

  while (true) {
    const resp = await meili("GET", "/indexes/products/documents?limit=1000&offset="+offset+"&fields=id,name");
    if (!resp.results || resp.results.length === 0) break;

    const updates = resp.results.map(d => {
      const { department, category_path } = categorize(d.name);
      deptCounts[department] = (deptCounts[department] || 0) + 1;
      subCounts[category_path] = (subCounts[category_path] || 0) + 1;
      return { id: d.id, department, category_path };
    });

    await meili("PUT", "/indexes/products/documents", updates);
    total += updates.length;
    offset += 1000;
    if (total % 10000 === 0) console.log(total + " done");
    if (resp.results.length < 1000) break;
  }

  console.log("\n=== TOP DEPARTMENTS ===");
  Object.entries(deptCounts).sort((a,b)=>b[1]-a[1]).forEach(([d,c])=>console.log("  "+d+": "+c));
  console.log("\n=== SUBCATEGORIES ===");
  Object.entries(subCounts).sort((a,b)=>b[1]-a[1]).slice(0,40).forEach(([s,c])=>console.log("  "+s+": "+c));
  console.log("\nTotal:", total, "| Departments:", Object.keys(deptCounts).length, "| Subcategories:", Object.keys(subCounts).length);
}
main();
