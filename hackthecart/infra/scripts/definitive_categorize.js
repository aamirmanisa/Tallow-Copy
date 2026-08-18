// DEFINITIVE CATEGORIZER — One pass, all 79K products, correct departments
// Uses strict matching to prevent false positives
// Run on Hetzner server: node /tmp/definitive_categorize.js

const http = require("http");
const MEILI_KEY = "c299deec78c7b31d3d0db75b5aa25c5c";
function meili(method, path, body) {
  return new Promise((resolve) => {
    const req = http.request({hostname:"127.0.0.1",port:7700,path,method,headers:{"Authorization":"Bearer "+MEILI_KEY,"Content-Type":"application/json"}}, res => {let d="";res.on("data",c=>d+=c);res.on("end",()=>{try{resolve(JSON.parse(d))}catch{resolve(d)}});});
    if(body) req.write(typeof body==="string"?body:JSON.stringify(body));
    req.end();
  });
}

// ============================================================
// BRAND → TYPE (most reliable signal)
// ============================================================
const PET_BRANDS = /purina|pedigree|iams|blue buffalo|friskies|fancy feast|meow mix|milk-bone|beggin|greenies|temptations|rachael ray nutrish|hill's science|royal canin|nutro |cesar |beneful|kibbles|alpo|fresh step|tidy cat|world's best cat|sheba|whiskas/i;
const HOUSEHOLD_BRANDS = /lysol|clorox|windex|mr clean|pine-sol|swiffer|pledge|febreze|glade|glad |hefty|bounty|charmin|cottonelle|scott |reynolds|ziploc|tide |gain |downy|cascade|finish |dawn |palmolive|ajax |oxiclean|resolve|snuggle|mrs\. meyer|method |seventh generation|faultless/i;
const BEAUTY_BRANDS = /dove |nivea|olay|neutrogena|l'oreal|garnier|pantene|head & shoulders|tresemme|suave|old spice|secret |degree |axe |gillette|venus |schick|harry's|colgate|crest |oral-b|listerine|sensodyne|aveeno|cetaphil|cerave|vaseline|jergens|eucerin|coppertone|banana boat|essie |revlon|maybelline|covergirl|nyx /i;
const HEALTH_BRANDS = /tylenol|advil|aleve|benadryl|zyrtec|claritin|allegra|nyquil|dayquil|mucinex|robitussin|tums|pepto|imodium|dulcolax|miralax|metamucil|band-aid|neosporin|vicks|gaia herbs|nature made|centrum|one a day|emergen-c/i;
const BABY_BRANDS = /gerber|beech-nut|enfamil|similac|huggies|pampers|luvs|honest company baby|earth's best/i;
const ALCOHOL_BRANDS = /bud light|miller lite|coors|modelo|corona|heineken|stella artois|michelob|barefoot|yellow tail|josh cellars|woodbridge|smirnoff|jack daniel|jim beam|jose cuervo|tito's|bacardi|captain morgan|tanqueray|white claw|truly|twisted tea/i;

