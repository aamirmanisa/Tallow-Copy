#!/usr/bin/env node
// ============================================================================
// HackTheCart — Unified Product Pipeline
// Parses, enriches, cross-matches, and uploads products from all stores
// Run: node hackthecart/pipeline_process.mjs
// ============================================================================

import fs from 'fs';
import path from 'path';
import { execSync } from 'child_process';

// ============================================================================
// CONFIG
// ============================================================================

const BASE = path.resolve('hackthecart/infra/scripts');
const PIPELINE_OUT = path.resolve('hackthecart/pipeline_data');
const SSH_KEY = (process.env.HOME || process.env.USERPROFILE) + '/.ssh/hackthecart_deploy';
const SERVER = 'root@204.168.219.219';
const MEILI_URL = 'http://127.0.0.1:7700';
const MEILI_KEY = 'c299deec78c7b31d3d0db75b5aa25c5c';
const BATCH_SIZE = 10_000;
const NOW_UNIX = Math.floor(Date.now() / 1000);

// ============================================================================
// STAPLES DICTIONARY — anti-words + boost-words for scoring
// ============================================================================

const STAPLES = {
  milk: {
    depts: ['Dairy & Eggs', 'Beverages'],
    anti: ['chocolate', 'duds', 'bar', 'bone', 'bath', 'thistle', 'weed', 'shake', 'protein', 'cookie', 'crunchie', 'body lotion', 'soap', 'shampoo', 'conditioner', 'makeup'],
    boost: ['whole', '2%', '1%', 'skim', 'gallon', 'half', 'fat', 'lactose', 'organic', 'vitamin', 'reduced', 'oat milk', 'almond milk', 'soy milk', 'coconut milk']
  },
  eggs: {
    depts: ['Dairy & Eggs'],
    anti: ['beater', 'noodle', 'roll', 'nog', 'wash', 'plant', 'chair', 'crate', 'salad', 'mcmuffin', 'sandwich', 'burrito', 'deviled', 'pickled'],
    boost: ['large', 'dozen', 'cage', 'free range', 'grade a', 'brown', 'white', 'organic', 'farm', 'fresh', 'pasture', 'ct', 'count']
  },
  butter: {
    depts: ['Dairy & Eggs'],
    anti: ['lettuce', 'wine', 'sauvignon', 'peanut', 'almond', 'finger', 'cup', 'scotch', 'bean', 'pecan', 'crunch', 'cookie', 'bread', 'nutter', 'body', 'popcorn'],
    boost: ['salted', 'unsalted', 'stick', 'whipped', 'european', 'grass', 'kerrygold', 'challenge', 'land o', 'sweet cream', 'quarters']
  },
  bread: {
    depts: ['Bakery & Bread'],
    anti: ['wine', 'crumb', 'pudding', 'butter', 'stick', 'pan', 'maker', 'knife', 'box', 'basket', 'plate', 'machine'],
    boost: ['sliced', 'white', 'wheat', 'whole', 'loaf', 'sourdough', 'rye', 'sandwich', 'wonder', 'sara lee', 'natures own', 'pepperidge', 'arnold', 'oz']
  },
  flour: {
    depts: ['Pantry & Canned'],
    anti: ['tortilla', 'noodle', 'stick', 'pancit', 'sack', 'corn tortilla'],
    boost: ['all purpose', 'self rising', 'whole wheat', 'unbleached', 'bread flour', 'cake flour', 'king arthur', 'gold medal', 'pillsbury', 'bob', 'ap', 'bleached', 'lb', 'bag']
  },
  sugar: {
    depts: ['Pantry & Canned'],
    anti: ['zero', 'free', 'substitute', 'snap', 'drink', 'energy', 'water', 'soda', 'gum', 'cookie', 'cereal', 'candy', 'ghost'],
    boost: ['granulated', 'brown', 'powdered', 'confectioner', 'cane', 'domino', 'c&h', 'imperial', 'pure', 'white', 'bag', 'lb']
  },
  salt: {
    depts: ['Pantry & Canned', 'Condiments & Sauces'],
    anti: ['free', 'lick', 'water', 'lamp', 'caramel', 'vinegar', 'alternative', 'substitute', 'away', 'body', 'bath', 'scrub', 'spray'],
    boost: ['table', 'iodized', 'sea', 'kosher', 'morton', 'himalayan', 'celtic', 'fine', 'coarse', 'rock']
  },
  rice: {
    depts: ['Pantry & Canned'],
    anti: ['roni', 'krispies', 'cake', 'treat', 'noodle', 'paper', 'vinegar', 'wine', 'milk', 'pudding', 'flour', 'cereal', 'crispy', 'syrup'],
    boost: ['white', 'brown', 'long grain', 'jasmine', 'basmati', 'instant', 'minute', 'uncle', 'calrose', 'wild', 'enriched', 'bag', 'lb']
  },
  pasta: {
    depts: ['Pantry & Canned'],
    anti: ['roni', 'sauce', 'salad', 'bake', 'night'],
    boost: ['spaghetti', 'penne', 'rigatoni', 'rotini', 'fusilli', 'elbow', 'macaroni', 'linguine', 'fettuccine', 'barilla', 'ronzoni', 'angel hair', 'dry', 'box', 'oz', 'lb']
  },
  cheese: {
    depts: ['Dairy & Eggs'],
    anti: ['crouton', 'cake', 'cloth', 'steak', 'burger', 'ball', 'puff', 'straw', 'whiz', 'nip', 'flavor', 'cracker'],
    boost: ['shredded', 'sliced', 'block', 'cheddar', 'mozzarella', 'swiss', 'provolone', 'american', 'colby', 'pepper jack', 'parmesan', 'cream cheese', 'cottage', 'kraft', 'sargento', 'tillamook']
  },
  chicken: {
    depts: ['Meat & Seafood'],
    anti: ['of the sea', 'noodle', 'soup', 'broth', 'stock', 'gizzard', 'liver', 'heart', 'feet', 'alfredo', 'pot pie', 'fried rice', 'salad', 'flavor', 'bouillon', 'ramen', 'nugget', 'tender', 'strip', 'wing', 'finger', 'kiev'],
    boost: ['breast', 'thigh', 'drumstick', 'whole', 'boneless', 'skinless', 'organic', 'free range', 'fresh', 'raw', 'lb', 'per pound', 'split', 'quarter']
  },
  beef: {
    depts: ['Meat & Seafood'],
    anti: ['jerky', 'broth', 'stock', 'stew', 'ravioli', 'burrito', 'taco', 'flavor', 'bouillon', 'ramen'],
    boost: ['ground', 'chuck', 'sirloin', 'ribeye', 'steak', 'roast', 'stew meat', 'lean', '80', '85', '90', 'fresh', 'raw', 'lb', 'per pound', 'angus']
  },
  coffee: {
    depts: ['Beverages', 'Breakfast & Cereal'],
    anti: ['mate', 'creamer', 'table', 'filter', 'mug', 'maker', 'machine', 'weather', 'shirt', 'cup', 'sleeve', 'book', 'syrup', 'liqueur', 'candy', 'ice cream', 'cake', 'yogurt'],
    boost: ['ground', 'whole bean', 'roast', 'medium', 'dark', 'light', 'folgers', 'maxwell', 'starbucks', 'dunkin', 'keurig', 'pod', 'k-cup', 'arabica', 'colombian', 'french roast', 'espresso', 'decaf', 'organic', 'instant', 'cafe', 'oz', 'bag', 'can']
  },
  water: {
    depts: ['Beverages'],
    anti: ['cracker', 'melon', 'color', 'proof', 'bottle cap', 'gun', 'fall', 'slide', 'hose', 'heater', 'filter', 'purifier', 'softener', 'sport', 'park', 'table', 'flosser', 'resistant', 'tight', 'balloon'],
    boost: ['spring', 'purified', 'distilled', 'drinking', 'mineral', 'sparkling', 'gallon', 'pack', 'dasani', 'aquafina', 'poland', 'fiji', 'evian', 'essentia', 'smart', 'arrowhead', 'ozarka', 'deer park', 'nestle pure', 'crystal geyser', 'case', 'bottle']
  },
  soda: {
    depts: ['Beverages'],
    anti: ['baking', 'bread', 'ash', 'stream', 'boot', 'shoe', 'jerk', 'fountain', 'maker', 'machine', 'can cooler', 'blaster', 'bottle opener'],
    boost: ['cola', 'pepsi', 'coke', 'sprite', 'fanta', 'mountain dew', 'dr pepper', '7up', 'crush', 'ginger ale', 'root beer', 'diet', 'zero', 'cherry', 'pack', 'liter', 'can', 'oz', 'bottle']
  },
  bacon: {
    depts: ['Meat & Seafood'],
    anti: ['bit', 'grease', 'flavored', 'seasoning', 'wrapped', 'ranch', 'burger', 'mac', 'salad', 'jerky', 'crumble', 'topping', 'cheddar'],
    boost: ['thick', 'sliced', 'cut', 'hickory', 'smoked', 'applewood', 'center', 'regular', 'turkey', 'oscar', 'hormel', 'wright', 'fresh', 'uncured', 'nitrate', 'lb', 'package', 'strip', 'oz']
  },
  yogurt: {
    depts: ['Dairy & Eggs'],
    anti: ['container', 'covered', 'raisin', 'pretzel', 'chip', 'bark', 'dip', 'parfait', 'snack', 'tube', 'bar', 'holder', 'spoon', 'cup holder'],
    boost: ['greek', 'plain', 'vanilla', 'strawberry', 'blueberry', 'chobani', 'fage', 'oikos', 'yoplait', 'dannon', 'siggi', 'stonyfield', 'noosa', 'whole milk', 'nonfat', 'low fat', 'organic', 'cup', 'oz']
  },
  cereal: {
    depts: ['Breakfast & Cereal'],
    anti: ['bar', 'bowl', 'container', 'dispenser', 'killer', 'book', 'holder', 'spoon'],
    boost: ['cheerios', 'frosted', 'flakes', 'loops', 'krispies', 'chex', 'raisin', 'bran', 'granola', 'oat', 'corn', 'puffs', 'crunch', 'kellogg', 'general mills', 'post', 'quaker', 'lucky', 'cinnamon', 'honey', 'fruit', 'cocoa', 'captain', 'life', 'special', 'family', 'box', 'oz']
  },
  tortillas: {
    depts: ['Bakery & Bread', 'Pantry & Canned'],
    anti: ['chip', 'soup', 'warmer', 'press', 'maker', 'bowl', 'strip', 'casserole', 'kit', 'crusted', 'pizza'],
    boost: ['flour', 'corn', 'soft', 'mission', 'guerrero', 'la banderita', 'old el paso', 'small', 'medium', 'large', 'burrito', 'fajita', 'taco', 'whole wheat', 'street', 'pack', 'ct', 'count', 'wrap']
  },
  honey: {
    depts: ['Pantry & Canned', 'Condiments & Sauces'],
    anti: ['nut', 'mustard', 'butter', 'ham', 'wheat', 'crisp', 'smack', 'bunches', 'graham', 'bun', 'glaze', 'roasted', 'bbq', 'sriracha', 'comb', 'badger', 'bee', 'bear shaped', 'dijon'],
    boost: ['raw', 'pure', 'organic', 'clover', 'wildflower', 'manuka', 'local', 'bear', 'squeeze', 'bottle', 'oz', 'lb', '100%', 'natural']
  },
  shrimp: {
    depts: ['Meat & Seafood', 'Frozen'],
    anti: ['chip', 'cracker', 'ramen', 'flavor', 'sauce', 'cocktail', 'tempura', 'scampi', 'linguine', 'pasta', 'alfredo', 'fried rice'],
    boost: ['raw', 'cooked', 'peeled', 'deveined', 'tail', 'frozen', 'fresh', 'jumbo', 'large', 'medium', 'small', 'wild', 'farm', 'count', 'lb', 'bag', 'ring', 'ez peel']
  },
  salmon: {
    depts: ['Meat & Seafood', 'Frozen'],
    anti: ['cake', 'burger', 'jerky', 'dip', 'spread', 'croquette', 'flavor', 'pouches'],
    boost: ['fillet', 'filet', 'fresh', 'frozen', 'atlantic', 'wild', 'sockeye', 'king', 'coho', 'smoked', 'skin', 'skinless', 'boneless', 'portion', 'steak', 'lb', 'oz', 'farm raised', 'alaskan']
  },
};

// ============================================================================
// DEPARTMENT CLASSIFIER (from product name)
// ============================================================================

const VALID_DEPARTMENTS = new Set([
  'Dairy & Eggs', 'Meat & Seafood', 'Produce', 'Bakery & Bread',
  'Pantry & Canned', 'Snacks & Chips', 'Frozen', 'Beverages',
  'Breakfast & Cereal', 'Candy & Sweets', 'Condiments & Sauces',
  'Household & Cleaning', 'Health & Personal Care', 'Baby', 'Pet',
  'Electronics & Tech', 'Clothing & Shoes', 'Home & Kitchen',
  'Toys & Games', 'Books & Entertainment',
]);

