// Smart Two-Pass Department System — runs on Hetzner
// Pass 1: Detect type (pet, household, beauty, health, alcohol, food)
// Pass 2: Assign dept+sub within type
// Prevents: soap→Dairy, dog treats→Milk, soda→Produce

const http = require("http");
const MEILI_KEY = "c299deec78c7b31d3d0db75b5aa25c5c";

function meili(method, path, body) {
  return new Promise((resolve) => {
    const req = http.request({hostname:"127.0.0.1",port:7700,path,method,headers:{"Authorization":"Bearer "+MEILI_KEY,"Content-Type":"application/json"}}, res => {let d="";res.on("data",c=>d+=c);res.on("end",()=>{try{resolve(JSON.parse(d))}catch{resolve(d)}});});
    if(body) req.write(typeof body==="string"?body:JSON.stringify(body));
    req.end();
  });
}

// PASS 1: Type detection
function detectType(name, brand) {
  const n = (name||"").toLowerCase();
  const b = (brand||"").toLowerCase();
  const c = n + " " + b;

  // Pet brands
  const petBrands = ["purina","pedigree","iams","blue buffalo","friskies","fancy feast","meow mix","milk-bone","beggin","greenies","temptations","rachael ray nutrish","wellness pet","hill's science","royal canin","nutro","cesar ","beneful","kibbles","alpo","fresh step","tidy cat","arm & hammer cat","world's best cat"];
  for (const pb of petBrands) if (c.includes(pb)) return "pet";
  if (/dog food|cat food|cat litter|dog treat|cat treat|puppy |kitten |pet |flea |bird seed|fish food/i.test(n)) return "pet";

  // Household
  const householdBrands = ["lysol","clorox","windex","mr clean","pine-sol","swiffer","pledge","febreze","glade","glad ","hefty","bounty","charmin","cottonelle","scott ","quilted","dixie","reynolds","ziploc","tide ","gain ","downy","cascade","finish ","dawn ","palmolive","ajax ","oxiclean","resolve","snuggle"];
  for (const hb of householdBrands) if (c.includes(hb)) return "household";
  if (/detergent|dish soap|cleaner|disinfect|paper towel|toilet paper|trash bag|garbage bag|dryer sheet|fabric softener|bleach |sponge|mop |broom|air freshener|candle|aluminum foil|plastic wrap|parchment|light bulb|battery |napkin|stain remover/i.test(n)) return "household";

  // Beauty
  const beautyBrands = ["dove ","nivea","olay","neutrogena","l'oreal","garnier","pantene","head & shoulders","tresemme","suave","old spice","secret ","degree ","axe ","gillette","venus ","schick","harry's","colgate","crest ","oral-b","listerine","sensodyne","aveeno","cetaphil","cerave","vaseline","jergens","eucerin","coppertone","banana boat"];
  for (const bb of beautyBrands) if (c.includes(bb)) return "beauty";
  if (/shampoo|conditioner|body wash|bar soap|hand soap|deodorant|antiperspirant|toothpaste|toothbrush|mouthwash|dental floss|razor|shaving|lotion|moisturizer|sunscreen|lip balm|makeup|mascara|nail polish|hair dye|cotton swab/i.test(n)) return "beauty";

  // Health
  const healthBrands = ["tylenol","advil","aleve","benadryl","zyrtec","claritin","allegra","nyquil","dayquil","mucinex","robitussin","tums","pepto","imodium","dulcolax","miralax","metamucil","band-aid","neosporin"];
  for (const hb of healthBrands) if (c.includes(hb)) return "health";
  if (/ibuprofen|acetaminophen|aspirin|medicine|supplement|vitamin |multivitamin|probiotic|melatonin|fish oil|pain relief|allergy |cold & flu|cough |first aid|bandage|thermometer|antacid/i.test(n)) return "health";

  // Baby (non-food)
  if (/diaper|pull-up|baby wipe|baby lotion|baby shampoo|baby wash|diaper cream|pacifier|sippy cup|nursing pad/i.test(n)) return "baby";

  // Alcohol
  if (/vodka|whiskey|bourbon|tequila| gin |rum |brandy|cognac|scotch|mezcal|wine |cabernet|chardonnay|merlot|pinot|champagne|prosecco|moscato| beer|craft beer| ipa |lager| ale |stout|hard seltzer|hard cider/i.test(n)) return "alcohol";

  return "food";
}

