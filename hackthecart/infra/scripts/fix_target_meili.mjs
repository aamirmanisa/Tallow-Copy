// Fix Target Meilisearch docs: store_name, departments, dietary_tags, brands, SNAP
import fs from 'fs';
const DIR = 'hackthecart/infra/scripts/target_data/gp99';

// Load enriched products (has names for classification)
const products = JSON.parse(fs.readFileSync(DIR + '/target_gp99_FINAL_enriched.json'));
console.log('Products loaded:', products.length);

// Load H-E-B for cross-ref
let heb = [];
for (const f of fs.readdirSync('hackthecart/infra/scripts/heb_data').filter(f => f.endsWith('.json'))) {
  try { const d = JSON.parse(fs.readFileSync('hackthecart/infra/scripts/heb_data/' + f)); if (Array.isArray(d)) heb.push(...d); } catch {}
}
function normUpc(u) { return (u || '').replace(/[^0-9]/g, '').replace(/^0+/, ''); }
const hebByUpc = new Map();
for (const p of heb) { const u = normUpc(p.upc); if (u) hebByUpc.set(u, p); }

// ── BRAND EXTRACTION ───────────────────────────────────────────────────
// Target store brands (with trademark symbols stripped for matching)
const TARGET_BRANDS = [
  'Good & Gather', 'Favorite Day', 'Market Pantry', 'Up & Up', 'Kindfull',
  'Threshold', 'Room Essentials', 'Hearth & Hand', 'Casaluna', 'Opalhouse',
  'All in Motion', 'Cat & Jack', 'A New Day', 'Universal Thread', 'Goodfellow',
  'Pillowfort', 'Mondo Llama', 'Sun Squad', 'Spritz', 'Hyde & EEK', 'Wondershop',
  'Brightroom', 'Figmint', 'Dealworthy', 'Smartly', 'Boots & Barkley',
  'Cloud Island', 'Embark', 'Open Story', 'Shade & Shore', 'Stars Above',
  'Wild Fable', 'Auden', 'Colsie', 'Future Collective', 'Kona Sol',
  'Original Use', 'Sugar Paper', 'Be Rooted', 'Big Moods',
];