function classifyDepartment(name, existingDept) {
  if (existingDept && VALID_DEPARTMENTS.has(existingDept)) {
    return existingDept;
  }
  const n = (name || '').toLowerCase();

  // === NON-GROCERY DEPARTMENTS (check first) ===

  // Electronics & Tech
  if (/\b(tv|television|laptop|chromebook|macbook|ipad|tablet|computer|monitor|printer|keyboard|mouse|webcam|usb|hard drive|ssd|flash drive|iphone|samsung galaxy|phone case|charger|cable|power bank|airpods|earbuds|headphone|speaker|echo|google nest|apple watch|smartwatch|fitbit|gopro|camera|doorbell|security camera|thermostat|smart plug|smart light|roku|fire stick|apple tv|chromecast|xbox|playstation|ps5|nintendo switch|gaming|controller|steam deck|drone|wifi router|modem|hdmi|ethernet|microphone|bluetooth|led light|ring doorbell|blink|tile|airtag|wireless|battery pack|adapter|battery|memory card|sd card|usb.c|lightning|thunderbolt|projector|scanner|ink cartridge|toner)\b/.test(n)) return 'Electronics & Tech';

  // Clothing & Shoes
  if (/\b(t.shirt|shirt|polo|blouse|tank top|sweater|hoodie|sweatshirt|jacket|coat|vest|blazer|cardigan|dress|romper|jumpsuit|jeans|pants|leggings|joggers|shorts|skirt|pajamas|robe|underwear|boxer|bra|sports bra|socks|tights|swimsuit|bikini|sneakers|running shoes|nike|adidas|new balance|puma|converse|vans|skechers|boots|sandals|flip flops|slides|slippers|heels|flats|loafers|crocs|birkenstock|ugg|graphic tee|sweatpant|cargo|denim|bodysuit|onesie|tunic|fleece|puffer|windbreaker|raincoat|beanie|hat|cap|scarf|gloves|mittens|belt)\b/.test(n)) return 'Clothing & Shoes';

  // Home & Kitchen
  if (/\b(sofa|couch|recliner|coffee table|dining table|desk|office chair|bookshelf|tv stand|dresser|nightstand|bed frame|mattress|futon|lamp|ceiling fan|rug|curtain|throw pillow|blanket|comforter|bedding|sheet set|shower curtain|mirror|wall art|frame|candle|vase|basket|storage bin|vacuum|roomba|air purifier|humidifier|heater|fan\b|pots|pans|cookware|skillet|baking sheet|cutting board|knife set|utensil|blender|food processor|kitchenaid|air fryer|instant pot|slow cooker|toaster|microwave|coffee maker|keurig|electric kettle|plate set|dinnerware|flatware|threshold|room essentials|casaluna|opalhouse|hearth|magnolia|project 62|pillowfort|furniture|duvet|quilt|tablecloth|placemat|napkin ring|organizer|shelf|hook|hanger|drawer|cabinet|wreath|garland|ornament|seasonal|christmas|halloween|easter|valentine|decor|decoration|bicycle|bike\b|skateboard|basketball|football|soccer|baseball|tennis|golf|yoga mat|dumbbell|kettlebell|treadmill|exercise|camping|tent|sleeping bag|cooler\b|fishing|hiking|pool\b|inflatable|trampoline|grill\b|charcoal|lawn mower|garden|patio|outdoor furniture|fire pit|gazebo|umbrella|notebook|pen\b|pencil|marker|crayon|highlighter|glue\b|tape\b|scissors|stapler|folder|binder|calculator|paper\b|envelope|greeting card|gift wrap|planner|journal|backpack|lunch box|dry erase|whiteboard|post.it|sticky note)\b/.test(n)) return 'Home & Kitchen';

  // Toys & Games
  if (/\b(lego|barbie|hot wheels|nerf|play.doh|action figure|doll|dollhouse|stuffed animal|plush|board game|card game|puzzle|rc car|toy|pokemon|trading card|uno|monopoly|squishmallow|paw patrol|disney princess|marvel|star wars|mario|minecraft|roblox|coloring|craft kit|sticker|play set|building block|ride on|scooter|tricycle|swing set|playhouse)\b/.test(n)) return 'Toys & Games';

  // Books & Entertainment
  if (/\b(book|novel|paperback|hardcover|dvd|blu.ray|vinyl|record|cd\b|movie|film|series|season|documentary|audio|magazine|comic|manga|graphic novel|streaming|music)\b/.test(n) && !/\b(cook|recipe|food)\b/.test(n)) return 'Books & Entertainment';

  // === GROCERY DEPARTMENTS ===

  // Dairy & Eggs
  if (/\b(milk|cheese|yogurt|butter|eggs?|cream cheese|cottage cheese|sour cream|half & half|half and half|whipped cream|creamer|oat milk|almond milk|soy milk|coconut milk|cashew milk|lactose|eggnog|kefir|ghee|margarine|ricotta|brie|gouda|feta|goat cheese|mozzarella|parmesan|cheddar|provolone|swiss|colby|monterey jack|pepper jack|muenster|havarti|gruyere|american cheese)\b/.test(n) &&
      !/\b(chocolate milk|milkshake|body|lotion|bath|soap|shampoo|conditioner)\b/.test(n)) return 'Dairy & Eggs';

  // Meat & Seafood
  if (/\b(chicken|beef|pork|turkey|bacon|sausage|ham|steak|ground|ribeye|sirloin|drumstick|thigh|breast|lamb|veal|bison|venison|shrimp|salmon|tuna|cod|tilapia|crab|lobster|fish fillet|catfish|mahi|swordfish|halibut|trout|oyster|clam|mussel|scallop|crawfish|deli meat|lunch meat|cold cut|rotisserie|hot dog|bratwurst|kielbasa|chorizo|pepperoni|salami|prosciutto|corned beef|pastrami|pork chop|pork loin|rack of lamb|ground turkey|ground pork|ground chicken|filet mignon|t.bone|new york strip|flank|skirt steak|brisket|roast|prime rib|meatball|meat loaf|crab cake|fish stick|anchov|sardine|mackerel|sea bass|grouper|snapper|calamari|squid|octopus)\b/.test(n) &&
      !/\b(broth|stock|soup|bouillon|flavor|ramen|cracker|chip|goldfish|body|lotion)\b/.test(n)) return 'Meat & Seafood';

  // Produce
  if (/\b(apple|banana|orange|grape|strawberr|blueberr|raspberr|blackberr|mango|pineapple|watermelon|cantaloupe|peach|pear|plum|cherry|avocado|lemon|lime|kiwi|pomegranate|papaya|guava|tomato|potato|onion|garlic|carrot|celery|broccoli|cauliflower|spinach|lettuce|kale|cucumber|pepper|zucchini|squash|corn on|sweet potato|mushroom|asparagus|cabbage|eggplant|radish|beet|turnip|artichoke|jalapeno|serrano|cilantro|parsley|basil|mint leaves|ginger root|arugula|chard|collard|romaine|spring mix|salad mix|herb|dill|thyme|rosemary|sage|chive|scallion|shallot|leek|fennel|endive|bok choy|bean sprout|jicama|plantain|coconut|fig|date|apricot|nectarine|tangerine|clementine|mandarin|grapefruit|persimmon|dragon fruit|passion fruit|lychee|starfruit)\b/.test(n) &&
      !/\b(juice|jam|jelly|sauce|salsa|chip|cracker|candy|gummies|flavored|dried|cereal|yogurt|ice cream|pie|cake|sticker|book|decor|print|fabric|candle|costume|toy|figurine|shirt|phone|case|cushion|pillow|rug|curtain|towel|plate|bowl|cup|mug|bag|backpack|wallet|ring|necklace|earring|bracelet|watch|game|puzzle|paint|soap|lotion|shampoo|lip|nail|scent|fragrance|body wash|body lotion|hand cream|air freshener|wax melt|car|vehicle|fries|seed|plant|garden|bulb|flower|bouquet|arrangement|extract|essential oil|flavor|infused|candle|room spray|perfume|cologne|bath bomb|scrub|mask|peel|cleaner|detergent|dish|sponge|spray|wipe|sanitizer|color|dye|art|craft|drawing|vinyl|wrap|label|tape|ribbon|box|container|bin|tray|holder|rack|stand|mount|kit|set|collection|bundle|pack\b|assortment)\b/.test(n)) return 'Produce';

  // Bakery & Bread
  if (/\b(bread|bagel|muffin|croissant|roll|bun|biscuit|donut|doughnut|cake|pie|cupcake|pastry|danish|scone|tortilla|pita|naan|ciabatta|focaccia|brioche|cornbread|english muffin|flatbread|sourdough|rye bread|wheat bread|white bread|pumpernickel|challah|pretzel bread|crumpet|waffle|pancake)\b/.test(n) &&
      !/\b(crumb|pudding|machine|maker|pan|knife|board|mix\b)\b/.test(n)) return 'Bakery & Bread';

  // Frozen
  if (/\b(frozen|ice cream|popsicle|gelato|frozen pizza|frozen dinner|frozen meal|frozen waffle|frozen vegetable|frozen fruit|frozen chicken|frozen fish|frozen shrimp|frozen burrito|tv dinner|hot pocket|lean cuisine|stouffer|totino|digiorno|eggo|pillsbury|frozen yogurt|sorbet|frozen pie|frozen bread|frozen appetizer|frozen breakfast|frozen snack|frozen entree|frozen lasagna|frozen pot pie|frozen wing|frozen nugget|frozen fry|frozen tater tot|frozen onion ring|frozen mozzarella stick|ben & jerry|haagen|talenti|breyers|blue bunny|klondike|drumstick|outshine)\b/.test(n)) return 'Frozen';

  // Beverages (includes beer, wine, spirits)
  if (/\b(water\b|soda|cola|pepsi|coke|sprite|juice|lemonade|tea\b|coffee|energy drink|gatorade|powerade|kombucha|sparkling|seltzer|drink mix|kool.aid|crystal light|v8|coconut water|beer|ale|lager|ipa|stout|porter|wine|champagne|prosecco|moscato|cabernet|merlot|chardonnay|tequila|vodka|whiskey|bourbon|rum\b|gin\b|brandy|cognac|mezcal|scotch|hard seltzer|hard cider|sake|limeade|punch|smoothie|protein shake|electrolyte|pedialyte|body armor|celsius|monster|red bull|rockstar|bang|reign|prime|liquid iv|mio|tang|capri sun|kool aid|hawaiian punch|nesquik|ovaltine|hot chocolate|chai)\b/.test(n) &&
      !/\b(filter|heater|hose|gun|balloon|proof|table|flosser|maker|machine|mug|cup|pot|kettle)\b/.test(n)) return 'Beverages';

  // Breakfast & Cereal
  if (/\b(cereal|oatmeal|granola|pancake mix|waffle mix|syrup|breakfast bar|pop.?tart|grits|cream of wheat|instant breakfast|breakfast sandwich|breakfast burrito|breakfast sausage|toaster strudel|muesli|bran flakes|corn flakes|cheerios|frosted flakes|fruit loops|cocoa puffs|lucky charms|cinnamon toast|raisin bran|life cereal|grape nuts|special k|honey bunches|captain crunch|apple jacks|froot loops|overnight oats|steel cut oats|quick oats|rolled oats)\b/.test(n) &&
      !/\b(bar holder|dispenser|container)\b/.test(n)) return 'Breakfast & Cereal';

  // Candy & Sweets (separate from snacks)
  if (/\b(candy|candies|gummy|gummies|chocolate bar|lollipop|licorice|taffy|caramel chew|jelly bean|hard candy|sour patch|skittles|starburst|m&m|reese|snickers|twix|kit kat|milky way|butterfinger|nerds|jolly rancher|airheads|swedish fish|trolli|haribo|twizzler|fruit snack|gum\b|chewing gum|bubble gum|mint\b|breath mint|altoids|tic tac|lifesaver|tootsie|hershey|godiva|lindt|ghirardelli|ferrero|toblerone|york peppermint|almond joy|mounds|heath|skor|whoppers|milk duds|raisinets|100 grand|baby ruth|payday|zagnut|bit o honey|charleston chew|sugar daddy|peeps|marshmallow|cotton candy|rock candy|fudge|praline|truffle|bonbon|caramel|butterscotch|peppermint|spearmint|wintergreen|cinnamon candy|sour candy|gumball|gum drop|jelly belly|smarties|sweet tarts|pixie stix|fun dip|warheads|cry baby|ring pop|push pop|blow pop)\b/.test(n)) return 'Candy & Sweets';

  // Snacks & Chips
  if (/\b(chips?|crackers?|popcorn|pretzel|nuts?\b|trail mix|jerky|snack|cookies?|brownie|goldfish|cheez.it|doritos|lays|pringles|cheetos|ruffles|tostitos|oreo|nutter|fig newton|granola bar|protein bar|rice cake|rice crisp|cheese puff|cheese ball|corn chip|tortilla chip|pita chip|veggie chip|kettle|funyuns|fritos|bugles|chex mix|combos|munchies|snack mix|party mix|animal cracker|graham cracker|ritz|triscuit|wheat thin|club cracker|saltine|oyster cracker|cheese cracker|nilla wafer|oreo|chips ahoy|nutter butter|fig bar|belvita|nature valley|kind bar|cliff bar|rxbar|larabar|quest bar|luna bar|power bar|think thin|slim jim|beef stick|meat stick|pork rind|pirate booty|smart food|skinny pop|boom chicka pop)\b/.test(n) &&
      !/\b(chocolate milk|chip dip)\b/.test(n)) return 'Snacks & Chips';

  // Condiments & Sauces
  if (/\b(ketchup|mustard|mayo|mayonnaise|sauce|dressing|hot sauce|salsa|vinegar|soy sauce|bbq|seasoning|spice|cumin|paprika|cinnamon|oregano|basil|chili powder|garlic powder|onion powder|worcestershire|sriracha|tabasco|ranch|italian dressing|caesar|relish|horseradish|teriyaki|hoisin|fish sauce|oyster sauce|curry paste|chutney|pesto|marinara|alfredo|enchilada sauce|taco sauce|buffalo sauce|wing sauce|steak sauce|a1|heinz|french|thousand island|blue cheese|honey mustard|chipotle|adobo|gochujang|sambal|tahini|hummus|guacamole|mole|salad dressing|cooking spray|cooking oil|olive oil|vegetable oil|canola|coconut oil|sesame oil|avocado oil|peanut oil|corn oil|sunflower oil)\b/.test(n)) return 'Condiments & Sauces';

  // Pantry & Canned (catch-all for dry goods, canned, baking, grains, international)
  if (/\b(rice|pasta|spaghetti|penne|macaroni|noodle|bean|lentil|canned|soup|broth|stock|tuna can|tomato sauce|tomato paste|diced tomato|flour|sugar|salt\b|baking powder|baking soda|yeast|vanilla extract|corn starch|peanut butter|jelly|jam|honey|maple|molasses|tortilla|taco shell|enchilada|tamale|mole|adobo|curry|ramen|udon|soba|nori|wasabi|miso|garam masala|goya|la costena|mi tienda|thai kitchen|kikkoman|chickpea|black bean|kidney bean|pinto bean|navy bean|great northern|refried bean|green bean|corn\b|pea\b|mixed vegetable|diced tomato|crushed tomato|whole tomato|tomato puree|tomato soup|chicken noodle|clam chowder|minestrone|chili\b|stew\b|ravioli|chef boyardee|spam|corned beef hash|vienna sausage|deviled ham|potted meat|sardine|anchovy|smoked oyster|tuna|salmon can|crab meat|coconut milk|evaporated milk|condensed milk|powdered milk|dry milk|cake mix|brownie mix|muffin mix|cookie mix|bread mix|frosting|sprinkle|food coloring|chocolate chip|baking cocoa|gelatin|pectin|pie crust|pie filling|corn meal|corn flour|masa|semolina|bread crumb|panko|crouton|stuffing|gravy|bouillon cube|roux|shortening|lard|crisco)\b/.test(n) &&
      !/\b(roni|krispies|treat|paper|cereal|crispy|cat food|dog food)\b/.test(n)) return 'Pantry & Canned';

  // Household & Cleaning
  if (/\b(paper towel|toilet paper|trash bag|laundry detergent|dish soap|bleach|cleaning|sponge|aluminum foil|plastic wrap|ziploc|napkin|disinfectant|lysol|windex|bounty|charmin|glad|hefty|tide|gain|downy|dryer sheet|fabric softener|clorox|mop|broom|duster|dust pan|bucket|scrub brush|toilet cleaner|bathroom cleaner|kitchen cleaner|glass cleaner|all purpose cleaner|oven cleaner|drain cleaner|stain remover|oxiclean|resolve|shout|febreze|air freshener|glade|renuzit|candle|trash can|recycling|light bulb|extension cord|duct tape|super glue|command strip|velcro|zip tie|battery|garbage bag|food storage|container|tupperware|glad|reynolds|saran|parchment paper|wax paper|freezer bag)\b/.test(n)) return 'Household & Cleaning';

  // Health & Personal Care (includes beauty)
  if (/\b(shampoo|conditioner|body wash|soap|toothpaste|toothbrush|deodorant|lotion|sunscreen|razor|mouthwash|floss|vitamin|supplement|pain relief|allergy|medicine|melatonin|probiotic|tylenol|advil|tums|bandage|first aid|ibuprofen|acetaminophen|makeup|foundation|concealer|mascara|eyeliner|eyeshadow|lipstick|lip gloss|blush|bronzer|primer|nail polish|maybelline|loreal|nyx|revlon|perfume|cologne|face mask|moisturizer|serum|retinol|eye cream|cleanser|toner|hair dye|curling iron|flat iron|hair dryer|beauty|contour|highlighter|setting spray|brow|lash|facial|skincare|cotton ball|cotton swab|q.tip|hand sanitizer|rubbing alcohol|hydrogen peroxide|epsom salt|heating pad|ice pack|thermometer|blood pressure|glucose|cough|cold|flu|sinus|antibiotic|antacid|laxative|pepto|mucinex|dayquil|nyquil|benadryl|claritin|zyrtec|allegra|flonase|eye drop|contact lens|saline|nasal spray|cough drop|throat lozenge|zinc|elderberry|echinacea|fish oil|calcium|magnesium|iron|biotin|collagen|multivitamin|prenatal|fiber|digestive)\b/.test(n)) return 'Health & Personal Care';

  // Baby
  if (/\b(diaper|formula|baby food|baby wipe|sippy|teether|pacifier|baby cereal|gerber|enfamil|similac|pampers|huggies|luvs|pull.up|training pant|baby bottle|nipple|breast pump|nursing|swaddle|onesie|bib|baby blanket|crib|bassinet|stroller|car seat|baby gate|baby monitor|baby lotion|baby shampoo|baby wash|baby powder|diaper cream|desitin|aquaphor baby|infant|newborn|toddler formula)\b/.test(n)) return 'Baby';

  // Pet
  if (/\b(dog food|cat food|cat litter|dog treat|pet toy|pet bed|purina|iams|pedigree|meow mix|blue buffalo|rachael ray|dog bone|dog chew|cat treat|pet shampoo|flea|tick|heartworm|pet carrier|leash|collar|harness|pet bowl|pet feeder|aquarium|fish food|bird food|bird seed|hamster|guinea pig|rabbit food|reptile|terrarium|dog toy|cat toy|catnip|scratching post|litter box|pee pad|puppy pad|pet stain|pet odor|nature.s miracle|kong|greenies|milk.bone|beggin|beneful|fancy feast|friskies|sheba|wellness|nutro|science diet|royal canin|instinct)\b/.test(n)) return 'Pet';

  // === FALLBACK: detect food vs non-food ===
  const foodSignals = /\b(oz|lb|lbs|gallon|quart|pint|ct|count|pk|pack|serve|serving|calorie|ingredient|flavor|taste|eat|cook|bake|roast|grill|fry|boil|simmer|recipe|delicious|yummy|tasty|fresh|organic|natural|whole|grain|protein|carb|fat|sugar|sodium|cholesterol|gluten|dairy|vegan|vegetarian|kosher|halal|non.gmo)\b/.test(n);

  if (foodSignals) return 'Pantry & Canned';
  return 'Home & Kitchen';
}

