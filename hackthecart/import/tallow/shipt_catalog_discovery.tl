// hackthecart/import/tallow/shipt_catalog_discovery.tl
//
// Discovers product catalogs for Houston stores available on Shipt:
//   H-E-B, Kroger, Target, Joe V's, Central Market, Randalls.
//
// Strategy: Shipt exposes a consistent search UI across all partner
// stores at /shop/{store-slug}/search?query={term}. We enumerate
// products by iterating through category keywords and paginating
// results. This gives us: product name, brand, size, image URL,
// price (delivery-marked-up, not ground truth), category, and
// sometimes UPC.
//
// This script is a CATALOG source — not a pricing source. Shipt's
// own "Store pricing" policy states "product prices are generally
// not the same as in-store." We use Shipt for discovery + images
// only; real in-store prices come from direct store scrapers.
//
// Discovered SKUs are written to the same `raw_store_sku` table
// used by catalog_discovery.tl, with source='shipt'.

import tallow.http
import tallow.db
import tallow.log
import tallow.time
import tallow.json

// ---------- Houston Shipt store slugs ----------

struct ShiptStore {
    slug:       String,
    name:       String,
    store_id:   String,
    in_original_12: bool
}

const SHIPT_STORES: []ShiptStore = [
    ShiptStore {
        slug: "h-e-b",
        name: "H-E-B",
        store_id: "heb",
        in_original_12: true
    },
    ShiptStore {
        slug: "kroger",
        name: "Kroger",
        store_id: "kroger",
        in_original_12: true
    },
    ShiptStore {
        slug: "target",
        name: "Target",
        store_id: "target",
        in_original_12: true
    },
    ShiptStore {
        slug: "joe-vs",
        name: "Joe V's",
        store_id: "joevs",
        in_original_12: false
    },
    ShiptStore {
        slug: "central-market",
        name: "Central Market",
        store_id: "central_market",
        in_original_12: false
    },
    ShiptStore {
        slug: "randalls",
        name: "Randalls",
        store_id: "randalls",
        in_original_12: false
    }
]

// Category keywords to enumerate. Each is searched per store to discover
// the full catalog. Overlap is fine — deduplication happens at the
// canonical_matcher stage.
const CATEGORY_KEYWORDS: []String = [
    "eggs", "milk", "bread", "chicken", "beef", "pork", "turkey",
    "rice", "pasta", "cereal", "yogurt", "cheese", "butter",
    "bananas", "apples", "oranges", "potatoes", "onions", "tomatoes",
    "lettuce", "avocado", "garlic", "cilantro", "jalapeno",
    "tortillas", "beans", "salsa", "chips", "crackers", "cookies",
    "coffee", "tea", "juice", "soda", "water",
    "flour", "sugar", "salt", "oil", "vinegar",
    "ketchup", "mustard", "mayo", "hot sauce", "soy sauce",
    "diapers", "paper towels", "toilet paper", "soap", "detergent",
    "frozen pizza", "ice cream", "frozen vegetables",
    "bacon", "sausage", "deli meat", "hot dogs",
    "shrimp", "salmon", "tilapia",
    "protein bar", "protein shake", "cottage cheese", "kefir",
    "oat milk", "almond milk", "coconut milk",
    "masa harina", "queso fresco", "crema", "chayote", "jicama",
    "plantain", "yuca", "tamarind", "jamaica"
]

// ---------- Types ----------

struct ShiptProduct {
    shipt_id:       String,
    name:           String,
    brand:          String?,
    size:           String?,
    image_url:      String?,
    price_cents:    i64?,
    was_price_cents: i64?,
    category:       String?,
    rating:         f64?,
    rating_count:   u32?,
    in_stock:       bool,
    url:            String
}

struct DiscoveryReport {
    store:       String,
    keywords_searched: u32,
    products_found: u32,
    unique_products: u32,
    duration_seconds: f64
}

// ---------- Core discovery ----------

@legal(
    basis:         .public_data,
    purpose:       "grocery catalog enumeration via Shipt for HackTheCart product discovery",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    90.days,
    robots_txt:    .respect,
    rate_limit:    1.per_second
)
fn discover_shipt_store(store: ShiptStore) -> Result<DiscoveryReport> {
    let started = tallow.time.now()
    tallow.log.info("shipt catalog discovery starting for {store.name} (/{store.slug})")

    let pool = IPPool { size: 50, rotation: .per_request }
    var all_products: Map<String, ShiptProduct> = {}
    var keywords_searched: u32 = 0

    let results = pool.map_ratelimited(CATEGORY_KEYWORDS, rate: 1.per_second) { keyword ->
        search_shipt_category(store.slug, keyword)
    }

    for result in results {
        keywords_searched = keywords_searched + 1
        match result {
            Ok(products) -> {
                for p in products {
                    // Deduplicate by shipt_id
                    if !all_products.contains_key(p.shipt_id) {
                        all_products[p.shipt_id] = p
                    }
                }
            }
            Err(e) -> {
                tallow.log.warn("shipt search failed for {store.name}: {e}")
            }
        }
    }

    // Write to raw_store_sku table
    for (id, product) in all_products {
        db_insert_shipt_sku(store, product)?
    }

    let duration = (tallow.time.now() - started).as_seconds()
    let report = DiscoveryReport {
        store:             store.name,
        keywords_searched: keywords_searched,
        products_found:    all_products.len as u32,
        unique_products:   all_products.len as u32,
        duration_seconds:  duration
    }

    tallow.log.info(
        "shipt discovery {store.name}: {report.unique_products} unique products "
        "from {report.keywords_searched} keywords in {duration}s"
    )
    Ok(report)
}

