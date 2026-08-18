// Staple Score v2 — Smart grocery product ranking
// Anti-words prevent wrong matches, boost-words confirm correct ones
const MEILI_URL = "http://127.0.0.1:7700";
const MEILI_KEY = "c299deec78c7b31d3d0db75b5aa25c5c";

const STAPLES = {
  milk:     { depts:["dairy","Dairy & Eggs"], anti:["chocolate","duds","bar","bone","bath","thistle","weed","shake","protein","cookie","crunchie"], boost:["whole","2%","1%","skim","gallon","half","fat","lactose","organic","vitamin","reduced"] },
  eggs:     { depts:["dairy","Dairy & Eggs"], anti:["beater","noodle","roll","nog","wash","plant","chair","crate","salad","mcmuffin","sandwich","burrito"], boost:["large","dozen","cage","free range","grade a","brown","white","organic","farm","fresh"] },
  butter:   { depts:["dairy","Dairy & Eggs"], anti:["lettuce","wine","sauvignon","peanut","almond","finger","cup","scotch","bean","pecan","crunch","cookie","bread","nutter","body"], boost:["salted","unsalted","stick","whipped","european","grass","kerrygold","challenge","land o","sweet cream"] },
  bread:    { depts:["bakery","Bakery & Bread","Bakery"], anti:["wine","crumb","pudding","butter","stick","pan","maker","knife","box","basket","plate"], boost:["sliced","white","wheat","whole","loaf","sourdough","rye","sandwich","wonder","sara lee","natures own","pepperidge","arnold"] },
  flour:    { depts:["pantry","Pantry","Grocery","Baking"], anti:["tortilla","noodle","stick","pancit","sack","corn"], boost:["all purpose","self rising","whole wheat","unbleached","bread flour","cake flour","king arthur","gold medal","pillsbury","bob","ap","bleached"] },
  sugar:    { depts:["pantry","Pantry","Grocery","Baking"], anti:["zero","free","substitute","snap","drink","energy","water","soda","gum","cookie","cereal","candy","ghost"], boost:["granulated","brown","powdered","confectioner","cane","domino","c&h","imperial","pure","white","bag","lb"] },
  salt:     { depts:["pantry","Pantry","condiments","Grocery"], anti:["free","lick","water","lamp","caramel","vinegar","alternative","substitute","away","body","bath","scrub","spray"], boost:["table","iodized","sea","kosher","morton","himalayan","celtic","fine","coarse","rock"] },
  rice:     { depts:["pantry","Pantry","Grocery","grains"], anti:["roni","krispies","cake","treat","noodle","paper","vinegar","wine","milk","pudding","flour","cereal","crispy","syrup"], boost:["white","brown","long grain","jasmine","basmati","instant","minute","uncle","calrose","wild","enriched","bag","lb"] },
  pasta:    { depts:["pantry","Pantry","Grocery","grains"], anti:["roni","sauce","salad","bake","night"], boost:["spaghetti","penne","rigatoni","rotini","fusilli","elbow","macaroni","linguine","fettuccine","barilla","ronzoni","angel hair","dry","box","oz","lb"] },
  cheese:   { depts:["dairy","Dairy & Eggs","Dairy","Deli","deli"], anti:["crouton","cake","cloth","steak","burger","ball","puff","straw","whiz","nip","flavor","cracker"], boost:["shredded","sliced","block","cheddar","mozzarella","swiss","provolone","american","colby","pepper jack","parmesan","cream cheese","cottage","kraft","sargento","tillamook"] },
  chicken:  { depts:["meat","Meat & Seafood","Grocery"], anti:["of the sea","noodle","soup","broth","stock","gizzard","liver","heart","feet","alfredo","pot pie","fried rice","salad","flavor","bouillon","ramen","nugget","tender","strip","wing","finger","kiev"], boost:["breast","thigh","drumstick","whole","boneless","skinless","organic","free range","fresh","raw","lb","per pound","split","quarter"] },
  beef:     { depts:["meat","Meat & Seafood","Grocery"], anti:["jerky","broth","stock","stew","ravioli","burrito","taco","flavor","bouillon","ramen"], boost:["ground","chuck","sirloin","ribeye","steak","roast","stew meat","lean","80","85","90","fresh","raw","lb","per pound","angus"] },
  onion:    { depts:["produce","Produce","Grocery"], anti:["ring","soup","dip","bagel","powder","salt","flake","chip","blossom","french","string","crunch"], boost:["yellow","white","red","sweet","vidalia","green","fresh","whole","organic","lb","each","bunch","medium","large"] },
  garlic:   { depts:["produce","Produce","Grocery","pantry","condiments"], anti:["bread","toast","knot","powder","salt","sauce","spread","crouton","seasoning","fries"], boost:["fresh","whole","head","bulb","clove","minced","peeled","organic","elephant","jar","chopped"] },
  tomato:   { depts:["produce","Produce","Grocery"], anti:["sauce","paste","soup","ketchup","salsa","juice","diced","stewed","sun dried","puree","can"], boost:["fresh","vine","roma","cherry","grape","beefsteak","heirloom","organic","on the vine","cluster","hothouse","lb","each","hot house"] },
  banana:   { depts:["produce","Produce","Grocery"], anti:["chip","pepper","pudding","bread","boat","split","foster","republic","leaf","cream","nut","flavored","dried"], boost:["fresh","organic","ripe","yellow","bunch","plantain","lb","each","single"] },
  avocado:  { depts:["produce","Produce","Grocery"], anti:["oil","spray","toast","dip","mask","ranch","dressing","sauce","spread","chip","hummus","guac"], boost:["fresh","hass","organic","ripe","large","small","medium","bag","each","lb","ready"] },
  coffee:   { depts:["beverages","Beverages","Grocery","coffee","Coffee"], anti:["mate","creamer","table","filter","mug","maker","machine","weather","shirt","sweatshirt","cup","sleeve","book","syrup","liqueur","candy","ice cream","cake","yogurt"], boost:["ground","whole bean","roast","medium","dark","light","folgers","maxwell","starbucks","dunkin","keurig","pod","k-cup","arabica","colombian","french roast","espresso","decaf","organic","instant","cafe","peet","oz","bag","can"] },
  water:    { depts:["beverages","Beverages","Grocery"], anti:["cracker","melon","color","proof","bottle cap","gun","fall","slide","hose","heater","filter","purifier","softener","sport","park","table","flosser","resistant","tight","balloon"], boost:["spring","purified","distilled","drinking","mineral","sparkling","gallon","pack","dasani","aquafina","poland","fiji","evian","essentia","smart","arrowhead","ozarka","deer park","nestle pure","crystal geyser","case","bottle"] },
  soda:     { depts:["beverages","Beverages","Grocery"], anti:["baking","bread","ash","stream","boot","shoe","jerk","fountain","maker","machine","can cooler","blaster","bottle"], boost:["cola","pepsi","coke","sprite","fanta","mountain dew","dr pepper","7up","crush","ginger ale","root beer","diet","zero","cherry","pack","liter","can","oz","bottle"] },
  bacon:    { depts:["meat","Meat & Seafood","Grocery"], anti:["bit","grease","flavored","seasoning","wrapped","ranch","burger","mac","salad","jerky","crumble","topping","cheddar"], boost:["thick","sliced","cut","hickory","smoked","applewood","center","regular","turkey","oscar","hormel","wright","fresh","uncured","nitrate","lb","package","strip","oz"] },
  yogurt:   { depts:["dairy","Dairy & Eggs","Dairy"], anti:["container","covered","raisin","pretzel","chip","bark","dip","parfait","snack","tube","bar","holder","spoon","cup holder"], boost:["greek","plain","vanilla","strawberry","blueberry","chobani","fage","oikos","yoplait","dannon","siggi","stonyfield","noosa","whole milk","nonfat","low fat","organic","cup","oz"] },
  cereal:   { depts:["breakfast","Breakfast & Cereal","Grocery","Breakfast"], anti:["bar","bowl","container","dispenser","killer","book","holder","spoon"], boost:["cheerios","frosted","flakes","loops","krispies","chex","raisin","bran","granola","oat","corn","puffs","crunch","kellogg","general mills","post","quaker","lucky","cinnamon","honey","fruit","cocoa","captain","life","special","family","box","oz"] },
  tortilla: { depts:["bakery","Bakery & Bread","Grocery","Bakery"], anti:["chip","soup","warmer","press","maker","bowl","strip","casserole","kit","crusted","pizza"], boost:["flour","corn","soft","mission","guerrero","la banderita","old el paso","small","medium","large","burrito","fajita","taco","whole wheat","street","pack","ct","count","wrap"] },
  honey:    { depts:["pantry","Pantry","condiments","Grocery"], anti:["nut","mustard","butter","ham","wheat","crisp","smack","bunches","graham","bun","glaze","roasted","bbq","sriracha","comb","badger","bee","bear shaped","dijon"], boost:["raw","pure","organic","clover","wildflower","manuka","local","bear","squeeze","bottle","oz","lb","100%","natural"] },
  shrimp:   { depts:["meat","Meat & Seafood","Grocery","seafood"], anti:["chip","cracker","ramen","flavor","sauce","cocktail","tempura","scampi","linguine","pasta","alfredo","fried rice"], boost:["raw","cooked","peeled","deveined","tail","frozen","fresh","jumbo","large","medium","small","wild","farm","count","lb","bag","ring","ez peel"] },
  salmon:   { depts:["meat","Meat & Seafood","Grocery","seafood"], anti:["cake","burger","jerky","dip","spread","croquette","flavor","pouches"], boost:["fillet","filet","fresh","frozen","atlantic","wild","sockeye","king","coho","smoked","skin","skinless","boneless","portion","steak","lb","oz","farm raised","alaskan"] },
};