// ============================================================================
// DIETARY TAG EXTRACTION
// ============================================================================

function extractDietaryTags(name, existingTags, lifestyles, ingredients, snapEligible) {
  const tags = new Set();
  const n = (name || '').toLowerCase();
  const ls = (lifestyles || []).map(l => l.toLowerCase());
  const ing = (ingredients || '').toLowerCase();
  const combined = n + ' ' + ing;

  // 1. organic
  if (ls.includes('organic') || /\borganic\b/.test(combined)) tags.add('organic');

  // 2. gluten-free
  if (ls.includes('gluten free verified') || ls.includes('gluten free') || /\bgluten[\s-]?free\b/.test(combined)) tags.add('gluten-free');

  // 3. vegan
  if (ls.includes('vegan') || /\bvegan\b/.test(combined)) tags.add('vegan');

  // 4. vegetarian
  if (ls.includes('vegetarian') || /\bvegetarian\b/.test(combined)) tags.add('vegetarian');

  // 5. keto
  if (ls.includes('keto friendly') || ls.includes('keto') || /\bketo\b/.test(combined)) tags.add('keto');

  // 6. dairy-free
  if (ls.includes('non dairy') || ls.includes('dairy free') || /\bdairy[\s-]?free\b/.test(combined) || /\bnon[\s-]?dairy\b/.test(combined)) tags.add('dairy-free');

  // 7. sugar-free
  if (ls.includes('sugar free') || ls.includes('no added sugar') || /\bsugar[\s-]?free\b/.test(combined) || /\bno added sugar\b/.test(combined) || /\bzero sugar\b/.test(combined)) tags.add('sugar-free');

  // 8. non-gmo
  if (ls.includes('non gmo') || /\bnon[\s-]?gmo\b/.test(combined)) tags.add('non-gmo');

  // 9. kosher
  if (ls.includes('kosher') || /\bkosher\b/.test(combined)) tags.add('kosher');

  // 10. halal
  if (ls.includes('halal') || /\bhalal\b/.test(combined)) tags.add('halal');

  // 11. plant-based
  if (ls.includes('plant based') || /\bplant[\s-]?based\b/.test(combined)) tags.add('plant-based');

  // 12. low-sodium
  if (ls.includes('low sodium') || /\blow[\s-]?sodium\b/.test(combined) || /\breduced sodium\b/.test(combined) || /\bno salt added\b/.test(combined) || /\bunsalted\b/.test(combined)) tags.add('low-sodium');

  // 13. whole-grain
  if (ls.includes('whole grain') || /\bwhole[\s-]?grain\b/.test(combined) || /\bwhole wheat\b/.test(combined) || /\b100% whole\b/.test(combined)) tags.add('whole-grain');

  // 14. high-protein
  if (ls.includes('high protein') || /\bhigh[\s-]?protein\b/.test(combined) || /\bprotein[\s-]?rich\b/.test(combined)) tags.add('high-protein');

  // 15. snap-eligible (from data field, not name)
  if (snapEligible) tags.add('snap-eligible');

  return [...tags];
}

// ============================================================================
// ALLERGEN DETECTION
// ============================================================================

function detectAllergens(ingredients) {
  if (!ingredients) return [];
  const ing = ingredients.toLowerCase();
  const allergens = [];
  if (/\b(milk|dairy|cream|butter|cheese|whey|casein|lactose)\b/.test(ing)) allergens.push('milk');
  if (/\b(wheat|gluten|flour)\b/.test(ing)) allergens.push('wheat');
  if (/\b(soy|soybean|soya)\b/.test(ing)) allergens.push('soy');
  if (/\b(egg)\b/.test(ing)) allergens.push('eggs');
  if (/\b(peanut)\b/.test(ing)) allergens.push('peanuts');
  if (/\b(tree nut|almond|walnut|pecan|cashew|pistachio|macadamia|hazelnut)\b/.test(ing)) allergens.push('tree-nuts');
  if (/\b(fish|cod|salmon|tuna|anchov)\b/.test(ing)) allergens.push('fish');
  if (/\b(shellfish|shrimp|crab|lobster)\b/.test(ing)) allergens.push('shellfish');
  if (/\b(sesame)\b/.test(ing)) allergens.push('sesame');
  return allergens;
}

// ============================================================================
// BRAND EXTRACTION
// ============================================================================

function extractBrand(name, existingBrand) {
  if (existingBrand && existingBrand.trim()) return existingBrand.trim();

  // Known store brands
  const storeBrands = [
    'Good & Gather', 'Market Pantry', 'Favorite Day', 'Up & Up', 'Threshold',
    'Great Value', 'Equate', 'Sam\'s Choice', 'Mainstays',
    'Kroger', 'Simple Truth', 'Private Selection', 'Heritage Farm',
    'H-E-B', 'Hill Country Fare', 'Mi Tienda', 'Central Market',
  ];
  const n = name || '';
  for (const b of storeBrands) {
    if (n.toLowerCase().startsWith(b.toLowerCase())) return b;
    if (n.includes(b)) return b;
  }

  // Try trademark symbol
  const tmMatch = n.match(/^(.+?)[\u2122\u00AE\u00A9]/);
  if (tmMatch) return tmMatch[1].trim();

  // Known national brands — check if name starts with one
  const nationalBrands = [
    'Kraft', 'Heinz', 'Kellogg', 'General Mills', 'Nabisco', 'Frito-Lay', 'Frito Lay',
    'Pepsi', 'Coca-Cola', 'Coca Cola', 'Nestle', 'Nestlé', 'Unilever', 'Procter',
    'Campbell', 'Hershey', 'Mars', 'Mondelez', 'Tyson', 'Hormel', 'Oscar Mayer',
    'Barilla', 'Del Monte', 'Dole', 'Green Giant', 'Birds Eye', 'Stouffer',
    'DiGiorno', 'Totino', 'Hot Pocket', 'Lean Cuisine', 'Marie Callender',
    'Pillsbury', 'Betty Crocker', 'Duncan Hines', 'Quaker', 'Post',
    'Nature Valley', 'Kind', 'Clif', 'RXBar', 'Larabar', 'Quest',
    'Folgers', 'Maxwell House', 'Starbucks', 'Dunkin', 'Peet',
    'Chobani', 'Fage', 'Oikos', 'Yoplait', 'Dannon', 'Siggi',
    'Sargento', 'Tillamook', 'Cabot', 'Kerrygold', 'Land O Lakes', 'Land O\'Lakes',
    'Challenge', 'Daisy', 'Philadelphia', 'Breakstone',
    'Perdue', 'Foster Farms', 'Butterball', 'Jennie-O', 'Jennie O',
    'Ball Park', 'Hebrew National', 'Nathan',
    'Tide', 'Gain', 'Downy', 'Bounty', 'Charmin', 'Clorox', 'Lysol', 'Windex',
    'Glad', 'Hefty', 'Ziploc', 'Reynolds', 'Scott',
    'Purina', 'Iams', 'Pedigree', 'Meow Mix', 'Blue Buffalo', 'Rachael Ray',
    'Pampers', 'Huggies', 'Luvs', 'Gerber', 'Enfamil', 'Similac',
    'Colgate', 'Crest', 'Oral-B', 'Oral B', 'Dove', 'Olay', 'Neutrogena',
    'Aveeno', 'Cetaphil', 'CeraVe', 'Nivea', 'Vaseline', 'Aquaphor',
    'Tylenol', 'Advil', 'Benadryl', 'Zyrtec', 'Claritin', 'Allegra',
    'Band-Aid', 'Band Aid', 'Neosporin',
    'Doritos', 'Lays', 'Lay\'s', 'Pringles', 'Cheetos', 'Ruffles', 'Tostitos',
    'Oreo', 'Chips Ahoy', 'Ritz', 'Triscuit', 'Wheat Thins', 'Goldfish',
    'Cheez-It', 'Cheez It', 'Smartfood', 'SkinnyPop', 'Skinny Pop',
    'Boom Chicka Pop', 'Pirate Booty', 'Sun Chips', 'SunChips',
    'Gatorade', 'Powerade', 'Body Armor', 'BodyArmor', 'Celsius',
    'Monster', 'Red Bull', 'Rockstar', 'Bang', 'Reign', 'Prime',
    'LaCroix', 'Topo Chico', 'Perrier', 'San Pellegrino', 'S.Pellegrino',
    'Dasani', 'Aquafina', 'Poland Spring', 'Fiji', 'Evian', 'Essentia', 'Smart Water',
    'Tropicana', 'Minute Maid', 'Simply', 'Ocean Spray', 'V8', 'Welch',
    'Arizona', 'Snapple', 'Lipton', 'Bigelow', 'Celestial Seasonings', 'Tazo', 'Twinings',
    'McCormick', 'Lawry', 'Old Spice', 'Secret', 'Degree', 'Speed Stick',
    'French', 'Hidden Valley', 'Wish-Bone', 'Wish Bone', 'Ken\'s',
    'Classico', 'Prego', 'Ragu', 'Bertolli', 'Newman\'s Own', 'Newman',
    'Hellmann', 'Best Foods', 'Duke', 'Sir Kensington',
    'Tabasco', 'Frank', 'Cholula', 'Valentina', 'Tapatio',
    'Skippy', 'Jif', 'Peter Pan', 'Smucker', 'Welch',
    'Goya', 'La Costeña', 'Old El Paso', 'Ortega', 'Taco Bell',
    'Thai Kitchen', 'Kikkoman', 'La Choy', 'Annie Chun',
    'Swanson', 'Progresso', 'Amy\'s', 'Annie\'s', 'Banza',
    'Mission', 'Guerrero', 'La Banderita',
    'Sara Lee', 'Nature\'s Own', 'Pepperidge Farm', 'Arnold', 'Dave\'s Killer',
    'Thomas', 'Bimbo', 'Wonder', 'King\'s Hawaiian', 'Martin',
    'Ben & Jerry', 'Häagen-Dazs', 'Haagen Dazs', 'Talenti', 'Breyers', 'Blue Bunny',
    'Outshine', 'Klondike', 'Magnum', 'Drumstick',
  ];
  const nLower = n.toLowerCase();
  for (const b of nationalBrands) {
    if (nLower.startsWith(b.toLowerCase())) return b;
  }

  // Last resort: extract leading capitalized words as brand (1-3 words)
  // e.g. "Cheerios Honey Nut Cereal 12oz" -> "Cheerios"
  // e.g. "Great Value Whole Milk 1 Gallon" -> already caught above
  const leadingCaps = n.match(/^([A-Z][a-zA-Z''\-]+(?:\s+[A-Z][a-zA-Z''\-]+){0,2})\s+/);
  if (leadingCaps) {
    const candidate = leadingCaps[1].trim();
    // Reject if it looks like a generic product descriptor, not a brand
    const genericWords = /^(Fresh|Whole|Organic|Natural|Premium|Classic|Original|Large|Small|Medium|Thick|Thin|Sliced|Boneless|Skinless|Raw|Cooked|Frozen|Canned|Dried|Smoked|Roasted|Grilled|Baked|Fried|Crispy|Creamy|Chunky|Smooth|Plain|Regular|Lite|Light|Diet|Zero|Sugar|Reduced|Low|High|Extra|Super|Ultra|Mini|Jumbo|Giant|Family|Value|Economy|Bulk|Multi|Single|Double|Triple)$/i;
    if (!genericWords.test(candidate) && candidate.length >= 2 && candidate.length <= 40) {
      return candidate;
    }
  }

  return '';
}

