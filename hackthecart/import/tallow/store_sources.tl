// hackthecart/import/tallow/store_sources.tl
//
// Multi-source configuration for all 13 Houston stores.
// Each store has 1-3 scraper sources in priority order.
// The fallback_scraper.tl orchestrator tries them in sequence.
//
// PRICING RULE (absolute, no exceptions):
//   Every displayed price on HackTheCart is the REAL IN-STORE SHELF PRICE.
//   Instacart and Shipt are NEVER used as the displayed price — they
//   inflate by 10-30%. These platforms are used ONLY for:
//     1. Catalog discovery (what products a store carries)
//     2. Markup exposure ("In-store: $2.09 · Shipt: $2.29 (+10%)")
//   If the direct store scraper fails and only a delivery price exists,
//   the SERP shows "Price unavailable" with the last known shelf price.
//   Delivery observations are always tagged is_delivery=true and NEVER
//   flow into the main price_observation table as shelf prices.
//
// Source types:
//   "direct"    — the store's own website (in-store shelf price, TRUSTED)
//   "shipt"     — Shipt's catalog page (delivery-marked-up, UNTRUSTED for pricing)
//   "instacart" — Instacart's listing (delivery-marked-up, UNTRUSTED for pricing)
//   "api"       — structured API endpoint (in-store price if from store's own API)
//
// Stealth profiles:
//   "standard"    — regular StealthBrowser with fingerprint rotation
//   "aggressive"  — max stealth: canvas noise, WebGL spoof, CDP masking
//   "tor"         — route through Tor for stores with IP-based blocking

import fallback_scraper

const HOUSTON_ZIP: String = "77406"