// PASS 2: Food categorization with exclusion checks
function categorizeFood(name) {
  const n = (name||"").toLowerCase();

  // Produce Fruits — but NOT flavored products
  if (/banana|apple |apples|orange |oranges|strawberr|blueberr|raspberr|blackberr|grape |grapes|watermelon|pineapple|mango |peach |pear |avocado|lemon |lime |cherry|cherries|kiwi|pomegranate/.test(n)) {
    if (!/juice|yogurt|soda|candy|gummy|jam|jelly|pie |cake|muffin|ice cream|flavored|flavor |scent|extract|syrup|snack|bar |drink|tea |smoothie|chip|dried|freeze|vitamin|lotion|soap/.test(n)) {
      return ["Produce", "Fresh Fruits"];
    }
  }
  // Produce Vegetables — but NOT processed
  if (/tomato|potato |potatoes|sweet potato|onion|garlic |lettuce|spinach|kale |broccoli|cauliflower|carrot|celery|cucumber|zucchini|squash|eggplant|mushroom|corn |asparagus|cabbage/.test(n)) {
    if (!/soup|sauce|chip|snack|frozen|canned|juice|cream of|powder|seasoning|flake|ring|nugget|stick/.test(n)) {
      return ["Produce", "Fresh Vegetables"];
    }
  }

  // Dairy — specific patterns only
  if (/whole milk|2% milk|1% milk|skim milk|chocolate milk|strawberry milk|buttermilk|lactaid/.test(n)) return ["Dairy & Eggs", "Milk"];
  if (/oat milk|almond milk|soy milk|coconut milk|cashew milk|rice milk/.test(n)) return ["Dairy & Eggs", "Plant-Based Milk"];
  if (/cheddar cheese|mozzarella cheese|parmesan cheese|swiss cheese|shredded cheese|sliced cheese|cream cheese|cottage cheese|ricotta|feta cheese|goat cheese|string cheese|block cheese/.test(n)) return ["Dairy & Eggs", "Cheese"];
  if (/greek yogurt|yogurt cup|yogurt tub|plain yogurt|vanilla yogurt|strawberry yogurt/.test(n)) return ["Dairy & Eggs", "Yogurt"];
  if (/unsalted butter|salted butter|stick butter|whipped butter|butter spread/.test(n)) return ["Dairy & Eggs", "Butter & Spreads"];
  if (/dozen eggs|large eggs|cage free egg|organic egg|egg whites|liquid egg|brown eggs/.test(n)) return ["Dairy & Eggs", "Eggs"];
  if (/sour cream|heavy cream|whipping cream|half and half|half & half|coffee creamer/.test(n)) return ["Dairy & Eggs", "Cream & Creamers"];

  // Meat
  if (/chicken breast|chicken thigh|chicken wing|whole chicken|rotisserie chicken|ground chicken|chicken tender/.test(n)) return ["Meat & Seafood", "Chicken"];
  if (/ground beef|steak |ribeye|sirloin|filet mignon|chuck roast|brisket|flank steak/.test(n)) return ["Meat & Seafood", "Beef"];
  if (/pork chop|pork loin|pork tenderloin|pork shoulder|pulled pork|ground pork/.test(n)) return ["Meat & Seafood", "Pork"];
  if (/\bbacon\b|turkey bacon|canadian bacon/.test(n)) return ["Meat & Seafood", "Bacon"];
  if (/sausage|bratwurst|kielbasa|chorizo|hot dog/.test(n)) return ["Meat & Seafood", "Sausage & Hot Dogs"];
  if (/salmon |tuna |cod |tilapia|catfish|trout |mahi|halibut|snapper/.test(n) && !/canned|can |pouch/.test(n)) return ["Meat & Seafood", "Fresh Fish"];
  if (/shrimp|crab |lobster|scallop|crawfish/.test(n)) return ["Meat & Seafood", "Shellfish"];
  if (/deli meat|lunch meat|sliced turkey|sliced ham|salami|pepperoni|bologna/.test(n)) return ["Deli", "Deli Meats"];

  // Bakery
  if (/wheat bread|white bread|sourdough|rye bread|whole grain bread|sandwich bread/.test(n)) return ["Bakery", "Bread"];
  if (/flour tortilla|corn tortilla|wrap |pita |naan |flatbread/.test(n)) return ["Bakery", "Tortillas & Flatbreads"];
  if (/bagel|english muffin|hamburger bun|hot dog bun|dinner roll|croissant/.test(n)) return ["Bakery", "Rolls & Buns"];

  // Pantry
  if (/peanut butter|almond butter|cashew butter/.test(n)) return ["Pantry", "Nut Butters & Jelly"];
  if (/pasta |spaghetti|penne|rigatoni|fettuccine|linguine|rotini|macaroni/.test(n)) return ["Pantry", "Pasta"];
  if (/jasmine rice|brown rice|white rice|basmati|wild rice|quinoa/.test(n)) return ["Pantry", "Rice & Grains"];
  if (/olive oil|vegetable oil|canola oil|coconut oil|avocado oil|cooking spray/.test(n)) return ["Pantry", "Cooking Oils"];
  if (/black bean|pinto bean|kidney bean|chickpea|lentil|refried bean/.test(n)) return ["Pantry", "Beans & Legumes"];
  if (/chicken broth|beef broth|vegetable broth|bone broth/.test(n)) return ["Pantry", "Broth & Stock"];
  if (/tomato sauce|marinara|alfredo sauce|pasta sauce|pesto/.test(n)) return ["Pantry", "Pasta Sauce"];
  if (/flour |sugar |brown sugar|baking powder|baking soda|vanilla extract|cocoa powder|cake mix/.test(n)) return ["Pantry", "Baking"];
  if (/cumin|paprika|cinnamon|garlic powder|onion powder|taco seasoning|italian seasoning|chili powder/.test(n)) return ["Pantry", "Spices & Seasonings"];
  if (/canned tuna|canned salmon|sardine/.test(n)) return ["Pantry", "Canned Seafood"];
  if (/soup |chicken noodle|tomato soup|chili /.test(n)) return ["Pantry", "Soup"];
  if (/honey |maple syrup|agave/.test(n)) return ["Pantry", "Honey & Syrups"];
  if (/jelly |jam |preserves/.test(n)) return ["Pantry", "Jelly & Preserves"];

  // Breakfast
  if (/cereal|cheerios|frosted flakes|corn flakes|raisin bran|froot loop/.test(n)) return ["Breakfast", "Cereal"];
  if (/oatmeal|instant oatmeal|steel cut oat|rolled oat/.test(n)) return ["Breakfast", "Oatmeal"];
  if (/granola /.test(n)) return ["Breakfast", "Granola"];
  if (/pancake mix|waffle mix/.test(n)) return ["Breakfast", "Pancakes & Waffles"];

  // Snacks
  if (/potato chip|tortilla chip|doritos|lays |cheetos|fritos|pringles|ruffles|tostitos/.test(n)) return ["Snacks", "Chips"];
  if (/pretzel|cracker|goldfish|cheez-it|wheat thin|ritz /.test(n)) return ["Snacks", "Crackers & Pretzels"];
  if (/popcorn|kettle corn/.test(n)) return ["Snacks", "Popcorn"];
  if (/trail mix|mixed nuts/.test(n)) return ["Snacks", "Nuts & Trail Mix"];
  if (/protein bar|granola bar|energy bar|kind bar|clif bar/.test(n)) return ["Snacks", "Bars"];
  if (/beef jerky|slim jim/.test(n)) return ["Snacks", "Jerky"];
  if (/hummus|guacamole|salsa |queso /.test(n)) return ["Snacks", "Dips & Salsa"];

  // Frozen
  if (/frozen pizza|digiorno|totino|red baron/.test(n)) return ["Frozen", "Pizza"];
  if (/ice cream|blue bell|ben & jerry|popsicle|frozen yogurt|sherbet|sorbet/.test(n)) return ["Frozen", "Ice Cream & Desserts"];
  if (/frozen dinner|lean cuisine|healthy choice|stouffer|marie callender|pot pie/.test(n)) return ["Frozen", "Frozen Meals"];
  if (/chicken nugget|chicken strip|corn dog|fish stick/.test(n)) return ["Frozen", "Frozen Snacks"];
  if (/frozen fries|tater tot|hash brown/.test(n)) return ["Frozen", "Frozen Potatoes"];
  if (/hot pocket|pizza roll|bagel bite|burrito|taquito/.test(n)) return ["Frozen", "Frozen Appetizers"];

  // Beverages
  if (/coca-cola|coca cola|pepsi|sprite|dr pepper|mountain dew|diet coke|coke zero|ginger ale|root beer|7up|fanta/.test(n)) return ["Beverages", "Soda"];
  if (/sparkling water|seltzer|topo chico|la croix|perrier/.test(n)) return ["Beverages", "Sparkling Water"];
  if (/orange juice|apple juice|grape juice|cranberry juice|lemonade|fruit punch/.test(n)) return ["Beverages", "Juice"];
  if (/ground coffee|coffee bean|k-cup|keurig|cold brew|espresso/.test(n)) return ["Beverages", "Coffee"];
  if (/green tea|black tea|herbal tea|iced tea|chai tea/.test(n)) return ["Beverages", "Tea"];
  if (/energy drink|red bull|monster energy|celsius|bang energy/.test(n)) return ["Beverages", "Energy Drinks"];
  if (/gatorade|powerade|body armor|sports drink/.test(n)) return ["Beverages", "Sports Drinks"];
  if (/bottled water|spring water|purified water/.test(n)) return ["Beverages", "Water"];

  // Condiments
  if (/ketchup|mustard /.test(n)) return ["Condiments", "Ketchup & Mustard"];
  if (/mayonnaise|mayo /.test(n)) return ["Condiments", "Mayonnaise"];
  if (/hot sauce|sriracha|tabasco|cholula/.test(n)) return ["Condiments", "Hot Sauce"];
  if (/bbq sauce|barbecue sauce/.test(n)) return ["Condiments", "BBQ Sauce"];
  if (/ranch dressing|salad dressing|italian dressing|caesar dressing/.test(n)) return ["Condiments", "Salad Dressing"];
  if (/soy sauce|teriyaki|hoisin/.test(n)) return ["Condiments", "Asian Sauces"];

  // Baby food
  if (/baby food|gerber |beech-nut/.test(n)) return ["Baby", "Baby Food"];
  if (/baby formula|infant formula|enfamil|similac/.test(n)) return ["Baby", "Formula"];

  return ["General Grocery", "General Grocery"];
}