// ============================================================================
// QUANTITY / WEIGHT EXTRACTION
// ============================================================================

function extractQuantity(name, existingSize) {
  if (existingSize && existingSize.trim()) return existingSize.trim();
  const n = name || '';

  // Match patterns like "12 oz", "1.5 lb", "64 fl oz", "1 gallon", "6 ct", "12 pk"
  const patterns = [
    /(\d+\.?\d*)\s*(fl\.?\s*oz|fluid\s*ounce)/i,
    /(\d+\.?\d*)\s*(oz|ounce|ounces)/i,
    /(\d+\.?\d*)\s*(lb|lbs|pound|pounds)/i,
    /(\d+\.?\d*)\s*(gal|gallon|gallons)/i,
    /(\d+\.?\d*)\s*(qt|quart|quarts)/i,
    /(\d+\.?\d*)\s*(pt|pint|pints)/i,
    /(\d+\.?\d*)\s*(ct|count|pk|pack|pc|pcs)/i,
    /(\d+\.?\d*)\s*(kg|kilogram)/i,
    /(\d+\.?\d*)\s*(g|gram|grams)\b/i,
    /(\d+\.?\d*)\s*(ml|milliliter)/i,
    /(\d+\.?\d*)\s*(l|liter|liters)\b/i,
  ];

  for (const pat of patterns) {
    const m = n.match(pat);
    if (m) return `${m[1]} ${m[2]}`.trim();
  }
  return '';
}

// ============================================================================
// STAPLE SCORE COMPUTATION
// ============================================================================

function computeStapleScore(name, dept, categoryPath) {
  const n = (name || '').toLowerCase();
  const d = (dept || categoryPath || '').toLowerCase();
  const wordCount = n.split(/[\s,\-]+/).filter(w => w.length > 0).length;
  let best = 0;

  for (const [staple, cfg] of Object.entries(STAPLES)) {
    if (!n.includes(staple)) continue;
    const deptMatch = cfg.depts.some(dd => d.includes(dd.toLowerCase()));
    const hasAnti = cfg.anti.some(a => n.includes(a));
    const boostCount = cfg.boost.filter(b => n.includes(b)).length;
    const hasBoost = boostCount > 0;

    let score = 0;
    if (hasAnti && !deptMatch) score = 5;
    else if (hasAnti && deptMatch) score = 100 + boostCount * 20;
    else if (deptMatch && hasBoost && wordCount <= 6) score = 2000 + boostCount * 100 - wordCount * 10;
    else if (deptMatch && hasBoost) score = 1500 + boostCount * 50;
    else if (deptMatch && wordCount <= 4) score = 1800 - wordCount * 10;
    else if (deptMatch) score = 800;
    else if (hasBoost) score = 50;
    else score = 10;

    best = Math.max(best, score);
  }
  return best;
}

// ============================================================================
// SNAP ELIGIBILITY (TX SB 379)
// ============================================================================

function computeSnapEligibility(name, dept, existingSnap) {
  const n = (name || '').toLowerCase();
  const d = (dept || '').toLowerCase();

  // Non-food categories are never SNAP eligible
  const nonFoodDepts = ['Household & Cleaning', 'Health & Personal Care', 'Pet', 'Baby', 'Electronics & Tech', 'Clothing & Shoes', 'Home & Kitchen', 'Toys & Games', 'Books & Entertainment'];
  if (nonFoodDepts.some(nd => d.toLowerCase().includes(nd.toLowerCase()))) return false;

  // TX SB 379: candy and sweetened drinks excluded from SNAP (eff. Apr 1 2026)
  // Candy: items where sugar is primary ingredient and no flour/protein
  const isCandyOrSweetenedDrink =
    /\b(candy|candies|gummy|gummies|chocolate bar|lollipop|licorice|taffy|caramel chew|jelly bean|hard candy|sour patch|skittles|starburst|m&m|reese|snickers|twix|kit kat|milky way|butterfinger|nerds|jolly rancher|airheads|swedish fish|trolli|haribo|twizzler)\b/.test(n) ||
    /\b(soda|cola|pepsi|coke|sprite|fanta|mountain dew|dr pepper|7up|crush|root beer|energy drink|monster|red bull|rockstar|bang|celsius|gfuel|arnold palmer)\b/.test(n);

  if (isCandyOrSweetenedDrink) return false;

  // Beer/wine/spirits never SNAP eligible
  if (d.includes('beer') || d.includes('wine') || /\b(beer|wine|vodka|whiskey|tequila|rum|gin|brandy|cognac|liquor|champagne|sake)\b/.test(n)) return false;

  // Non-food items
  if (/\b(shampoo|soap|deodorant|toothpaste|razor|lotion|sunscreen|diaper|paper towel|trash bag|detergent|bleach|sponge|cleaning|pet food|dog food|cat food|cat litter|vitamin|supplement|medicine)\b/.test(n)) return false;

  // Default: food items are SNAP eligible
  return true;
}

// ============================================================================
// DATA QUALITY SCORE
// ============================================================================

function computeDataQuality(doc) {
  let score = 0;
  if (doc.name) score += 20;
  if (doc.brand) score += 15;
  if (doc.image_url) score += 15;
  if (doc.min_price_cents > 0) score += 20;
  if (doc.category_path && VALID_DEPARTMENTS.has(doc.category_path)) score += 10;
  if (doc.dietary_tags && doc.dietary_tags.length > 0) score += 5;
  if (doc.upc) score += 5;
  if (doc.size) score += 5;
  if (doc.nutrition) score += 5;
  return score;
}

// ============================================================================
// UPC NORMALIZATION
// ============================================================================

function normUpc(u) {
  // Normalize to GTIN-13 (pad to 13 digits with leading zeros)
  const digits = (u || '').replace(/[^0-9]/g, '');
  if (!digits || digits.length < 6) return '';
  return digits.padStart(13, '0');
}

// ============================================================================
// PARSERS — One per store
// ============================================================================

function parseTargetRedsky(filePath) {
  const stats = { total: 0, parsed: 0, skipped: 0, noprice: 0 };
  const products = [];

  try {
    const raw = JSON.parse(fs.readFileSync(filePath, 'utf8'));
    const items = raw.data?.search?.products || [];
    stats.total = items.length;

    for (const p of items) {
      const item = p.item || {};
      const price = p.price || {};
      const priceCents = Math.round((price.current_retail || price.reg_retail || 0) * 100);

      if (priceCents <= 0) { stats.noprice++; continue; }

      const name = item.product_description?.title || '';
      const brand = item.primary_brand?.name || '';
      const upc = item.dpci || ''; // Target uses DPCI not UPC in search
      const image = item.enrichment?.images?.primary_image_url || '';
      const wellness = item.wellness_merchandise_attributes || [];
      const onSale = price.reg_retail && price.current_retail && price.current_retail < price.reg_retail;

      products.push({
        id: `target-${p.tcin}`,
        tcin: p.tcin,
        name,
        brand,
        upc: normUpc(upc),
        image_url: image,
        price_cents: priceCents,
        reg_price_cents: Math.round((price.reg_retail || 0) * 100),
        on_sale: onSale || false,
        snap_eligible: item.eligibility_rules?.snap?.is_active || false,
        wellness: wellness.map(w => w.toLowerCase?.() || w),
        category_id: p.category?.category_id || '',
        unit_price_label: price.formatted_unit_price || '',
        chain: 'target',
        store_id: 'target-2868',
        store_name: 'Target Grand Parkway',
      });
      stats.parsed++;
    }
  } catch (e) {
    console.error(`  ERROR parsing Target file ${filePath}: ${e.message}`);
  }
  return { products, stats };
}

function parseTargetEnriched(filePath) {
  // Reads the Target data from target_full_catalog.mjs scraper output
  const stats = { total: 0, parsed: 0, skipped: 0, noprice: 0 };
  const products = [];

  try {
    const raw = JSON.parse(fs.readFileSync(filePath, 'utf8'));
    const items = raw.products || (Array.isArray(raw) ? raw : []);
    stats.total = items.length;

    for (const p of items) {
      // Handle both old format (price_cents) and new format (price in dollars)
      const priceCents = p.price_cents || (p.price ? Math.round(p.price * 100) : 0);
      if (priceCents <= 0) { stats.noprice++; continue; }

      const regPriceCents = p.reg_price_cents || (p.regPrice ? Math.round(p.regPrice * 100) : priceCents);
      const onSale = regPriceCents > priceCents;

      // Normalize nutrition from new scraper format
      let nutrition = null;
      if (p.nutrition && p.nutrition.calories != null) {
        nutrition = {
          calories: p.nutrition.calories,
          fat_g: p.nutrition.total_fat_g,
          saturated_fat_g: p.nutrition.saturated_fat_g,
          trans_fat_g: p.nutrition.trans_fat_g,
          cholesterol_mg: p.nutrition.cholesterol_mg,
          carbs_g: p.nutrition.total_carbs_g,
          protein_g: p.nutrition.protein_g,
          fiber_g: p.nutrition.dietary_fiber_g,
          sugar_g: p.nutrition.total_sugars_g,
          added_sugars_g: p.nutrition.added_sugars_g,
          sodium_mg: p.nutrition.sodium_mg,
          vitamin_d_mcg: p.nutrition.vitamin_d_mcg,
          calcium_mg: p.nutrition.calcium_mg,
          iron_mg: p.nutrition.iron_mg,
          potassium_mg: p.nutrition.potassium_mg,
          serving_size: p.nutrition.serving_size || '',
          servings_per_container: p.nutrition.servings_per_container,
        };
      }
      // Old format: calories/fat_g/carbs_g/protein_g as top-level fields
      else if (p.calories && parseInt(p.calories) > 0) {
        nutrition = {
          calories: parseInt(p.calories) || 0,
          fat_g: parseFloat(p.fat_g) || 0,
          carbs_g: parseFloat(p.carbs_g) || 0,
          protein_g: parseFloat(p.protein_g) || 0,
          fiber_g: parseFloat(p.fiber_g) || 0,
          sugar_g: parseFloat(p.sugar_g) || 0,
          sodium_mg: parseFloat(p.sodium_mg) || 0,
        };
      }

      // Wellness tags from new scraper (array of strings like "Gluten Free", "Organic")
      const wellness = p.wellness || [];
      // Also parse dietary info from dietaryBullet if present
      const dietaryBullet = (p.dietaryBullet || '').toLowerCase();
      if (dietaryBullet.includes('gluten-free') || dietaryBullet.includes('gluten free')) wellness.push('Gluten Free');
      if (dietaryBullet.includes('kosher')) wellness.push('Kosher');
      if (dietaryBullet.includes('organic')) wellness.push('Organic');
      if (dietaryBullet.includes('vegan')) wellness.push('Vegan');

      products.push({
        id: `target-${p.tcin}`,
        tcin: p.tcin,
        name: p.name || '',
        brand: p.brand || '',
        upc: normUpc(p.upc || ''),
        image_url: p.image || p.images?.[0] || '',
        price_cents: priceCents,
        reg_price_cents: regPriceCents,
        on_sale: onSale,
        snap_eligible: p.snap_eligible || p.snap || false,
        wellness,
        category_path: p.category_path || p.category || '',
        unit_price_label: p.unitPrice || p.unit_price || '',
        size: p.size || '',
        rating: p.rating || 0,
        review_count: p.review_count || p.reviewCount || 0,
        nutrition,
        ingredients: p.ingredients || '',
        allergens: p.allergens || [],
        allergenWarning: p.allergenWarning || '',
        description: (p.description || '').replace(/<[^>]+>/g, ' ').trim().substring(0, 1000),
        chain: 'target',
        store_id: 'target-2868',
        store_name: 'Target Grand Parkway',
      });
      stats.parsed++;
    }
  } catch (e) {
    console.error(`  ERROR parsing Target enriched file ${filePath}: ${e.message}`);
  }
  return { products, stats };
}

