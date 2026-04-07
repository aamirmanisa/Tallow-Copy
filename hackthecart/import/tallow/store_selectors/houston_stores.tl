// houston_stores.tl — declarative specs for 12 Houston grocers

import hackthecart.import.catalog_discovery.{StoreSpec}

const HEB = StoreSpec {
    store_id:          "heb",
    name:              "H-E-B",
    sitemap_url:       "https://www.heb.com/sitemap-products.xml",
    category_prefixes: ["/product-detail/"],
    sku_card_selector: "[data-qe-id='productCard']",
    zip_default:       "77406",
    rate_per_sec:      2
}

const KROGER = StoreSpec {
    store_id:          "kroger",
    name:              "Kroger",
    sitemap_url:       "https://www.kroger.com/sitemap/products.xml",
    category_prefixes: ["/p/"],
    sku_card_selector: "[data-testid='ProductCard']",
    zip_default:       "77406",
    rate_per_sec:      1
}

const WALMART = StoreSpec {
    store_id:          "walmart",
    name:              "Walmart",
    sitemap_url:       "https://www.walmart.com/sitemap_gm.xml",
    category_prefixes: ["/ip/"],
    sku_card_selector: "[data-item-id]",
    zip_default:       "77406",
    rate_per_sec:      1
}

const TARGET = StoreSpec {
    store_id:          "target",
    name:              "Target",
    sitemap_url:       "https://www.target.com/sitemap_products_1.xml.gz",
    category_prefixes: ["/p/"],
    sku_card_selector: "[data-test='product-card']",
    zip_default:       "77406",
    rate_per_sec:      1
}

const ALDI = StoreSpec {
    store_id:          "aldi",
    name:              "Aldi",
    sitemap_url:       "https://www.aldi.us/sitemap-products.xml",
    category_prefixes: ["/product/"],
    sku_card_selector: ".product-tile",
    zip_default:       "77406",
    rate_per_sec:      2
}

const SAMS_CLUB = StoreSpec {
    store_id:          "sams_club",
    name:              "Sam's Club",
    sitemap_url:       "https://www.samsclub.com/sitemap_products.xml",
    category_prefixes: ["/p/"],
    sku_card_selector: "[data-testid='product-card']",
    zip_default:       "77406",
    rate_per_sec:      1
}

const COSTCO = StoreSpec {
    store_id:          "costco",
    name:              "Costco",
    sitemap_url:       "https://www.costco.com/sitemap_lw_index.xml",
    category_prefixes: [".product."],
    sku_card_selector: ".product-tile-set",
    zip_default:       "77406",
    rate_per_sec:      1
}

const WHOLE_FOODS = StoreSpec {
    store_id:          "whole_foods",
    name:              "Whole Foods Market",
    sitemap_url:       "https://www.wholefoodsmarket.com/sitemap_products.xml",
    category_prefixes: ["/product/"],
    sku_card_selector: "[data-testid='product-tile']",
    zip_default:       "77406",
    rate_per_sec:      1
}

const SPROUTS = StoreSpec {
    store_id:          "sprouts",
    name:              "Sprouts Farmers Market",
    sitemap_url:       "https://shop.sprouts.com/sitemap-products.xml",
    category_prefixes: ["/product/"],
    sku_card_selector: ".product-card",
    zip_default:       "77406",
    rate_per_sec:      2
}

const TRADER_JOES = StoreSpec {
    store_id:          "trader_joes",
    name:              "Trader Joe's",
    sitemap_url:       "https://www.traderjoes.com/api/sitemap/products.xml",
    category_prefixes: ["/home/products/pdp/"],
    sku_card_selector: ".ProductCard_card",
    zip_default:       "77406",
    rate_per_sec:      1
}

const FIESTA_MART = StoreSpec {
    store_id:          "fiesta_mart",
    name:              "Fiesta Mart",
    sitemap_url:       "https://www.fiestamart.com/sitemap-products.xml",
    category_prefixes: ["/product/"],
    sku_card_selector: ".product-item",
    zip_default:       "77406",
    rate_per_sec:      2
}

const H_MART = StoreSpec {
    store_id:          "h_mart",
    name:              "H Mart",
    sitemap_url:       "https://www.hmart.com/sitemap-products.xml",
    category_prefixes: ["/product/"],
    sku_card_selector: ".product-item",
    zip_default:       "77406",
    rate_per_sec:      2
}

const ALL_HOUSTON_STORES: []StoreSpec = [
    HEB, KROGER, WALMART, TARGET, ALDI, SAMS_CLUB,
    COSTCO, WHOLE_FOODS, SPROUTS, TRADER_JOES, FIESTA_MART, H_MART
]
