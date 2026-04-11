// H-E-B scraper using a SINGLE Chrome tab (navigates sequentially)
// This avoids bot detection from opening multiple tabs
const WebSocket = require("ws");
const http = require("http");
const fs = require("fs");

const PORT = 9222;

const CATS = ["milk","eggs","bread","chicken breast","ground beef","rice","pasta",
  "cheese","yogurt","butter","orange juice","coffee","chips","cereal",
  "banana","avocado","broccoli","carrots","onion","garlic","bacon",
  "salmon","tortillas","peanut butter","ice cream","frozen pizza",
  "ketchup","olive oil","shrimp","cream cheese","honey","flour",
  "mustard","mayonnaise","hot sauce","black beans","chicken broth",
  "strawberries","potatoes","spinach","lettuce","celery",
  "turkey deli","rotisserie chicken","frozen vegetables",
  "bagels","hamburger buns","almond milk","oat milk","soy sauce",
  "trail mix","hummus","crackers","cookies","ranch dressing"];

async function fetchJ(url) {
  return new Promise((r, j) => {
    http.get(url, res => {
      let d = ""; res.on("data", c => d += c);
      res.on("end", () => { try { r(JSON.parse(d)); } catch(e) { r(null); } });
    }).on("error", j);
  });
}

async function main() {
  // Find the existing tab (the one Chrome opened with)
  const tabs = await fetchJ(`http://127.0.0.1:${PORT}/json`);
  if (!tabs || tabs.length === 0) {
    console.log("No Chrome tabs found. Make sure Chrome is running with --remote-debugging-port=9222");
    return;
  }

  const tab = tabs[0]; // Use first tab
  console.log("Using tab:", tab.url?.substring(0, 60));

  const ws = new WebSocket(tab.webSocketDebuggerUrl);
  await new Promise((r, j) => { ws.on("open", r); ws.on("error", j); });

  let id = 1;
  function send(method, params = {}) {
    return new Promise(resolve => {
      const mid = id++;
      ws.send(JSON.stringify({ id: mid, method, params }));
      const handler = d => {
        const msg = JSON.parse(d.toString());
        if (msg.id === mid) { ws.removeListener("message", handler); resolve(msg.result); }
      };
      ws.on("message", handler);
      setTimeout(() => resolve(null), 15000);
    });
  }

  // Enable Page domain for navigation
  await send("Page.enable");

  const allProducts = [];
  const seen = new Set();

  for (let i = 0; i < CATS.length; i++) {
    const cat = CATS[i];
    process.stdout.write(`[${i + 1}/${CATS.length}] ${cat}...`);

    // Navigate to search
    await send("Page.navigate", { url: `https://www.heb.com/search?q=${encodeURIComponent(cat)}` });

    // Wait for page load
    await new Promise(r => setTimeout(r, 6000));

    // Scroll down to load more products
    await send("Runtime.evaluate", { expression: "window.scrollTo(0, 3000)" });
    await new Promise(r => setTimeout(r, 2000));
    await send("Runtime.evaluate", { expression: "window.scrollTo(0, 6000)" });
    await new Promise(r => setTimeout(r, 2000));

    // Extract products
    const result = await send("Runtime.evaluate", {
      expression: `JSON.stringify((() => {
        const products = [];
        const seen = new Set();
        const links = document.querySelectorAll('a[href*="product-detail"]');
        for (const link of links) {
          const href = link.getAttribute('href');
          if (!href || seen.has(href)) continue;
          seen.add(href);
          const card = link.closest('[class*="product"], [class*="Product"], div') || link.parentElement;
          const nameEl = card.querySelector('[class*="title"], [class*="name"], h3, h2') || link;
          let name = nameEl.textContent.trim();
          name = name.replace(/SNAP EBT/g, '').replace(/In \\w.*/g, '').trim();
          if (name.length < 4 || name.includes('Category') || name.includes('Skip')) continue;
          const img = card.querySelector('img[src*="heb.com"], img[src*="HEBGrocery"]');
          let imageUrl = img ? img.src : '';
          if (imageUrl.includes('hei=')) imageUrl = imageUrl.replace(/hei=\\d+/, 'hei=600').replace(/wid=\\d+/, 'wid=600');
          const priceEl = card.querySelector('[class*="price"]');
          let price = '';
          if (priceEl) { const m = priceEl.textContent.match(/\\$([\\d.]+)/); if (m) price = m[0]; }
          let size = '';
          const sizeMatch = name.match(/,\\s*([\\d.]+\\s*(?:oz|fl oz|lb|gal|ct|pk|qt|ml|L|kg|g)\\b.*?)$/i);
          if (sizeMatch) { size = sizeMatch[1].trim(); name = name.substring(0, name.indexOf(sizeMatch[0])).trim(); }
          const snap = card.textContent.includes('SNAP') || card.textContent.includes('EBT');
          products.push({ name, price, size, image: imageUrl.split('?')[0], url: 'https://www.heb.com' + href, snap });
        }
        return products;
      })())`,
      returnByValue: true,
    });

    let products = [];
    if (result?.result?.value) {
      try { products = JSON.parse(result.result.value); } catch(e) {}
    }

    let newCount = 0;
    for (const p of products) {
      const key = p.url || p.name;
      if (!seen.has(key)) {
        seen.add(key);
        allProducts.push({ ...p, category: cat });
        newCount++;
      }
    }

    console.log(` ${products.length} found, ${newCount} new (total: ${allProducts.length})`);
    await new Promise(r => setTimeout(r, 2000)); // rate limit
  }

  // Save
  fs.writeFileSync("e:/Nixe/heb_products.json", JSON.stringify({
    store: "heb",
    store_name: "H-E-B",
    scraped_at: new Date().toISOString(),
    total: allProducts.length,
    with_images: allProducts.filter(p => p.image).length,
    with_prices: allProducts.filter(p => p.price).length,
    products: allProducts,
  }, null, 2));

  console.log(`\nDone! ${allProducts.length} H-E-B products saved`);
  console.log(`  With images: ${allProducts.filter(p => p.image).length}`);
  console.log(`  With prices: ${allProducts.filter(p => p.price).length}`);
  console.log(`  Categories scraped: ${CATS.length}`);

  ws.close();
}

main().catch(e => { console.error("FATAL:", e.message); process.exit(1); });
