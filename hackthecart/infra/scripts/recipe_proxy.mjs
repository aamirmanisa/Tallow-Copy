// Recipe-to-Basket Meilisearch Proxy
// Runs on the server as a lightweight Node.js service
// Handles POST /recipe-to-basket by searching Meilisearch for real products
// Replaces the broken Postgres synonym-based matching

import http from 'http';

const MEILI_URL = 'http://127.0.0.1:7700';
const MEILI_KEY = 'c299deec78c7b31d3d0db75b5aa25c5c';
const PORT = 8082;

// Container/measurement words to strip from ingredient names
const CONTAINER_WORDS = new Set([
  'jar','can','bottle','bag','box','loaf','head','bunch','stick',
  'packet','package','pkg','carton','container','jug','tub','pouch'
]);

// Staple ingredient → better search term mapping
const STAPLE_SEARCH = {
  'milk': 'whole milk gallon',
  'butter': 'salted butter sticks',
  'flour': 'all purpose flour',
  'sugar': 'granulated sugar',
  'salt': 'table salt',
  'eggs': 'large eggs dozen',
  'oil': 'vegetable oil',
  'olive oil': 'extra virgin olive oil',
  'rice': 'long grain white rice',
  'pasta': 'dry spaghetti pasta',
  'bread': 'white bread sliced',
  'cheese': 'shredded cheddar cheese',
  'sour cream': 'daisy sour cream',
  'cream cheese': 'philadelphia cream cheese',
  'onion': 'yellow onion fresh',
  'garlic': 'fresh garlic',
  'tomato': 'fresh tomatoes',
  'corn': 'canned corn',
  'beans': 'pinto beans canned',
  'chicken breast': 'boneless skinless chicken breast',
  'ground beef': 'ground beef 80 lean',
  'bacon': 'thick cut bacon',
  'sausage': 'breakfast sausage',
  'lettuce': 'iceberg lettuce head',
  'tortillas': 'flour tortillas',
  'salsa': 'medium salsa jar',
  'taco seasoning': 'taco seasoning mix packet',
  'chicken broth': 'chicken broth carton',
  'tomato sauce': 'tomato sauce can',
  'vanilla extract': 'pure vanilla extract',
  'baking powder': 'baking powder',
  'baking soda': 'baking soda',
};

// Parse ingredients from text
function parseIngredients(text) {
  const units = new Set(['cup','cups','tbsp','tsp','oz','lb','lbs','can','cans','clove','cloves',
    'bunch','head','stick','sticks','package','pkg','slice','slices','pinch','dash',
    'tablespoon','tablespoons','teaspoon','teaspoons','ounce','ounces','pound','pounds',
    'gram','grams','g','gallon','gallons','quart','pint','ml','liter']);

  return text.split('\n').filter(l => l.trim()).map(line => {
    const raw = line.trim();
    const tokens = raw.split(/\s+/);
    let qty = 1, unit = '', skip = 0;

    // Parse quantity
    for (const t of tokens) {
      if (/^\d+\.?\d*$/.test(t)) { qty = parseFloat(t); skip++; }
      else if (/^\d+\/\d+$/.test(t)) { const [n,d] = t.split('/'); qty = parseInt(n)/parseInt(d); skip++; }
      else break;
    }
    // Parse unit
    if (skip < tokens.length && units.has(tokens[skip].toLowerCase().replace(/\.$/, ''))) {
      unit = tokens[skip].toLowerCase().replace(/\.$/, '');
      skip++;
    }
    const name = tokens.slice(skip).join(' ').replace(/,.*/, '').trim();
    return { raw_text: raw, qty, unit, name };
  });
}

// Search Meilisearch for a product
async function searchMeili(query) {
  const resp = await fetch(`${MEILI_URL}/indexes/products/search`, {
    method: 'POST',
    headers: { 'Authorization': `Bearer ${MEILI_KEY}`, 'Content-Type': 'application/json' },
    body: JSON.stringify({
      q: query,
      limit: 5,
      filter: 'department != "Electronics" AND department != "Clothing & Shoes" AND department != "Toys & Games" AND department != "Sports & Outdoors" AND department != "Office & School" AND department != "Books & Entertainment" AND department != "Party & Seasonal"',
      attributesToRetrieve: ['equivalence_group_id','name','store_breakdown','min_price_cents','department']
    }),
  });
  if (!resp.ok) return [];
  const data = await resp.json();
  return data.hits || [];
}

