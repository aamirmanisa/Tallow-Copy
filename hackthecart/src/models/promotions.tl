// HackTheCart models — promotions, tax, and layered prices
// Mirrors schema/002_promotions_tax_layers.sql

struct Promotion {
    id:               i64,
    store_listing_id: i64,
    promo_type:       String,  // bogo, percent_off, dollar_off, coupon_code, loyalty_price, bundle, rebate
    title:            String?,
    description:      String?,

    // Discount specification
    discount_type:           String?,  // 'percent', 'fixed_cents', 'free_item', 'buy_x_get_y'
    discount_value:          f64?,
    min_purchase_cents:      i64?,
    max_discount_cents:      i64?,
    buy_x:                   i32?,
    get_y:                   i32?,
    get_y_discount_percent:  f64?,

    // Eligibility
    requires_loyalty_card:    bool = false,
    loyalty_program:          String?,
    requires_coupon_code:     String?,
    requires_email_signup:    bool = false,
    requires_app_activation:  bool = false,
    min_quantity:             i32  = 1,
    max_quantity:             i32?,
    limit_per_customer:       i32?,

    // Stacking
    stackable_with_coupons:  bool = true,
    stackable_with_sales:    bool = true,
    stackable_with_cashback: bool = true,
    exclusive_group:         String?,

    // Time bounds
    valid_from:   i64,
    valid_until:  i64,
    days_of_week: String?,  // 'mon,tue,wed' or null for all

    // Source
    source:             String?,  // 'flipp', 'scrape', 'user_report', 'retailer_api'
    source_url:         String?,
    verified_at:        i64?,
    verification_count: i32 = 0,

    created_at: i64,
    updated_at: i64,
}

struct TaxJurisdiction {
    id:                i64,
    name:              String,
    jurisdiction_type: String,   // 'state' | 'county' | 'city' | 'district'
    parent_id:         i64?,
    zip_ranges:        String?,  // JSON array
}

struct TaxRate {
    id:              i64,
    jurisdiction_id: i64,
    category:        String,   // 'general' | 'grocery' | 'prepared_food' | 'soda' | 'candy' | 'alcohol' | 'tobacco'
    rate_percent:    f64,
    effective_from:  i64,
    effective_until: i64?,
}

struct SpecialTax {
    id:                  i64,
    jurisdiction_id:     i64,
    name:                String,
    applies_to_category: String,   // 'soda' | 'bottles' | 'plastic_bag'
    tax_type:            String,   // 'per_oz' | 'per_unit' | 'percent' | 'flat'
    amount_cents:        i64?,
    per_unit:            String?,  // 'gallon' | 'liter' | 'bottle' | 'oz'
    effective_from:      i64,
    effective_until:     i64?,
}

// ----- Layered price model -----

struct ConfirmedPrice {
    // Consensus price from N agreeing observations
    id:                     i64,
    canonical_product_id:   i64,
    store_id:               i64,
    price_cents:            i64,
    source_observation_ids: String,  // JSON array of price_observations.id
    agreement_count:        i32,
    confidence:             f64,
    confirmed_at:           i64,
}

struct EffectivePrice {
    // Confirmed price after promos / coupons / loyalty / cashback
    id:                      i64,
    confirmed_price_id:      i64,
    applied_promos:          String?,  // JSON array of promo ids
    cashback_cents:          i64 = 0,
    loyalty_discount_cents:  i64 = 0,
    coupon_discount_cents:   i64 = 0,
    effective_price_cents:   i64,
}

struct FinalPrice {
    // Effective price plus taxes for a specific ZIP
    id:                 i64,
    effective_price_id: i64,
    zip:                String,
    base_tax_cents:     i64 = 0,
    special_tax_cents:  i64 = 0,
    total_tax_cents:    i64 = 0,
    final_price_cents:  i64,
}
