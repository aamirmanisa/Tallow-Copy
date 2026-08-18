// FINAL FIX: Re-categorize ALL products with "Produce" department
// that shouldn't be there (44K H-E-B products incorrectly tagged)
// Also fix: Milk-Bone in Dairy, lactose-free tagged as dairy-free
const http = require("http");
const MEILI_KEY = "c299deec78c7b31d3d0db75b5aa25c5c";
function meili(method, path, body) {
  return new Promise((resolve) => {
    const req = http.request({hostname:"127.0.0.1",port:7700,path,method,headers:{"Authorization":"Bearer "+MEILI_KEY,"Content-Type":"application/json"}}, res => {let d="";res.on("data",c=>d+=c);res.on("end",()=>{try{resolve(JSON.parse(d))}catch{resolve(d)}});});
    if(body) req.write(typeof body==="string"?body:JSON.stringify(body));
    req.end();
  });
}

// Type detection (Pass 1)
function detectType(name) {
  const n = (name||"").toLowerCase();
  const petBrands = ["purina","pedigree","iams","blue buffalo","friskies","fancy feast","meow mix","milk-bone","beggin","greenies","temptations","rachael ray nutrish","wellness pet","hill's science","royal canin","nutro ","cesar ","beneful","kibbles","alpo","fresh step","tidy cat","world's best cat"];
  for (const b of petBrands) if (n.includes(b)) return "pet";
  if (/dog food|cat food|cat litter|dog treat|cat treat|puppy food|kitten food|pet food|flea |bird seed/.test(n)) return "pet";

  const householdBrands = ["lysol","clorox","windex","mr clean","pine-sol","swiffer","pledge","febreze","glade","glad ","hefty","bounty","charmin","cottonelle","scott ","reynolds","ziploc","tide ","gain ","downy","cascade","finish ","dawn ","palmolive","ajax ","oxiclean","resolve","snuggle","mrs. meyer","method ","seventh generation"];
  for (const b of householdBrands) if (n.includes(b)) return "household";
  if (/detergent|dish soap|cleaner|disinfect|paper towel|toilet paper|trash bag|garbage bag|dryer sheet|fabric softener|bleach |sponge|air freshener|candle|aluminum foil|plastic wrap|parchment|light bulb|battery |napkin|stain remover|ironing|oven bag|baking cup/.test(n)) return "household";

  const beautyBrands = ["dove ","nivea","olay","neutrogena","l'oreal","garnier","pantene","head & shoulders","tresemme","suave","old spice","secret ","degree ","axe ","gillette","venus ","schick","harry's","colgate","crest ","oral-b","listerine","sensodyne","aveeno","cetaphil","cerave","vaseline","jergens","eucerin","coppertone","banana boat","essie "];
  for (const b of beautyBrands) if (n.includes(b)) return "beauty";
  if (/shampoo|conditioner|body wash|bar soap|hand soap|deodorant|antiperspirant|toothpaste|toothbrush|mouthwash|dental floss|razor|shaving|lotion|moisturizer|sunscreen|lip balm|makeup|mascara|nail polish|hair dye|cotton swab|cologne|perfume|fragrance|body spray|contact lens|eye drops/.test(n)) return "beauty";

  const healthBrands = ["tylenol","advil","aleve","benadryl","zyrtec","claritin","allegra","nyquil","dayquil","mucinex","robitussin","tums","pepto","imodium","dulcolax","miralax","metamucil","band-aid","neosporin","vicks"];
  for (const b of healthBrands) if (n.includes(b)) return "health";
  if (/ibuprofen|acetaminophen|aspirin|medicine|supplement|vitamin |multivitamin|probiotic|melatonin|fish oil|pain relief|allergy |cold & flu|cough |first aid|bandage|thermometer|antacid|heartburn|sleep aid|wart remover|hydrocortisone|pregnancy test|laxative/.test(n)) return "health";

  if (/diaper|pull-up|baby wipe|baby lotion|baby shampoo|baby wash|diaper cream|pacifier|sippy cup/.test(n)) return "baby-care";
  if (/condom|trojan|lubricant|vagisil|feminine|tampon|panty liner|always |kotex/.test(n)) return "beauty";

  if (/vodka|whiskey|bourbon|tequila| gin |rum |brandy|cognac|scotch|mezcal|wine |cabernet|chardonnay|merlot|pinot|champagne|prosecco|moscato| beer|craft beer| ipa |lager| ale |stout|hard seltzer|hard cider/.test(n)) return "alcohol";

  return "food";
}