function parseKrogerJson(filePath) {
  const stats = { total: 0, parsed: 0, skipped: 0, noprice: 0 };
  const products = [];

  try {
    const raw = JSON.parse(fs.readFileSync(filePath, 'utf8'));
    const items = raw.products || (Array.isArray(raw) ? raw : []);
    stats.total = items.length;

    for (const p of items) {
      const priceCents = p.price ? Math.round(p.price * 100) : 0;
      if (priceCents <= 0) { stats.noprice++; continue; }

      // Parse nutrition from Kroger API format — handle both null and 0 values
      let nutrition = null;
      if (p.nutrition && (p.nutrition.calories != null || p.nutrition.protein_g != null)) {
        nutrition = {
          calories: p.nutrition.calories ?? null,
          fat_g: p.nutrition.total_fat_g ?? null,
          saturated_fat_g: p.nutrition.saturated_fat_g ?? null,
          trans_fat_g: p.nutrition.trans_fat_g ?? null,
          cholesterol_mg: p.nutrition.cholesterol_mg ?? null,
          carbs_g: p.nutrition.total_carbs_g ?? null,
          protein_g: p.nutrition.protein_g ?? null,
          fiber_g: p.nutrition.dietary_fiber_g ?? null,
          sugar_g: p.nutrition.total_sugars_g ?? null,
          added_sugars_g: p.nutrition.added_sugars_g ?? null,
          sodium_mg: p.nutrition.sodium_mg ?? null,
          vitamin_d_mcg: p.nutrition.vitamin_d_mcg ?? null,
          calcium_mg: p.nutrition.calcium_mg ?? null,
          iron_mg: p.nutrition.iron_mg ?? null,
          potassium_mg: p.nutrition.potassium_mg ?? null,
          serving_size: (p.nutrition.serving_size || '').replace('undefined', '').trim(),
          servings_per_container: p.nutrition.servings_per_container ?? null,
        };
      }

      products.push({
        id: `kr-${p.upc || p.productId}`,
        name: p.name || '',
        brand: p.brand || '',
        upc: normUpc(p.upc || p.productId),
        image_url: p.image || '',
        price_cents: priceCents,
        sale_price_cents: p.salePrice ? Math.round(p.salePrice * 100) : null,
        on_sale: !!p.salePrice,
        snap_eligible: p.snapEligible || p.snap || false,
        department: p.department || '',
        aisle: p.aisle || '',
        temperature: p.temperature || '',
        category: p.category || '',
        size: p.size || '',
        nutrition: nutrition,
        ingredients: p.ingredients || '',
        allergens: p.allergens || [],
        allergensDescription: p.allergensDescription || '',
        rating: p.rating || null,
        reviewCount: p.reviewCount || 0,
        countryOrigin: p.countryOrigin || '',
        organic: p.organic || false,
        stockLevel: p.stockLevel || '',
        chain: 'kroger',
        store_id: 'kroger',
        store_name: 'Kroger',
      });
      stats.parsed++;
    }
  } catch (e) {
    console.error(`  ERROR parsing Kroger file ${filePath}: ${e.message}`);
  }
  return { products, stats };
}

function parseHebJson(filePath) {
  const stats = { total: 0, parsed: 0, skipped: 0, noprice: 0 };
  const products = [];

  try {
    const items = JSON.parse(fs.readFileSync(filePath, 'utf8'));
    stats.total = Array.isArray(items) ? items.length : 0;

    for (const p of (Array.isArray(items) ? items : [])) {
      const price = p.onlinePrice ?? p.curbPrice ?? p.min_price_cents ?? 0;
      // If price is already in cents (from batch files), use directly; otherwise convert
      const priceCents = p.min_price_cents ? p.min_price_cents : Math.round(price * 100);
      if (priceCents <= 0) { stats.noprice++; continue; }

      // Parse nutrition if present
      let nutrition = null;
      if (p.calories || p.nutrition) {
        const n = p.nutrients || {};
        const getVal = (key) => {
          const item = n[key];
          if (!item?.amount) return 0;
          return parseFloat(String(item.amount).replace(/[^\d.]/g, '')) || 0;
        };
        if (p.calories) {
          nutrition = {
            calories: parseInt(p.calories) || 0,
            protein_g: getVal('Protein'),
            fat_g: getVal('Total Fat'),
            carbs_g: getVal('Total Carbohydrate'),
            sugar_g: getVal('Sugars') || getVal('Total Sugars'),
            sodium_mg: getVal('Sodium'),
            fiber_g: getVal('Dietary Fiber'),
            sat_fat_g: getVal('Saturated Fat'),
            cholesterol_mg: getVal('Cholesterol'),
          };
        } else if (p.nutrition) {
          nutrition = p.nutrition;
        }
      }

      // Parse allergens from safety field ("Contains: wheat, milk, soy.")
      const safetyText = p.safety || '';
      let hebAllergens = [];
      const containsMatch = safetyText.match(/contains?:\s*([^.]+)/i);
      if (containsMatch) {
        hebAllergens = containsMatch[1].split(/,\s*/).map(a => a.trim()).filter(Boolean);
      }

      products.push({
        id: p.id ? `heb-${p.id}` : `heb-${normUpc(p.upc)}`,
        name: p.name || '',
        brand: p.brand || (p.brand_tags?.[0]) || '',
        upc: normUpc(p.upc),
        image_url: p.images?.[0] || p.image_url || '',
        price_cents: priceCents,
        on_sale: p.isOnSale || p.isPriceCut || p.on_sale || false,
        snap_eligible: p.snap || p.snap_eligible || false,
        category: p.category || p.category_path || '',
        department: p.department || '',
        size: p.size || '',
        aisle: p.aisle || p.aisle_location || '',
        lifestyles: p.lifestyles || [],
        ingredients: p.ingredients || '',
        allergens: hebAllergens,
        allergenWarning: safetyText,
        description: (p.description || '').replace(/<[^>]+>/g, ' ').replace(/&[^;]+;/g, ' ').trim().substring(0, 1000),
        nutrition,
        isOwnBrand: p.isOwnBrand || false,
        onAd: p.onAd || false,
        chain: 'heb',
        store_id: 'heb',
        store_name: 'H-E-B',
      });
      stats.parsed++;
    }
  } catch (e) {
    console.error(`  ERROR parsing H-E-B file ${filePath}: ${e.message}`);
  }
  return { products, stats };
}

function parseWalmartJson(filePath) {
  const stats = { total: 0, parsed: 0, skipped: 0, noprice: 0 };
  const products = [];

  try {
    const raw = JSON.parse(fs.readFileSync(filePath, 'utf8'));
    // Walmart data can be in various formats: array of products or search response
    let items = [];
    if (Array.isArray(raw)) {
      items = raw;
    } else if (raw.data?.search?.searchResult?.itemStacks) {
      for (const stack of raw.data.search.searchResult.itemStacks) {
        items.push(...(stack.items || []));
      }
    } else if (raw.items) {
      items = raw.items;
    } else if (raw.products) {
      items = raw.products;
    }
    stats.total = items.length;

    for (const p of items) {
      const price = p.priceInfo?.currentPrice?.price || p.price || 0;
      const priceCents = Math.round(price * 100);
      if (priceCents <= 0) { stats.noprice++; continue; }

      products.push({
        id: `wm-${p.usItemId || p.id}`,
        name: p.name || p.title || '',
        brand: p.brand || '',
        upc: normUpc(p.upc || p.gtin || ''),
        image_url: p.imageInfo?.thumbnailUrl || p.image || p.thumbnailUrl || '',
        price_cents: priceCents,
        on_sale: !!(p.priceInfo?.wasPrice || p.wasPrice),
        snap_eligible: p.snapEligible || p.snap || false,
        category: p.category || '',
        size: p.size || '',
        chain: 'walmart',
        store_id: 'walmart',
        store_name: 'Walmart',
      });
      stats.parsed++;
    }
  } catch (e) {
    console.error(`  ERROR parsing Walmart file ${filePath}: ${e.message}`);
  }
  return { products, stats };
}

// ============================================================================
// Kroger department mapping
// ============================================================================

const KROGER_DEPT_MAP = {
  'Dairy': 'Dairy & Eggs',
  'Meat & Seafood': 'Meat & Seafood',
  'Produce': 'Produce',
  'Frozen': 'Frozen',
  'Beverages': 'Beverages',
  'Snacks': 'Snacks & Chips',
  'Breakfast': 'Breakfast & Cereal',
  'Condiment & Sauces': 'Condiments & Sauces',
  'Canned & Packaged': 'Pantry & Canned',
  'Baking Goods': 'Pantry & Canned',
  'Pasta, Sauces, Grain': 'Pantry & Canned',
  'Bakery': 'Bakery & Bread',
  'Deli': 'Meat & Seafood',
  'International': 'Pantry & Canned',
  'Natural & Organic': 'Pantry & Canned',
  'Candy': 'Candy & Sweets',
  'Pet Care': 'Pet',
  'Cleaning Products': 'Household & Cleaning',
  'Health & Beauty Care': 'Health & Personal Care',
  'Floral': 'Home & Kitchen',
  'Baby': 'Baby',
};

const KROGER_AISLE_MAP = {
  'DAIRY': 'Dairy & Eggs',
  'PRODUCE': 'Produce',
  'MEAT': 'Meat & Seafood',
  'DELI': 'Meat & Seafood',
  'DELI/BAKE': 'Bakery & Bread',
  'BAKERY': 'Bakery & Bread',
  'FROZEN': 'Frozen',
};

// ============================================================================
// H-E-B category mapping
// ============================================================================

const HEB_CATEGORY_MAP = {
  'Fruit & vegetables': 'Produce',
  'Dairy & eggs': 'Dairy & Eggs',
  'Meat & seafood': 'Meat & Seafood',
  'Deli & prepared food': 'Meat & Seafood',
  'Bakery & bread': 'Bakery & Bread',
  'Frozen food': 'Frozen',
  'Beverages': 'Beverages',
  'Baby & kids': 'Baby',
  'Pets': 'Pet',
  'Health & beauty': 'Health & Personal Care',
  'Home & outdoor': 'Household & Cleaning',
  'Everyday essentials': 'Household & Cleaning',
  'Donations': 'Home & Kitchen',
};

function mapHebCategory(product) {
  const cat = product.category || '';
  const name = (product.name || '').toLowerCase();
  const brand = (product.brand || '').toLowerCase();
  const aisle = (product.aisle || '').toLowerCase();

  if (HEB_CATEGORY_MAP[cat] && cat !== 'Pantry' && cat !== 'Beverages') {
    return HEB_CATEGORY_MAP[cat];
  }

  if (cat === 'Beverages') return 'Beverages';

  if (cat === 'Pantry') {
    if (/\b(cereal|oatmeal|granola|pancake|waffle mix|syrup|breakfast bar|pop.?tart)\b/i.test(name) ||
        aisle.includes('breakfast') || aisle.includes('cereal')) return 'Breakfast & Cereal';
    if (/\b(candy|candies|gummy|gummies|chocolate bar|lollipop|licorice|taffy|jelly bean|hard candy|sour patch|skittles|starburst|m&m|reese|snickers|twix|kit kat|milky way|butterfinger|nerds|jolly rancher|airheads|swedish fish|trolli|haribo|twizzler|marshmallow|fruit snack)\b/i.test(name) ||
        aisle.includes('candy')) return 'Candy & Sweets';
    if (/\b(chips?|crackers?|popcorn|pretzel|nuts?|trail mix|jerky|snack|cookie)\b/i.test(name) ||
        aisle.includes('snack') || aisle.includes('chip') || aisle.includes('cookie')) return 'Snacks & Chips';
    if (/\b(ketchup|mustard|mayo|sauce|dressing|hot sauce|salsa|vinegar|soy sauce|bbq|seasoning|spice)\b/i.test(name) ||
        aisle.includes('condiment') || aisle.includes('spice') || aisle.includes('sauce') || aisle.includes('dressing')) return 'Condiments & Sauces';
    return 'Pantry & Canned';
  }

  return HEB_CATEGORY_MAP[cat] || 'Pantry & Canned';
}

// ============================================================================
// ENRICHMENT — build a canonical Meilisearch document
// ============================================================================

