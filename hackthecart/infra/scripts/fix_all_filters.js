// Fix ALL filters: dietary tags, allergens, department normalization
// Runs on Hetzner server against Meilisearch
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
// DIETARY TAGS — detect from product name
// ============================================================
function getDietaryTags(name, ingredients) {
  const n = ((name||"") + " " + (ingredients||"")).toLowerCase();
  const tags = [];
  if (/\borganic\b/.test(n)) tags.push("organic");
  if (/gluten.?free/.test(n)) tags.push("gluten-free");
  if (/\bvegan\b/.test(n)) tags.push("vegan");
  if (/plant.?based/.test(n)) tags.push("plant-based");
  if (/sugar.?free|zero sugar|no sugar added/.test(n)) tags.push("sugar-free");
  if (/\bketo\b/.test(n)) tags.push("keto");
  if (/low.?sodium|no salt|unsalted/.test(n)) tags.push("low-sodium");
  if (/non.?gmo/.test(n)) tags.push("non-gmo");
  if (/dairy.?free|lactose.?free/.test(n)) tags.push("dairy-free");
  if (/whole.?grain|whole wheat|multigrain/.test(n)) tags.push("whole-grain");
  if (/\bkosher\b/.test(n)) tags.push("kosher");
  if (/\bhalal\b/.test(n)) tags.push("halal");
  if (/high protein|protein.?rich/.test(n)) tags.push("high-protein");
  if (/low.?fat|fat.?free|nonfat|non.?fat/.test(n)) tags.push("low-fat");
  if (/low.?calorie|lite\b|light\b/.test(n) && /food|drink|milk|yogurt|cheese|bread/.test(n)) tags.push("low-calorie");
  if (/no artificial|all natural|nothing artificial/.test(n)) tags.push("no-artificial");
  if (/fair trade/.test(n)) tags.push("fair-trade");
  if (/grass.?fed/.test(n)) tags.push("grass-fed");
  if (/cage.?free|free.?range|pasture.?raised/.test(n)) tags.push("cage-free");
  if (/heart healthy|heart.?smart/.test(n)) tags.push("heart-healthy");
  return [...new Set(tags)];
}

// ============================================================
// ALLERGENS — normalize from Kroger verbose format to FDA Big 9
// ============================================================
function normalizeAllergens(allergenList, name) {
  const text = ((allergenList||[]).join(" ") + " " + (name||"")).toLowerCase();
  const allergens = [];

  if (/milk|dairy|cream|cheese|butter|yogurt|whey|casein|lactose/.test(text)) allergens.push("milk");
  if (/egg|albumin|lysozyme/.test(text)) allergens.push("eggs");
  if (/wheat|flour|bread|gluten|semolina|spelt|barley|cereal/.test(text)) allergens.push("wheat");
  if (/\bpeanut/.test(text)) allergens.push("peanuts");
  if (/almond|cashew|walnut|pecan|pistachio|macadamia|hazelnut|brazil nut|tree.?nut|chestnut|coconut/.test(text)) allergens.push("tree-nuts");
  if (/\bsoy|soybean|tofu|edamame/.test(text)) allergens.push("soy");
  if (/salmon|tuna|cod\b|tilapia|halibut|bass\b|trout|anchov|sardine|\bfish/.test(text)) allergens.push("fish");
  if (/shrimp|crab|lobster|clam|mussel|oyster|scallop|crawfish|crustacean|shellfish/.test(text)) allergens.push("shellfish");
  if (/sesame|tahini/.test(text)) allergens.push("sesame");

  return [...new Set(allergens)];
}

async function main() {
  let offset = 0, updated = 0, total = 0;
  const tagCounts = {};
  const allergenCounts = {};

  while (true) {
    const resp = await meili("GET", "/indexes/products/documents?limit=1000&offset="+offset+"&fields=id,name,allergens,dietary_tags,ingredients");
    if (!resp.results || resp.results.length === 0) break;

    const updates = [];
    for (const d of resp.results) {
      const name = d.name || "";
      const ingredients = d.ingredients || "";
      const oldAllergens = d.allergens || [];

      // Compute new dietary tags
      const newTags = getDietaryTags(name, ingredients);

      // Normalize allergens
      const newAllergens = normalizeAllergens(oldAllergens, name);

      // Only update if changed
      const oldTags = d.dietary_tags || [];
      const tagsChanged = newTags.length !== oldTags.length || newTags.some(t => !oldTags.includes(t));
      const allergensChanged = JSON.stringify(newAllergens.sort()) !== JSON.stringify((oldAllergens||[]).sort());

      if (tagsChanged || allergensChanged) {
        updates.push({
          id: d.id,
          dietary_tags: newTags,
          allergens: newAllergens,
        });
        updated++;
      }

      // Count
      for (const t of newTags) tagCounts[t] = (tagCounts[t]||0)+1;
      for (const a of newAllergens) allergenCounts[a] = (allergenCounts[a]||0)+1;
    }

    if (updates.length > 0) await meili("PUT", "/indexes/products/documents", updates);
    total += resp.results.length;
    offset += 1000;
    if (total % 10000 === 0) console.log(total + " processed, " + updated + " updated");
    if (resp.results.length < 1000) break;
  }

  console.log("\n=== DIETARY TAGS ===");
  Object.entries(tagCounts).sort((a,b)=>b[1]-a[1]).forEach(([t,c])=>console.log("  "+t+": "+c));

  console.log("\n=== ALLERGENS (FDA Big 9) ===");
  Object.entries(allergenCounts).sort((a,b)=>b[1]-a[1]).forEach(([a,c])=>console.log("  "+a+": "+c));

  console.log("\nTotal:", total, "| Updated:", updated);
}
main();