// Food categorization (Pass 2)
function categorizeFood(name) {
  const n = (name||"").toLowerCase();

  // Produce — only ACTUAL fresh produce
  if (/\b(banana|apple |apples|oranges?|strawberr|blueberr|raspberr|blackberr|grapes?|watermelon|pineapple|mango |peaches?|pears?|avocado|lemons?|limes?|cherry|cherries|kiwi|pomegranate)\b/.test(n)) {
    if (!/juice|yogurt|soda|candy|gummy|jam|jelly|pie |cake|muffin|ice cream|flavored|flavor |scent|extract|syrup|snack|bar |drink|tea |smoothie|chip|dried|freeze|vitamin|lotion|soap|sauce|vinegar|wine|beer|cider|seltzer/.test(n))
      return ["Produce", "Fresh Fruits"];
  }
  if (/\b(tomato|potatoes?|sweet potato|onions?|garlic|lettuce|spinach|kale|broccoli|cauliflower|carrots?|celery|cucumber|zucchini|squash|eggplant|mushroom|corn |asparagus|cabbage|radish)\b/.test(n)) {
    if (!/soup|sauce|chip|snack|frozen|canned|juice|cream of|powder|seasoning|flake|ring|nugget|stick|chowder|salsa|ketchup|starch|extract|oil/.test(n))
      return ["Produce", "Fresh Vegetables"];
  }
  if (/fresh cilantro|fresh basil|fresh mint|fresh parsley|fresh rosemary|fresh thyme|fresh dill/.test(n)) return ["Produce", "Fresh Herbs"];

  // Dairy
  if (/whole milk|2% milk|1% milk|skim milk|fat free milk|chocolate milk|strawberry milk|buttermilk/.test(n)) return ["Dairy & Eggs", "Milk"];
  if (/oat milk|almond milk|soy milk|coconut milk|cashew milk|rice milk/.test(n)) return ["Dairy & Eggs", "Plant-Based Milk"];
  if (/cheddar cheese|mozzarella cheese|parmesan cheese|swiss cheese|shredded cheese|sliced cheese|cream cheese|cottage cheese|ricotta|feta cheese|goat cheese|string cheese|block cheese|colby|provolone|gouda|brie |manchego|gruyere|havarti|muenster|pepper jack/.test(n)) return ["Dairy & Eggs", "Cheese"];
  if (/greek yogurt|yogurt cup|yogurt tub|plain yogurt|vanilla yogurt|strawberry yogurt/.test(n)) return ["Dairy & Eggs", "Yogurt"];
  if (/unsalted butter|salted butter|stick butter|whipped butter|butter spread/.test(n) && !/peanut butter|almond butter|body butter/.test(n)) return ["Dairy & Eggs", "Butter & Spreads"];
  if (/dozen eggs|large eggs|cage.?free egg|organic egg|egg whites|liquid egg|brown eggs|grade a egg/.test(n)) return ["Dairy & Eggs", "Eggs"];
  if (/sour cream|heavy cream|whipping cream|half and half|half & half|coffee creamer|coffee mate|international delight/.test(n)) return ["Dairy & Eggs", "Cream & Creamers"];

  // Meat
  if (/chicken breast|chicken thigh|chicken wing|whole chicken|rotisserie chicken|ground chicken|chicken tender|chicken drumstick/.test(n)) return ["Meat & Seafood", "Chicken"];
  if (/ground beef|steak |ribeye|sirloin|filet mignon|chuck roast|brisket|flank steak|skirt steak/.test(n)) return ["Meat & Seafood", "Beef"];
  if (/pork chop|pork loin|pork tenderloin|pork shoulder|pulled pork|ground pork/.test(n)) return ["Meat & Seafood", "Pork"];
  if (/\bbacon\b|turkey bacon/.test(n)) return ["Meat & Seafood", "Bacon"];
  if (/sausage|bratwurst|kielbasa|chorizo|hot dog/.test(n)) return ["Meat & Seafood", "Sausage & Hot Dogs"];
  if (/deli meat|lunch meat|sliced turkey|sliced ham|salami|pepperoni|bologna/.test(n)) return ["Deli", "Deli Meats"];
  if (/(salmon|tuna|cod|tilapia|catfish|trout|mahi|halibut|snapper) /.test(n) && !/canned|can |pouch/.test(n)) return ["Meat & Seafood", "Fresh Fish"];
  if (/shrimp|crab |lobster|scallop|crawfish/.test(n)) return ["Meat & Seafood", "Shellfish"];

  // Bakery
  if (/wheat bread|white bread|sourdough|rye bread|whole grain bread|sandwich bread|bread loaf/.test(n)) return ["Bakery", "Bread"];
  if (/flour tortilla|corn tortilla|wrap |pita |naan |flatbread/.test(n)) return ["Bakery", "Tortillas & Flatbreads"];
  if (/bagel|english muffin|hamburger bun|hot dog bun|dinner roll|croissant/.test(n)) return ["Bakery", "Rolls & Buns"];
  if (/donut|doughnut|muffin|pastry|danish|scone|cinnamon roll/.test(n)) return ["Bakery", "Pastries"];

  // Pantry
  if (/peanut butter|almond butter|cashew butter/.test(n)) return ["Pantry", "Nut Butters & Jelly"];
  if (/mac & cheese|mac and cheese|macaroni and cheese|kraft.*mac|velveeta|shells & cheese/.test(n)) return ["Pantry", "Mac & Cheese"];
  if (/pasta |spaghetti|penne|rigatoni|fettuccine|linguine|rotini|macaroni|de cecco|barilla|ronzoni/.test(n)) return ["Pantry", "Pasta"];
  if (/ramen|udon|egg noodle|rice noodle|noodle/.test(n)) return ["Pantry", "Noodles"];
  if (/jasmine rice|brown rice|white rice|basmati|wild rice|quinoa/.test(n)) return ["Pantry", "Rice & Grains"];
  if (/olive oil|vegetable oil|canola oil|coconut oil|avocado oil|cooking spray/.test(n)) return ["Pantry", "Cooking Oils"];
  if (/black bean|pinto bean|kidney bean|chickpea|lentil|refried bean|baked beans|bush.s.*bean/.test(n)) return ["Pantry", "Beans & Legumes"];
  if (/chicken broth|beef broth|vegetable broth|bone broth/.test(n)) return ["Pantry", "Broth & Stock"];
  if (/tomato sauce|marinara|alfredo sauce|pasta sauce|pesto/.test(n)) return ["Pantry", "Pasta Sauce"];
  if (/flour |sugar |brown sugar|baking powder|baking soda|vanilla extract|cocoa powder|cake mix/.test(n)) return ["Pantry", "Baking"];
  if (/cumin|paprika|cinnamon|garlic powder|onion powder|taco seasoning|italian seasoning|chili powder|seasoning|spice /.test(n)) return ["Pantry", "Spices & Seasonings"];
  if (/canned tuna|canned salmon|sardine/.test(n)) return ["Pantry", "Canned Seafood"];
  if (/spam|canned chicken|canned meat|corned beef|vienna sausage/.test(n)) return ["Pantry", "Canned Meat"];
  if (/canned tomato|diced tomato|crushed tomato|tomato paste/.test(n)) return ["Pantry", "Canned Tomatoes"];
  if (/soup |chicken noodle|tomato soup|chili |stew /.test(n)) return ["Pantry", "Soup"];
  if (/honey |maple syrup|agave/.test(n) && !/shampoo|lotion|soap/.test(n)) return ["Pantry", "Honey & Syrups"];
  if (/jelly |jam |preserves|marmalade/.test(n)) return ["Pantry", "Jelly & Preserves"];
  if (/hamburger helper|betty crocker helper|tuna helper/.test(n)) return ["Pantry", "Boxed Meals"];
  if (/marinade|grill mates|mccormick|lawry/.test(n)) return ["Pantry", "Marinades & Rubs"];
  if (/stuffing|bread crumb|crouton|panko/.test(n)) return ["Pantry", "Bread Crumbs"];
  if (/pudding|jell-o|gelatin|knox/.test(n)) return ["Pantry", "Pudding & Gelatin"];
  if (/vinegar|balsamic/.test(n)) return ["Pantry", "Vinegar"];
  if (/worcestershire|steak sauce/.test(n)) return ["Condiments", "Steak Sauce"];
  if (/pickle|relish|olive |caper|pepperoncini/.test(n)) return ["Condiments", "Pickles & Olives"];
  if (/salsa |hot sauce|sriracha|tabasco|cholula/.test(n)) return ["Condiments", "Hot Sauce & Salsa"];
  if (/ketchup|mustard /.test(n)) return ["Condiments", "Ketchup & Mustard"];
  if (/mayonnaise|mayo /.test(n)) return ["Condiments", "Mayonnaise"];
  if (/bbq sauce|barbecue sauce/.test(n)) return ["Condiments", "BBQ Sauce"];
  if (/ranch dressing|salad dressing|italian dressing|caesar dressing|vinaigrette/.test(n)) return ["Condiments", "Salad Dressing"];
  if (/soy sauce|teriyaki|hoisin|oyster sauce|fish sauce/.test(n)) return ["Condiments", "Asian Sauces"];
  if (/sauce|dressing|glaze|marinade/.test(n) && !/apple|hot |pasta|tomato|soy/.test(n)) return ["Condiments", "Sauces"];

  // Breakfast
  if (/cereal|cheerios|frosted flakes|corn flakes|raisin bran|froot loop/.test(n)) return ["Breakfast", "Cereal"];
  if (/oatmeal|instant oatmeal|steel cut oat|rolled oat/.test(n)) return ["Breakfast", "Oatmeal"];
  if (/granola /.test(n)) return ["Breakfast", "Granola"];
  if (/pancake mix|waffle mix|pancake syrup|krusteaz/.test(n)) return ["Breakfast", "Pancakes & Waffles"];
  if (/pop.tart|toaster pastry|strudel/.test(n)) return ["Breakfast", "Breakfast Pastries"];

  // Snacks
  if (/potato chip|tortilla chip|doritos|lays |cheetos|fritos|pringles|ruffles|tostitos|kettle chip/.test(n)) return ["Snacks", "Chips"];
  if (/pretzel|cracker|goldfish|cheez-it|wheat thin|ritz |triscuit/.test(n)) return ["Snacks", "Crackers & Pretzels"];
  if (/popcorn|kettle corn|smartfood|skinny pop/.test(n)) return ["Snacks", "Popcorn"];
  if (/trail mix|mixed nuts/.test(n)) return ["Snacks", "Nuts & Trail Mix"];
  if (/protein bar|granola bar|energy bar|kind bar|clif bar|nature valley/.test(n)) return ["Snacks", "Bars"];
  if (/beef jerky|slim jim|meat stick/.test(n)) return ["Snacks", "Jerky"];
  if (/hummus|guacamole|queso dip|bean dip/.test(n)) return ["Snacks", "Dips & Spreads"];
  if (/cookie|cookies|oreo|chips ahoy|biscotti/.test(n)) return ["Snacks", "Cookies"];
  if (/candy|gummy|gummies|licorice|taffy|jelly bean|skittles|starburst/.test(n)) return ["Snacks", "Candy"];
  if (/chocolate|truffle|m&m|snickers|reese|hershey|kit kat/.test(n) && !/cocoa powder|baking|milk/.test(n)) return ["Snacks", "Chocolate"];
  if (/fruit snack|gushers|welch|applesauce|fruit cup/.test(n)) return ["Snacks", "Fruit Snacks"];
  if (/snack|crisps|veggie straw|pirate.s booty|harvest snap/.test(n)) return ["Snacks", "Snacks"];

  // Frozen
  if (/frozen pizza|digiorno|totino|red baron|tombstone/.test(n)) return ["Frozen", "Pizza"];
  if (/ice cream|blue bell|ben & jerry|haagen|popsicle|frozen yogurt|sherbet|sorbet|gelato/.test(n)) return ["Frozen", "Ice Cream & Desserts"];
  if (/frozen dinner|lean cuisine|healthy choice|stouffer|marie callender|pot pie|tv dinner/.test(n)) return ["Frozen", "Frozen Meals"];
  if (/chicken nugget|chicken strip|corn dog|fish stick/.test(n)) return ["Frozen", "Frozen Snacks"];
  if (/frozen fries|tater tot|hash brown/.test(n)) return ["Frozen", "Frozen Potatoes"];
  if (/hot pocket|pizza roll|bagel bite|burrito|taquito|egg roll/.test(n)) return ["Frozen", "Frozen Appetizers"];
  if (/frozen waffle|frozen pancake/.test(n)) return ["Frozen", "Frozen Breakfast"];
  if (/frozen vegetable|frozen broccoli|frozen corn|frozen pea|frozen spinach/.test(n)) return ["Frozen", "Frozen Vegetables"];
  if (/frozen fruit|frozen strawberr|frozen blueberr|acai/.test(n)) return ["Frozen", "Frozen Fruit"];
  if (/frozen/.test(n)) return ["Frozen", "Frozen Foods"];

  // Beverages
  if (/coca-cola|coca cola|pepsi|sprite|dr pepper|mountain dew|diet coke|coke zero|ginger ale|root beer|7up|fanta|sierra mist|\bsoda\b/.test(n)) return ["Beverages", "Soda"];
  if (/sparkling water|seltzer|topo chico|la croix|perrier|mineral water/.test(n)) return ["Beverages", "Sparkling Water"];
  if (/orange juice|apple juice|grape juice|cranberry juice|lemonade|fruit punch|\bjuice\b/.test(n)) return ["Beverages", "Juice"];
  if (/ground coffee|coffee bean|k-cup|keurig|cold brew|espresso|instant coffee|coffee/.test(n)) return ["Beverages", "Coffee"];
  if (/green tea|black tea|herbal tea|iced tea|chai tea|\btea\b/.test(n) && !/steak/.test(n)) return ["Beverages", "Tea"];
  if (/energy drink|red bull|monster energy|celsius|bang energy|reign/.test(n)) return ["Beverages", "Energy Drinks"];
  if (/gatorade|powerade|body armor|sports drink|electrolyte/.test(n)) return ["Beverages", "Sports Drinks"];
  if (/bottled water|spring water|purified water|distilled water/.test(n)) return ["Beverages", "Water"];
  if (/protein shake|ensure|boost|slim fast|nutrition shake/.test(n)) return ["Beverages", "Nutrition Drinks"];
  if (/kombucha|coconut water|aloe vera/.test(n)) return ["Beverages", "Specialty Drinks"];
  if (/crystal light|mio |drink mix|powder mix/.test(n)) return ["Beverages", "Drink Mixes"];
  if (/\bdrink\b|\bbeverage\b/.test(n) && !/dish|hand|fabric/.test(n)) return ["Beverages", "Beverages"];

  // Baby food
  if (/baby food|infant food|gerber |beech-nut/.test(n)) return ["Baby", "Baby Food"];
  if (/baby formula|infant formula|enfamil|similac/.test(n)) return ["Baby", "Formula"];

  // International
  if (/tortilla|taco |enchilada|chipotle|adobo|mole |jalape|tamale|masa /.test(n)) return ["International", "Mexican"];
  if (/curry|tikka|masala|chutney|biryani|naan /.test(n)) return ["International", "Indian"];
  if (/sushi|wasabi|miso|udon|soba|seaweed|nori|tofu|edamame/.test(n)) return ["International", "Asian"];
  if (/kimchi|gochujang|bulgogi/.test(n)) return ["International", "Korean"];
  if (/falafel|couscous|harissa|tahini/.test(n)) return ["International", "Mediterranean"];

  return ["General Grocery", "General Grocery"];
}