function enrichProduct(raw) {
  const name = (raw.name || '').trim();
  if (!name) return null;

  // Department classification
  let dept;
  if (raw.chain === 'kroger') {
    dept = KROGER_DEPT_MAP[raw.department] || KROGER_AISLE_MAP[(raw.aisle || '').toUpperCase()] || classifyDepartment(name, raw.category);
  } else if (raw.chain === 'heb') {
    dept = mapHebCategory(raw);
  } else {
    dept = classifyDepartment(name, raw.category_path || raw.department);
  }

  // Brand extraction
  const brand = extractBrand(name, raw.brand);

  // Quantity extraction
  const size = extractQuantity(name, raw.size);

  // SNAP eligibility
  const snapEligible = computeSnapEligibility(name, dept, raw.snap_eligible);

  // Dietary tags (pass snapEligible for snap-eligible tag)
  const dietaryTags = extractDietaryTags(name, raw.wellness, raw.lifestyles, raw.ingredients, snapEligible);

  // Allergens — use API data first, then detect from ingredients as fallback
  let allergens = [];
  if (raw.allergens && Array.isArray(raw.allergens) && raw.allergens.length > 0) {
    // Kroger/Target/HEB already provide structured allergens
    allergens = raw.allergens.filter(a => a && !a.includes('Does Not Contain'));
  }
  if (allergens.length === 0 && raw.allergenWarning) {
    // Parse from warning text ("CONTAINS: WHEAT, MILK.")
    const match = raw.allergenWarning.match(/contains?:\s*([^.]+)/i);
    if (match) allergens = match[1].split(/,\s*/).map(a => a.trim()).filter(Boolean);
  }
  if (allergens.length === 0 && raw.ingredients) {
    allergens = detectAllergens(raw.ingredients);
  }

  // Staple score
  const stapleScore = computeStapleScore(name, dept, dept);

  // Price — use sale price as min if available
  const regPriceCents = raw.reg_price_cents || raw.price_cents || 0;
  const salePriceCents = raw.sale_price_cents || 0;
  const priceCents = (salePriceCents > 0 && salePriceCents < regPriceCents) ? salePriceCents : regPriceCents;
  if (priceCents <= 0) return null;

  // Freshness tier
  const freshDepts = ['Produce', 'Dairy & Eggs', 'Meat & Seafood', 'Bakery & Bread'];
  const freshnessTier = freshDepts.includes(dept) ? 'fresh' : (dept === 'Frozen' ? 'frozen' : 'shelf');

  // Popularity score
  let popularityScore = 50;
  if (raw.rating && raw.review_count) {
    popularityScore = Math.min(Math.round(((raw.rating || 0) * (raw.review_count || 0)) / 1000 * 100), 100);
  }

  const doc = {
    id: raw.id,
    equivalence_group_id: raw.upc || raw.id,
    name,
    brand,
    upc: raw.upc || '',
    category_path: dept,
    department: dept,
    snap_eligible: snapEligible,
    dietary_tags: dietaryTags,
    allergens,
    image_url: raw.image_url || '',
    has_image: !!(raw.image_url),
    min_price_cents: priceCents,
    max_price_cents: regPriceCents || priceCents,
    price_per_unit_cents: priceCents,
    popularity_score: popularityScore,
    trending_delta_7d: 0,
    freshness_tier: freshnessTier,
    last_updated_unix: NOW_UNIX,
    on_sale: !!(raw.on_sale && raw.sale_price_cents && raw.sale_price_cents < priceCents) || !!(raw.on_sale && raw.reg_price_cents && priceCents < raw.reg_price_cents),
    on_sale_stores: (raw.on_sale && ((raw.sale_price_cents && raw.sale_price_cents < priceCents) || (raw.reg_price_cents && priceCents < raw.reg_price_cents))) ? [raw.store_id] : [],
    store_breakdown: [{
      store_id: raw.store_id,
      store_name: raw.store_name,
      chain: raw.chain,
      price_cents: priceCents,
      reg_price_cents: regPriceCents,
      on_sale: !!(salePriceCents > 0 && salePriceCents < regPriceCents) || !!(raw.on_sale && raw.reg_price_cents && priceCents < raw.reg_price_cents),
      last_seen_unix: NOW_UNIX,
    }],
    store_id: [raw.store_id],
    size,
    staple_score: stapleScore,
    data_quality_score: 0, // computed after
  };

  // Attach nutrition if present
  if (raw.nutrition) {
    doc.nutrition = raw.nutrition;
    if (raw.nutrition.protein_g > 0 && priceCents > 0) {
      doc.price_per_g_protein_cents = Math.round(priceCents / raw.nutrition.protein_g);
    }
  }

  // Attach description if present
  if (raw.description) {
    doc.description = raw.description.substring(0, 1000);
  }

  // Attach ingredients if present
  if (raw.ingredients) {
    doc.ingredients = raw.ingredients.substring(0, 500);
  }

  doc.data_quality_score = computeDataQuality(doc);

  return doc;
}

// ============================================================================
// CROSS-STORE MATCHING via UPC
// ============================================================================

function crossStoreMatch(allDocs) {
  // FULL EQUIVALENCE ENGINE — 3 matching strategies:
  //   1. GTIN-13 UPC match (exact barcode, different padding)
  //   2. Brand + normalized name + size match (fuzzy)
  //   3. Store brand equivalence (Simple Truth ≈ Good & Gather ≈ Hill Country Fare)

  const merged = [];
  const gtinMap = new Map();      // GTIN-13 → canonical doc index
  const nameKeyMap = new Map();   // "brand|normalizedName|size" → canonical doc index
  let upcMatches = 0;
  let nameMatches = 0;
  let brandEquivMatches = 0;

  // Store brand equivalence groups (same product, different store brands)
  const STORE_BRAND_GROUPS = [
    ['kroger', 'simple truth', 'private selection', 'heritage farm', 'comforts'],
    ['good & gather', 'favorite day', 'market pantry', 'up & up', 'dealworthy'],
    ['hill country fare', 'h-e-b', 'h-e-b organics', 'h-e-b select ingredients'],
    ['great value', 'sam\'s choice', 'marketside'],
    ['kirkland', 'kirkland signature'],
    ['365', '365 everyday value', '365 by whole foods'],
    ['simply nature', 'fit & active', 'baker\'s corner'],
  ];

  // Build store brand lookup: brand → group index
  const brandGroupMap = new Map();
  STORE_BRAND_GROUPS.forEach((group, idx) => {
    for (const brand of group) brandGroupMap.set(brand.toLowerCase(), idx);
  });

  // Normalize product name for fuzzy matching
  function normName(name) {
    return (name || '').toLowerCase()
      .replace(/[®™©]/g, '')
      .replace(/[^a-z0-9 ]/g, ' ')
      .replace(/\s+/g, ' ')
      .trim();
  }

  // Extract size from name or size field, normalize
  function normSize(size, name) {
    const s = (size || '').toLowerCase();
    if (s) return s.replace(/\s+/g, '').replace(/floz/, 'fl oz');
    // Try extracting from name
    const m = (name || '').match(/(\d+\.?\d*)\s*(oz|fl oz|lb|gal|ct|pk|ml|l|g|kg)/i);
    return m ? (m[1] + m[2].toLowerCase().replace(/\s+/g, '')) : '';
  }

  // Build a fuzzy key: "normalizedBrandGroup|coreProductName|size"
  function buildNameKey(doc) {
    const brand = (doc.brand || '').toLowerCase().replace(/[®™©]/g, '');
    const brandGroup = brandGroupMap.has(brand) ? `group${brandGroupMap.get(brand)}` : brand;
    const name = normName(doc.name)
      // Remove brand from name to get core product
      .replace(brand, '')
      .replace(/^\s+/, '')
      // Remove size info from name (already captured separately)
      .replace(/\d+\.?\d*\s*(oz|fl oz|lb|gal|ct|pk|ml|l|g|kg)\b/gi, '')
      .replace(/\s+/g, ' ')
      .trim();
    const size = normSize(doc.size, doc.name);
    if (!name || name.length < 3) return '';
    return `${brandGroup}|${name}|${size}`;
  }

  function mergeInto(existing, doc) {
    const newStore = doc.store_breakdown?.[0];
    if (!newStore) return;

    // Avoid duplicate stores
    const alreadyHas = existing.store_breakdown.some(s => s.store_id === newStore.store_id);
    if (!alreadyHas) {
      existing.store_breakdown.push(newStore);
      if (Array.isArray(existing.store_id)) {
        if (!existing.store_id.includes(newStore.store_id)) existing.store_id.push(newStore.store_id);
      }
    }

    // Update price range
    const allPrices = existing.store_breakdown.map(s => s.price_cents).filter(p => p > 0);
    if (allPrices.length > 0) {
      existing.min_price_cents = Math.min(...allPrices);
      existing.max_price_cents = Math.max(...allPrices);
    }

    // Merge on_sale_stores
    if (newStore.on_sale) {
      if (!existing.on_sale_stores) existing.on_sale_stores = [];
      if (!existing.on_sale_stores.includes(newStore.store_id)) {
        existing.on_sale_stores.push(newStore.store_id);
        existing.on_sale = true;
      }
    }

    // Fill missing fields from better-quality source
    if (!existing.brand && doc.brand) existing.brand = doc.brand;
    if (!existing.image_url && doc.image_url) existing.image_url = doc.image_url;
    if (!existing.nutrition && doc.nutrition) existing.nutrition = doc.nutrition;
    if (!existing.ingredients && doc.ingredients) existing.ingredients = doc.ingredients;
    if (!existing.description && doc.description) existing.description = doc.description;
    if ((!existing.dietary_tags || existing.dietary_tags.length === 0) && doc.dietary_tags?.length > 0) {
      existing.dietary_tags = doc.dietary_tags;
    }
    if ((!existing.allergens || existing.allergens.length === 0) && doc.allergens?.length > 0) {
      existing.allergens = doc.allergens;
    }
    if (!existing.size && doc.size) existing.size = doc.size;
    if (!existing.upc && doc.upc) existing.upc = doc.upc;
    if (!existing.aisle_location && doc.aisle_location) existing.aisle_location = doc.aisle_location;
    if ((doc.data_quality_score || 0) > (existing.data_quality_score || 0)) {
      existing.name = doc.name;
      existing.data_quality_score = doc.data_quality_score;
    }
    existing.has_image = !!(existing.image_url);
  }

  for (const doc of allDocs) {
    let matched = false;

    // Strategy 1: GTIN-13 UPC match
    const gtin = normUpc(doc.upc);
    if (gtin && gtin.length >= 10) {
      if (gtinMap.has(gtin)) {
        mergeInto(merged[gtinMap.get(gtin)], doc);
        upcMatches++;
        matched = true;
      }
    }

    // Strategy 2: Brand + name + size fuzzy match
    if (!matched) {
      const nameKey = buildNameKey(doc);
      if (nameKey && nameKey.length > 5) {
        if (nameKeyMap.has(nameKey)) {
          const existingDoc = merged[nameKeyMap.get(nameKey)];
          // Only merge if different store
          if (existingDoc.store_breakdown?.[0]?.store_id !== doc.store_breakdown?.[0]?.store_id) {
            mergeInto(existingDoc, doc);
            nameMatches++;
            matched = true;
          }
        }
      }
    }

    // No match — add as new product
    if (!matched) {
      const idx = merged.length;
      merged.push(doc);
      // Index for future matches
      if (gtin && gtin.length >= 10) gtinMap.set(gtin, idx);
      const nameKey = buildNameKey(doc);
      if (nameKey && nameKey.length > 5) nameKeyMap.set(nameKey, idx);
    }
  }

  const multiStore = merged.filter(d => d.store_breakdown?.length > 1).length;
  const tripleStore = merged.filter(d => d.store_breakdown?.length >= 3).length;

  console.log('  Matching strategies:');
  console.log(`    GTIN-13 UPC matches:      ${upcMatches}`);
  console.log(`    Brand+Name+Size matches:  ${nameMatches}`);
  console.log(`    Total cross-store links:  ${upcMatches + nameMatches}`);
  console.log(`  Products in 2+ stores:      ${multiStore}`);
  console.log(`  Products in 3 stores:       ${tripleStore}`);

  return merged;
}

// ============================================================================
// CSV EXPORT
// ============================================================================