function categorizeNonFood(type, name) {
  const n = (name||"").toLowerCase();
  if (type === "household") {
    if (/paper towel|toilet paper|tissue|napkin/.test(n)) return ["Household", "Paper Products"];
    if (/detergent|fabric softener|dryer sheet|bleach/.test(n)) return ["Household", "Laundry"];
    if (/dish soap|dishwasher/.test(n)) return ["Household", "Dish Care"];
    if (/trash bag|garbage bag/.test(n)) return ["Household", "Trash Bags"];
    if (/foil|plastic wrap|parchment|zip/.test(n)) return ["Household", "Food Storage"];
    if (/cleaner|disinfect/.test(n)) return ["Household", "Cleaning"];
    if (/air freshener|candle/.test(n)) return ["Household", "Air Fresheners"];
    return ["Household", "Household Essentials"];
  }
  if (type === "beauty") {
    if (/shampoo|conditioner/.test(n)) return ["Health & Beauty", "Hair Care"];
    if (/body wash|bar soap|hand soap/.test(n)) return ["Health & Beauty", "Body Care"];
    if (/deodorant|antiperspirant/.test(n)) return ["Health & Beauty", "Deodorant"];
    if (/toothpaste|toothbrush|mouthwash|floss/.test(n)) return ["Health & Beauty", "Oral Care"];
    if (/lotion|moisturizer|sunscreen/.test(n)) return ["Health & Beauty", "Skin Care"];
    if (/razor|shaving/.test(n)) return ["Health & Beauty", "Shaving"];
    return ["Health & Beauty", "Personal Care"];
  }
  if (type === "health") {
    if (/vitamin|supplement|probiotic|fish oil/.test(n)) return ["Health", "Vitamins & Supplements"];
    if (/pain|ibuprofen|acetaminophen|aspirin/.test(n)) return ["Health", "Pain Relief"];
    if (/allergy|zyrtec|claritin/.test(n)) return ["Health", "Allergy"];
    if (/cold|cough|flu/.test(n)) return ["Health", "Cold & Flu"];
    return ["Health", "Health Care"];
  }
  if (type === "pet") {
    if (/dog food|puppy/.test(n)) return ["Pet", "Dog Food"];
    if (/cat food|kitten|fancy feast|friskies|meow mix/.test(n)) return ["Pet", "Cat Food"];
    if (/cat litter|kitty litter/.test(n)) return ["Pet", "Cat Litter"];
    if (/dog treat|milk-bone|beggin/.test(n)) return ["Pet", "Dog Treats"];
    if (/cat treat|temptation/.test(n)) return ["Pet", "Cat Treats"];
    return ["Pet", "Pet Supplies"];
  }
  if (type === "baby") {
    if (/diaper/.test(n)) return ["Baby", "Diapers"];
    if (/wipe/.test(n)) return ["Baby", "Wipes"];
    if (/formula/.test(n)) return ["Baby", "Formula"];
    return ["Baby", "Baby Care"];
  }
  if (type === "alcohol") {
    if (/beer|ipa|lager|ale |stout/.test(n)) return ["Beer, Wine & Spirits", "Beer"];
    if (/wine|cabernet|chardonnay|merlot|pinot|champagne|prosecco/.test(n)) return ["Beer, Wine & Spirits", "Wine"];
    if (/hard seltzer|hard cider/.test(n)) return ["Beer, Wine & Spirits", "Hard Seltzer"];
    return ["Beer, Wine & Spirits", "Spirits"];
  }
  return ["General Grocery", "General Grocery"];
}

