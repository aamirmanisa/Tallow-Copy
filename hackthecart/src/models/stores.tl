// HackTheCart store hierarchy and clearance lifecycle models
// Mirrors schema/003_stores_clearance.sql

struct Chain {
    id:              i64,
    name:            String,
    parent_company:  String?,
    country:         String,
    website:         String?,
    api_available:   bool,
    api_docs_url:    String?,
    anti_bot_level:  i32,       // 0-5
    scrape_strategy: String?    // 'api' | 'direct_scrape' | 'flipp' | 'instacart' | 'headless_chrome' | 'vtex'
}

struct Banner {
    id:              i64,
    chain_id:        i64,
    name:            String,
    logo_url:        String?,
    brand_color:     String?,
    loyalty_program: String?,
    regions:         []String   // parsed from JSON array of state codes
}

struct Store {
    id:             i64,
    banner_id:      i64?,
    external_id:    String?,    // retailer's internal store ID
    name:           String,
    address:        String?,
    city:           String?,
    state:          String?,
    zip:            String?,
    lat:            f64?,
    lng:            f64?,
    phone:          String?,
    store_type:     String?,    // 'supercenter' | 'neighborhood' | 'warehouse' | 'express' | 'fuel'
    square_footage: i32?,
    opened_date:    String?,
    services:       []String,   // pickup, delivery, pharmacy, deli, bakery, fuel
    hours:          Map<String, String>,  // day -> hours
    delivery_zips:  []String,
    is_active:      bool,
    last_verified:  i64?
}

struct Department {
    id:           i64,
    name:         String,
    parent_id:    i64?,
    gs1_gpc_code: String?
}

struct StoreAisle {
    id:            i64,
    store_id:      i64,
    aisle_number:  String?,
    department_id: i64?,
    description:   String?
}

enum ClearanceTier {
    Markdown,
    Final,
    Penny,
    Ymmv
}

enum SignalSource {
    PriceDrop,
    TagDetected,
    InternalApi,
    UserReport
}

struct ClearanceEvent {
    id:                    i64,
    store_listing_id:      i64,
    clearance_tier:        ClearanceTier,
    original_price_cents:  i32?,
    clearance_price_cents: i32,
    discount_percent:      f64?,
    detected_at:           i64,
    sold_out_at:           i64?,        // nil if still available
    stock_count:           i32?,
    signal_source:         SignalSource?,
    verified:              bool
}

enum PennyStatus {
    Live,
    Dead,
    Ymmv
}

struct PennyItem {
    id:                   i64,
    canonical_product_id: i64?,
    walmart_tcin:         String?,
    walmart_dpci:         String?,
    walmart_item_id:      String?,
    first_detected:       i64?,
    last_confirmed:       i64?,
    stores_confirmed:     []i64,
    status:               PennyStatus
}
