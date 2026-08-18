const http = require("http");
const MEILI_KEY = "c299deec78c7b31d3d0db75b5aa25c5c";
function meili(method, path, body) {
  return new Promise((resolve) => {
    const req = http.request({hostname:"127.0.0.1",port:7700,path,method,headers:{"Authorization":"Bearer "+MEILI_KEY,"Content-Type":"application/json"}}, res => {let d="";res.on("data",c=>d+=c);res.on("end",()=>{try{resolve(JSON.parse(d))}catch{resolve(d)}});});
    if(body) req.write(typeof body==="string"?body:JSON.stringify(body));
    req.end();
  });
}
async function main() {
  // Sync: department = category_path everywhere
  let offset = 0, synced = 0, total = 0;
  while (true) {
    const resp = await meili("GET", "/indexes/products/documents?limit=1000&offset="+offset+"&fields=id,department,category_path");
    if (!resp.results || resp.results.length === 0) break;
    const updates = [];
    for (const d of resp.results) {
      const cat = d.category_path || "";
      const dept = d.department || "";
      if (cat && cat.includes(" > ") && dept !== cat) {
        updates.push({ id: d.id, department: cat });
        synced++;
      } else if (dept && dept.includes(" > ") && cat !== dept) {
        updates.push({ id: d.id, category_path: dept });
        synced++;
      }
    }
    if (updates.length > 0) await meili("PUT", "/indexes/products/documents", updates);
    total += resp.results.length;
    offset += 1000;
    if (total % 20000 === 0) console.log(total + " checked, " + synced + " synced");
    if (resp.results.length < 1000) break;
  }

  // Final count
  const topDepts = {};
  offset = 0;
  while (true) {
    const resp = await meili("GET", "/indexes/products/documents?limit=1000&offset="+offset+"&fields=department");
    if (!resp.results || resp.results.length === 0) break;
    for (const d of resp.results) {
      const top = (d.department || "General Grocery").split(" > ")[0];
      topDepts[top] = (topDepts[top] || 0) + 1;
    }
    offset += 1000;
    if (resp.results.length < 1000) break;
  }

  console.log("\nSynced:", synced);
  console.log("\n=== UNIFIED DEPARTMENTS ===");
  Object.entries(topDepts).sort((a,b)=>b[1]-a[1]).forEach(([d,c])=>console.log("  "+d+": "+c));
  console.log("\nTotal:", Object.values(topDepts).reduce((a,b)=>a+b,0));
}
main();