function categorizeNonFood(type, name) {
  const n = (name||"").toLowerCase();
  if (type === "pet") {
    if (/dog food|puppy/.test(n)) return ["Pet", "Dog Food"];
    if (/cat food|kitten|fancy feast|friskies|meow mix/.test(n)) return ["Pet", "Cat Food"];
    if (/cat litter|kitty litter/.test(n)) return ["Pet", "Cat Litter"];
    if (/dog treat|milk-bone|beggin/.test(n)) return ["Pet", "Dog Treats"];
    if (/cat treat|temptation/.test(n)) return ["Pet", "Cat Treats"];
    return ["Pet", "Pet Supplies"];
  }
  if (type === "household") {
    if (/paper towel|toilet paper|tissue|napkin/.test(n)) return ["Household", "Paper Products"];
    if (/detergent|fabric softener|dryer sheet|bleach|stain/.test(n)) return ["Household", "Laundry"];
    if (/dish soap|dishwasher/.test(n)) return ["Household", "Dish Care"];
    if (/trash bag|garbage bag/.test(n)) return ["Household", "Trash Bags"];
    if (/foil|plastic wrap|parchment|zip/.test(n)) return ["Household", "Food Storage"];
    if (/cleaner|disinfect|wipes/.test(n)) return ["Household", "Cleaning"];
    if (/air freshener|candle/.test(n)) return ["Household", "Air Fresheners"];
    return ["Household", "Household Essentials"];
  }
  if (type === "beauty") {
    if (/shampoo|conditioner/.test(n)) return ["Health & Beauty", "Hair Care"];
    if (/body wash|bar soap|hand soap|sanitizer/.test(n)) return ["Health & Beauty", "Body Care"];
    if (/deodorant|antiperspirant/.test(n)) return ["Health & Beauty", "Deodorant"];
    if (/toothpaste|toothbrush|mouthwash|floss/.test(n)) return ["Health & Beauty", "Oral Care"];
    if (/lotion|moisturizer|sunscreen|lip balm/.test(n)) return ["Health & Beauty", "Skin Care"];
    if (/razor|shaving|gillette|venus |schick/.test(n)) return ["Health & Beauty", "Shaving"];
    if (/contact lens|eye drop/.test(n)) return ["Health & Beauty", "Eye Care"];
    if (/condom|feminine|tampon|pad /.test(n)) return ["Health & Beauty", "Feminine Care"];
    if (/nail polish|mascara|lipstick|makeup|cosmetic/.test(n)) return ["Health & Beauty", "Cosmetics"];
    return ["Health & Beauty", "Personal Care"];
  }
  if (type === "health") {
    if (/vitamin|supplement|probiotic|fish oil/.test(n)) return ["Health", "Vitamins & Supplements"];
    if (/pain|ibuprofen|acetaminophen|aspirin/.test(n)) return ["Health", "Pain Relief"];
    if (/allergy|zyrtec|claritin/.test(n)) return ["Health", "Allergy"];
    if (/cold|cough|flu|vicks|nyquil|dayquil/.test(n)) return ["Health", "Cold & Flu"];
    if (/heartburn|antacid|digestive|laxative/.test(n)) return ["Health", "Digestive"];
    if (/sleep|melatonin/.test(n)) return ["Health", "Sleep"];
    return ["Health", "Health Care"];
  }
  if (type === "baby-care") {
    if (/diaper/.test(n)) return ["Baby", "Diapers"];
    if (/wipe/.test(n)) return ["Baby", "Wipes"];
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

// Fix dairy-free tag
function fixDietaryTags(tags, name) {
  const n = (name||"").toLowerCase();
  const newTags = (tags||[]).filter(t => {
    // Remove dairy-free if it's actually lactose-free dairy (still contains milk)
    if (t === "dairy-free" && /lactose.?free/.test(n) && /milk|cream|cheese|yogurt/.test(n)) return false;
    return true;
  });
  return newTags;
}

async function main() {
  let offset = 0, fixed = 0, total = 0;
  const deptCounts = {};

  while (true) {
    const resp = await meili("GET", "/indexes/products/documents?limit=1000&offset="+offset+"&fields=id,name,brand,department,dietary_tags");
    if (!resp.results || resp.results.length === 0) break;

    const updates = [];
    for (const d of resp.results) {
      const name = d.name || "";
      const type = detectType(name);
      let dept, sub;
      if (type === "food") {
        [dept, sub] = categorizeFood(name);
      } else {
        [dept, sub] = categorizeNonFood(type, name);
      }
      const catPath = dept === sub ? dept : dept + " > " + sub;

      // Fix dietary tags
      const fixedTags = fixDietaryTags(d.dietary_tags, name);
      const tagsChanged = JSON.stringify(fixedTags) !== JSON.stringify(d.dietary_tags||[]);

      if (d.department !== dept || tagsChanged) {
        updates.push({ id: d.id, department: dept, category_path: catPath, dietary_tags: fixedTags });
        fixed++;
      }
      deptCounts[dept] = (deptCounts[dept]||0)+1;
    }

    if (updates.length > 0) await meili("PUT", "/indexes/products/documents", updates);
    total += resp.results.length;
    offset += 1000;
    if (total % 10000 === 0) console.log(total + " processed, " + fixed + " fixed");
    if (resp.results.length < 1000) break;
  }

  console.log("\n=== FINAL DEPARTMENTS ===");
  Object.entries(deptCounts).sort((a,b)=>b[1]-a[1]).forEach(([d,c])=>console.log("  "+d+": "+c));
  console.log("\nTotal:", total, "| Fixed:", fixed);
}
main();
