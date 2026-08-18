// Align Meilisearch departments to match the browse page category names exactly
// Browse page uses: Dairy & Eggs, Meat & Seafood, Produce, Bakery, Pantry,
// Snacks, Beverages, Frozen, Household, Baby & Pet, Condiments, Breakfast, International
const http = require("http");
const MEILI_KEY = "c299deec78c7b31d3d0db75b5aa25c5c";
function meili(method, path, body) {
  return new Promise((resolve) => {
    const req = http.request({hostname:"127.0.0.1",port:7700,path,method,headers:{"Authorization":"Bearer "+MEILI_KEY,"Content-Type":"application/json"}}, res => {let d="";res.on("data",c=>d+=c);res.on("end",()=>{try{resolve(JSON.parse(d))}catch{resolve(d)}});});
    if(body) req.write(typeof body==="string"?body:JSON.stringify(body));
    req.end();
  });
}

// Map current department names → browse page names
const DEPT_MAP = {
  "Dairy & Eggs": "Dairy & Eggs",
  "Meat & Seafood": "Meat & Seafood",
  "Produce": "Produce",
  "Bakery": "Bakery",
  "Pantry": "Pantry",
  "Snacks": "Snacks",
  "Beverages": "Beverages",
  "Frozen": "Frozen",
  "Household": "Household",
  "Baby": "Baby & Pet",
  "Pet": "Baby & Pet",
  "Baby & Pet": "Baby & Pet",
  "Condiments": "Condiments",
  "Breakfast": "Breakfast",
  "International": "International",
  "Health & Beauty": "Health & Beauty",
  "Health": "Health & Beauty",
  "Beer, Wine & Spirits": "Beer, Wine & Spirits",
  "Deli": "Deli",
  "Natural & Organic": "Pantry",
  "General Grocery": "Pantry",
};

async function main() {
  let offset = 0, updated = 0, total = 0;
  const finalDepts = {};

  while (true) {
    const resp = await meili("GET", "/indexes/products/documents?limit=1000&offset="+offset+"&fields=id,department,category_path");
    if (!resp.results || resp.results.length === 0) break;

    const updates = [];
    for (const d of resp.results) {
      const oldDept = d.department || "General Grocery";
      const newDept = DEPT_MAP[oldDept] || "Pantry";

      // Update category_path to use new dept name
      const oldCat = d.category_path || "";
      const oldSub = oldCat.includes(" > ") ? oldCat.split(" > ").slice(1).join(" > ") : "";
      const newCatPath = oldSub ? newDept + " > " + oldSub : newDept;

      if (oldDept !== newDept) {
        updates.push({ id: d.id, department: newDept, category_path: newCatPath });
        updated++;
      }
      finalDepts[newDept] = (finalDepts[newDept]||0)+1;
    }

    if (updates.length > 0) await meili("PUT", "/indexes/products/documents", updates);
    total += resp.results.length;
    offset += 1000;
    if (total % 20000 === 0) console.log(total + " processed, " + updated + " updated");
    if (resp.results.length < 1000) break;
  }

  console.log("\n=== FINAL ALIGNED DEPARTMENTS ===");
  Object.entries(finalDepts).sort((a,b)=>b[1]-a[1]).forEach(([d,c])=>console.log("  "+d+": "+c));
  console.log("\nTotal:", total, "| Updated:", updated);
  console.log("Departments:", Object.keys(finalDepts).length);
}
main();
