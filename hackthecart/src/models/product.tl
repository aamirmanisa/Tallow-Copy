// HackTheCart data models — mirrors schema/001_canonical_product.sql
// Tallow struct definitions for canonical product, listings, stores,
// price observations, and promotions.

import tallow.time

struct CanonicalProduct {
    id:           i64,
    upc:          String?,        // UPC-A 12 digit
    gtin:         String?,        // GTIN-14
    asin:         String?,        // Amazon
    name:         String,
    brand:        String?,
    manufacturer: String?,
    category:     String?,        // gs1_gpc category code
    size_value:   f64,            // e.g. 12.0
    size_unit:    String,         // 'oz', 'lb', 'dz', 'ml', 'g'
    pack_count:   i32 = 1,
    image_url:    String?,
    image_phash:  String?,        // perceptual hash
    description:  String?,
    created_at:   i64,
    updated_at:   i64,
}

struct Store {
    id:         i64,
    chain:      String?,          // 'Kroger'
    banner:     String?,          // 'Harris Teeter'
    name:       String,
    address:    String?,
    city:       String?,
    state:      String?,
    zip:        String?,
    lat:        f64,
    lng:        f64,
    store_type: String?,          // 'supercenter' | 'neighborhood' | 'warehouse'
    services:   String?,          // JSON blob: pickup, delivery, in_store
}

struct StoreListing {
    id:                   i64,
    canonical_product_id: i64,
    store_id:             i64,
    sku:                  String?,
    listing_url:          String?,
    listing_name:         String,
    last_seen_at:         i64,
    is_active:            bool = true,
}

struct PriceObservation {
    id:                i64,
    store_listing_id:  i64,
    observed_at:       i64,
    price_cents:       i64,
    sale_price_cents:  i64?,
    unit_price_cents:  i64?,
    unit_price_unit:   String?,     // 'oz', 'lb', 'dz'
    in_stock:          bool,
    stock_level:       String?,     // 'high' | 'low' | 'oos'
    source:            String,      // 'kroger_api' | 'walmart_scrape'
    confidence:        f64,         // 0.0 - 1.0
    raw_html_ref:      String?,     // R2 path if archived
}

struct Promotion {
    id:                   i64,
    store_listing_id:     i64,
    promo_type:           String,   // 'BOGO' | 'percent_off' | 'dollar_off' | 'coupon'
    description:          String?,
    discount_value:       f64,
    requires_loyalty:     bool = false,
    requires_coupon_code: String?,
    valid_from:           i64,
    valid_until:          i64,
    stackable_with:       String?,  // JSON array
}

// -----------------------------------------------------------------------------
// Helpers
// -----------------------------------------------------------------------------

fn make_canonical(name: String, brand: String, size: f64, unit: String) -> CanonicalProduct {
    let now = tallow.time.now_unix()
    CanonicalProduct {
        id:           0,          // assigned on insert
        upc:          nil,
        gtin:         nil,
        asin:         nil,
        name:         name,
        brand:        brand,
        manufacturer: nil,
        category:     nil,
        size_value:   size,
        size_unit:    unit,
        pack_count:   1,
        image_url:    nil,
        image_phash:  nil,
        description:  nil,
        created_at:   now,
        updated_at:   now,
    }
}

// Normalize a name for loose comparison
fn normalize_name(s: String) -> String {
    s.to_lower().trim().replace("  ", " ")
}

// Attempt to match a store listing to a canonical product.
// Strategy: identifier match > name+brand+size match.
fn match_listing_to_canonical(listing: StoreListing, canonical: CanonicalProduct) -> bool {
    // Strong match: SKU equal to UPC/GTIN/ASIN
    if let Some(sku) = listing.sku {
        if let Some(upc) = canonical.upc {
            if sku == upc { return true }
        }
        if let Some(gtin) = canonical.gtin {
            if sku == gtin { return true }
        }
        if let Some(asin) = canonical.asin {
            if sku == asin { return true }
        }
    }

    // Weak match: normalized listing name contains brand and canonical name
    let listing_norm   = normalize_name(listing.listing_name)
    let canonical_norm = normalize_name(canonical.name)

    if !listing_norm.contains(canonical_norm) { return false }

    if let Some(brand) = canonical.brand {
        let brand_norm = normalize_name(brand)
        if brand_norm.len > 0 && !listing_norm.contains(brand_norm) {
            return false
        }
    }

    true
}

// Convert any supported unit to ounces (fluid or weight — context dependent).
fn to_ounces(size_value: f64, size_unit: String) -> f64? {
    match size_unit.to_lower() {
        "oz"  -> Some(size_value)
        "lb"  -> Some(size_value * 16.0)
        "g"   -> Some(size_value * 0.035274)
        "kg"  -> Some(size_value * 35.274)
        "ml"  -> Some(size_value * 0.033814)
        "l"   -> Some(size_value * 33.814)
        "dz"  -> Some(size_value * 12.0)   // per-item dozen => "ounces" proxy
        _     -> None
    }
}

// Compute unit price in cents-per-ounce. Returns 0 if conversion fails.
fn unit_price_per_oz(price_cents: i64, size_value: f64, size_unit: String) -> i64 {
    if size_value <= 0.0 { return 0 }

    let ounces = to_ounces(size_value, size_unit) match {
        Some(v) -> v
        None    -> return 0
    }

    if ounces <= 0.0 { return 0 }

    let per_oz = (price_cents as f64) / ounces
    per_oz.round() as i64
}