// Main recipe handler
async function handleRecipe(body) {
  const req = JSON.parse(body);
  let ingredientText = req.ingredients_text || '';
  let title = 'My Recipe';

  // URL parsing (basic — fetch and extract)
  if (req.url) {
    try {
      const url = req.url.startsWith('http') ? req.url : 'https://' + req.url;
      const resp = await fetch(url, { headers: { 'User-Agent': 'Mozilla/5.0' }, signal: AbortSignal.timeout(10000) });
      const html = await resp.text();
      // Try JSON-LD
      const ldMatch = html.match(/<script[^>]*type="application\/ld\+json"[^>]*>([\s\S]*?)<\/script>/i);
      if (ldMatch) {
        try {
          let ld = JSON.parse(ldMatch[1]);
          if (Array.isArray(ld)) ld = ld.find(x => x['@type'] === 'Recipe') || ld[0];
          if (ld['@graph']) ld = ld['@graph'].find(x => x['@type'] === 'Recipe') || ld;
          if (ld.recipeIngredient) {
            ingredientText = ld.recipeIngredient.join('\n');
            title = ld.name || title;
          }
        } catch {}
      }
      // Fallback: look for ingredient list in HTML
      if (!ingredientText) {
        const liMatch = html.match(/ingredient/i);
        if (liMatch) {
          const after = html.substring(liMatch.index);
          const lis = [...after.matchAll(/<li[^>]*>(.*?)<\/li>/gi)].map(m => m[1].replace(/<[^>]*>/g, '').trim()).filter(l => l.length > 2 && l.length < 200);
          if (lis.length >= 2) ingredientText = lis.join('\n');
        }
      }
    } catch (e) {
      return { error: 'Could not fetch recipe URL: ' + e.message };
    }
  }

  if (!ingredientText.trim()) {
    return { error: 'No ingredients found. Try pasting ingredients manually.' };
  }

  const parsed = parseIngredients(ingredientText);
  const multiplier = req.servings_multiplier || 1;

  // Search Meilisearch for each ingredient → build per-store baskets
  const storeBaskets = {}; // store_id → { name, items[], total }
  const resolved = [];

  for (const ing of parsed) {
    if (!ing.name) { resolved.push({ raw_text: ing.raw_text, qty: ing.qty * multiplier, unit: ing.unit, price_cents: null }); continue; }

    // Strip container words from ingredient name ("jar salsa" → "salsa")
    let cleanName = ing.name.split(/\s+/).filter(w => !CONTAINER_WORDS.has(w.toLowerCase())).join(' ').trim() || ing.name;

    // Use staple lookup table for better search terms
    const stapleKey = cleanName.toLowerCase();
    const searchTerm = STAPLE_SEARCH[stapleKey] || cleanName;

    const hits = await searchMeili(searchTerm);

    // Find best match per store
    const bestPerStore = {};
    for (const hit of hits) {
      // Skip non-food departments (electronics, clothing, etc.)
      const dept = (hit.department || '').toLowerCase();
      if (['electronics','clothing & shoes','toys & games','sports & outdoors','office & school','books & entertainment','party & seasonal'].includes(dept)) continue;

      const breakdown = hit.store_breakdown || [];
      for (const sb of breakdown) {
        const sid = sb.store_id;
        const price = sb.price_cents;
        if (!sid || !price || price <= 0) continue;
        if (!bestPerStore[sid] || price < bestPerStore[sid].price) {
          bestPerStore[sid] = { id: hit.equivalence_group_id, name: hit.name, price, store_name: sb.store_name || sid };
        }
      }
    }

    // Backfill ingredient with cheapest match
    const cheapest = Object.values(bestPerStore).sort((a,b) => a.price - b.price)[0];
    resolved.push({
      raw_text: ing.raw_text,
      equivalence_group_id: cheapest?.id || null,
      canonical_name: cheapest?.name || null,
      qty: ing.qty * multiplier,
      unit: ing.unit,
      price_cents: cheapest ? cheapest.price : null,
    });

    // Add to each store's basket
    for (const [sid, match] of Object.entries(bestPerStore)) {
      if (!storeBaskets[sid]) storeBaskets[sid] = { store_name: match.store_name, items: [], total: 0 };
      const scaledPrice = Math.round(match.price * ing.qty * multiplier);
      storeBaskets[sid].items.push({ equivalence_group_id: match.id, name: match.name, price_cents: scaledPrice, qty: ing.qty * multiplier });
      storeBaskets[sid].total += scaledPrice;
    }
  }

  // Sort baskets: most items first, then cheapest
  const baskets = Object.entries(storeBaskets)
    .map(([id, b]) => ({ store_id: id, store_name: b.store_name, total_cents: b.total, line_items: b.items, items_available: b.items.length }))
    .sort((a, b) => b.items_available - a.items_available || a.total_cents - b.total_cents)
    .slice(0, 5);

  return {
    recipe_url: req.url || '',
    recipe_title: title,
    ingredients: resolved,
    baskets,
    cheapest_total_cents: baskets[0]?.total_cents || 0,
  };
}

// HTTP server
const server = http.createServer(async (req, res) => {
  res.setHeader('Access-Control-Allow-Origin', '*');
  res.setHeader('Access-Control-Allow-Methods', 'POST, OPTIONS');
  res.setHeader('Access-Control-Allow-Headers', 'Content-Type');

  if (req.method === 'OPTIONS') { res.writeHead(204); res.end(); return; }
  if (req.method !== 'POST') { res.writeHead(405); res.end('Method not allowed'); return; }

  let body = '';
  req.on('data', c => body += c);
  req.on('end', async () => {
    try {
      const result = await handleRecipe(body);
      if (result.error) {
        res.writeHead(400, { 'Content-Type': 'application/json' });
        res.end(JSON.stringify({ error: 'bad_request', message: result.error }));
      } else {
        res.writeHead(200, { 'Content-Type': 'application/json' });
        res.end(JSON.stringify(result));
      }
    } catch (e) {
      res.writeHead(500, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ error: 'internal', message: e.message }));
    }
  });
});

server.listen(PORT, '127.0.0.1', () => {
  console.log(`Recipe proxy listening on http://127.0.0.1:${PORT}`);
});
