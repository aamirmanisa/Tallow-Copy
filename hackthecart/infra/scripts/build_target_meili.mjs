// Build Meilisearch-ready docs for Target Grand Parkway + upload
import fs from 'fs';
const DIR = 'hackthecart/infra/scripts/target_data/gp99';
const products = JSON.parse(fs.readFileSync(DIR + '/target_gp99_FINAL_enriched.json'));

// Load H-E-B for cross-ref
let heb = [];
for (const f of fs.readdirSync('hackthecart/infra/scripts/heb_data').filter(f => f.endsWith('.json'))) {
  try { const d = JSON.parse(fs.readFileSync('hackthecart/infra/scripts/heb_data/' + f)); if (Array.isArray(d)) heb.push(...d); } catch {}
}
function normUpc(u) { return (u || '').replace(/[^0-9]/g, '').replace(/^0+/, ''); }
const hebByUpc = new Map();
for (const p of heb) { const u = normUpc(p.upc); if (u) hebByUpc.set(u, p); }
console.log('Products:', products.length, '| H-E-B UPCs:', hebByUpc.size);

// Department classification from product name
function getDept(name) {
  const n = (name || '').toLowerCase();
  if (/\b(milk|cheese|yogurt|butter|eggs?|cream|chicken|beef|pork|turkey|bacon|sausage|ham|steak|shrimp|salmon|fish|tuna|bread|tortilla|rice|pasta|cereal|oatmeal|flour|sugar|beans|soup|sauce|salsa|ketchup|mustard|mayo|honey|jelly|chips|crackers|cookies|candy|chocolate|nuts|popcorn|pretzels|water bottle|soda|juice|coffee|tea|beer|wine|vodka|whiskey|ice cream|frozen|waffle|pizza|granola|jerky|broth|olive oil|vinegar|syrup|jam|seasoning|spice|cinnamon|garlic|vanilla|baking|cake mix|brownie|frosting|condensed milk|coconut milk|oat milk|almond milk|kombucha|lemonade|gatorade|energy drink|ranch|dressing|bbq|soy sauce|hot sauce|pickle|canned|good.gather|market pantry|favorite day)\b/.test(n)) return 'Grocery';
  if (/\b(tv|television|laptop|chromebook|macbook|ipad|tablet|computer|monitor|printer|keyboard|mouse|webcam|usb|hard drive|ssd|flash drive|iphone|samsung galaxy|phone case|charger|cable|power bank|airpods|earbuds|headphone|speaker|echo|google nest|apple watch|smartwatch|fitbit|gopro|camera|doorbell|security camera|thermostat|smart plug|smart light|roku|fire stick|apple tv|chromecast|xbox|playstation|ps5|nintendo switch|gaming|controller|steam deck|drone|wifi router|modem|hdmi|ethernet|microphone)\b/.test(n)) return 'Electronics';
  if (/\b(t.shirt|shirt|polo|blouse|tank top|sweater|hoodie|sweatshirt|jacket|coat|vest|blazer|cardigan|dress|romper|jumpsuit|jeans|pants|leggings|joggers|shorts|skirt|pajamas|robe|underwear|boxer|bra|sports bra|socks|tights|swimsuit|bikini|sneakers|running shoes|nike|adidas|new balance|puma|converse|vans|skechers|boots|sandals|flip flops|slides|slippers|heels|flats|loafers|crocs|birkenstock|ugg)\b/.test(n)) return 'Clothing & Shoes';
  if (/\b(makeup|foundation|concealer|mascara|eyeliner|eyeshadow|lipstick|lip gloss|blush|bronzer|primer|nail polish|false lash|maybelline|loreal|nyx|elf cosmetic|revlon|perfume|cologne|face mask|moisturizer|serum|retinol|eye cream|cleanser|toner|self tanner|hair dye|curling iron|flat iron|hair dryer)\b/.test(n)) return 'Beauty';
  if (/\b(shampoo|conditioner|body wash|soap|toothpaste|toothbrush|deodorant|lotion|sunscreen|razor|mouthwash|floss|hand soap|face wash|vitamins?|pain relief|allergy|medicine|melatonin|probiotic|tylenol|advil|tums|bandage|first aid)\b/.test(n)) return 'Health';
  if (/\b(sofa|couch|recliner|coffee table|dining table|desk|office chair|bookshelf|tv stand|dresser|nightstand|bed frame|mattress|futon|lamp|ceiling fan|rug|curtain|throw pillow|blanket|comforter|bedding|sheet|towel|shower curtain|mirror|wall art|frame|candle|vase|basket|storage|vacuum|roomba|air purifier|humidifier|heater|fan|pots|pans|cookware|skillet|baking sheet|cutting board|knife set|utensil|blender|food processor|kitchenaid|air fryer|instant pot|slow cooker|toaster|microwave|coffee maker|keurig|electric kettle|plate set|dinnerware|flatware|threshold|room essentials|casaluna|opalhouse)\b/.test(n)) return 'Home & Kitchen';
  if (/\b(lego|barbie|hot wheels|nerf|play.doh|action figure|doll|dollhouse|stuffed animal|plush|board game|card game|puzzle|rc car|toy|pokemon|trading card|uno|monopoly|squishmallow|paw patrol|disney princess|marvel|star wars|mario|minecraft|roblox)\b/.test(n)) return 'Toys & Games';
  if (/\b(baby food|diapers?|formula|baby wipes|stroller|car seat|high chair|baby gate|baby monitor|crib|bassinet|pacifier|sippy cup|teether|baby toy|baby swing|bouncer|swaddle)\b/.test(n)) return 'Baby';
  if (/\b(dog food|cat food|cat litter|dog treat|pet toy|pet bed|dog leash|flea|tick)\b/.test(n)) return 'Pets';
  if (/\b(bicycle|bike|scooter|skateboard|basketball|football|soccer|baseball|tennis|golf|yoga mat|dumbbell|kettlebell|treadmill|exercise|camping|tent|sleeping bag|cooler|fishing|hiking|pool|inflatable|trampoline|grill|charcoal|lawn mower|garden)\b/.test(n)) return 'Sports & Outdoors';
  if (/\b(paper towel|toilet paper|trash bag|laundry detergent|dish soap|bleach|cleaning|sponge|aluminum foil|plastic wrap|ziploc|napkin|disinfectant|lysol|windex|bounty|charmin)\b/.test(n)) return 'Household';
  if (/\b(notebook|pen\b|pencil|marker|crayon|highlighter|glue\b|tape\b|scissors|stapler|folder|binder|calculator|paper\b|envelope|greeting card|gift wrap|sticker|planner|journal)\b/.test(n)) return 'Office & School';
  if (/\b(book|novel|paperback|hardcover|dvd|blu.ray|vinyl|record)\b/.test(n)) return 'Entertainment';
  return 'General';
}