async function meili(method, path, body) {
  const r = await fetch(MEILI_URL + path, {
    method,
    headers: {"Authorization":"Bearer "+MEILI_KEY,"Content-Type":"application/json"},
    body: body ? JSON.stringify(body) : undefined,
  });
  return r.json();
}

async function getAllDocs() {
  const docs = [];
  let offset = 0;
  while (true) {
    const r = await meili("GET", `/indexes/products/documents?limit=1000&offset=${offset}&fields=id,name,department,category_path,brand,dietary_tags`);
    if (!r.results || r.results.length === 0) break;
    docs.push(...r.results);
    offset += r.results.length;
    if (r.results.length < 1000) break;
    if (offset % 20000 === 0) process.stdout.write(`  ${offset} docs...\r`);
  }
  return docs;
}

function computeStapleScore(doc) {
  const name = (doc.name || "").toLowerCase();
  const dept = (doc.department || doc.category_path || "").toLowerCase();
  const wordCount = name.split(/[\s,\-]+/).filter(w => w.length > 0).length;
  let best = 0;

  for (const [staple, cfg] of Object.entries(STAPLES)) {
    if (!name.includes(staple)) continue;
    const deptMatch = cfg.depts.some(d => dept.includes(d.toLowerCase()));
    const hasAnti = cfg.anti.some(a => name.includes(a));
    const boostCount = cfg.boost.filter(b => name.includes(b)).length;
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

console.log("Fetching all documents...");
const allDocs = await getAllDocs();
console.log(`\nTotal: ${allDocs.length}`);

console.log("Computing staple_score v2...");
const updates = allDocs.map(doc => ({
  id: doc.id, name: doc.name || "", department: doc.department || "",
  category_path: doc.category_path || "", brand: doc.brand || "",
  dietary_tags: doc.dietary_tags || [], staple_score: computeStapleScore(doc),
}));

const boosted = updates.filter(u => u.staple_score > 0).length;
const top = updates.filter(u => u.staple_score >= 2000).length;
console.log(`Boosted: ${boosted} | Top tier (2000+): ${top}`);

for (let i = 0; i < updates.length; i += 10000) {
  const batch = updates.slice(i, i + 10000);
  const result = await meili("POST", "/indexes/products/documents", batch);
  console.log(`  Batch ${Math.floor(i/10000)}: task ${result.taskUid}`);
}
console.log("All batches submitted! Waiting 120s...");
await new Promise(r => setTimeout(r, 120000));

console.log("\n=== SEARCH QUALITY TEST ===");
const tests = ["milk","eggs","butter","bread","flour","sugar","salt","rice","pasta","cheese",
  "chicken","beef","onion","garlic","tomato","banana","avocado","coffee","water","soda",
  "bacon","yogurt","cereal","tortillas","honey","shrimp","salmon","ketchup","salsa","mustard",
  "mayo","leche","huevos","cherios","brocoli"];
let pass = 0, fail = 0;
for (const term of tests) {
  const r = await meili("POST", "/indexes/products/search", {q:term,limit:1,attributesToRetrieve:["name","department","staple_score"]});
  const hit = r.hits?.[0];
  const n = (hit?.name||"").substring(0,55);
  const d = hit?.department||"";
  const s = hit?.staple_score||0;
  const ok = s >= 800 ? "PASS" : "FAIL";
  if (s >= 800) pass++; else fail++;
  console.log(`  ${ok} ${term.padEnd(12)} → ${n.padEnd(57)} [${d}] s:${s}`);
}
console.log(`\nScore: ${pass}/${tests.length} PASS, ${fail}/${tests.length} FAIL`);
