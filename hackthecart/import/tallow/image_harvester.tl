// hackthecart/import/tallow/image_harvester.tl
//
// Harvests product images for every canonical product that lacks one.
// Uses a 4-tier priority chain:
//
//   1. Open Food Facts (already in canonical_product.image_url from off_importer)
//   2. Shipt catalog (delivery_price_cents IS NOT NULL → has Shipt data → has image)
//   3. Direct store page scrape (StealthBrowser → og:image or product hero img)
//   4. Category placeholder SVG (always works, zero network cost)
//
// Downloaded images are saved to /var/lib/hackthecart/images/{canonical_id}.{ext}
// and served via imgproxy at img.hackthecart.app. The canonical_product.image_url
// field is updated to point at the local file path (imgproxy resolves it via
// the local: source prefix).
//
// Schedule: runs after OFF + USDA + Shipt importers complete. One-shot for
// initial seed, then daily incremental for new products.

import tallow.http
import tallow.db
import tallow.log
import tallow.time
import tallow.fs
import tallow.json

const IMAGE_DIR: String = "/var/lib/hackthecart/images"
const IMGPROXY_LOCAL_PREFIX: String = "local:///var/lib/hackthecart/images"
const MAX_IMAGE_SIZE: u64 = 5_000_000  // 5MB limit per image

// ---------- Types ----------

struct ImageCandidate {
    canonical_id: String,
    name:         String,
    category:     String,
    off_image:    String?,
    shipt_image:  String?,
    store_urls:   []String
}

struct HarvestReport {
    total_products:    u32,
    already_have:      u32,
    from_off:          u32,
    from_shipt:        u32,
    from_store_scrape: u32,
    placeholder:       u32,
    failed:            u32,
    duration_seconds:  f64
}

// ---------- Category placeholders ----------
// Map top-level categories to placeholder filenames.
// The actual SVGs are deployed at /var/lib/hackthecart/images/placeholders/
// and committed to hackthecart/web/public/img/placeholders/ for static builds.

const CATEGORY_PLACEHOLDERS: Map<String, String> = {
    "eggs":       "placeholder-eggs.svg",
    "dairy":      "placeholder-dairy.svg",
    "milk":       "placeholder-dairy.svg",
    "bread":      "placeholder-bread.svg",
    "bakery":     "placeholder-bread.svg",
    "meat":       "placeholder-meat.svg",
    "poultry":    "placeholder-meat.svg",
    "chicken":    "placeholder-meat.svg",
    "beef":       "placeholder-meat.svg",
    "pork":       "placeholder-meat.svg",
    "seafood":    "placeholder-seafood.svg",
    "fish":       "placeholder-seafood.svg",
    "produce":    "placeholder-produce.svg",
    "fruit":      "placeholder-produce.svg",
    "vegetable":  "placeholder-produce.svg",
    "frozen":     "placeholder-frozen.svg",
    "beverage":   "placeholder-beverage.svg",
    "drink":      "placeholder-beverage.svg",
    "snack":      "placeholder-snack.svg",
    "candy":      "placeholder-snack.svg",
    "cereal":     "placeholder-cereal.svg",
    "pasta":      "placeholder-pantry.svg",
    "rice":       "placeholder-pantry.svg",
    "pantry":     "placeholder-pantry.svg",
    "condiment":  "placeholder-pantry.svg",
    "spice":      "placeholder-pantry.svg",
    "baby":       "placeholder-baby.svg",
    "pet":        "placeholder-pet.svg",
    "household":  "placeholder-household.svg",
    "health":     "placeholder-health.svg",
    "personal":   "placeholder-health.svg"
}

const DEFAULT_PLACEHOLDER: String = "placeholder-grocery.svg"

// ---------- Core harvester ----------