async function main() {
  let offset = 0, total = 0;
  const deptCounts = {}, subCounts = {};

  while (true) {
    const resp = await meili("GET", "/indexes/products/documents?limit=1000&offset="+offset+"&fields=id,name,brand");
    if (!resp.results || resp.results.length === 0) break;

    const updates = resp.results.map(d => {
      const type = detectType(d.name, d.brand);
      let dept, sub;
      if (type === "food") {
        [dept, sub] = categorizeFood(d.name);
      } else {
        [dept, sub] = categorizeNonFood(type, d.name);
      }
      const catPath = dept === sub ? dept : dept + " > " + sub;
      deptCounts[dept] = (deptCounts[dept] || 0) + 1;
      subCounts[catPath] = (subCounts[catPath] || 0) + 1;
      return { id: d.id, department: dept, category_path: catPath };
    });

    await meili("PUT", "/indexes/products/documents", updates);
    total += updates.length;
    offset += 1000;
    if (total % 10000 === 0) console.log(total + " done");
    if (resp.results.length < 1000) break;
  }

  console.log("\n=== DEPARTMENTS (" + Object.keys(deptCounts).length + ") ===");
  Object.entries(deptCounts).sort((a,b)=>b[1]-a[1]).forEach(([d,c])=>console.log("  "+d+": "+c));
  console.log("\n=== TOP SUBCATEGORIES ===");
  Object.entries(subCounts).sort((a,b)=>b[1]-a[1]).slice(0,30).forEach(([s,c])=>console.log("  "+s+": "+c));
  console.log("\nTotal:", total);
}
main();