// Classify + build docs
const depts = {};
const meiliDocs = products.filter(p => p.price_cents > 0).map(p => {
  const dept = getDept(p.name);
  depts[dept] = (depts[dept] || 0) + 1;

  const stores = [{
    store_id: 'target-2868', store_name: 'Target Grand Parkway', chain: 'target',
    price_cents: p.price_cents, on_sale: p.on_sale || false,
    last_seen_unix: Math.floor(Date.now() / 1000)
  }];
  const u = normUpc(p.upc);
  if (u && hebByUpc.has(u)) {
    const h = hebByUpc.get(u);
    const hp = h.min_price_cents || 0;
    if (hp > 0) stores.push({ store_id: 'heb', store_name: 'H-E-B', chain: 'heb', price_cents: hp, on_sale: h.on_sale || false, last_seen_unix: Math.floor(Date.now() / 1000) });
  }
  const prices = stores.map(s => s.price_cents).filter(x => x > 0);

  return {
    equivalence_group_id: 'target-' + p.tcin,
    name: p.name || '', brand: p.brand || '',
    category_path: p.category_path || dept, department: dept,
    min_price_cents: Math.min(...prices), max_price_cents: Math.max(...prices),
    price_per_unit_cents: p.price_per_unit_cents || null,
    store_breakdown: stores, image_url: p.image || '',
    snap_eligible: p.snap_eligible || false, dietary_tags: p.wellness || [],
    allergens: [], freshness_tier: null, trending_delta_7d: 0,
    popularity_score: Math.min(((p.rating || 0) * (p.review_count || 0)) / 1000, 1),
    on_sale: p.on_sale || false,
    on_sale_stores: p.on_sale ? ['target-2868'] : [],
    last_updated_unix: Math.floor(Date.now() / 1000),
    store_id: stores.map(s => s.store_id),
  };
});

// Save in 20K batches
for (let i = 0; i < meiliDocs.length; i += 20000) {
  const batch = meiliDocs.slice(i, i + 20000);
  fs.writeFileSync(DIR + '/meili_batch_' + Math.floor(i / 20000) + '.json', JSON.stringify(batch));
}

console.log('\nDepartment breakdown:');
for (const [d, n] of Object.entries(depts).sort((a, b) => b[1] - a[1]))
  console.log('  ' + String(n).padStart(6) + '  ' + d);
console.log('\nTotal:', meiliDocs.length, 'docs in', Math.ceil(meiliDocs.length / 20000), 'batches');
console.log('Multi-store:', meiliDocs.filter(d => d.store_breakdown.length > 1).length);