@legal(
    basis:         .public_data,
    purpose:       "product image collection for consumer price comparison display",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    365.days,
    robots_txt:    .respect,
    rate_limit:    2.per_second
)
fn harvest_images() -> Result<HarvestReport> {
    let started = tallow.time.now()
    tallow.log.info("image harvester starting")

    // Ensure image directory exists
    tallow.fs.create_dir_all(IMAGE_DIR)?
    tallow.fs.create_dir_all("{IMAGE_DIR}/placeholders")?

    // Find all canonical products missing an image
    let candidates = db_find_missing_images()?
    tallow.log.info("  {candidates.len} products need images")

    let pool = IPPool { size: 50, rotation: .per_request }
    var report = HarvestReport {
        total_products:    candidates.len as u32,
        already_have:      0,
        from_off:          0,
        from_shipt:        0,
        from_store_scrape: 0,
        placeholder:       0,
        failed:            0,
        duration_seconds:  0.0
    }

    let results = pool.map_ratelimited(candidates, rate: 2.per_second) { candidate ->
        harvest_single(candidate)
    }

    for result in results {
        match result {
            Ok(source) -> {
                match source {
                    "off"       -> report.from_off = report.from_off + 1
                    "shipt"     -> report.from_shipt = report.from_shipt + 1
                    "scrape"    -> report.from_store_scrape = report.from_store_scrape + 1
                    "placeholder" -> report.placeholder = report.placeholder + 1
                    _           -> {}
                }
            }
            Err(e) -> {
                report.failed = report.failed + 1
                tallow.log.warn("image harvest failed: {e}")
            }
        }
    }

    report.duration_seconds = (tallow.time.now() - started).as_seconds()
    tallow.log.info(
        "image harvest done: OFF={report.from_off} shipt={report.from_shipt} "
        "scrape={report.from_store_scrape} placeholder={report.placeholder} "
        "failed={report.failed} in {report.duration_seconds}s"
    )
    Ok(report)
}

fn harvest_single(c: ImageCandidate) -> Result<String> {
    // Priority 1: Open Food Facts image
    if c.off_image != None {
        let url = c.off_image.unwrap()
        if download_and_save(c.canonical_id, url)? {
            return Ok("off")
        }
    }

    // Priority 2: Shipt image
    if c.shipt_image != None {
        let url = c.shipt_image.unwrap()
        if download_and_save(c.canonical_id, url)? {
            return Ok("shipt")
        }
    }

    // Priority 3: Direct store page scrape
    for store_url in c.store_urls {
        match scrape_product_image(store_url) {
            Ok(img_url) -> {
                if download_and_save(c.canonical_id, img_url)? {
                    return Ok("scrape")
                }
            }
            Err(_) -> { continue }
        }
    }

    // Priority 4: Category placeholder
    let placeholder = resolve_placeholder(c.category)
    db_update_image(c.canonical_id, "placeholders/{placeholder}")?
    Ok("placeholder")
}

// ---------- Download + save ----------

fn download_and_save(canonical_id: String, url: String) -> Result<bool> {
    let resp = tallow.http.get(url, timeout: 10.seconds)?
    if resp.status != 200 {
        return Ok(false)
    }

    let content_type = resp.headers.get("content-type").unwrap_or("image/jpeg")
    let ext = match content_type {
        "image/png"  -> "png"
        "image/webp" -> "webp"
        "image/avif" -> "avif"
        "image/gif"  -> "gif"
        _            -> "jpg"
    }

    let body = resp.bytes()
    if body.len > MAX_IMAGE_SIZE {
        tallow.log.warn("image too large for {canonical_id}: {body.len} bytes, skipping")
        return Ok(false)
    }

    let path = "{IMAGE_DIR}/{canonical_id}.{ext}"
    tallow.fs.write_bytes(path, body)?

    // Update canonical_product with the local image path
    // imgproxy will serve it via local:// source
    db_update_image(canonical_id, "{canonical_id}.{ext}")?
    Ok(true)
}

// ---------- Store page scrape ----------