fn load_all_store_configs() -> []StoreSourceConfig {
    [
        // ============================================================
        // 1. H-E-B (25.2% Houston market share)
        // ============================================================
        StoreSourceConfig {
            store_id: "heb",
            store_name: "H-E-B",
            sources: [
                ScraperSource {
                    source_type:     "direct",
                    url_template:    "https://www.heb.com/product-detail/{product_id}",
                    selector_chain:  "\{\"price\": \".product-price, [data-qe-id='productPrice']\", \"sale\": \".savings-value\", \"snap\": \".snap-ebt\"\}",
                    is_delivery:     false,
                    timeout_seconds: 10,
                    stealth_profile: "aggressive"
                },
                ScraperSource {
                    source_type:     "shipt",
                    url_template:    "https://www.shipt.com/shop/h-e-b/search?query={product_id}",
                    selector_chain:  "\{\"price\": \"[data-testid='product-price'], .product-price\", \"sale\": \".was-price\", \"snap\": \".snap-badge\"\}",
                    is_delivery:     true,
                    timeout_seconds: 12,
                    stealth_profile: "standard"
                },
                ScraperSource {
                    source_type:     "instacart",
                    url_template:    "https://www.instacart.com/store/h-e-b/product_page/{product_id}",
                    selector_chain:  "\{\"price\": \"[data-testid='item-price'], .item-price\", \"sale\": \".sale-badge\", \"snap\": \".ebt-badge\"\}",
                    is_delivery:     true,
                    timeout_seconds: 12,
                    stealth_profile: "aggressive"
                }
            ]
        },

        // ============================================================
        // 2. Kroger (21.7% Houston market share)
        // ============================================================
        StoreSourceConfig {
            store_id: "kroger",
            store_name: "Kroger",
            sources: [
                ScraperSource {
                    source_type:     "direct",
                    url_template:    "https://www.kroger.com/p/{product_id}",
                    selector_chain:  "\{\"price\": \"[data-qa='cart-page-item-price'], .kds-Price\", \"sale\": \".kds-Price--promo\", \"snap\": \".snap-eligible\"\}",
                    is_delivery:     false,
                    timeout_seconds: 10,
                    stealth_profile: "aggressive"
                },
                ScraperSource {
                    source_type:     "shipt",
                    url_template:    "https://www.shipt.com/shop/kroger/search?query={product_id}",
                    selector_chain:  "\{\"price\": \"[data-testid='product-price'], .product-price\", \"sale\": \".was-price\", \"snap\": \".snap-badge\"\}",
                    is_delivery:     true,
                    timeout_seconds: 12,
                    stealth_profile: "standard"
                },
                ScraperSource {
                    source_type:     "instacart",
                    url_template:    "https://www.instacart.com/store/kroger/product_page/{product_id}",
                    selector_chain:  "\{\"price\": \"[data-testid='item-price']\", \"sale\": \".sale-badge\", \"snap\": \".ebt-badge\"\}",
                    is_delivery:     true,
                    timeout_seconds: 12,
                    stealth_profile: "aggressive"
                }
            ]
        },

        // ============================================================
        // 3. Walmart (19.8% Houston share)
        // ============================================================
        StoreSourceConfig {
            store_id: "walmart",
            store_name: "Walmart",
            sources: [
                ScraperSource {
                    source_type:     "direct",
                    url_template:    "https://www.walmart.com/ip/{product_id}",
                    selector_chain:  "\{\"price\": \"[itemprop='price'], .price-characteristic\", \"sale\": \".was-line-through\", \"snap\": \".ebt-eligible\"\}",
                    is_delivery:     false,
                    timeout_seconds: 10,
                    stealth_profile: "aggressive"
                },
                ScraperSource {
                    source_type:     "api",
                    url_template:    "https://www.walmart.com/orchestra/home/graphql/search?query={product_id}&store={zip}",
                    selector_chain:  "\{\"json_path\": \"$.data.search.searchResult.itemStacks[0].items[0].priceInfo.currentPrice.price\"\}",
                    is_delivery:     false,
                    timeout_seconds: 8,
                    stealth_profile: "standard"
                }
            ]
        },

        // ============================================================
        // 4. Target (~5% Houston share)
        // ============================================================
        StoreSourceConfig {
            store_id: "target",
            store_name: "Target",
            sources: [
                ScraperSource {
                    source_type:     "direct",
                    url_template:    "https://www.target.com/p/{product_id}",
                    selector_chain:  "\{\"price\": \"[data-test='product-price'], .styles__CurrentPriceFontSize\", \"sale\": \".styles__SalePrice\", \"snap\": \".snap-badge\"\}",
                    is_delivery:     false,
                    timeout_seconds: 10,
                    stealth_profile: "aggressive"
                },
                ScraperSource {
                    source_type:     "shipt",
                    url_template:    "https://www.shipt.com/shop/target/search?query={product_id}",
                    selector_chain:  "\{\"price\": \"[data-testid='product-price']\", \"sale\": \".was-price\", \"snap\": \".snap-badge\"\}",
                    is_delivery:     true,
                    timeout_seconds: 12,
                    stealth_profile: "standard"
                }
            ]
        },

        // ============================================================
        // 5. Aldi
        // ============================================================
        StoreSourceConfig {
            store_id: "aldi",
            store_name: "Aldi",
            sources: [
                ScraperSource {
                    source_type:     "direct",
                    url_template:    "https://www.aldi.us/products/{product_id}",
                    selector_chain:  "\{\"price\": \".product-price, .base-price\", \"sale\": \".sale-price\", \"snap\": \".snap\"\}",
                    is_delivery:     false,
                    timeout_seconds: 10,
                    stealth_profile: "standard"
                },
                ScraperSource {
                    source_type:     "instacart",
                    url_template:    "https://www.instacart.com/store/aldi/product_page/{product_id}",
                    selector_chain:  "\{\"price\": \"[data-testid='item-price']\", \"sale\": \".sale-badge\", \"snap\": \".ebt-badge\"\}",
                    is_delivery:     true,
                    timeout_seconds: 12,
                    stealth_profile: "standard"
                }
            ]
        },

        // ============================================================
        // 6. Sam's Club
        // ============================================================
        StoreSourceConfig {
            store_id: "sams",
            store_name: "Sam's Club",
            sources: [
                ScraperSource {
                    source_type:     "direct",
                    url_template:    "https://www.samsclub.com/p/{product_id}",
                    selector_chain:  "\{\"price\": \".Price-group, [data-automation='item-price']\", \"sale\": \".instant-savings\", \"snap\": \".snap\"\}",
                    is_delivery:     false,
                    timeout_seconds: 10,
                    stealth_profile: "aggressive"
                },
                ScraperSource {
                    source_type:     "instacart",
                    url_template:    "https://www.instacart.com/store/sams-club/product_page/{product_id}",
                    selector_chain:  "\{\"price\": \"[data-testid='item-price']\", \"sale\": \".sale-badge\", \"snap\": \".ebt-badge\"\}",
                    is_delivery:     true,
                    timeout_seconds: 12,
                    stealth_profile: "standard"
                }
            ]
        },

        // ============================================================
        // 7. Costco
        // ============================================================
        StoreSourceConfig {
            store_id: "costco",
            store_name: "Costco",
            sources: [
                ScraperSource {
                    source_type:     "direct",
                    url_template:    "https://www.costco.com/p/{product_id}.html",
                    selector_chain:  "\{\"price\": \".price, [automation-id='itemPriceOutput']\", \"sale\": \".instant-rebate\", \"snap\": \".snap\"\}",
                    is_delivery:     false,
                    timeout_seconds: 10,
                    stealth_profile: "aggressive"
                },
                ScraperSource {
                    source_type:     "instacart",
                    url_template:    "https://www.instacart.com/store/costco/product_page/{product_id}",
                    selector_chain:  "\{\"price\": \"[data-testid='item-price']\", \"sale\": \".sale-badge\", \"snap\": \".ebt-badge\"\}",
                    is_delivery:     true,
                    timeout_seconds: 12,
                    stealth_profile: "standard"
                }
            ]
        },

        // ============================================================
        // 8. Whole Foods (prices live on Amazon, not wholefoodsmarket.com)
        // ============================================================
        // wholefoodsmarket.com 301-redirects to Amazon's ALM storefront.
        // Prices are location-gated (require Houston ZIP cookie).
        // Anti-bot: Amazon-grade (JS challenges, fingerprinting, client hints).
        // Whole Foods is NOT on Instacart — Amazon owns it exclusively.
        // Delivery only via Amazon Fresh / Prime.
        StoreSourceConfig {
            store_id: "wholefoods",
            store_name: "Whole Foods",
            sources: [
                ScraperSource {
                    source_type:     "direct",
                    url_template:    "https://www.amazon.com/dp/{product_id}?almBrandId=VUZHIFdob2xlIEZvb2Rz&fpw=alm",
                    selector_chain:  "\{\"price\": \".a-price .a-offscreen, #priceblock_ourprice, .apexPriceToPay .a-offscreen\", \"sale\": \".a-text-price .a-offscreen\", \"snap\": \".snap-badge, [data-snap-eligible]\"\}",
                    is_delivery:     false,
                    timeout_seconds: 15,
                    stealth_profile: "aggressive"
                },
                ScraperSource {
                    source_type:     "api",
                    url_template:    "https://www.amazon.com/s?i=wholefoods&k={product_id}&zipCode={zip}",
                    selector_chain:  "\{\"price\": \".a-price .a-offscreen, [data-a-color='price'] .a-offscreen\", \"sale\": \".a-text-price\", \"snap\": \".snap-badge\"\}",
                    is_delivery:     false,
                    timeout_seconds: 15,
                    stealth_profile: "aggressive"
                },
                ScraperSource {
                    source_type:     "direct",
                    url_template:    "https://www.amazon.com/alm/storefront?almBrandId=VUZHIFdob2xlIEZvb2Rz&searchQuery={product_id}",
                    selector_chain:  "\{\"price\": \".a-price .a-offscreen\", \"sale\": \".a-text-price\", \"snap\": \".snap-badge\"\}",
                    is_delivery:     false,
                    timeout_seconds: 15,
                    stealth_profile: "tor"
                }
            ]
        },

        // ============================================================
        // 9. Sprouts
        // ============================================================
        StoreSourceConfig {
            store_id: "sprouts",
            store_name: "Sprouts",
            sources: [
                ScraperSource {
                    source_type:     "direct",
                    url_template:    "https://shop.sprouts.com/product/{product_id}",
                    selector_chain:  "\{\"price\": \".product-price, .price\", \"sale\": \".on-sale\", \"snap\": \".snap\"\}",
                    is_delivery:     false,
                    timeout_seconds: 10,
                    stealth_profile: "standard"
                },
                ScraperSource {
                    source_type:     "instacart",
                    url_template:    "https://www.instacart.com/store/sprouts/product_page/{product_id}",
                    selector_chain:  "\{\"price\": \"[data-testid='item-price']\", \"sale\": \".sale-badge\", \"snap\": \".ebt-badge\"\}",
                    is_delivery:     true,
                    timeout_seconds: 12,
                    stealth_profile: "standard"
                }
            ]
        },

        // ============================================================
        // 10. Trader Joe's (single source — no delivery partners)
        // ============================================================
        StoreSourceConfig {
            store_id: "traderjoes",
            store_name: "Trader Joe's",
            sources: [
                ScraperSource {
                    source_type:     "direct",
                    url_template:    "https://www.traderjoes.com/home/products/pdp/{product_id}",
                    selector_chain:  "\{\"price\": \".ProductPrice_productPrice, .product-price\", \"sale\": \".sale\", \"snap\": \".snap\"\}",
                    is_delivery:     false,
                    timeout_seconds: 10,
                    stealth_profile: "standard"
                }
            ]
        },

        // ============================================================
        // 11. Fiesta Mart
        // ============================================================
        StoreSourceConfig {
            store_id: "fiesta",
            store_name: "Fiesta Mart",
            sources: [
                ScraperSource {
                    source_type:     "direct",
                    url_template:    "https://www.fiestamart.com/product/{product_id}",
                    selector_chain:  "\{\"price\": \".product-price, .price\", \"sale\": \".sale-price\", \"snap\": \".snap\"\}",
                    is_delivery:     false,
                    timeout_seconds: 10,
                    stealth_profile: "standard"
                },
                ScraperSource {
                    source_type:     "instacart",
                    url_template:    "https://www.instacart.com/store/fiesta-mart/product_page/{product_id}",
                    selector_chain:  "\{\"price\": \"[data-testid='item-price']\", \"sale\": \".sale-badge\", \"snap\": \".ebt-badge\"\}",
                    is_delivery:     true,
                    timeout_seconds: 12,
                    stealth_profile: "standard"
                }
            ]
        },

        // ============================================================
        // 12. H Mart (single source — niche, no delivery coverage)
        // ============================================================
        StoreSourceConfig {
            store_id: "hmart",
            store_name: "H Mart",
            sources: [
                ScraperSource {
                    source_type:     "direct",
                    url_template:    "https://www.hmart.com/product/{product_id}",
                    selector_chain:  "\{\"price\": \".product-price, .price\", \"sale\": \".sale\", \"snap\": \".snap\"\}",
                    is_delivery:     false,
                    timeout_seconds: 10,
                    stealth_profile: "standard"
                }
            ]
        },

        // ============================================================
        // 13. Central Market (H-E-B premium gourmet, 2 Houston locations)
        // ============================================================
        // H-E-B's upscale concept. Own website at centralmarket.com.
        // Also available on Shipt for catalog discovery only (NOT pricing).
        StoreSourceConfig {
            store_id: "centralmarket",
            store_name: "Central Market",
            sources: [
                ScraperSource {
                    source_type:     "direct",
                    url_template:    "https://centralmarket.com/product/{product_id}",
                    selector_chain:  "\{\"price\": \".product-price, [data-price], .price-value\", \"sale\": \".sale-price, .savings\", \"snap\": \".snap-eligible\"\}",
                    is_delivery:     false,
                    timeout_seconds: 10,
                    stealth_profile: "standard"
                }
            ]
        }
    ]
}