// National brands commonly found at Target (prefix-match from product name)
const NATIONAL_BRANDS = [
  // Food & Beverage
  'General Mills', 'Kelloggs', "Kellogg's", 'Post', 'Quaker', 'Pepsi', 'Coca-Cola',
  'Coca Cola', 'Dr Pepper', 'Mountain Dew', 'Gatorade', 'Powerade', 'Tropicana',
  'Minute Maid', 'Simply', 'Nestle', 'Nestlé', 'Kraft', 'Heinz', 'Oscar Mayer',
  'Tyson', 'Perdue', 'Hormel', 'Smithfield', 'Hillshire', 'Ball Park', 'Hebrew National',
  'Jimmy Dean', 'Bob Evans', 'Sara Lee', 'Thomas', "Thomas'", 'Arnold', 'Pepperidge Farm',
  'Wonder', 'Daves Killer Bread', "Dave's Killer Bread", 'Canyon Bakehouse',
  'Barilla', 'Ronzoni', 'Mueller', "Mueller's", 'Buitoni', 'Rao', "Rao's",
  'Prego', 'Ragu', 'Ragú', 'Classico', 'Newman', "Newman's Own",
  'Campbell', "Campbell's", 'Progresso', 'Amy', "Amy's", 'Annie', "Annie's",
  'Knorr', 'Lipton', 'McCormick', 'Old El Paso', 'Taco Bell', 'Ortega',
  'Chi-Chi', "Chi-Chi's", 'Mission', 'Guerrero', 'La Banderita',
  'Frito-Lay', 'Frito Lay', 'Doritos', 'Lays', "Lay's", 'Cheetos', 'Tostitos',
  'Ruffles', 'Fritos', 'SunChips', 'Pringles', 'Kettle Brand', 'Cape Cod',
  'Snyder', "Snyder's", 'Goldfish', 'Cheez-It', 'Wheat Thins', 'Triscuit', 'Ritz',
  'Nabisco', 'Oreo', 'Chips Ahoy', 'Nutter Butter', 'Fig Newtons', 'Nilla',
  'Keebler', 'Little Debbie', 'Hostess', 'Entenmann', "Entenmann's",
  'Nature Valley', 'Kind', 'CLIF', 'Larabar', 'RXBAR', 'Perfect Bar',
  'Cheerios', 'Lucky Charms', 'Cinnamon Toast Crunch', 'Cocoa Puffs', 'Trix',
  'Frosted Flakes', 'Froot Loops', 'Apple Jacks', 'Corn Flakes', 'Rice Krispies',
  'Special K', 'Raisin Bran', 'Grape-Nuts', 'Honey Bunches', 'Life',
  'Chex', 'Total', 'Wheaties', 'Fiber One', 'Cascadian Farm',
  'Jif', 'Skippy', "Smucker's", 'Smuckers', 'Nutella', 'Peter Pan',
  'Del Monte', 'Dole', 'Green Giant', 'Birds Eye', 'Stouffers', "Stouffer's",
  'Lean Cuisine', 'Marie Callender', "Marie Callender's", 'Banquet', 'Kid Cuisine',
  'Hot Pockets', 'Totino', "Totino's", 'DiGiorno', 'Red Baron', 'Tombstone',
  'Jack', "Jack's", 'Bagel Bites', 'El Monterey', 'José Olé',
  'Ben & Jerry', "Ben & Jerry's", 'Häagen-Dazs', 'Haagen-Dazs', 'Talenti', 'Breyers',
  'Blue Bunny', 'Turkey Hill', 'Edy', "Edy's", 'Dreyer', "Dreyer's", 'Magnum',
  'Hershey', "Hershey's", 'M&M', "M&M's", 'Reese', "Reese's", 'Snickers', 'Twix',
  'Kit Kat', 'Milky Way', 'Butterfinger', 'Skittles', 'Starburst', 'Sour Patch',
  'Swedish Fish', 'Haribo', 'Trolli', 'Jolly Rancher', 'Tootsie',
  'Ghirardelli', 'Lindt', 'Godiva', 'Ferrero', 'Toblerone',
  'Chobani', 'Fage', 'Oikos', 'Dannon', 'Yoplait', 'Siggi', "Siggi's",
  'Stonyfield', 'Noosa', 'Two Good', 'Tillamook',
  'Fairlife', 'Horizon', 'Organic Valley', 'Silk', 'Almond Breeze',
  'Oatly', 'Califia', 'So Delicious', 'Planet Oat', 'Ripple',
  'Sargento', 'Tillamook', 'Cabot', 'Cracker Barrel', 'Babybel', 'Boursin',
  'Philadelphia', 'Land O Lakes', "Land O'Lakes", 'Challenge', 'Kerrygold', 'Lurpak',
  'Eggland', "Eggland's Best", 'Pete and Gerry', "Pete and Gerry's", 'Vital Farms',
  'Pillsbury', 'Betty Crocker', 'Duncan Hines', 'Ghirardelli',
  'King Arthur', 'Gold Medal', 'Domino', 'C&H', "Baker's",
  'Starbucks', 'Folgers', 'Maxwell House', 'Dunkin', "Dunkin'", 'Peet', "Peet's",
  'Lavazza', 'Illy', 'Nescafe', 'Nescafé', 'Green Mountain',
  'Celestial Seasonings', 'Twinings', 'Bigelow', 'Tazo', 'Yogi',
  'LaCroix', 'Perrier', 'San Pellegrino', 'S.Pellegrino', 'Topo Chico',
  'Poland Spring', 'Dasani', 'Aquafina', 'Evian', 'Fiji', 'Essentia', 'Smartwater',
  'Celsius', 'Monster', 'Red Bull', 'Bang', 'Alani Nu', 'Prime',
  'Bai', 'Bodyarmor', 'BodyArmor', 'Liquid Death', 'Olipop', 'Poppi',
  'Hidden Valley', 'Bolthouse', 'Marzetti', 'Litehouse', "Ken's",
  'French', "French's", 'Gulden', "Gulden's", 'Grey Poupon',
  'Hellmann', "Hellmann's", 'Duke', "Duke's", 'Best Foods', 'Miracle Whip',
  'Kikkoman', 'La Choy', 'Huy Fong', 'Sriracha', 'Frank', "Frank's",
  'Tabasco', 'Cholula', 'Valentina', 'Crystal',
  'Bertolli', 'Pompeian', 'Filippo Berio', 'California Olive Ranch',
  'Crisco', 'Wesson', 'PAM',
  'Planters', 'Blue Diamond', 'Wonderful', 'Fisher',
  'Ocean Spray', 'Welch', "Welch's", 'Mott', "Mott's", 'TreeTop',
  'Capri Sun', 'Kool-Aid', 'Crystal Light', 'MiO', 'Pedialyte',
  'Ensure', 'Boost', 'Carnation', 'Muscle Milk', 'Premier Protein', 'Orgain',
  'Garden of Life', 'Vega', 'Quest', 'think!', 'ONE',
  'Spam', 'Vienna', 'Bumble Bee', 'StarKist', 'Chicken of the Sea',
  'Bush', "Bush's", 'Goya', 'S&W', 'Kuner', "Kuner's",
  'Uncle Ben', "Uncle Ben's", 'Ben\'s Original', 'Minute', 'Zatarain', "Zatarain's",
  'Near East', 'Rice-A-Roni', 'Pasta Roni',
  'Maruchan', 'Nissin', 'Cup Noodles', 'Top Ramen',
  'Velveeta', 'Stovetop', 'Stove Top', 'Hamburger Helper',

  // Health & Personal Care
  'Dove', 'Axe', 'Old Spice', 'Secret', 'Degree', 'Native', 'Schmidt',
  'Pantene', 'Head & Shoulders', 'Herbal Essences', 'TRESemmé', 'Tresemme',
  'Garnier', 'Aussie', 'Suave', 'VO5', 'OGX', 'Shea Moisture', 'SheaMoisture',
  'Colgate', 'Crest', 'Oral-B', 'Sensodyne', 'Listerine', 'Scope',
  'Aveeno', 'Neutrogena', 'CeraVe', 'Cetaphil', 'Eucerin', 'Lubriderm',
  'Vaseline', 'Jergens', 'Gold Bond', "St. Ives", 'St Ives',
  'Gillette', 'Schick', 'Harry', "Harry's", 'Barbasol', 'Edge',
  'Tylenol', 'Advil', 'Motrin', 'Aleve', 'Excedrin', 'Bayer',
  'Zyrtec', 'Claritin', 'Allegra', 'Benadryl', 'Flonase', 'Mucinex',
  'NyQuil', 'DayQuil', 'Vicks', 'Robitussin', 'Delsym',
  'Tums', 'Pepto', 'Pepto-Bismol', 'Imodium', 'Gas-X', 'Prilosec', 'Nexium',
  'Band-Aid', 'Neosporin', 'Aquaphor',
  'Nature Made', 'Centrum', 'One A Day', 'Vitafusion', 'Olly',
  'Coppertone', 'Banana Boat', 'Sun Bum', 'Hawaiian Tropic', 'Supergoop',

  // Beauty
  'Maybelline', "L'Oreal", 'L\'Oreal', 'LOreal', 'NYX', 'e.l.f.', 'elf',
  'Revlon', 'CoverGirl', 'Covergirl', 'Rimmel', 'Milani', 'Physicians Formula',
  'MAC', 'Clinique', 'Estee Lauder', 'Lancôme', 'Lancome',
  'Too Faced', 'Urban Decay', 'Tarte', 'Benefit', 'Nars', 'NARS',
  'Fenty', 'Rare Beauty', 'Charlotte Tilbury', 'Laura Mercier',
  'OPI', 'Essie', 'Sally Hansen',
  'Bath & Body Works', 'Yankee Candle', 'Mrs. Meyer', "Mrs. Meyer's",

  // Household & Cleaning
  'Tide', 'Gain', 'All', 'Arm & Hammer', 'Persil', 'Seventh Generation',
  'Downy', 'Snuggle', 'OxiClean',
  'Dawn', 'Palmolive', 'Cascade', 'Finish',
  'Bounty', 'Charmin', 'Scott', 'Cottonelle', 'Quilted Northern', 'Angel Soft',
  'Glad', 'Hefty', 'Ziploc', 'Reynolds',
  'Lysol', 'Clorox', 'Windex', 'Pine-Sol', 'Pine Sol', 'Mr. Clean', 'Mr Clean',
  'Swiffer', 'Pledge', 'Febreze', 'Glade', 'Air Wick',
  'Method', 'Mrs. Meyer', 'Seventh Generation', 'Grove',

  // Baby
  'Huggies', 'Pampers', 'Luvs', 'Honest', 'Gerber', 'Enfamil', 'Similac',
  'Earth\'s Best', "Earth's Best", 'Beech-Nut', 'Happy Baby', 'Plum Organics',
  'Graco', 'Chicco', 'Fisher-Price', 'Fisher Price', 'Baby Einstein',
  'Dr. Brown', "Dr. Brown's", 'Avent', 'MAM', 'NUK', 'Tommee Tippee',

  // Pets
  'Purina', 'Blue Buffalo', 'Iams', 'Pedigree', 'Rachael Ray',
  'Meow Mix', 'Fancy Feast', 'Friskies', 'Sheba', 'Wellness',
  'Royal Canin', 'Hill\'s', "Hill's", 'Nutro', 'Greenies',

  // Electronics / Tech
  'Apple', 'Samsung', 'Google', 'Sony', 'LG', 'Bose', 'JBL',
  'Beats', 'Anker', 'Belkin', 'Logitech', 'HP', 'Canon', 'Epson',
  'Ring', 'Roku', 'Amazon', 'Meta', 'Nintendo', 'PlayStation', 'Xbox', 'Microsoft',

  // Toys
  'LEGO', 'Lego', 'Barbie', 'Hot Wheels', 'Nerf', 'Play-Doh', 'Hasbro',
  'Mattel', 'Disney', 'Marvel', 'Star Wars', 'Funko', 'Squishmallows',
  'Melissa & Doug', 'VTech', 'LeapFrog', 'Crayola', 'MEGA',

  // Sports & Outdoors
  'Nike', 'Adidas', 'Under Armour', 'New Balance', 'Puma', 'Reebok',
  'Converse', 'Vans', 'Skechers', 'Crocs', 'Birkenstock', 'ASICS',
  'Coleman', 'Igloo', 'YETI', 'Hydro Flask', 'Stanley', 'CamelBak',
  'Schwinn', 'Razor', 'Spalding', 'Wilson', 'Franklin',

  // Home
  'KitchenAid', 'Cuisinart', 'Hamilton Beach', 'Ninja', 'Instant Pot',
  'Keurig', 'Nespresso', 'Dyson', 'iRobot', 'Roomba', 'Shark', 'Bissell',
  'Rubbermaid', 'OXO', 'Pyrex', 'Corelle', 'Lodge',

  // Office
  'Sharpie', 'Expo', 'Paper Mate', 'BIC', 'Pilot', 'Pentel',
  'Post-it', 'Scotch', '3M', 'Avery', 'Five Star', 'Mead',

  // Other common
  'ArtSkills', 'Cra-Z-Art', 'Horizon Group', 'Fashion Angels', 'Yoobi',
  'Teacher Created Resources', 'Highlights', 'Bendon', 'Crenstone',
  'Hamee', 'Sanrio', 'Hello Kitty',
];