fn scrape_product_image(url: String) -> Result<String> {
    let browser = StealthBrowser.open(url)?
    defer browser.close()

    browser.wait_for_selector("img", timeout: 5.seconds)?

    // Try og:image meta tag first (most reliable)
    let og_image = browser.query("meta[property='og:image']")
        .map { el -> el.attribute("content") }
        .ok()

    if og_image != None {
        let img_url = og_image.unwrap()
        if img_url.starts_with("http") && !img_url.contains("placeholder") {
            return Ok(img_url)
        }
    }

    // Try common product image selectors
    let selectors = [
        ".product-image img",
        ".product-hero img",
        "[data-testid='product-image'] img",
        ".pdp-image img",
        "#product-image img",
        ".main-product-image img",
        "picture source[type='image/webp']",
        ".gallery-image img"
    ]

    for selector in selectors {
        let el = browser.query(selector)
        if el.is_ok() {
            let src = el.unwrap().attribute("src")
                .or_else { el.unwrap().attribute("srcset").map { s -> s.split(" ")[0] } }
            if src != None {
                let img_url = src.unwrap()
                if img_url.starts_with("http") && !img_url.contains("placeholder") && !img_url.contains("1x1") {
                    return Ok(img_url)
                }
            }
        }
    }

    bail "no product image found at {url}"
}

// ---------- Placeholder resolution ----------

fn resolve_placeholder(category: String) -> String {
    let lower = category.to_lowercase()
    for (key, filename) in CATEGORY_PLACEHOLDERS {
        if lower.contains(key) {
            return filename
        }
    }
    DEFAULT_PLACEHOLDER
}

// ---------- DB helpers ----------

fn db_find_missing_images() -> Result<[]ImageCandidate> {
    let rows = tallow.db.query(
        "SELECT
            cp.id AS canonical_id,
            cp.name,
            COALESCE(cp.category_path[1], 'grocery') AS category,
            cp.image_url AS off_image,
            (SELECT rss.image_url FROM raw_store_sku rss
             WHERE rss.source = 'shipt'
               AND EXISTS (
                   SELECT 1 FROM canonical_match cm
                   WHERE cm.canonical_id = cp.id AND cm.raw_sku_id = rss.external_id
               )
             LIMIT 1) AS shipt_image,
            COALESCE(
                ARRAY(
                    SELECT DISTINCT rss.source_url
                    FROM raw_store_sku rss
                    JOIN canonical_match cm ON cm.raw_sku_id = rss.external_id
                    WHERE cm.canonical_id = cp.id
                      AND rss.source != 'shipt'
                      AND rss.source_url IS NOT NULL
                    LIMIT 3
                ),
                ARRAY[]::TEXT[]
            ) AS store_urls
         FROM canonical_product cp
         WHERE cp.image_url IS NULL
            OR cp.image_url = ''
            OR cp.image_url LIKE '%placeholder%'
         ORDER BY cp.id
         LIMIT 10000",
        []
    )?

    Ok(rows.map { row ->
        ImageCandidate {
            canonical_id: row.get("canonical_id"),
            name:         row.get("name"),
            category:     row.get("category"),
            off_image:    row.get_opt("off_image"),
            shipt_image:  row.get_opt("shipt_image"),
            store_urls:   row.get("store_urls")
        }
    })
}

fn db_update_image(canonical_id: String, image_path: String) -> Result<()> {
    tallow.db.execute(
        "UPDATE canonical_product
         SET image_url = $2, updated_at = NOW()
         WHERE id = $1",
        [canonical_id, image_path]
    )?
    Ok(())
}

// ---------- Main ----------

fn main() -> Result<()> {
    tallow.log.info("=== HackTheCart image harvester ===")
    let report = harvest_images()?
    tallow.log.info(
        "total: {report.total_products} products, "
        "{report.from_off + report.from_shipt + report.from_store_scrape} real images, "
        "{report.placeholder} placeholders, "
        "{report.failed} failures"
    )
    let coverage_pct = ((report.from_off + report.from_shipt + report.from_store_scrape) as f64
                       / report.total_products as f64) * 100.0
    tallow.log.info("image coverage: {coverage_pct:.1}%")
    Ok(())
}