function escapeCsv(val) {
  const s = String(val ?? '');
  if (s.includes(',') || s.includes('"') || s.includes('\n')) {
    return '"' + s.replace(/"/g, '""') + '"';
  }
  return s;
}

function exportCsv(docs, outPath) {
  const headers = [
    'id', 'name', 'brand', 'upc', 'department', 'min_price_cents', 'max_price_cents',
    'snap_eligible', 'on_sale', 'dietary_tags', 'size', 'image_url', 'stores',
    'staple_score', 'data_quality_score', 'store_count'
  ];
  const lines = [headers.join(',')];

  for (const d of docs) {
    lines.push([
      escapeCsv(d.id),
      escapeCsv(d.name),
      escapeCsv(d.brand),
      escapeCsv(d.upc),
      escapeCsv(d.department),
      d.min_price_cents,
      d.max_price_cents,
      d.snap_eligible,
      d.on_sale,
      escapeCsv((d.dietary_tags || []).join(';')),
      escapeCsv(d.size),
      escapeCsv(d.image_url),
      escapeCsv((d.store_id || []).join(';')),
      d.staple_score || 0,
      d.data_quality_score || 0,
      d.store_breakdown?.length || 1,
    ].join(','));
  }

  fs.writeFileSync(outPath, lines.join('\n'), 'utf8');
  console.log(`  CSV written: ${outPath} (${lines.length - 1} rows)`);
}

// ============================================================================
// MEILISEARCH UPLOAD via SSH
// ============================================================================

function uploadToMeilisearch(docs) {
  console.log(`\n=== UPLOADING ${docs.length} PRODUCTS TO MEILISEARCH ===`);
  const totalBatches = Math.ceil(docs.length / BATCH_SIZE);
  let successCount = 0;
  let failCount = 0;

  for (let i = 0; i < docs.length; i += BATCH_SIZE) {
    const batchNum = Math.floor(i / BATCH_SIZE) + 1;
    const batch = docs.slice(i, i + BATCH_SIZE);
    const tmpLocal = path.resolve(`/tmp/htc_batch_${batchNum}.json`);
    const tmpRemote = `/tmp/htc_batch_${batchNum}.json`;

    try {
      fs.writeFileSync(tmpLocal, JSON.stringify(batch));

      // SCP to server
      execSync(`scp -i "${SSH_KEY}" -o StrictHostKeyChecking=no "${tmpLocal}" ${SERVER}:${tmpRemote}`, {
        stdio: 'pipe',
        timeout: 60000,
      });

      // POST to Meilisearch
      const result = execSync(
        `ssh -i "${SSH_KEY}" -o StrictHostKeyChecking=no ${SERVER} "curl -s -X POST '${MEILI_URL}/indexes/products/documents?primaryKey=id' -H 'Authorization: Bearer ${MEILI_KEY}' -H 'Content-Type: application/json' --data-binary @${tmpRemote}"`,
        { encoding: 'utf8', timeout: 120000 }
      );
      const parsed = JSON.parse(result);
      console.log(`  Batch ${batchNum}/${totalBatches}: ${batch.length} docs -> taskUid ${parsed.taskUid || 'ok'}`);
      successCount += batch.length;

      // Cleanup remote
      execSync(`ssh -i "${SSH_KEY}" -o StrictHostKeyChecking=no ${SERVER} "rm -f ${tmpRemote}"`, { stdio: 'pipe', timeout: 10000 }).toString();
    } catch (e) {
      console.error(`  Batch ${batchNum}/${totalBatches} FAILED: ${e.message.substring(0, 120)}`);
      failCount += batch.length;
    }

    // Cleanup local
    try { fs.unlinkSync(tmpLocal); } catch {}
  }

  console.log(`  Upload complete: ${successCount} succeeded, ${failCount} failed`);

  // Verify count
  try {
    const stats = execSync(
      `ssh -i "${SSH_KEY}" -o StrictHostKeyChecking=no ${SERVER} "curl -s '${MEILI_URL}/indexes/products/stats' -H 'Authorization: Bearer ${MEILI_KEY}'"`,
      { encoding: 'utf8', timeout: 30000 }
    );
    const s = JSON.parse(stats);
    console.log(`  Meilisearch index: ${s.numberOfDocuments} total documents`);
  } catch (e) {
    console.log(`  Could not verify index stats: ${e.message.substring(0, 80)}`);
  }
}

// ============================================================================
// STATS REPORT
// ============================================================================

function printStats(docs) {
  console.log('\n============================================================');
  console.log('  PIPELINE STATS REPORT');
  console.log('============================================================\n');

  // Per-store counts
  const storeStats = {};
  for (const d of docs) {
    for (const sb of (d.store_breakdown || [])) {
      const sid = sb.store_id || 'unknown';
      if (!storeStats[sid]) storeStats[sid] = { count: 0, withPrice: 0, withImage: 0, withBrand: 0, withUpc: 0, onSale: 0, snap: 0 };
      storeStats[sid].count++;
      if (d.min_price_cents > 0) storeStats[sid].withPrice++;
      if (d.image_url) storeStats[sid].withImage++;
      if (d.brand) storeStats[sid].withBrand++;
      if (d.upc) storeStats[sid].withUpc++;
      if (sb.on_sale) storeStats[sid].onSale++;
      if (d.snap_eligible) storeStats[sid].snap++;
    }
  }
  console.log('PER-STORE BREAKDOWN:');
  for (const [store, s] of Object.entries(storeStats).sort((a, b) => b[1].count - a[1].count)) {
    console.log(`  ${store.padEnd(18)} ${String(s.count).padStart(7)} products | img:${pct(s.withImage, s.count)} brand:${pct(s.withBrand, s.count)} upc:${pct(s.withUpc, s.count)} sale:${s.onSale} snap:${s.snap}`);
  }

  // Department distribution
  const deptCounts = {};
  for (const d of docs) {
    const dept = d.department || 'unknown';
    deptCounts[dept] = (deptCounts[dept] || 0) + 1;
  }
  console.log('\nDEPARTMENT DISTRIBUTION:');
  for (const [dept, count] of Object.entries(deptCounts).sort((a, b) => b[1] - a[1])) {
    console.log(`  ${dept.padEnd(20)} ${String(count).padStart(7)}`);
  }

  // Field coverage
  const withImage = docs.filter(d => d.image_url).length;
  const withBrand = docs.filter(d => d.brand).length;
  const withUpc = docs.filter(d => d.upc).length;
  const withSize = docs.filter(d => d.size).length;
  const withNutrition = docs.filter(d => d.nutrition).length;
  const withDietary = docs.filter(d => d.dietary_tags && d.dietary_tags.length > 0).length;
  const withAllergens = docs.filter(d => d.allergens && d.allergens.length > 0).length;
  const snapCount = docs.filter(d => d.snap_eligible).length;
  const onSaleCount = docs.filter(d => d.on_sale).length;
  const multiStore = docs.filter(d => d.store_breakdown.length > 1).length;

  console.log('\nFIELD COVERAGE:');
  console.log(`  Total products:     ${docs.length}`);
  console.log(`  With image:         ${withImage} (${pct(withImage, docs.length)})`);
  console.log(`  With brand:         ${withBrand} (${pct(withBrand, docs.length)})`);
  console.log(`  With UPC:           ${withUpc} (${pct(withUpc, docs.length)})`);
  console.log(`  With size:          ${withSize} (${pct(withSize, docs.length)})`);
  console.log(`  With nutrition:     ${withNutrition} (${pct(withNutrition, docs.length)})`);
  console.log(`  With dietary tags:  ${withDietary} (${pct(withDietary, docs.length)})`);
  console.log(`  With allergens:     ${withAllergens} (${pct(withAllergens, docs.length)})`);
  console.log(`  SNAP eligible:      ${snapCount} (${pct(snapCount, docs.length)})`);
  console.log(`  On sale:            ${onSaleCount} (${pct(onSaleCount, docs.length)})`);
  console.log(`  Multi-store:        ${multiStore} (${pct(multiStore, docs.length)})`);

  // Staple score distribution
  const stapleHigh = docs.filter(d => (d.staple_score || 0) >= 2000).length;
  const stapleMid = docs.filter(d => (d.staple_score || 0) >= 800 && (d.staple_score || 0) < 2000).length;
  const stapleLow = docs.filter(d => (d.staple_score || 0) > 0 && (d.staple_score || 0) < 800).length;
  console.log('\nSTAPLE SCORE:');
  console.log(`  High (2000+):  ${stapleHigh}`);
  console.log(`  Mid (800-1999): ${stapleMid}`);
  console.log(`  Low (1-799):    ${stapleLow}`);
  console.log(`  None (0):       ${docs.filter(d => (d.staple_score || 0) === 0).length}`);

  // Price range
  const prices = docs.map(d => d.min_price_cents).filter(p => p > 0);
  if (prices.length) {
    prices.sort((a, b) => a - b);
    console.log('\nPRICE RANGE:');
    console.log(`  Min:    $${(prices[0] / 100).toFixed(2)}`);
    console.log(`  Median: $${(prices[Math.floor(prices.length / 2)] / 100).toFixed(2)}`);
    console.log(`  Max:    $${(prices[prices.length - 1] / 100).toFixed(2)}`);
    console.log(`  Avg:    $${(prices.reduce((a, b) => a + b, 0) / prices.length / 100).toFixed(2)}`);
  }

  // Data quality distribution
  const dqHigh = docs.filter(d => (d.data_quality_score || 0) >= 80).length;
  const dqMid = docs.filter(d => (d.data_quality_score || 0) >= 50 && (d.data_quality_score || 0) < 80).length;
  const dqLow = docs.filter(d => (d.data_quality_score || 0) < 50).length;
  console.log('\nDATA QUALITY:');
  console.log(`  High (80+):   ${dqHigh} (${pct(dqHigh, docs.length)})`);
  console.log(`  Medium (50-79): ${dqMid} (${pct(dqMid, docs.length)})`);
  console.log(`  Low (<50):    ${dqLow} (${pct(dqLow, docs.length)})`);

  console.log('\n============================================================\n');
}

function pct(n, total) {
  if (total === 0) return '0%';
  return `${((n / total) * 100).toFixed(1)}%`;
}

// ============================================================================
// GLOB helper — find JSON files in a directory
// ============================================================================

function findJsonFiles(dir) {
  if (!fs.existsSync(dir)) return [];
  return fs.readdirSync(dir).filter(f => f.endsWith('.json')).map(f => path.join(dir, f));
}

function findHtmlFiles(dir) {
  if (!fs.existsSync(dir)) return [];
  return fs.readdirSync(dir).filter(f => f.endsWith('.html')).map(f => path.join(dir, f));
}

// ============================================================================
// MAIN
// ============================================================================

async function main() {
  const startTime = Date.now();
  console.log('============================================================');
  console.log('  HACKTHECART PRODUCT PIPELINE');
  console.log(`  ${new Date().toISOString()}`);
  console.log('============================================================\n');

  // Ensure output directory exists
  if (!fs.existsSync(PIPELINE_OUT)) {
    fs.mkdirSync(PIPELINE_OUT, { recursive: true });
  }

  const allRawProducts = [];

  // ============================
  // STEP 1: PARSE ALL STORES
  // ============================
  console.log('=== STEP 1: PARSING RAW DATA ===\n');

  // --- TARGET ---
  console.log('[TARGET] Parsing...');
  let targetTotal = { total: 0, parsed: 0, noprice: 0 };

  // (a) Target Redsky search responses
  const targetSearchDir = path.resolve(BASE, 'target_data');
  const targetSearchFiles = findJsonFiles(targetSearchDir).filter(f => path.basename(f).startsWith('search_'));
  if (targetSearchFiles.length > 0) {
    console.log(`  Found ${targetSearchFiles.length} Redsky search files`);
    for (const f of targetSearchFiles) {
      const { products, stats } = parseTargetRedsky(f);
      allRawProducts.push(...products);
      targetTotal.total += stats.total;
      targetTotal.parsed += stats.parsed;
      targetTotal.noprice += stats.noprice;
    }
  }

  // (b) Target enriched data (gp99)
  const targetEnrichedFile = path.resolve(BASE, 'target_data/gp99/target_gp99_FINAL_enriched.json');
  if (fs.existsSync(targetEnrichedFile)) {
    console.log('  Found enriched Target GP99 data');
    const { products, stats } = parseTargetEnriched(targetEnrichedFile);
    allRawProducts.push(...products);
    targetTotal.total += stats.total;
    targetTotal.parsed += stats.parsed;
    targetTotal.noprice += stats.noprice;
  }

  // (c) Check pipeline_data/target/ for any additional files
  const targetPipelineDir = path.resolve(PIPELINE_OUT, 'target');
  const targetPipelineFiles = findJsonFiles(targetPipelineDir);
  if (targetPipelineFiles.length > 0) {
    console.log(`  Found ${targetPipelineFiles.length} files in pipeline_data/target/`);
    for (const f of targetPipelineFiles) {
      // Try as Redsky first, then as enriched array
      const { products: rp, stats: rs } = parseTargetRedsky(f);
      if (rp.length > 0) {
        allRawProducts.push(...rp);
        targetTotal.total += rs.total;
        targetTotal.parsed += rs.parsed;
      } else {
        const { products: ep, stats: es } = parseTargetEnriched(f);
        allRawProducts.push(...ep);
        targetTotal.total += es.total;
        targetTotal.parsed += es.parsed;
      }
    }
  }

  console.log(`  Target: ${targetTotal.parsed} parsed / ${targetTotal.total} total (${targetTotal.noprice} no price)\n`);

  // --- KROGER ---
  console.log('[KROGER] Parsing...');
  let krogerTotal = { total: 0, parsed: 0, noprice: 0 };

  // (a) Main Kroger JSON — try fresh full catalog first, fall back to old
  const krogerFullFile = path.resolve('kroger_full_catalog.json');
  const krogerMainFile = path.resolve('kroger_products.json');
  const krogerFile = fs.existsSync(krogerFullFile) ? krogerFullFile : krogerMainFile;
  if (fs.existsSync(krogerFile)) {
    console.log(`  Found ${path.basename(krogerFile)}`);
    const { products, stats } = parseKrogerJson(krogerFile);
    allRawProducts.push(...products);
    krogerTotal.total += stats.total;
    krogerTotal.parsed += stats.parsed;
    krogerTotal.noprice += stats.noprice;
  }

  // (b) Check pipeline_data/kroger/
  const krogerPipelineDir = path.resolve(PIPELINE_OUT, 'kroger');
  const krogerPipelineJsonFiles = findJsonFiles(krogerPipelineDir);
  if (krogerPipelineJsonFiles.length > 0) {
    console.log(`  Found ${krogerPipelineJsonFiles.length} JSON files in pipeline_data/kroger/`);
    for (const f of krogerPipelineJsonFiles) {
      const { products, stats } = parseKrogerJson(f);
      allRawProducts.push(...products);
      krogerTotal.total += stats.total;
      krogerTotal.parsed += stats.parsed;
      krogerTotal.noprice += stats.noprice;
    }
  }

  // (c) Kroger HTML files — extract embedded JSON
  const krogerHtmlFiles = findHtmlFiles(krogerPipelineDir);
  if (krogerHtmlFiles.length > 0) {
    console.log(`  Found ${krogerHtmlFiles.length} HTML files in pipeline_data/kroger/`);
    for (const f of krogerHtmlFiles) {
      try {
        const html = fs.readFileSync(f, 'utf8');
        // Kroger SSR embeds product data in __NEXT_DATA__ or similar JSON blobs
        const nextDataMatch = html.match(/<script id="__NEXT_DATA__"[^>]*>([\s\S]*?)<\/script>/);
        if (nextDataMatch) {
          const nextData = JSON.parse(nextDataMatch[1]);
          const products = nextData?.props?.pageProps?.products || nextData?.props?.pageProps?.data?.products || [];
          for (const p of products) {
            const priceCents = Math.round((p.price || p.items?.[0]?.price?.regular || 0) * 100);
            if (priceCents <= 0) continue;
            allRawProducts.push({
              id: `kr-${p.upc || p.productId}`,
              name: p.description || p.name || '',
              brand: p.brand || '',
              upc: normUpc(p.upc || p.productId || ''),
              image_url: p.images?.[0]?.url || '',
              price_cents: priceCents,
              on_sale: false,
              snap_eligible: true,
              size: p.items?.[0]?.size || '',
              chain: 'kroger',
              store_id: 'kroger',
              store_name: 'Kroger',
            });
            krogerTotal.parsed++;
          }
        }
      } catch (e) {
        console.error(`  Kroger HTML parse error for ${path.basename(f)}: ${e.message.substring(0, 80)}`);
      }
    }
  }

  console.log(`  Kroger: ${krogerTotal.parsed} parsed / ${krogerTotal.total} total (${krogerTotal.noprice} no price)\n`);

  // --- H-E-B ---
  console.log('[H-E-B] Parsing...');
  let hebTotal = { total: 0, parsed: 0, noprice: 0 };

  // (a) Main HEB catalog
  const hebCatalogFile = path.resolve(BASE, 'heb_data/heb_full_catalog.json');
  if (fs.existsSync(hebCatalogFile)) {
    console.log('  Found heb_full_catalog.json');
    const { products, stats } = parseHebJson(hebCatalogFile);
    allRawProducts.push(...products);
    hebTotal.total += stats.total;
    hebTotal.parsed += stats.parsed;
    hebTotal.noprice += stats.noprice;
  } else {
    // Fallback: read batch files
    const hebBatchDir = path.resolve(BASE, 'heb_data');
    const hebBatchFiles = findJsonFiles(hebBatchDir).filter(f => path.basename(f).startsWith('batch_'));
    if (hebBatchFiles.length > 0) {
      console.log(`  Found ${hebBatchFiles.length} H-E-B batch files`);
      for (const f of hebBatchFiles) {
        const { products, stats } = parseHebJson(f);
        allRawProducts.push(...products);
        hebTotal.total += stats.total;
        hebTotal.parsed += stats.parsed;
        hebTotal.noprice += stats.noprice;
      }
    }
  }

  // (b) Check heb_data/ in pipeline root
  const hebPipelineDir = path.resolve('hackthecart', 'heb_data');
  if (fs.existsSync(hebPipelineDir) && hebPipelineDir !== path.resolve(BASE, 'heb_data')) {
    const hebPipelineFiles = findJsonFiles(hebPipelineDir);
    if (hebPipelineFiles.length > 0) {
      console.log(`  Found ${hebPipelineFiles.length} files in heb_data/`);
      for (const f of hebPipelineFiles) {
        const { products, stats } = parseHebJson(f);
        allRawProducts.push(...products);
        hebTotal.total += stats.total;
        hebTotal.parsed += stats.parsed;
        hebTotal.noprice += stats.noprice;
      }
    }
  }

  console.log(`  H-E-B: ${hebTotal.parsed} parsed / ${hebTotal.total} total (${hebTotal.noprice} no price)\n`);

  // --- WALMART ---
  console.log('[WALMART] Parsing...');
  let walmartTotal = { total: 0, parsed: 0, noprice: 0 };

  const walmartPipelineDir = path.resolve(PIPELINE_OUT, 'walmart');
  const walmartFiles = findJsonFiles(walmartPipelineDir);
  if (walmartFiles.length > 0) {
    console.log(`  Found ${walmartFiles.length} Walmart files`);
    for (const f of walmartFiles) {
      const { products, stats } = parseWalmartJson(f);
      allRawProducts.push(...products);
      walmartTotal.total += stats.total;
      walmartTotal.parsed += stats.parsed;
      walmartTotal.noprice += stats.noprice;
    }
  } else {
    console.log('  No Walmart data found (pipeline_data/walmart/ empty or missing)');
  }

  console.log(`  Walmart: ${walmartTotal.parsed} parsed / ${walmartTotal.total} total (${walmartTotal.noprice} no price)\n`);

  console.log(`TOTAL RAW PRODUCTS: ${allRawProducts.length}`);

  // ============================
  // STEP 2: ENRICH ALL PRODUCTS
  // ============================
  console.log('\n=== STEP 2: ENRICHING PRODUCTS ===\n');

  const enriched = [];
  let enrichErrors = 0;

  for (const raw of allRawProducts) {
    try {
      const doc = enrichProduct(raw);
      if (doc) enriched.push(doc);
    } catch (e) {
      enrichErrors++;
      if (enrichErrors <= 5) console.error(`  Enrich error: ${e.message}`);
    }
  }

  console.log(`  Enriched: ${enriched.length} products (${enrichErrors} errors)`);

  // Deduplicate by ID (same store can have duplicates from multiple data files)
  const idMap = new Map();
  for (const doc of enriched) {
    if (!idMap.has(doc.id)) {
      idMap.set(doc.id, doc);
    }
    // If duplicate ID, keep the one with higher data quality
    else if (doc.data_quality_score > (idMap.get(doc.id).data_quality_score || 0)) {
      idMap.set(doc.id, doc);
    }
  }
  const deduped = [...idMap.values()];
  console.log(`  After dedup: ${deduped.length} unique products (removed ${enriched.length - deduped.length} duplicates)`);

  // ============================
  // STEP 3: CROSS-STORE MATCHING
  // ============================
  console.log('\n=== STEP 3: CROSS-STORE MATCHING ===\n');

  const merged = crossStoreMatch(deduped);
  console.log(`  Final catalog: ${merged.length} products`);

  // ============================
  // STEP 4: GENERATE OUTPUTS
  // ============================
  console.log('\n=== STEP 4: GENERATING OUTPUTS ===\n');

  // JSON catalog
  const jsonPath = path.resolve(PIPELINE_OUT, 'all_products.json');
  fs.writeFileSync(jsonPath, JSON.stringify(merged, null, 0));
  const jsonSizeMB = (fs.statSync(jsonPath).size / 1024 / 1024).toFixed(1);
  console.log(`  JSON: ${jsonPath} (${jsonSizeMB} MB)`);

  // CSV export
  const csvPath = path.resolve(PIPELINE_OUT, 'all_products.csv');
  exportCsv(merged, csvPath);

  // Print stats
  printStats(merged);

  // ============================
  // STEP 5: PRODUCT VERIFICATION — check EVERY product
  // ============================
  console.log('=== STEP 5: PRODUCT VERIFICATION ===\n');

  const REQUIRED_FIELDS = ['name', 'min_price_cents', 'store_id', 'image_url'];
  const ENRICHED_FIELDS = ['department', 'brand', 'dietary_tags', 'size', 'staple_score'];
  const NUTRITION_FIELDS = ['nutrition'];
  const COMPLETE_FIELDS = ['upc', 'ingredients', 'allergens'];

  const tier1_fail = []; // Missing required (reject)
  const tier2_missing = []; // Missing enriched (warn)
  const tier3_missing = []; // Missing nutrition (info)
  const tier4_missing = []; // Missing complete (best effort)
  let tier1_pass = 0, tier2_pass = 0, tier3_pass = 0, tier4_pass = 0;

  for (const p of merged) {
    // Tier 1: REQUIRED — reject if missing
    const missingRequired = REQUIRED_FIELDS.filter(f => {
      if (f === 'min_price_cents') return !p[f] || p[f] <= 0;
      if (f === 'image_url') return !p[f] || p[f].length < 10;
      return !p[f];
    });
    if (missingRequired.length > 0) {
      tier1_fail.push({ id: p.id, name: p.name?.substring(0, 40), missing: missingRequired });
      continue;
    }
    tier1_pass++;

    // Tier 2: ENRICHED — warn but keep
    const missingEnriched = ENRICHED_FIELDS.filter(f => {
      if (f === 'dietary_tags') return !p[f] || p[f].length === 0;
      if (f === 'staple_score') return false; // 0 is valid
      return !p[f];
    });
    if (missingEnriched.length > 0) tier2_missing.push({ id: p.id, missing: missingEnriched });
    else tier2_pass++;

    // Tier 3: NUTRITION — info
    const hasNutrition = p.nutrition && (p.nutrition.calories || p.nutrition.calories === 0);
    if (!hasNutrition) tier3_missing.push(p.id);
    else tier3_pass++;

    // Tier 4: COMPLETE — best effort
    const missingComplete = COMPLETE_FIELDS.filter(f => !p[f]);
    if (missingComplete.length === 0) tier4_pass++;
    else tier4_missing.push(p.id);
  }

  // Remove tier 1 failures
  const verified = merged.filter(p => {
    const hasName = !!p.name;
    const hasPrice = p.min_price_cents > 0;
    const hasStore = !!p.store_id;
    const hasImage = p.image_url && p.image_url.length >= 10;
    return hasName && hasPrice && hasStore && hasImage;
  });

  console.log('╔══════════════════════════════════════════════════════╗');
  console.log('║  PRODUCT VERIFICATION REPORT                        ║');
  console.log('╠══════════════════════════════════════════════════════╣');
  console.log(`║  Total products checked:    ${String(merged.length).padStart(8)}                ║`);
  console.log(`║                                                      ║`);
  console.log(`║  Tier 1 (required):                                  ║`);
  console.log(`║    PASS (name+price+store+image): ${String(tier1_pass).padStart(8)}            ║`);
  console.log(`║    FAIL (rejected):               ${String(tier1_fail.length).padStart(8)}            ║`);
  console.log(`║                                                      ║`);
  console.log(`║  Tier 2 (enriched):                                  ║`);
  console.log(`║    PASS (dept+brand+dietary+size): ${String(tier2_pass).padStart(8)}            ║`);
  console.log(`║    MISSING some fields:            ${String(tier2_missing.length).padStart(8)}            ║`);
  console.log(`║                                                      ║`);
  console.log(`║  Tier 3 (nutrition):                                 ║`);
  console.log(`║    PASS (has calories/macros):     ${String(tier3_pass).padStart(8)}            ║`);
  console.log(`║    MISSING nutrition:              ${String(tier3_missing.length).padStart(8)}            ║`);
  console.log(`║                                                      ║`);
  console.log(`║  Tier 4 (complete):                                  ║`);
  console.log(`║    PASS (UPC+ingredients+allergens):${String(tier4_pass).padStart(7)}            ║`);
  console.log(`║    MISSING some fields:            ${String(tier4_missing.length).padStart(8)}            ║`);
  console.log(`║                                                      ║`);
  console.log(`║  VERIFIED (uploading):             ${String(verified.length).padStart(8)}            ║`);
  console.log('╚══════════════════════════════════════════════════════╝');

  if (tier1_fail.length > 0) {
    console.log(`\n  Rejected products (sample 10):`);
    for (const f of tier1_fail.slice(0, 10)) {
      console.log(`    ${f.id}: "${f.name}" — missing: ${f.missing.join(', ')}`);
    }
  }

  // Per-store verification breakdown
  console.log('\n  Per-store verification:');
  const storeVerify = {};
  for (const p of verified) {
    const s = p.store_id || 'unknown';
    if (!storeVerify[s]) storeVerify[s] = { total: 0, hasBrand: 0, hasDept: 0, hasNutr: 0, hasUpc: 0, hasDiet: 0, hasSize: 0 };
    storeVerify[s].total++;
    if (p.brand) storeVerify[s].hasBrand++;
    if (p.department) storeVerify[s].hasDept++;
    if (p.nutrition) storeVerify[s].hasNutr++;
    if (p.upc) storeVerify[s].hasUpc++;
    if (p.dietary_tags?.length > 0) storeVerify[s].hasDiet++;
    if (p.size) storeVerify[s].hasSize++;
  }
  for (const [store, v] of Object.entries(storeVerify)) {
    const pct = (n) => `${Math.round(n / v.total * 100)}%`;
    console.log(`    ${store.padEnd(8)} | ${v.total} products | brand:${pct(v.hasBrand)} dept:${pct(v.hasDept)} nutr:${pct(v.hasNutr)} upc:${pct(v.hasUpc)} diet:${pct(v.hasDiet)} size:${pct(v.hasSize)}`);
  }

  // Department distribution check — verify all 20 departments have products
  console.log('\n  Department distribution:');
  const deptDist = {};
  for (const p of verified) deptDist[p.department] = (deptDist[p.department] || 0) + 1;
  const EXPECTED_DEPTS = [
    'Dairy & Eggs', 'Meat & Seafood', 'Produce', 'Bakery & Bread', 'Pantry & Canned',
    'Snacks & Chips', 'Frozen', 'Beverages', 'Breakfast & Cereal', 'Candy & Sweets',
    'Condiments & Sauces', 'Household & Cleaning', 'Health & Personal Care', 'Baby',
    'Pet', 'Electronics & Tech', 'Clothing & Shoes', 'Home & Kitchen', 'Toys & Games',
    'Books & Entertainment'
  ];
  for (const dept of EXPECTED_DEPTS) {
    const count = deptDist[dept] || 0;
    const bar = count > 0 ? '█'.repeat(Math.min(Math.round(count / 500), 40)) : '░';
    console.log(`    ${dept.padEnd(24)} ${String(count).padStart(6)} ${bar}`);
  }
  // Any products in unexpected departments
  const unexpected = Object.entries(deptDist).filter(([d]) => !EXPECTED_DEPTS.includes(d));
  if (unexpected.length > 0) {
    console.log('    ⚠ Unexpected departments:');
    for (const [d, n] of unexpected) console.log(`      ${d}: ${n}`);
  }

  // Use verified products for upload — splice in-place to avoid const reassign
  merged.splice(0, merged.length, ...verified.slice(0, 50000));
  for (let vi = 50000; vi < verified.length; vi += 50000) {
    merged.push(...verified.slice(vi, vi + 50000));
  }

  // Save verification report
  const verifyReport = {
    timestamp: new Date().toISOString(),
    total_checked: merged.length + tier1_fail.length,
    tier1_pass, tier1_fail: tier1_fail.length,
    tier2_pass, tier2_missing: tier2_missing.length,
    tier3_pass, tier3_missing: tier3_missing.length,
    tier4_pass, tier4_missing: tier4_missing.length,
    verified: verified.length,
    per_store: storeVerify,
    department_distribution: deptDist,
  };
  fs.writeFileSync(`${PIPELINE_OUT}/verification_report.json`, JSON.stringify(verifyReport, null, 2));
  console.log(`\n  Saved: ${PIPELINE_OUT}/verification_report.json`);
  console.log('');

  // ============================
  // STEP 6: UPLOAD TO MEILISEARCH
  // ============================
  console.log('=== STEP 6: UPLOAD TO MEILISEARCH ===\n');
  const skipUpload = process.argv.includes('--skip-upload') || process.argv.includes('--dry-run');
  if (skipUpload) {
    console.log('  SKIPPED (--skip-upload)\n');
  } else {
    try {
      uploadToMeilisearch(merged);
    } catch (e) {
      console.error(`\nMeilisearch upload failed: ${e.message}`);
      console.log('Data is saved locally. Re-run without --skip-upload to retry.');
    }
  }

  const elapsed = ((Date.now() - startTime) / 1000).toFixed(1);
  console.log(`\n============================================================`);
  console.log(`  PIPELINE COMPLETE — ${merged.length} products in ${elapsed}s`);
  console.log(`============================================================`);
}

main().catch(e => {
  console.error('FATAL:', e.message);
  console.error(e.stack);
  process.exit(1);
});