function categorize(name) {
  const n = (name || "").toLowerCase();

  // ── PASS 1: Brand detection (highest confidence) ──
  if (PET_BRANDS.test(n)) {
    if (/dog|puppy|canine/.test(n)) return ["Pet", "Dog Food"];
    if (/cat |kitten|feline/.test(n)) return ["Pet", "Cat Food"];
    if (/litter/.test(n)) return ["Pet", "Cat Litter"];
    if (/treat/.test(n)) return ["Pet", n.includes("dog") ? "Dog Treats" : "Cat Treats"];
    return ["Pet", "Pet Supplies"];
  }
  if (HOUSEHOLD_BRANDS.test(n)) {
    if (/paper towel|toilet paper|tissue|napkin/.test(n)) return ["Household", "Paper Products"];
    if (/detergent|softener|dryer|bleach|stain/.test(n)) return ["Household", "Laundry"];
    if (/dish/.test(n)) return ["Household", "Dish Care"];
    if (/trash|garbage/.test(n)) return ["Household", "Trash Bags"];
    if (/foil|wrap|parchment|zip/.test(n)) return ["Household", "Food Storage"];
    if (/clean|disinfect|wipe/.test(n)) return ["Household", "Cleaning"];
    if (/freshener|candle/.test(n)) return ["Household", "Air Fresheners"];
    return ["Household", "Cleaning"];
  }
  if (BEAUTY_BRANDS.test(n)) {
    if (/shampoo|conditioner|hair/.test(n)) return ["Health & Beauty", "Hair Care"];
    if (/body wash|bar soap|hand soap/.test(n)) return ["Health & Beauty", "Body Care"];
    if (/deodorant|antiperspirant/.test(n)) return ["Health & Beauty", "Deodorant"];
    if (/toothpaste|toothbrush|mouthwash|floss/.test(n)) return ["Health & Beauty", "Oral Care"];
    if (/lotion|moisturizer|sunscreen|lip/.test(n)) return ["Health & Beauty", "Skin Care"];
    if (/razor|shav/.test(n)) return ["Health & Beauty", "Shaving"];
    if (/mascara|lipstick|foundation|nail/.test(n)) return ["Health & Beauty", "Cosmetics"];
    return ["Health & Beauty", "Personal Care"];
  }
  if (HEALTH_BRANDS.test(n)) {
    if (/vitamin|supplement|probiotic|fish oil/.test(n)) return ["Health & Beauty", "Vitamins"];
    if (/pain|relief/.test(n)) return ["Health & Beauty", "Pain Relief"];
    if (/allergy/.test(n)) return ["Health & Beauty", "Allergy"];
    if (/cold|cough|flu/.test(n)) return ["Health & Beauty", "Cold & Flu"];
    return ["Health & Beauty", "Health Care"];
  }
  if (BABY_BRANDS.test(n)) {
    if (/diaper|pull-up/.test(n)) return ["Baby", "Diapers"];
    if (/wipe/.test(n)) return ["Baby", "Wipes"];
    if (/formula/.test(n)) return ["Baby", "Formula"];
    return ["Baby", "Baby Food"];
  }
  if (ALCOHOL_BRANDS.test(n)) {
    if (/beer|ipa|lager|ale|stout/.test(n)) return ["Beer, Wine & Spirits", "Beer"];
    if (/wine|cabernet|chardonnay|merlot|pinot|champagne|prosecco/.test(n)) return ["Beer, Wine & Spirits", "Wine"];
    if (/seltzer|cider/.test(n)) return ["Beer, Wine & Spirits", "Hard Seltzer"];
    return ["Beer, Wine & Spirits", "Spirits"];
  }

  // ── PASS 2: Keyword detection (with exclusions) ──

  // Pet keywords
  if (/dog food|cat food|cat litter|dog treat|cat treat|puppy food|kitten food|pet food|flea collar|bird seed/.test(n)) return ["Pet", "Pet Supplies"];

  // Non-food keywords
  if (/shampoo|conditioner|body wash|bar soap|hand soap|deodorant|antiperspirant|toothpaste|toothbrush|mouthwash|dental floss|razor|shaving|lotion|moisturizer|sunscreen|lip balm|makeup|mascara|nail polish|hair dye|cotton swab|cologne|perfume|fragrance/.test(n)) return ["Health & Beauty", "Personal Care"];
  if (/vitamin |multivitamin|supplement|probiotic|melatonin|fish oil cap|ibuprofen|acetaminophen|aspirin|medicine|pain relief|allergy med|cold & flu|cough |bandage|first aid|antacid|heartburn|sleep aid|laxative|wart remover|hydrocortisone/.test(n)) return ["Health & Beauty", "Health Care"];
  if (/contact lens|eye drops|eye care/.test(n)) return ["Health & Beauty", "Eye Care"];
  if (/condom|trojan|vagisil|feminine|tampon|panty liner/.test(n)) return ["Health & Beauty", "Feminine Care"];
  if (/detergent|dish soap|cleaner|disinfect|paper towel|toilet paper|trash bag|garbage bag|dryer sheet|fabric softener|bleach |sponge|air freshener|candle|aluminum foil|plastic wrap|parchment|napkin|stain remover|ironing|oven bag|baking cup|bug spray|insect|light bulb|battery /.test(n)) return ["Household", "Household"];
  if (/diaper|pull-up|baby wipe|baby lotion|baby shampoo|diaper cream|pacifier|sippy cup/.test(n)) return ["Baby", "Baby Care"];

  // Alcohol
  if (/vodka|whiskey|bourbon|tequila|\bgin\b|\brum\b|brandy|cognac|scotch|mezcal/.test(n)) return ["Beer, Wine & Spirits", "Spirits"];
  if (/\bwine\b|cabernet|chardonnay|merlot|pinot|champagne|prosecco|moscato|sauvignon/.test(n)) return ["Beer, Wine & Spirits", "Wine"];
  if (/\bbeer\b|craft beer|\bipa\b|\blager\b|\bale\b|\bstout\b|hard seltzer|hard cider/.test(n)) return ["Beer, Wine & Spirits", "Beer"];

  // ── PASS 3: Food categories (strict patterns, with exclusions) ──

  // Produce — ONLY fresh/raw produce
  if (/\b(fresh |organic |bunch |head of )?(banana|apple|orange|strawberr|blueberr|raspberr|blackberr|grape|watermelon|pineapple|mango|peach|pear|avocado|lemon|lime|cherry|kiwi|pomegranate|cantaloupe|honeydew|plum|nectarine|coconut)\b/.test(n)) {
    if (!/juice|yogurt|soda|candy|gummy|jam|jelly|pie |cake|muffin|ice cream|flavored|flavor |scent|extract|syrup|snack|bar |drink|tea |smoothie|chip|dried|freeze|vitamin|lotion|soap|sauce|vinegar|wine|beer|cider|seltzer|puree|baby|infant|cup |slice|can |canned|pouch/.test(n))
      return ["Produce", "Fresh Fruits"];
  }
  if (/\b(fresh |organic )?(tomato|potato|sweet potato|onion|garlic|lettuce|spinach|kale|broccoli|cauliflower|carrot|celery|cucumber|zucchini|squash|eggplant|mushroom|asparagus|cabbage|radish)\b/.test(n)) {
    if (!/soup|sauce|chip|snack|frozen|canned|juice|cream of|powder|seasoning|flake|ring|nugget|stick|chowder|salsa|ketchup|starch|extract|oil|baby|puree|mix |helper|pizza|dinner|can /.test(n))
      return ["Produce", "Fresh Vegetables"];
  }

  // Dairy — strict patterns
  if (/\b(whole|2%|1%|skim|fat free|lowfat|reduced fat|chocolate|strawberry) milk\b/.test(n)) return ["Dairy & Eggs", "Milk"];
  if (/\b(oat|almond|soy|coconut|cashew|rice) milk\b/.test(n)) return ["Dairy & Eggs", "Plant-Based Milk"];
  if (/\b(cheddar|mozzarella|parmesan|swiss|provolone|gouda|brie|colby|monterey|pepper jack|american|shredded|sliced|block|string|cream|cottage|ricotta|feta|goat) cheese\b/.test(n)) return ["Dairy & Eggs", "Cheese"];
  if (/\b(greek |plain |vanilla |strawberry )?yogurt\b/.test(n) && !/frozen yogurt|yogurt covered|yogurt pretzel/.test(n)) return ["Dairy & Eggs", "Yogurt"];
  if (/\b(unsalted|salted|stick|whipped) butter\b/.test(n)) return ["Dairy & Eggs", "Butter"];
  if (/\b(large|cage.?free|organic|brown|grade a|dozen) eggs?\b/.test(n)) return ["Dairy & Eggs", "Eggs"];
  if (/\b(sour cream|heavy cream|whipping cream|half and half|half & half|coffee creamer)\b/.test(n)) return ["Dairy & Eggs", "Cream & Creamers"];

  // Meat — strict
  if (/\b(chicken breast|chicken thigh|chicken wing|whole chicken|rotisserie chicken|ground chicken|chicken tender|chicken drumstick)\b/.test(n)) return ["Meat & Seafood", "Chicken"];
  if (/\b(ground beef|steak|ribeye|sirloin|filet mignon|chuck roast|brisket|flank steak|skirt steak)\b/.test(n)) return ["Meat & Seafood", "Beef"];
  if (/\b(pork chop|pork loin|pork tenderloin|pork shoulder|pulled pork|ground pork)\b/.test(n)) return ["Meat & Seafood", "Pork"];
  if (/\bbacon\b/.test(n) && !/turkey bacon/.test(n)) return ["Meat & Seafood", "Bacon"];
  if (/\b(sausage|bratwurst|kielbasa|chorizo|hot dog)\b/.test(n)) return ["Meat & Seafood", "Sausage"];
  if (/\b(salmon|tuna|cod|tilapia|catfish|trout|mahi|halibut|snapper) (fillet|steak|portion)?\b/.test(n) && !/canned|can |pouch|helper/.test(n)) return ["Meat & Seafood", "Fish"];
  if (/\b(shrimp|crab|lobster|scallop|crawfish)\b/.test(n)) return ["Meat & Seafood", "Shellfish"];

  // Deli
  if (/\b(deli meat|lunch meat|sliced turkey|sliced ham|salami|pepperoni|bologna|deli slice)\b/.test(n)) return ["Deli", "Deli Meats"];
  if (/rotisserie|prepared meal/.test(n)) return ["Deli", "Prepared Foods"];

  // Bakery
  if (/\b(wheat bread|white bread|sourdough|rye bread|whole grain bread|sandwich bread|bread loaf)\b/.test(n)) return ["Bakery", "Bread"];
  if (/\b(flour tortilla|corn tortilla|wrap|pita|naan|flatbread)\b/.test(n) && !/chip/.test(n)) return ["Bakery", "Tortillas"];
  if (/\b(bagel|english muffin|hamburger bun|hot dog bun|dinner roll|croissant|biscuit)\b/.test(n)) return ["Bakery", "Rolls & Buns"];
  if (/\b(donut|doughnut|muffin|pastry|danish|scone|cinnamon roll)\b/.test(n)) return ["Bakery", "Pastries"];

  // Frozen — check first (frozen + food word)
  if (/frozen pizza|digiorno|totino|red baron|tombstone/.test(n)) return ["Frozen", "Pizza"];
  if (/ice cream|blue bell|ben & jerry|haagen|popsicle|frozen yogurt|sherbet|sorbet|gelato/.test(n)) return ["Frozen", "Ice Cream"];
  if (/frozen dinner|lean cuisine|healthy choice|stouffer|marie callender|pot pie|tv dinner/.test(n)) return ["Frozen", "Frozen Meals"];
  if (/chicken nugget|chicken strip|corn dog|fish stick/.test(n)) return ["Frozen", "Frozen Snacks"];
  if (/frozen (fries|fry)|tater tot|hash brown/.test(n)) return ["Frozen", "Frozen Potatoes"];
  if (/hot pocket|pizza roll|bagel bite|frozen burrito|taquito|egg roll/.test(n)) return ["Frozen", "Frozen Appetizers"];
  if (/frozen (waffle|pancake|french toast)/.test(n)) return ["Frozen", "Frozen Breakfast"];
  if (/frozen (vegetable|broccoli|corn|pea|spinach|green bean)/.test(n)) return ["Frozen", "Frozen Vegetables"];
  if (/frozen (fruit|strawberr|blueberr|mango)|acai/.test(n)) return ["Frozen", "Frozen Fruit"];

  // Beverages — strict
  if (/coca-cola|coca cola|\bpepsi\b|\bsprite\b|dr pepper|dr\. pepper|mountain dew|diet coke|coke zero|ginger ale|root beer|\b7up\b|\bfanta\b|sierra mist/.test(n)) return ["Beverages", "Soda"];
  if (/sparkling water|seltzer|topo chico|la croix|perrier|mineral water/.test(n)) return ["Beverages", "Sparkling Water"];
  if (/\b(orange|apple|grape|cranberry|tomato|pineapple|pomegranate) juice\b/.test(n)) return ["Beverages", "Juice"];
  if (/lemonade|fruit punch/.test(n)) return ["Beverages", "Juice"];
  if (/ground coffee|coffee bean|k-cup|keurig|cold brew|espresso|instant coffee|folgers|maxwell house|starbucks.*coffee/.test(n)) return ["Beverages", "Coffee"];
  if (/\b(green|black|herbal|iced|chai) tea\b|lipton|celestial|tazo|twinings/.test(n) && !/steak/.test(n)) return ["Beverages", "Tea"];
  if (/energy drink|red bull|monster energy|celsius|bang energy|reign/.test(n)) return ["Beverages", "Energy Drinks"];
  if (/gatorade|powerade|body armor|sports drink|electrolyte/.test(n)) return ["Beverages", "Sports Drinks"];
  if (/\b(spring|purified|distilled|bottled) water\b/.test(n)) return ["Beverages", "Water"];
  if (/protein shake|ensure|boost|slim fast|nutrition shake/.test(n)) return ["Beverages", "Nutrition Drinks"];
  if (/kombucha|coconut water/.test(n)) return ["Beverages", "Specialty Drinks"];

  // Snacks
  if (/\b(potato|tortilla|pita|veggie) chip|doritos|lays |cheetos|fritos|pringles|ruffles|tostitos|kettle chip/.test(n)) return ["Snacks", "Chips"];
  if (/pretzel|cracker|goldfish|cheez-it|wheat thin|ritz |triscuit/.test(n)) return ["Snacks", "Crackers"];
  if (/popcorn|kettle corn|smartfood|skinny pop/.test(n)) return ["Snacks", "Popcorn"];
  if (/trail mix|mixed nuts/.test(n)) return ["Snacks", "Nuts & Trail Mix"];
  if (/protein bar|granola bar|energy bar|kind bar|clif bar|nature valley/.test(n)) return ["Snacks", "Bars"];
  if (/beef jerky|slim jim/.test(n)) return ["Snacks", "Jerky"];
  if (/hummus|guacamole|queso dip|bean dip/.test(n)) return ["Snacks", "Dips"];
  if (/\bcookie|oreo|chips ahoy/.test(n)) return ["Snacks", "Cookies"];
  if (/\bcandy\b|gummy|gummies|licorice|taffy|jelly bean|skittles|starburst|sour patch/.test(n)) return ["Snacks", "Candy"];
  if (/\bchocolate\b|m&m|snickers|reese|hershey|kit kat|milky way|twix/.test(n) && !/milk|cocoa powder|baking|syrup/.test(n)) return ["Snacks", "Chocolate"];

  // Pantry
  if (/peanut butter|almond butter|cashew butter/.test(n)) return ["Pantry", "Nut Butters"];
  if (/mac & cheese|mac and cheese|macaroni and cheese|kraft.*mac|velveeta shells/.test(n)) return ["Pantry", "Mac & Cheese"];
  if (/\b(pasta|spaghetti|penne|rigatoni|fettuccine|linguine|rotini|macaroni|lasagna)\b/.test(n) && !/sauce|roni/.test(n)) return ["Pantry", "Pasta"];
  if (/\b(jasmine|brown|white|basmati|wild) rice\b|quinoa/.test(n)) return ["Pantry", "Rice & Grains"];
  if (/\b(olive|vegetable|canola|coconut|avocado) oil\b|cooking spray/.test(n)) return ["Pantry", "Cooking Oils"];
  if (/\b(black|pinto|kidney|navy|great northern) bean|chickpea|lentil|refried bean|baked bean/.test(n)) return ["Pantry", "Beans"];
  if (/\b(chicken|beef|vegetable|bone) broth\b|bouillon/.test(n)) return ["Pantry", "Broth & Stock"];
  if (/tomato sauce|marinara|alfredo|pasta sauce|pesto/.test(n)) return ["Pantry", "Pasta Sauce"];
  if (/canned tomato|diced tomato|crushed tomato|tomato paste/.test(n)) return ["Pantry", "Canned Tomatoes"];
  if (/canned tuna|canned salmon|sardine/.test(n)) return ["Pantry", "Canned Seafood"];
  if (/spam|canned chicken|corned beef|vienna sausage/.test(n)) return ["Pantry", "Canned Meat"];
  if (/\bsoup\b|chicken noodle|tomato soup|chili con/.test(n)) return ["Pantry", "Soup"];
  if (/flour |sugar |brown sugar|baking powder|baking soda|vanilla extract|cocoa powder|cake mix|frosting/.test(n)) return ["Pantry", "Baking"];
  if (/cumin|paprika|cinnamon|garlic powder|onion powder|taco seasoning|italian seasoning|chili powder|black pepper|seasoning blend/.test(n)) return ["Pantry", "Spices"];
  if (/\bhoney\b|maple syrup|agave/.test(n) && !/shampoo|lotion|soap|cereal|nut/.test(n)) return ["Pantry", "Honey & Syrups"];
  if (/jelly |jam |preserves|marmalade/.test(n)) return ["Pantry", "Jelly & Preserves"];
  if (/vinegar|balsamic/.test(n)) return ["Pantry", "Vinegar"];
  if (/ramen|udon|egg noodle|rice noodle/.test(n)) return ["Pantry", "Noodles"];
  if (/hamburger helper|tuna helper|betty crocker helper/.test(n)) return ["Pantry", "Boxed Meals"];
  if (/stuffing|bread crumb|crouton|panko/.test(n)) return ["Pantry", "Bread Crumbs"];
  if (/pudding|jell-o|gelatin/.test(n)) return ["Pantry", "Pudding & Gelatin"];

  // Condiments
  if (/ketchup|mustard/.test(n) && !/pretzel/.test(n)) return ["Condiments", "Ketchup & Mustard"];
  if (/mayonnaise|mayo /.test(n)) return ["Condiments", "Mayonnaise"];
  if (/hot sauce|sriracha|tabasco|cholula|frank's/.test(n)) return ["Condiments", "Hot Sauce"];
  if (/bbq sauce|barbecue sauce/.test(n)) return ["Condiments", "BBQ Sauce"];
  if (/ranch dressing|salad dressing|italian dressing|caesar dressing|vinaigrette/.test(n)) return ["Condiments", "Salad Dressing"];
  if (/soy sauce|teriyaki|hoisin|oyster sauce|fish sauce|worcestershire/.test(n)) return ["Condiments", "Asian Sauces"];
  if (/pickle|relish|\bolive\b|pepperoncini/.test(n) && !/oil/.test(n)) return ["Condiments", "Pickles & Olives"];
  if (/salsa /.test(n)) return ["Condiments", "Salsa"];

  // Breakfast
  if (/cereal|cheerios|frosted flakes|corn flakes|raisin bran|froot loop|lucky charms|cinnamon toast/.test(n)) return ["Breakfast", "Cereal"];
  if (/oatmeal|instant oatmeal|steel cut oat|rolled oat|cream of wheat|grits/.test(n)) return ["Breakfast", "Oatmeal"];
  if (/\bgranola\b/.test(n) && !/bar/.test(n)) return ["Breakfast", "Granola"];
  if (/pancake mix|waffle mix|pancake syrup|krusteaz|aunt jemima|mrs. butterworth/.test(n)) return ["Breakfast", "Pancakes & Waffles"];
  if (/pop.tart|toaster strudel|toaster pastry/.test(n)) return ["Breakfast", "Breakfast Pastries"];

  // International
  if (/\b(taco|enchilada|tamale|mole|adobo|chipotle|salsa verde)\b/.test(n)) return ["International", "Mexican"];
  if (/curry|tikka|masala|chutney|biryani/.test(n)) return ["International", "Indian"];
  if (/sushi|wasabi|miso|udon|soba|seaweed|nori|tofu|edamame/.test(n)) return ["International", "Asian"];
  if (/kimchi|gochujang|bulgogi/.test(n)) return ["International", "Korean"];
  if (/falafel|couscous|tahini|harissa/.test(n)) return ["International", "Mediterranean"];

  // Baby food (after brand check)
  if (/baby food|infant food|toddler food/.test(n)) return ["Baby", "Baby Food"];
  if (/baby formula|infant formula/.test(n)) return ["Baby", "Formula"];

  return ["Pantry", "General"];
}

async function main() {
  let offset = 0, total = 0, changed = 0;
  const deptCounts = {};

  while (true) {
    const resp = await meili("GET", "/indexes/products/documents?limit=1000&offset="+offset+"&fields=id,name");
    if (!resp.results || resp.results.length === 0) break;

    const updates = resp.results.map(d => {
      const [dept, sub] = categorize(d.name);
      const catPath = dept + " > " + sub;
      deptCounts[dept] = (deptCounts[dept]||0)+1;
      return { id: d.id, department: dept, category_path: catPath };
    });

    await meili("PUT", "/indexes/products/documents", updates);
    changed += updates.length;
    total += resp.results.length;
    offset += 1000;
    if (total % 10000 === 0) console.log(total + " categorized");
    if (resp.results.length < 1000) break;
  }

  console.log("\n=== DEFINITIVE DEPARTMENTS ===");
  Object.entries(deptCounts).sort((a,b)=>b[1]-a[1]).forEach(([d,c])=>console.log("  "+d+": "+c));
  console.log("\nTotal:", total, "| Changed:", changed);
}
main();
