// FINAL unified department normalization
// Maps ALL department names to one clean system
const http = require("http");
const MEILI_KEY = "c299deec78c7b31d3d0db75b5aa25c5c";
function meili(method, path, body) {
  return new Promise((resolve) => {
    const req = http.request({hostname:"127.0.0.1",port:7700,path,method,headers:{"Authorization":"Bearer "+MEILI_KEY,"Content-Type":"application/json"}}, res => {let d="";res.on("data",c=>d+=c);res.on("end",()=>{try{resolve(JSON.parse(d))}catch{resolve(d)}});});
    if(body) req.write(typeof body==="string"?body:JSON.stringify(body));
    req.end();
  });
}

// Normalize map: old dept → new unified dept
const NORMALIZE = {
  "produce":             "Produce",
  "Produce":             "Produce",
  "Produce > Fresh Fruits": "Produce",
  "Produce > Fresh Vegetables": "Produce",
  "Produce > Fresh Herbs": "Produce",
  "Produce > Prepared Salads": "Produce",
  "Produce > Fresh Produce": "Produce",
  "Dairy":               "Dairy & Eggs",
  "Dairy & Eggs":        "Dairy & Eggs",
  "dairy":               "Dairy & Eggs",
  "Meat & Seafood":      "Meat & Seafood",
  "Deli":                "Deli",
  "Bakery":              "Bakery",
  "Pantry":              "Pantry",
  "Pasta, Sauces, Grain":"Pantry",
  "Canned & Packaged":   "Pantry",
  "Baking Goods":        "Pantry",
  "Breakfast":           "Breakfast",
  "Snacks":              "Snacks",
  "Candy":               "Snacks",
  "Frozen":              "Frozen",
  "Beverages":           "Beverages",
  "Beer, Wine & Spirits":"Beer, Wine & Spirits",
  "Adult Beverage":      "Beer, Wine & Spirits",
  "Condiments":          "Condiments",
  "Condiment & Sauces":  "Condiments",
  "Household":           "Household",
  "Cleaning Products":   "Household",
  "Kitchen":             "Household",
  "Health & Beauty":     "Health & Beauty",
  "Health":              "Health & Beauty",
  "Beauty":              "Health & Beauty",
  "Personal Care":       "Health & Beauty",
  "Pet":                 "Pet",
  "Pet Care":            "Pet",
  "Baby":                "Baby",
  "International":       "International",
  "Natural & Organic":   "Natural & Organic",
  "General Grocery":     "General Grocery",
  "grocery":             "General Grocery",
};

async function main() {
  let offset = 0, normalized = 0, total = 0;
  const finalDepts = {};

  while (true) {
    const resp = await meili("GET", "/indexes/products/documents?limit=1000&offset="+offset+"&fields=id,department,category_path");
    if (!resp.results || resp.results.length === 0) break;

    const updates = [];
    for (const d of resp.results) {
      const oldDept = d.department || d.category_path || "General Grocery";
      // Get top-level from "Dept > Sub" format
      const topOld = oldDept.split(" > ")[0].trim();
      const newDept = NORMALIZE[topOld] || NORMALIZE[oldDept] || "General Grocery";

      // Build subcategory from old category_path if available
      const oldCat = d.category_path || oldDept;
      const oldSub = oldCat.includes(" > ") ? oldCat.split(" > ").slice(1).join(" > ") : "";
      const fullPath = oldSub ? newDept + " > " + oldSub : newDept;

      if (d.department !== newDept || d.category_path !== fullPath) {
        updates.push({ id: d.id, department: newDept, category_path: fullPath });
        normalized++;
      }

      finalDepts[newDept] = (finalDepts[newDept] || 0) + 1;
    }

    if (updates.length > 0) await meili("PUT", "/indexes/products/documents", updates);
    total += resp.results.length;
    offset += 1000;
    if (total % 20000 === 0) console.log(total + " processed, " + normalized + " normalized");
    if (resp.results.length < 1000) break;
  }

  console.log("\n=== FINAL UNIFIED DEPARTMENTS ===");
  console.log("Normalized:", normalized, "/ Total:", total);
  Object.entries(finalDepts).sort((a,b)=>b[1]-a[1]).forEach(([d,c])=>console.log("  "+d+": "+c));
}
main();
