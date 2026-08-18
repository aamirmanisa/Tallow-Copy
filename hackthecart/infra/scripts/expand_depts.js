const http = require("http");
const MEILI_KEY = "c299deec78c7b31d3d0db75b5aa25c5c";
function meili(method, path, body) {
  return new Promise((resolve) => {
    const req = http.request({hostname:"127.0.0.1",port:7700,path,method,headers:{"Authorization":"Bearer "+MEILI_KEY,"Content-Type":"application/json"}}, res => {let d="";res.on("data",c=>d+=c);res.on("end",()=>{try{resolve(JSON.parse(d))}catch{resolve(d)}});});
    if(body) req.write(typeof body==="string"?body:JSON.stringify(body));
    req.end();
  });
}

function reclassify(name) {
  const n = (name||"").toLowerCase();
  // Beauty/Personal Care
  if (/razor|shave|shaving|aftershave|bic razors|gillette|venus /.test(n)) return ["Health & Beauty", "Shaving"];
  if (/contact lens|eye drops|eye care|refresh |biotrue|opti-free/.test(n)) return ["Health & Beauty", "Eye Care"];
  if (/condom|trojan|lubricant|vagisil|feminine|tampon|pad |panty liner|always |kotex|playtex/.test(n)) return ["Health & Beauty", "Feminine Care"];
  if (/hair color|hair dye|just for men|clairol|revlon|cosmetic|makeup|mascara|foundation|lipstick|eyeliner|nail polish/.test(n)) return ["Health & Beauty", "Cosmetics"];
  if (/body lotion|body cream|hand cream|face wash|face cream|cleanser|toner|serum/.test(n)) return ["Health & Beauty", "Skin Care"];
  if (/cologne|perfume|fragrance|body spray/.test(n)) return ["Health & Beauty", "Fragrance"];
  if (/cotton swab|q-tip|cotton ball|cotton pad/.test(n)) return ["Health & Beauty", "Personal Care"];
  if (/soap|hand wash|sanitizer/.test(n)) return ["Health & Beauty", "Body Care"];
  // Health
  if (/heartburn|acid reflux|antacid|pepcid|prilosec|zantac/.test(n)) return ["Health", "Digestive"];
  if (/laxative|stool|fiber supplement|miralax|dulcolax/.test(n)) return ["Health", "Digestive"];
  if (/cough drop|throat lozenge|halls |ricola/.test(n)) return ["Health", "Cold & Flu"];
  if (/nasal spray|saline|sinus/.test(n)) return ["Health", "Cold & Flu"];
  if (/hydrocortisone|anti-itch|cortisone/.test(n)) return ["Health", "Skin Treatment"];
  if (/wart remover|compound w|anti-fungal|lotrimin/.test(n)) return ["Health", "Skin Treatment"];
  if (/sleep aid|unisom|zzzquil/.test(n)) return ["Health", "Sleep"];
  if (/pregnancy test|ovulation/.test(n)) return ["Health", "Family Planning"];
  if (/vicks|vaporub|vapor rub/.test(n)) return ["Health", "Cold & Flu"];
  if (/gaia herb|herbal supplement|phyto|echinacea|elderberry|turmeric supplement/.test(n)) return ["Health", "Herbal Supplements"];
  if (/lactaid.*caplet|lactase|digestive enzyme/.test(n)) return ["Health", "Digestive"];
  // Household
  if (/ironing|starch|wrinkle release|faultless/.test(n)) return ["Household", "Laundry"];
  if (/oven bag|baking cup|cupcake liner|muffin liner|reynolds|paperchef/.test(n)) return ["Household", "Baking Supplies"];
  if (/bug spray|insect|raid |ant |roach|mouse trap|pest/.test(n)) return ["Household", "Pest Control"];
  if (/light bulb|battery |batteries|tape |glue |adhesive/.test(n)) return ["Household", "Hardware"];
  if (/mrs\. meyer|method |seventh generation/.test(n)) return ["Household", "Cleaning"];
  // Pantry
  if (/mac & cheese|mac and cheese|macaroni and cheese|kraft.*mac|velveeta|shells & cheese/.test(n)) return ["Pantry", "Mac & Cheese"];
  if (/hamburger helper|betty crocker helper|tuna helper/.test(n)) return ["Pantry", "Boxed Meals"];
  if (/spam|canned chicken|canned meat|corned beef|vienna sausage/.test(n)) return ["Pantry", "Canned Meat"];
  if (/baked beans|bush.s.*beans|ranch style bean/.test(n)) return ["Pantry", "Beans & Legumes"];
  if (/tahini|sesame paste/.test(n)) return ["Pantry", "International"];
  if (/marinade|grill mates|mccormick|lawry|montreal/.test(n)) return ["Pantry", "Marinades & Rubs"];
  if (/stuffing|bread crumb|crouton|panko/.test(n)) return ["Pantry", "Bread Crumbs"];
  if (/gravy|au jus/.test(n)) return ["Pantry", "Gravy & Sauce Mix"];
  if (/pudding|jell-o|gelatin|knox/.test(n)) return ["Pantry", "Pudding & Gelatin"];
  if (/cocoa mix|hot chocolate|hot cocoa/.test(n)) return ["Pantry", "Hot Cocoa"];
  if (/dried fruit|raisins|dried cranberr|prunes|dried apricot/.test(n)) return ["Pantry", "Dried Fruit"];
  if (/navitas|superfood|chia seed|flax seed|hemp seed|spirulina/.test(n)) return ["Pantry", "Superfoods"];
  if (/de cecco|barilla|ronzoni/.test(n)) return ["Pantry", "Pasta"];
  if (/simple syrup|grenadine|cocktail mix|margarita mix/.test(n)) return ["Beverages", "Mixers"];
  if (/pickle|relish|olive |caper|pepperoncini|artichoke heart/.test(n)) return ["Condiments", "Pickles & Olives"];
  if (/worcestershire|steak sauce|a\.?1/.test(n)) return ["Condiments", "Steak Sauce"];
  if (/cream |nestle.*cream|evaporated milk|condensed milk|coconut cream/.test(n)) return ["Dairy & Eggs", "Cream & Creamers"];
  if (/cheese|kerrygold|manchego|gruyere|gouda|havarti|muenster/.test(n)) return ["Dairy & Eggs", "Cheese"];
  // Snacks
  if (/snack|crisps|veggie straw|pirate.s booty|skinny pop|smartfood|harvest snap/.test(n)) return ["Snacks", "Snacks"];
  if (/cookie|cookies|biscotti|wafer/.test(n)) return ["Snacks", "Cookies"];
  if (/candy|gummy|gummies|licorice|taffy|caramel|toffee|jelly bean/.test(n)) return ["Snacks", "Candy & Chocolate"];
  if (/fruit snack|gushers|welch|applesauce|fruit cup/.test(n)) return ["Snacks", "Fruit Snacks"];
  // Frozen
  if (/amy.s.*soup|amy.s.*organic|amy.s kitchen/.test(n)) return ["Frozen", "Frozen Meals"];
  if (/frozen/.test(n)) return ["Frozen", "Frozen Foods"];
  // Beverages
  if (/drink|beverage|refresher/.test(n) && !/dish|hand|fabric/.test(n)) return ["Beverages", "Beverages"];
  if (/crystal light|mio |drink mix|powder mix/.test(n)) return ["Beverages", "Drink Mixes"];
  // Breakfast
  if (/pancake syrup|waffle syrup|log cabin|aunt jemima/.test(n)) return ["Breakfast", "Pancakes & Waffles"];
  if (/pop.tart|toaster pastry|strudel/.test(n)) return ["Breakfast", "Breakfast Pastries"];
  // International
  if (/tortilla|taco |enchilada|chipotle|adobo|mole |jalape/.test(n)) return ["International", "Mexican"];
  if (/curry|tikka|masala|chutney|biryani/.test(n)) return ["International", "Indian"];
  if (/sushi|wasabi|miso|teriyaki|udon|soba|seaweed|nori|tofu|edamame/.test(n)) return ["International", "Asian"];
  if (/kimchi|gochujang|bulgogi/.test(n)) return ["International", "Korean"];
  if (/falafel|couscous|harissa|za.atar/.test(n)) return ["International", "Mediterranean"];
  if (/plantain|yuca|sofrito|sazon/.test(n)) return ["International", "Latin"];
  // Bread catch-all
  if (/bread|loaf |baguette/.test(n)) return ["Bakery", "Bread"];
  // Rice catch-all
  if (/rice |grain/.test(n) && !/rice cake|rice crisp|rice milk/.test(n)) return ["Pantry", "Rice & Grains"];
  // Sauce catch-all
  if (/sauce|dressing|marinade|glaze/.test(n)) return ["Condiments", "Sauces"];
  // Mix/seasoning catch-all
  if (/seasoning|spice|herb|rub /.test(n)) return ["Pantry", "Spices & Seasonings"];
  // Oil catch-all
  if (/oil /.test(n) && !/essential oil|baby oil|motor oil|hair oil/.test(n)) return ["Pantry", "Cooking Oils"];
  return null;
}

async function main() {
  let offset = 0, total = 0, reclassified = 0;
  const newDepts = {};
  while (true) {
    const resp = await meili("GET", "/indexes/products/documents?limit=1000&offset="+offset+"&fields=id,name,department");
    if (!resp.results || resp.results.length === 0) break;
    const updates = [];
    for (const d of resp.results) {
      if (d.department !== "General Grocery") continue;
      const result = reclassify(d.name);
      if (result) {
        const [dept, sub] = result;
        updates.push({ id: d.id, department: dept, category_path: dept + " > " + sub });
        newDepts[dept + " > " + sub] = (newDepts[dept + " > " + sub] || 0) + 1;
        reclassified++;
      }
    }
    if (updates.length > 0) await meili("PUT", "/indexes/products/documents", updates);
    total += resp.results.length;
    offset += 1000;
    if (total % 10000 === 0) console.log(total + " scanned, " + reclassified + " reclassified");
    if (resp.results.length < 1000) break;
  }
  console.log("\nReclassified:", reclassified);
  console.log("Remaining General Grocery:", (41677 - reclassified));
  Object.entries(newDepts).sort((a,b)=>b[1]-a[1]).slice(0,30).forEach(([s,c])=>console.log("  "+s+": "+c));
}
main();