// Sort brands longest-first so "Good & Gather" matches before "Good"
const TARGET_BRANDS_SORTED = [...TARGET_BRANDS].sort((a, b) => b.length - a.length);
const NATIONAL_BRANDS_SORTED = [...NATIONAL_BRANDS].sort((a, b) => b.length - a.length);

function extractBrand(name) {
  if (!name) return '';

  // Strip trademark symbols for matching
  const clean = name.replace(/[™®©]/g, '').trim();
  const lower = clean.toLowerCase();

  // 1. Check Target store brands — can appear anywhere in name
  for (const brand of TARGET_BRANDS_SORTED) {
    const bl = brand.toLowerCase();
    // Check if brand appears in the name (with word boundary-ish check)
    const idx = lower.indexOf(bl);
    if (idx !== -1) {
      // Verify it's at a word boundary (start of string, after space/dash, or after " - ")
      if (idx === 0 || /[\s\-–—(]/.test(lower[idx - 1])) {
        return brand;
      }
    }
  }

  // 2. Check national brands — must appear at START of product name
  for (const brand of NATIONAL_BRANDS_SORTED) {
    const bl = brand.toLowerCase();
    if (lower.startsWith(bl)) {
      // Make sure it's followed by a word boundary
      const afterIdx = bl.length;
      if (afterIdx >= lower.length || /[\s\-–—®™(]/.test(clean[afterIdx])) {
        return brand;
      }
    }
  }

  // 3. Try to extract brand before " - " separator (Target uses "Brand Product - Details")
  const dashIdx = name.indexOf(' - ');
  if (dashIdx > 0 && dashIdx < 40) {
    const beforeDash = name.substring(0, dashIdx).replace(/[™®©]/g, '').trim();
    // Only use if it looks like a brand (not too long, no generic words)
    if (beforeDash.length <= 30 && beforeDash.split(' ').length <= 4) {
      // Check it's not a generic product description
      const genericStarts = /^(the |a |an |\d|mini |large |small |extra |super |ultra |new |big |little |set |pack |pair )/i;
      if (!genericStarts.test(beforeDash)) {
        return beforeDash;
      }
    }
  }

  return '';
}

// ── DEPARTMENT CLASSIFIER ──────────────────────────────────────────────
function getDepartment(name) {
  const n = (name || '').toLowerCase();

  // Grocery — food & drink
  if (/\b(milk|cheese|yogurt|butter|eggs?\b|cream cheese|sour cream|chicken breast|chicken thigh|ground beef|ground turkey|beef|pork|turkey|bacon|sausage|ham\b|steak|shrimp|salmon|fish\b|tuna|tilapia|cod\b|bread|tortilla|rolls\b|bagel|muffin|bun\b|rice\b|pasta|cereal|oatmeal|flour|sugar\b|beans|soup\b|sauce|salsa|ketchup|mustard|mayo|honey\b|jelly|peanut butter|chips\b|crackers|cookies|candy|chocolate|nuts\b|popcorn|pretzels|water\b|soda|juice|coffee|tea\b|beer|wine\b|vodka|whiskey|tequila|rum\b|gin\b|bourbon|ice cream|frozen pizza|frozen meal|frozen vegetable|frozen fruit|waffle|granola|jerky|broth|olive oil|vinegar|syrup|jam\b|seasoning|spice|cinnamon|garlic powder|cumin|paprika|oregano|vanilla|baking|cake mix|brownie mix|frosting|yeast|condensed milk|coconut milk|oat milk|almond milk|soy milk|kombucha|lemonade|gatorade|energy drink|sparkling water|ranch|dressing|bbq sauce|soy sauce|hot sauce|sriracha|pickle|olive\b|canned|tomato sauce|mac.cheese|ramen|burrito|pizza\b|good.gather|market pantry|favorite day|cheerios|oreo|doritos|pepsi|coca.cola|nestle|kraft|heinz|tyson|campbell|smuckers|jif|skippy|barilla|del monte|pillsbury|chobani|fage|oikos|fairlife|silk\b|califia|oatly|horizon|organic milk|greek yogurt|string cheese|cottage cheese|parmesan|mozzarella|cheddar|provolone|swiss cheese|colby|gouda|brie|cream\b|half.half|whipped|egg white|protein shake|protein bar|granola bar|trail mix|fruit snack|applesauce|pudding|gelatin|marshmallow|chocolate chip|baking soda|baking powder|cornstarch|food coloring|extract\b|pie crust|flour tortilla|corn tortilla|pita|naan|sourdough|wheat bread|white bread|english muffin|croissant|flatbread|wrap\b|bagel|pretzel\b|cracker\b|goldfish|cheez.it|fig newton|animal cracker|graham|rice cake|fruit leather|dried fruit|raisin|almond\b|cashew|walnut|pecan|pistachio|peanut\b|sunflower|pumpkin seed|coconut\b|olive oil|vegetable oil|canola|avocado oil|sesame oil|cooking spray|shortening|lard|ghee|broth\b|stock\b|bouillon|tomato paste|tomato sauce|enchilada|alfredo|marinara|pesto|teriyaki|worcestershire|steak sauce|mayo\b|relish|horseradish|dijon|yellow mustard|apple cider|balsamic|red wine vinegar|rice vinegar|lemon juice|lime juice|taco seasoning|chili powder|curry|turmeric|nutmeg|allspice|bay leaf|thyme|rosemary|basil\b|dill\b|parsley|cilantro|mint\b)\b/.test(n)) return 'Grocery';

  // Electronics & Tech
  if (/\b(tv\b|television|laptop|chromebook|macbook|ipad|tablet|computer|monitor|printer|keyboard\b|mouse\b|webcam|usb\b|hard drive|ssd\b|flash drive|memory card|iphone|samsung galaxy|pixel phone|phone case|screen protector|charger\b|lightning cable|usb.c|power bank|wireless charger|airpods|earbuds|headphone|bluetooth speaker|smart speaker|echo\b|google nest|apple watch|smartwatch|fitbit|garmin|gopro|camera\b|ring doorbell|security camera|smart lock|thermostat|smart plug|smart light|philips hue|roku|fire stick|apple tv|chromecast|xbox|playstation|ps5|nintendo switch|gaming headset|controller\b|gaming chair|vr headset|steam deck|drone\b|dash cam|wifi router|mesh wifi|modem|hdmi|ethernet|surge protector|microphone\b|ring light|tripod)\b/.test(n)) return 'Electronics';

  // Clothing & Shoes
  if (/\b(t.shirt|polo shirt|blouse|tank top|sweater|hoodie|sweatshirt|jacket\b|coat\b|parka|vest\b|blazer|cardigan|dress\b|maxi dress|sundress|romper|jumpsuit|jeans|pants\b|leggings|joggers|shorts\b|skirt|pajamas|robe\b|underwear|boxer|briefs\b|bra\b|sports bra|socks\b|ankle sock|tights|swimsuit|bikini|swim trunk|athletic wear|activewear|yoga pants|workout\b|running shorts|sneakers|running shoes|nike\b|adidas|new balance|puma\b|converse|vans\b|skechers|boots\b|ankle boot|rain boot|winter boot|sandals|flip flop|slides\b|slippers|heels\b|flats\b|loafers|dress shoe|crocs|birkenstock|ugg\b|hey dude|backpack\b|purse|handbag|wallet|belt\b|sunglasses|hat\b|baseball cap|beanie|scarf\b|gloves\b|jewelry|necklace|bracelet|earring|ring\b|watch\b)\b/.test(n)) return 'Clothing & Shoes';

  // Beauty & Cosmetics
  if (/\b(makeup|foundation|concealer|mascara|eyeliner|eyeshadow|lipstick|lip gloss|lip balm|blush\b|bronzer|highlighter\b|primer|setting spray|makeup brush|beauty blender|nail polish|false lash|nail\b|maybelline|loreal|nyx\b|elf cosmetic|revlon|covergirl|perfume|cologne|body spray|eau de|face mask|sheet mask|moisturizer|serum\b|retinol|vitamin c serum|eye cream|cleanser|toner\b|exfoliant|self tanner|hair dye|hair color|curling iron|flat iron|straightener|hair dryer|dyson airwrap)\b/.test(n)) return 'Beauty';

  // Health & Personal Care
  if (/\b(shampoo|conditioner|body wash|bar soap|hand soap|toothpaste|toothbrush|deodorant|antiperspirant|lotion\b|body lotion|sunscreen|spf\b|razor\b|shaving|mouthwash|dental floss|face wash|vitamin\b|supplement|pain relief|ibuprofen|acetaminophen|allergy\b|cold medicine|cough|melatonin|probiotic|fiber supplement|protein powder|tylenol|advil|motrin|tums|pepto|zyrtec|claritin|benadryl|bandage|first aid|thermometer|blood pressure|heating pad|ice pack|antacid|laxative|prenatal)\b/.test(n)) return 'Health & Personal Care';

  // Home & Kitchen
  if (/\b(sofa|couch|sectional|recliner|ottoman|coffee table|end table|console table|dining table|dining chair|bar stool|desk\b|office chair|bookshelf|bookcase|shelving|tv stand|entertainment center|dresser|nightstand|bed frame|mattress|headboard|futon|bean bag|floor lamp|table lamp|desk lamp|ceiling fan|chandelier|pendant light|rug\b|area rug|curtain|drapes|blinds|throw pillow|throw blanket|duvet|comforter|bedding|sheet set|pillow\b|mattress pad|quilt\b|towel\b|bath towel|shower curtain|bath mat|mirror\b|wall art|picture frame|canvas\b|vase\b|candle\b|diffuser|artificial plant|planter|basket\b|storage bin|closet organizer|vacuum\b|dyson\b|roomba|robot vacuum|steam mop|air purifier|humidifier|dehumidifier|space heater|fan\b|tower fan|pots\b|pans\b|cookware|skillet|dutch oven|baking sheet|cake pan|muffin tin|mixing bowl|cutting board|knife set|utensil|spatula|whisk\b|tongs\b|can opener|peeler|grater|colander|measuring cup|food storage|container\b|water bottle|travel mug|tumbler|stanley cup|yeti\b|hydro flask|coffee maker|keurig|nespresso|espresso machine|toaster\b|toaster oven|microwave\b|air fryer|instant pot|slow cooker|blender\b|food processor|stand mixer|kitchenaid|juicer|waffle maker|electric kettle|rice cooker|pressure cooker|griddle|indoor grill|dish rack|plate set|dinnerware|flatware|silverware|threshold|room essentials|hearth.hand|casaluna|opalhouse|project 62)\b/.test(n)) return 'Home & Kitchen';

  // Toys & Games
  if (/\b(lego\b|barbie|hot wheels|nerf\b|play.doh|action figure|doll\b|dollhouse|stuffed animal|plush\b|board game|card game|puzzle\b|building block|rc car|remote control car|toy car|train set|play kitchen|science kit|stem toy|art set|coloring\b|paint set|slime\b|fidget|pokemon|trading card|uno\b|monopoly|scrabble|jenga|connect four|transformer|paw patrol|disney princess|frozen\b|marvel\b|star wars|sonic\b|mario\b|minecraft|roblox|fortnite|squishmallow)\b/.test(n)) return 'Toys & Games';

  // Baby
  if (/\b(baby food|diaper\b|diapers|formula\b|baby wipe|stroller|car seat|high chair|baby gate|baby monitor|crib\b|bassinet|changing pad|diaper bag|pacifier|baby bottle|sippy cup|teether|baby toy|baby swing|bouncer|walker\b|playmat|baby bath|nursery|mobile\b|swaddle|onesie|bodysuit|infant|toddler|newborn)\b/.test(n)) return 'Baby';

  // Pets
  if (/\b(dog food|cat food|cat litter|dog treat|cat treat|pet toy|pet bed|dog leash|dog collar|flea\b|tick\b|pet shampoo|aquarium|fish food|bird food|hamster|guinea pig|rabbit\b|pet carrier|dog crate|cat tree|scratching post|pedigree|purina|iams|blue buffalo|rachel ray|meow mix|friskies|fancy feast|beneful|kibble|wet food)\b/.test(n)) return 'Pets';

  // Sports & Outdoors
  if (/\b(bicycle|bike\b|scooter|skateboard|roller skate|helmet\b|knee pad|basketball|football|soccer ball|baseball|tennis\b|golf\b|yoga mat|dumbbell|kettlebell|resistance band|weight bench|treadmill|exercise bike|pull up bar|jump rope|foam roller|camping|tent\b|sleeping bag|cooler\b|flashlight|lantern|portable grill|fishing\b|hiking\b|kayak|pool\b|inflatable|water gun|sprinkler|swing set|trampoline|basketball hoop|cornhole|frisbee|patio furniture|outdoor chair|patio umbrella|grill\b|charcoal|propane|lawn mower|garden hose|garden tool|plant food|potting soil|mulch|weed killer)\b/.test(n)) return 'Sports & Outdoors';

  // Household & Cleaning
  if (/\b(paper towel|toilet paper|trash bag|garbage bag|laundry detergent|dish soap|dishwasher|bleach\b|cleaning spray|all.purpose|sponge\b|scrub brush|aluminum foil|plastic wrap|parchment|wax paper|ziploc|zip lock|storage bag|napkin\b|disinfectant|fabric softener|dryer sheet|air freshener|febreze|lysol|windex|clorox|bounty|charmin|scott\b|glad\b|hefty|dawn\b|cascade|tide\b|gain\b|downy|oxiclean|resolve|pledge|swiffer|mr clean|pine.sol|comet)\b/.test(n)) return 'Household';

  // Office & School Supplies
  if (/\b(notebook\b|pen\b|pencil\b|marker\b|crayon|colored pencil|highlighter|glue stick|tape\b|scotch tape|scissors|stapler|folder\b|binder\b|backpack|lunch box|pencil case|calculator|ruler\b|eraser\b|index card|sticky note|post.it|printer paper|construction paper|envelope|stamp\b|greeting card|gift wrap|gift bag|tissue paper|ribbon\b|sticker\b|planner|journal\b|label maker|paper clip|rubber band|push pin|dry erase|whiteboard)\b/.test(n)) return 'Office & School';

  // Books & Entertainment
  if (/\b(paperback|hardcover|board book|coloring book|activity book|workbook|novel\b|fiction|nonfiction|biography|memoir|cookbook|self.help|children.s book|picture book|chapter book|graphic novel|comic\b|manga|dvd\b|blu.ray|vinyl record|cd\b|audiobook|movie\b|album\b)\b/.test(n)) return 'Books & Entertainment';

  // Party & Seasonal
  if (/\b(party supplies|balloon|banner|streamer|confetti|plates party|cups party|napkins party|pinata|birthday candle|invitation|costume|halloween|christmas|easter|valentine|mother.s day|father.s day|thanksgiving|decoration|ornament|wreath|garland|string light)\b/.test(n)) return 'Party & Seasonal';

  return 'General';
}

// ── DIETARY TAG EXTRACTOR ──────────────────────────────────────────────
function getDietaryTags(name, ingredients) {
  const n = (name || '').toLowerCase();
  const ing = (ingredients || '').toLowerCase();
  const tags = [];

  if (/\borganic\b/.test(n)) tags.push('organic');
  if (/\bgluten.free\b/.test(n)) tags.push('gluten-free');
  if (/\bvegan\b/.test(n)) tags.push('vegan');
  if (/\bvegetarian\b/.test(n)) tags.push('vegetarian');
  if (/\bplant.based\b/.test(n)) tags.push('plant-based');
  if (/\bketo\b/.test(n)) tags.push('keto');
  if (/\bpaleo\b/.test(n)) tags.push('paleo');
  if (/\bsugar.free\b/.test(n)) tags.push('sugar-free');
  if (/\bdairy.free\b/.test(n)) tags.push('dairy-free');
  if (/\blactose.free\b/.test(n)) tags.push('lactose-free');
  if (/\bnut.free\b/.test(n)) tags.push('nut-free');
  if (/\bsoy.free\b/.test(n)) tags.push('soy-free');
  if (/\bnon.gmo\b/.test(n)) tags.push('non-gmo');
  if (/\bkosher\b/.test(n)) tags.push('kosher');
  if (/\bhalal\b/.test(n)) tags.push('halal');
  if (/\bwhole grain\b/.test(n)) tags.push('whole-grain');
  if (/\bhigh protein\b/.test(n)) tags.push('high-protein');
  if (/\blow sodium\b/.test(n) || /\breduced sodium\b/.test(n)) tags.push('low-sodium');
  if (/\blow fat\b/.test(n) || /\breduced fat\b/.test(n) || /\bfat.free\b/.test(n)) tags.push('low-fat');
  if (/\blow calorie\b/.test(n) || /\blight\b/.test(n) || /\blite\b/.test(n)) tags.push('low-calorie');
  if (/\bno artificial\b/.test(n)) tags.push('no-artificial');
  if (/\bgrass.fed\b/.test(n)) tags.push('grass-fed');
  if (/\bfree.range\b/.test(n) || /\bcage.free\b/.test(n)) tags.push('cage-free');
  if (/\bwild.caught\b/.test(n)) tags.push('wild-caught');
  if (/\bfair trade\b/.test(n)) tags.push('fair-trade');
  if (/\bnatural\b/.test(n) && !/\bnatural flavor\b/.test(ing)) tags.push('natural');
  if (/\braw\b/.test(n)) tags.push('raw');
  if (/\bunsweetened\b/.test(n)) tags.push('unsweetened');

  return tags;
}

// ── SNAP ELIGIBILITY ───────────────────────────────────────────────────
// TX SB 379: candy + sweetened drinks excluded from SNAP/EBT after Apr 1 2026
function isSB379Excluded(name) {
  const n = (name || '').toLowerCase();
  // Candy
  if (/\bcandy\b|\bgummies\b|\bgummy\b|\bjelly beans?\b|\blollipop\b|\bhard candy\b|\btaffy\b|\blicorice\b|\bskittles\b|\bstarburst\b|\bsour patch\b|\bswedish fish\b|\bharibo\b|\btrolli\b|\bjolly rancher\b|\btootsie\b|\bchocolate bar\b|\bchocolate candy\b|\breese.s\b|\bsnickers\b|\btwix\b|\bkit kat\b|\bmilky way\b|\bbutterfinger\b|\bm&m\b|\bnerds\b|\bairheads\b/.test(n)) return true;
  // Sweetened drinks (sodas, energy drinks, sports drinks, sweetened teas/coffees)
  if (/\bsoda\b|\bcola\b|\bpepsi\b|\bdr pepper\b|\bsprite\b|\bfanta\b|\b7.?up\b|\bmountain dew\b|\benergy drink\b|\bmonster energy\b|\bred bull\b|\bbang\b|\bcelsius\b|\bgatorade\b|\bpowerade\b|\bbodyarmor\b|\bsweetened.*tea\b|\bsweet tea\b|\bfruit punch\b|\blemonade\b|\bkool.aid\b/.test(n)) {
    // Exclude unsweetened, diet, zero-sugar variants
    if (/\bunsweetened\b|\bdiet\b|\bzero sugar\b|\bsugar free\b|\bzero calorie\b/.test(n)) return false;
    return true;
  }
  return false;
}

// ── BUILD FIXED MEILI DOCS ─────────────────────────────────────────────
const depts = {};
let brandHits = 0;
let snapCount = 0;
const brandCounts = {};
const meiliDocs = products.filter(p => p.price_cents > 0).map(p => {
  const dept = getDepartment(p.name);
  depts[dept] = (depts[dept] || 0) + 1;

  const dietaryTags = getDietaryTags(p.name, p.ingredients);
  const wellness = [...new Set([...(p.wellness || []), ...dietaryTags])];

  // Extract brand from product name
  const brand = extractBrand(p.name);
  if (brand) {
    brandHits++;
    brandCounts[brand] = (brandCounts[brand] || 0) + 1;
  }

  // SNAP: all Grocery items eligible except SB 379 exclusions
  const snapEligible = dept === 'Grocery' && !isSB379Excluded(p.name);
  if (snapEligible) snapCount++;

  const stores = [{
    store_id: 'target', store_name: 'Target', chain: 'target',
    price_cents: p.price_cents, on_sale: p.on_sale || false,
    last_seen_unix: Math.floor(Date.now() / 1000)
  }];

  const u = normUpc(p.upc);
  if (u && hebByUpc.has(u)) {
    const h = hebByUpc.get(u);
    const hp = h.min_price_cents || 0;
    if (hp > 0) stores.push({
      store_id: 'heb', store_name: 'H-E-B', chain: 'heb',
      price_cents: hp, on_sale: h.on_sale || false,
      last_seen_unix: Math.floor(Date.now() / 1000)
    });
  }

  const prices = stores.map(s => s.price_cents).filter(x => x > 0);

  // Build size string from quantity
  const size = p.quantity_value ? `${p.quantity_value} ${p.quantity_unit || ''}`.trim() : '';

  // Build nutrition object if we have calories
  const nutrition = (p.calories !== null && p.calories !== undefined) ? {
    calories: p.calories,
    fat_g: p.fat_g,
    carbs_g: p.carbs_g,
    protein_g: p.protein_g,
    fiber_g: p.fiber_g,
    sugar_g: p.sugar_g,
    sodium_mg: p.sodium_mg,
    serving_size: p.serving_size || '',
  } : null;

  // Price per gram of protein for sortability
  const ppgp = (nutrition && nutrition.protein_g > 0 && p.price_cents > 0)
    ? Math.round(p.price_cents / nutrition.protein_g)
    : null;

  // category_path: use department as category since we lack Target's actual breadcrumbs
  const categoryPath = dept;

  return {
    id: 'target-' + p.tcin,
    equivalence_group_id: 'target-' + p.tcin,
    name: p.name || '',
    brand: brand,
    category_path: categoryPath,
    department: dept,
    min_price_cents: Math.min(...prices),
    max_price_cents: Math.max(...prices),
    price_per_unit_cents: p.price_per_unit_cents || null,
    price_per_g_protein_cents: ppgp,
    store_breakdown: stores,
    image_url: p.image || '',
    snap_eligible: snapEligible,
    dietary_tags: wellness,
    allergens: [],
    freshness_tier: dept === 'Grocery' ? 'shelf' : null,
    trending_delta_7d: 0,
    popularity_score: Math.min(((p.rating || 0) * (p.review_count || 0)) / 1000, 1),
    on_sale: p.on_sale || false,
    on_sale_stores: p.on_sale ? ['target'] : [],
    last_updated_unix: Math.floor(Date.now() / 1000),
    store_id: 'target',
    upc: p.upc || '',
    size: size,
    nutrition: nutrition,
    ingredients: p.ingredients || '',
    description: p.name || '',
  };
});

// Save in 20K batches
for (let i = 0; i < meiliDocs.length; i += 20000) {
  const batch = meiliDocs.slice(i, i + 20000);
  fs.writeFileSync(DIR + '/meili_batch_' + Math.floor(i / 20000) + '.json', JSON.stringify(batch));
}

console.log('\n── DEPARTMENT BREAKDOWN ──');
for (const [d, n] of Object.entries(depts).sort((a, b) => b[1] - a[1]))
  console.log('  ' + String(n).padStart(6) + '  ' + d);

console.log('\n── BRAND EXTRACTION ──');
console.log('  Products with brand:', brandHits, '(' + Math.round(brandHits / meiliDocs.length * 100) + '%)');
console.log('  Products without brand:', meiliDocs.length - brandHits);
console.log('  Top 25 brands:');
for (const [b, n] of Object.entries(brandCounts).sort((a, b) => b[1] - a[1]).slice(0, 25))
  console.log('    ' + String(n).padStart(5) + '  ' + b);

console.log('\n── SNAP ELIGIBILITY ──');
console.log('  SNAP eligible:', snapCount, '(' + Math.round(snapCount / meiliDocs.length * 100) + '%)');
console.log('  Not eligible:', meiliDocs.length - snapCount);
const sb379excluded = meiliDocs.filter(d => d.department === 'Grocery' && !d.snap_eligible).length;
console.log('  SB 379 excluded (candy/sweetened drinks):', sb379excluded);

const withDiet = meiliDocs.filter(d => d.dietary_tags.length > 0);
const dietCounts = {};
for (const d of meiliDocs) for (const t of d.dietary_tags) dietCounts[t] = (dietCounts[t] || 0) + 1;

console.log('\n── DIETARY TAGS ──');
for (const [t, n] of Object.entries(dietCounts).sort((a, b) => b[1] - a[1]))
  console.log('  ' + String(n).padStart(6) + '  ' + t);

console.log('\nProducts with dietary tags:', withDiet.length, '(' + Math.round(withDiet.length / meiliDocs.length * 100) + '%)');
console.log('Total:', meiliDocs.length, 'docs in', Math.ceil(meiliDocs.length / 20000), 'batches');
console.log('Store name: "Target" (not "Target Grand Parkway")');