fn search_shipt_category(store_slug: String, keyword: String) -> Result<[]ShiptProduct> {
    let base_url = "https://www.shipt.com/shop/{store_slug}/search"
    var products: []ShiptProduct = []
    var page: u32 = 1
    let max_pages: u32 = 10

    loop {
        let url = "{base_url}?query={keyword}&page={page}"
        let browser = StealthBrowser.open(url)?
        defer browser.close()

        browser.wait_for_selector("[data-testid='product-card'], .product-card", timeout: 8.seconds)?

        let cards = browser.query_all("[data-testid='product-card'], .product-card")
        if cards.len == 0 { break }

        for card in cards {
            let product = parse_shipt_card(card, store_slug)?
            products.push(product)
        }

        // Check for next page
        let has_next = browser.query_exists("[aria-label='Next page'], button:has-text('Next')")
        if !has_next || page >= max_pages { break }
        page = page + 1
    }

    Ok(products)
}

fn parse_shipt_card(card: Element, store_slug: String) -> Result<ShiptProduct> {
    let name = card.query(".product-name, [data-testid='product-name']")?.text().trim()
    let price_text = card.query(".product-price, [data-testid='product-price']")?.text().trim()
    let was_text = card.query(".was-price, [data-testid='was-price']")
        .map { el -> el.text().trim() }
        .ok()

    let image_url = card.query("img")
        .map { el -> el.attribute("src") }
        .ok()

    let size_text = card.query(".product-size, [data-testid='product-size']")
        .map { el -> el.text().trim() }
        .ok()

    let brand_text = card.query(".product-brand, [data-testid='product-brand']")
        .map { el -> el.text().trim() }
        .ok()

    let rating_text = card.query("[aria-label*='star'], .star-rating")
        .map { el -> el.text().trim() }
        .ok()

    let link = card.query("a")
        .map { el -> el.attribute("href") }
        .unwrap_or("/shop/{store_slug}")

    let in_stock = !card.query_exists(".out-of-stock, [data-testid='out-of-stock']")

    // Generate a stable ID from the product URL or name
    let shipt_id = link.split("/").last().unwrap_or(name.replace(" ", "-").to_lowercase())

    Ok(ShiptProduct {
        shipt_id:        shipt_id,
        name:            name,
        brand:           brand_text,
        size:            size_text,
        image_url:       image_url,
        price_cents:     parse_price_maybe(price_text),
        was_price_cents: was_text.and_then { t -> parse_price_maybe(t) },
        category:        None,
        rating:          None,
        rating_count:    None,
        in_stock:        in_stock,
        url:             "https://www.shipt.com{link}"
    })
}

fn parse_price_maybe(text: String) -> i64? {
    let cleaned = text.trim().trim_start_matches('$').replace(",", "")
    match cleaned.parse::<f64>() {
        Ok(v) -> Some((v * 100.0).round() as i64)
        Err(_) -> None
    }
}

// ---------- DB helpers ----------

fn db_insert_shipt_sku(store: ShiptStore, product: ShiptProduct) -> Result<()> {
    tallow.db.execute(
        "INSERT INTO raw_store_sku
         (store_id, source, external_id, name, brand, size, image_url,
          delivery_price_cents, category, in_stock, source_url, discovered_at)
         VALUES ($1, 'shipt', $2, $3, $4, $5, $6, $7, $8, $9, $10, NOW())
         ON CONFLICT (store_id, source, external_id) DO UPDATE SET
           name = EXCLUDED.name,
           delivery_price_cents = EXCLUDED.delivery_price_cents,
           in_stock = EXCLUDED.in_stock,
           discovered_at = NOW()",
        [store.store_id, product.shipt_id, product.name, product.brand,
         product.size, product.image_url, product.price_cents,
         product.category, product.in_stock, product.url]
    )?
    Ok(())
}

// ---------- Main ----------

fn main() -> Result<()> {
    tallow.log.info("=== Shipt catalog discovery for Houston ===")
    tallow.log.info("{SHIPT_STORES.len} stores, {CATEGORY_KEYWORDS.len} category keywords each")

    var total_products: u32 = 0
    for store in SHIPT_STORES {
        let report = discover_shipt_store(store)?
        total_products = total_products + report.unique_products
        tallow.log.info("  {report.store}: {report.unique_products} products")
    }

    tallow.log.info("=== Shipt discovery complete: {total_products} total unique products ===")
    Ok(())
}
