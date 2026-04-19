//! Deep discovery: probes a site for additional data endpoints beyond the initial HTML.
//! Runs async fetches against sitemap, robots.txt, Shopify API, WordPress API, etc.

use reqwest::Client;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataSource {
    pub name: String,
    pub url: String,
    pub item_count: usize,
    pub fields: Vec<String>,
    pub sample_value: Option<String>,
    pub accessible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryResult {
    pub sources: Vec<DataSource>,
    pub shopify_products: Option<ShopifyDiscovery>,
    pub sitemap: Option<SitemapDiscovery>,
    pub robots_txt: Option<RobotsDiscovery>,
    pub wordpress: Option<WordPressDiscovery>,
    pub api_hints: Vec<String>,
    pub known_api_sources: Vec<DataSource>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShopifyDiscovery {
    pub product_count: usize,
    pub collection_count: usize,
    pub page_count: usize,
    pub product_fields: Vec<String>,
    pub example_product: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SitemapDiscovery {
    pub total_urls: usize,
    pub product_urls: usize,
    pub collection_urls: usize,
    pub page_urls: usize,
    pub blog_urls: usize,
    pub other_urls: usize,
    pub child_sitemaps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RobotsDiscovery {
    pub found: bool,
    pub sitemap_urls: Vec<String>,
    pub disallow_rules: Vec<String>,
    pub crawl_delay: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WordPressDiscovery {
    pub has_rest_api: bool,
    pub post_count: Option<usize>,
    pub has_woocommerce: bool,
    pub woo_product_count: Option<usize>,
}

impl Default for DiscoveryResult {
    fn default() -> Self {
        Self {
            sources: Vec::new(),
            shopify_products: None,
            sitemap: None,
            robots_txt: None,
            wordpress: None,
            api_hints: Vec::new(),
            known_api_sources: Vec::new(),
        }
    }
}

/// Run all discovery probes in parallel against a domain.
pub async fn run_discovery(
    client: &Client,
    base_url: &str,
    frameworks: &[String],
) -> DiscoveryResult {
    let origin = extract_origin(base_url);
    let is_shopify = frameworks.iter().any(|f| f.contains("Shopify"));
    let is_wordpress = frameworks.iter().any(|f| f.contains("WordPress") || f.contains("WooCommerce"));
    let is_woocommerce = frameworks.iter().any(|f| f.contains("WooCommerce"));

    // Extract the domain for known-API matching
    let domain = {
        let without_scheme = origin
            .strip_prefix("https://")
            .or_else(|| origin.strip_prefix("http://"))
            .unwrap_or(&origin);
        without_scheme
            .split(&['/', ':'][..])
            .next()
            .unwrap_or("")
            .to_string()
    };

    // Run all probes concurrently (including known API probes)
    let (robots, sitemap, shopify, wordpress, known_api_sources) = tokio::join!(
        probe_robots(client, &origin),
        probe_sitemap(client, &origin),
        async {
            if is_shopify {
                probe_shopify(client, &origin).await
            } else {
                // Try anyway — some non-detected Shopify stores exist
                probe_shopify_light(client, &origin).await
            }
        },
        async {
            if is_wordpress || is_woocommerce {
                probe_wordpress(client, &origin, is_woocommerce).await
            } else {
                None
            }
        },
        probe_known_apis(&domain, client),
    );

    let mut sources = Vec::new();

    // Build sources from HTML (always available)
    sources.push(DataSource {
        name: "HTML Page".into(),
        url: base_url.to_string(),
        item_count: 1,
        fields: vec![
            "title".into(), "meta_description".into(), "og_tags".into(),
            "links".into(), "images".into(),
        ],
        sample_value: None,
        accessible: true,
    });

    // Robots.txt source
    if let Some(ref r) = robots {
        if r.found {
            sources.push(DataSource {
                name: "robots.txt".into(),
                url: format!("{origin}/robots.txt"),
                item_count: r.sitemap_urls.len() + r.disallow_rules.len(),
                fields: vec![
                    "sitemap_urls".into(), "disallow_rules".into(), "crawl_delay".into(),
                ],
                sample_value: r.sitemap_urls.first().cloned(),
                accessible: true,
            });
        }
    }

    // Sitemap source
    if let Some(ref s) = sitemap {
        if s.total_urls > 0 {
            let mut fields = vec!["url".into(), "lastmod".into()];
            if s.product_urls > 0 { fields.push("product_urls".into()); }
            if s.collection_urls > 0 { fields.push("collection_urls".into()); }
            if s.blog_urls > 0 { fields.push("blog_urls".into()); }

            sources.push(DataSource {
                name: "Sitemap XML".into(),
                url: format!("{origin}/sitemap.xml"),
                item_count: s.total_urls,
                fields,
                sample_value: Some(format!("{} URLs across {} categories",
                    s.total_urls,
                    [s.product_urls > 0, s.collection_urls > 0, s.page_urls > 0, s.blog_urls > 0]
                        .iter().filter(|x| **x).count()
                )),
                accessible: true,
            });
        }
    }

    // Shopify source
    if let Some(ref sh) = shopify {
        if sh.product_count > 0 {
            sources.push(DataSource {
                name: "Shopify Products API".into(),
                url: format!("{origin}/products.json"),
                item_count: sh.product_count,
                fields: sh.product_fields.clone(),
                sample_value: sh.example_product.as_ref()
                    .and_then(|p| p.get("title"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                accessible: true,
            });
        }
        if sh.collection_count > 0 {
            sources.push(DataSource {
                name: "Shopify Collections API".into(),
                url: format!("{origin}/collections.json"),
                item_count: sh.collection_count,
                fields: vec![
                    "id".into(), "handle".into(), "title".into(),
                    "body_html".into(), "image".into(), "products_count".into(),
                ],
                sample_value: None,
                accessible: true,
            });
        }
        if sh.page_count > 0 {
            sources.push(DataSource {
                name: "Shopify Pages API".into(),
                url: format!("{origin}/pages.json"),
                item_count: sh.page_count,
                fields: vec![
                    "id".into(), "title".into(), "handle".into(),
                    "body_html".into(), "author".into(),
                ],
                sample_value: None,
                accessible: true,
            });
        }
    }

    // WordPress source
    if let Some(ref wp) = wordpress {
        if wp.has_rest_api {
            let post_count = wp.post_count.unwrap_or(0);
            if post_count > 0 {
                sources.push(DataSource {
                    name: "WordPress REST API".into(),
                    url: format!("{origin}/wp-json/wp/v2/posts"),
                    item_count: post_count,
                    fields: vec![
                        "id".into(), "title".into(), "content".into(),
                        "excerpt".into(), "date".into(), "author".into(),
                        "categories".into(), "tags".into(), "featured_media".into(),
                    ],
                    sample_value: None,
                    accessible: true,
                });
            }
        }
        if wp.has_woocommerce {
            if let Some(wc) = wp.woo_product_count {
                sources.push(DataSource {
                    name: "WooCommerce Products API".into(),
                    url: format!("{origin}/wp-json/wc/v3/products"),
                    item_count: wc,
                    fields: vec![
                        "id".into(), "name".into(), "slug".into(), "price".into(),
                        "regular_price".into(), "sale_price".into(), "description".into(),
                        "categories".into(), "images".into(), "attributes".into(),
                        "stock_status".into(), "sku".into(),
                    ],
                    sample_value: None,
                    accessible: true,
                });
            }
        }
    }

    // Known API sources
    for src in &known_api_sources {
        sources.push(src.clone());
    }

    // Extra sitemap URLs from robots.txt
    let mut api_hints = Vec::new();
    if let Some(ref r) = robots {
        for url in &r.sitemap_urls {
            if !url.contains("sitemap.xml") {
                api_hints.push(format!("Additional sitemap: {url}"));
            }
        }
        if let Some(delay) = r.crawl_delay {
            api_hints.push(format!("Crawl-Delay: {delay}s"));
        }
    }

    DiscoveryResult {
        sources,
        shopify_products: shopify,
        sitemap,
        robots_txt: robots,
        wordpress,
        api_hints,
        known_api_sources,
    }
}

// ─── Probe implementations ──────────────────────────────────────────────────

async fn probe_robots(client: &Client, origin: &str) -> Option<RobotsDiscovery> {
    let url = format!("{origin}/robots.txt");
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return Some(RobotsDiscovery {
            found: false,
            sitemap_urls: Vec::new(),
            disallow_rules: Vec::new(),
            crawl_delay: None,
        });
    }
    let text = resp.text().await.ok()?;

    let mut sitemap_urls = Vec::new();
    let mut disallow_rules = Vec::new();
    let mut crawl_delay = None;

    for line in text.lines() {
        let line = line.trim();
        let lower = line.to_lowercase();
        if lower.starts_with("sitemap:") {
            let url = line.strip_prefix("Sitemap:")
                .or_else(|| line.strip_prefix("sitemap:"))
                .or_else(|| line.strip_prefix("SITEMAP:"))
                .unwrap_or("")
                .trim()
                .to_string();
            if !url.is_empty() {
                sitemap_urls.push(url);
            }
        } else if lower.starts_with("disallow:") {
            if let Some(path) = line.split_once(':').map(|(_, v)| v.trim().to_string()) {
                if !path.is_empty() {
                    disallow_rules.push(path);
                }
            }
        } else if lower.starts_with("crawl-delay:") {
            if let Some(val) = line.split_once(':').and_then(|(_, v)| v.trim().parse::<f64>().ok()) {
                crawl_delay = Some(val);
            }
        }
    }

    Some(RobotsDiscovery {
        found: true,
        sitemap_urls,
        disallow_rules,
        crawl_delay,
    })
}

async fn probe_sitemap(client: &Client, origin: &str) -> Option<SitemapDiscovery> {
    let url = format!("{origin}/sitemap.xml");
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let text = resp.text().await.ok()?;

    let mut total_urls = 0usize;
    let mut product_urls = 0usize;
    let mut collection_urls = 0usize;
    let mut page_urls = 0usize;
    let mut blog_urls = 0usize;
    let mut other_urls = 0usize;
    let mut child_sitemaps = Vec::new();

    // Check if this is a sitemap index
    let lower = text.to_lowercase();
    if lower.contains("<sitemapindex") {
        // Extract child sitemap URLs
        let mut search_from = 0;
        while let Some(loc_start) = lower[search_from..].find("<loc>") {
            let abs_start = search_from + loc_start + 5;
            if let Some(loc_end) = lower[abs_start..].find("</loc>") {
                let child_url = text[abs_start..abs_start + loc_end].trim().to_string();
                child_sitemaps.push(child_url.clone());

                // Categorize child sitemap by name
                let child_lower = child_url.to_lowercase();
                if child_lower.contains("product") {
                    product_urls += 100; // estimate
                } else if child_lower.contains("collection") || child_lower.contains("categor") {
                    collection_urls += 20;
                } else if child_lower.contains("blog") || child_lower.contains("article") || child_lower.contains("post") {
                    blog_urls += 50;
                } else if child_lower.contains("page") {
                    page_urls += 20;
                } else {
                    other_urls += 50;
                }

                search_from = abs_start + loc_end;
            } else {
                break;
            }
        }

        // Try to fetch one child sitemap for real counts (cap effort)
        if let Some(first_child) = child_sitemaps.first() {
            if let Ok(child_resp) = client.get(first_child).send().await {
                if child_resp.status().is_success() {
                    if let Ok(child_text) = child_resp.text().await {
                        let child_count = child_text.to_lowercase().matches("<url>").count();
                        if child_count > 0 {
                            // Scale estimate: first child count * number of child sitemaps
                            let child_lower = first_child.to_lowercase();
                            if child_lower.contains("product") {
                                product_urls = child_count;
                            }
                        }
                    }
                }
            }
        }

        total_urls = product_urls + collection_urls + page_urls + blog_urls + other_urls;
    } else {
        // Regular sitemap — count <url> entries
        let mut search_from = 0;
        while let Some(loc_start) = lower[search_from..].find("<loc>") {
            let abs_start = search_from + loc_start + 5;
            if let Some(loc_end) = lower[abs_start..].find("</loc>") {
                let entry_url = &text[abs_start..abs_start + loc_end];
                let entry_lower = entry_url.to_lowercase();
                total_urls += 1;

                if entry_lower.contains("/product") || entry_lower.contains("/p/") {
                    product_urls += 1;
                } else if entry_lower.contains("/collection") || entry_lower.contains("/categor") || entry_lower.contains("/c/") {
                    collection_urls += 1;
                } else if entry_lower.contains("/blog") || entry_lower.contains("/article") || entry_lower.contains("/post") {
                    blog_urls += 1;
                } else if entry_lower.contains("/page") {
                    page_urls += 1;
                } else {
                    other_urls += 1;
                }

                search_from = abs_start + loc_end;
            } else {
                break;
            }
        }
    }

    if total_urls == 0 && child_sitemaps.is_empty() {
        return None;
    }

    Some(SitemapDiscovery {
        total_urls,
        product_urls,
        collection_urls,
        page_urls,
        blog_urls,
        other_urls,
        child_sitemaps,
    })
}

async fn probe_shopify(client: &Client, origin: &str) -> Option<ShopifyDiscovery> {
    // Products
    let products_url = format!("{origin}/products.json?limit=1");
    let product_resp = client.get(&products_url).send().await.ok()?;
    if !product_resp.status().is_success() {
        return None;
    }
    let product_json: serde_json::Value = product_resp.json().await.ok()?;
    let products = product_json.get("products")?.as_array()?;

    // Extract fields from first product
    let product_fields = if let Some(first) = products.first() {
        extract_json_keys(first, "")
    } else {
        Vec::new()
    };
    let example_product = products.first().cloned();

    // Count total products by paginating (cap at 10 pages = 2500)
    let mut product_count = 0usize;
    for page in 1..=10 {
        let page_url = format!("{origin}/products.json?limit=250&page={page}");
        match client.get(&page_url).send().await {
            Ok(resp) if resp.status().is_success() => {
                match resp.json::<serde_json::Value>().await {
                    Ok(json) => {
                        if let Some(prods) = json.get("products").and_then(|v| v.as_array()) {
                            if prods.is_empty() {
                                break;
                            }
                            product_count += prods.len();
                            if prods.len() < 250 {
                                break; // last page
                            }
                        } else {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            _ => break,
        }
    }

    // Collections
    let collection_count = probe_shopify_endpoint_count(client, origin, "collections").await;

    // Pages
    let page_count = probe_shopify_endpoint_count(client, origin, "pages").await;

    Some(ShopifyDiscovery {
        product_count,
        collection_count,
        page_count,
        product_fields,
        example_product,
    })
}

/// Light Shopify probe — just check if /products.json exists (for non-detected stores).
async fn probe_shopify_light(client: &Client, origin: &str) -> Option<ShopifyDiscovery> {
    let url = format!("{origin}/products.json?limit=1");
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: serde_json::Value = resp.json().await.ok()?;
    let products = json.get("products")?.as_array()?;
    if products.is_empty() {
        return None;
    }

    // Found Shopify — do full probe
    probe_shopify(client, origin).await
}

async fn probe_shopify_endpoint_count(client: &Client, origin: &str, endpoint: &str) -> usize {
    let url = format!("{origin}/{endpoint}.json?limit=250");
    match client.get(&url).send().await {
        Ok(resp) if resp.status().is_success() => {
            match resp.json::<serde_json::Value>().await {
                Ok(json) => {
                    json.get(endpoint)
                        .and_then(|v| v.as_array())
                        .map(|a| a.len())
                        .unwrap_or(0)
                }
                Err(_) => 0,
            }
        }
        _ => 0,
    }
}

async fn probe_wordpress(client: &Client, origin: &str, check_woo: bool) -> Option<WordPressDiscovery> {
    let posts_url = format!("{origin}/wp-json/wp/v2/posts?per_page=1");
    let resp = client.get(&posts_url).send().await.ok()?;

    let has_rest_api = resp.status().is_success();
    let post_count = if has_rest_api {
        // X-WP-Total header gives total count
        resp.headers()
            .get("x-wp-total")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<usize>().ok())
    } else {
        None
    };

    let (has_woocommerce, woo_product_count) = if check_woo {
        let woo_url = format!("{origin}/wp-json/wc/v3/products?per_page=1");
        match client.get(&woo_url).send().await {
            Ok(woo_resp) if woo_resp.status().is_success() => {
                let count = woo_resp.headers()
                    .get("x-wp-total")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<usize>().ok());
                (true, count)
            }
            _ => (false, None),
        }
    } else {
        (false, None)
    };

    if !has_rest_api && !has_woocommerce {
        return None;
    }

    Some(WordPressDiscovery {
        has_rest_api,
        post_count,
        has_woocommerce,
        woo_product_count,
    })
}

/// Extract all top-level + one-deep keys from a JSON value for field discovery.
fn extract_json_keys(value: &serde_json::Value, prefix: &str) -> Vec<String> {
    let mut keys = Vec::new();
    if let Some(obj) = value.as_object() {
        for (key, val) in obj {
            let full_key = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{prefix}.{key}")
            };

            match val {
                serde_json::Value::Array(arr) => {
                    keys.push(format!("{full_key}[]"));
                    // Descend into first element for nested fields
                    if prefix.is_empty() {
                        if let Some(first) = arr.first() {
                            if first.is_object() {
                                let nested = extract_json_keys(first, &format!("{full_key}[]"));
                                keys.extend(nested);
                            }
                        }
                    }
                }
                serde_json::Value::Object(_) if prefix.is_empty() => {
                    keys.push(full_key.clone());
                    let nested = extract_json_keys(val, &full_key);
                    keys.extend(nested);
                }
                _ => {
                    keys.push(full_key);
                }
            }
        }
    }
    keys
}

// ─── Known API Database ─────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum ApiType {
    GraphQL,
    RestApi,
    WebSocket,
    RssFeed,
    PublicJson,
    Blocked,
}

#[derive(Debug, Clone)]
pub struct ApiEndpoint {
    pub url_template: &'static str,
    pub method: &'static str,
    pub data_type: &'static str,
    pub needs_auth: bool,
    pub min_level: &'static str,
}

#[derive(Debug, Clone)]
pub struct KnownApi {
    pub domain_patterns: Vec<&'static str>,
    pub name: &'static str,
    pub api_type: ApiType,
    pub endpoints: Vec<ApiEndpoint>,
    pub auth_required: bool,
    pub notes: &'static str,
    pub antibot: Option<&'static str>,
    pub fallback_message: Option<&'static str>,
}

fn get_known_apis() -> Vec<KnownApi> {
    vec![
        // ── H-E-B ──
        KnownApi {
            domain_patterns: vec!["heb.com", "heb-ecom-api"],
            name: "H-E-B GraphQL",
            api_type: ApiType::GraphQL,
            endpoints: vec![
                ApiEndpoint {
                    url_template: "https://api-edge.heb-ecom-api.hebdigital-prd.com/graphql",
                    method: "POST",
                    data_type: "products",
                    needs_auth: false,
                    min_level: "L1",
                },
            ],
            auth_required: false,
            notes: "Bypasses Incapsula WAF. 44K+ products with store-specific pricing.",
            antibot: Some("Incapsula (bypassed via API)"),
            fallback_message: None,
        },

        // ── Kroger ──
        KnownApi {
            domain_patterns: vec!["kroger.com", "kroger.co"],
            name: "Kroger API",
            api_type: ApiType::Blocked,
            endpoints: vec![
                ApiEndpoint {
                    url_template: "https://www.kroger.com/atlas/v1/product/v2/products",
                    method: "GET",
                    data_type: "products",
                    needs_auth: true,
                    min_level: "L3",
                },
            ],
            auth_required: true,
            notes: "Developer portal requires partnership application.",
            antibot: Some("Akamai"),
            fallback_message: Some("Kroger blocks API access. Use L3 Deep with Akamai cookie farm."),
        },

        // ── Target ──
        KnownApi {
            domain_patterns: vec!["target.com"],
            name: "Target Redsky",
            api_type: ApiType::RestApi,
            endpoints: vec![
                ApiEndpoint {
                    url_template: "https://redsky.target.com/redsky_aggregations/v1/web/plp_search_v2?key=9f36aeafbe60771e321a5cc55a267d38e2578b93&channel=WEB&count=24&default_purchasability_filter=true&keyword=grocery&offset=0&page=%2Fs%2Fgrocery&pricing_store_id=2868&scheduled_delivery_store_id=2868&store_ids=2868",
                    method: "GET",
                    data_type: "products",
                    needs_auth: false,
                    min_level: "L1",
                },
            ],
            auth_required: false,
            notes: "API key is public (embedded in frontend JS). Full product catalog with prices.",
            antibot: None,
            fallback_message: None,
        },

        // ── Walmart ──
        KnownApi {
            domain_patterns: vec!["walmart.com"],
            name: "Walmart",
            api_type: ApiType::Blocked,
            endpoints: vec![
                ApiEndpoint {
                    url_template: "https://www.walmart.com/orchestra/home/graphql/search",
                    method: "POST",
                    data_type: "products",
                    needs_auth: true,
                    min_level: "L4",
                },
            ],
            auth_required: true,
            notes: "Affiliate API limited to 5K/day. Main site heavily protected.",
            antibot: Some("PerimeterX"),
            fallback_message: Some("Walmart uses PerimeterX. Use L4 Full with residential proxy."),
        },

        // ── Costco ──
        KnownApi {
            domain_patterns: vec!["costco.com"],
            name: "Costco",
            api_type: ApiType::Blocked,
            endpoints: vec![
                ApiEndpoint {
                    url_template: "https://www.costco.com/CatalogSearch?keyword=grocery&dept=All",
                    method: "GET",
                    data_type: "products",
                    needs_auth: false,
                    min_level: "L3",
                },
            ],
            auth_required: false,
            notes: "Cloudflare protected. Requires warmup + cookie farm.",
            antibot: Some("Cloudflare"),
            fallback_message: Some("Costco uses Cloudflare. Use L3 Deep with warmup + cookie farm."),
        },

        // ── TradingView ──
        KnownApi {
            domain_patterns: vec!["tradingview.com"],
            name: "TradingView",
            api_type: ApiType::RestApi,
            endpoints: vec![
                ApiEndpoint {
                    url_template: "https://scanner.tradingview.com/america/scan",
                    method: "POST",
                    data_type: "stocks",
                    needs_auth: false,
                    min_level: "L1",
                },
            ],
            auth_required: false,
            notes: "Scanner API is unauthenticated POST. WebSocket requires free account for L3.",
            antibot: None,
            fallback_message: None,
        },

        // ── Yahoo Finance ──
        KnownApi {
            domain_patterns: vec!["finance.yahoo.com", "yahoo.com/finance"],
            name: "Yahoo Finance",
            api_type: ApiType::PublicJson,
            endpoints: vec![
                ApiEndpoint {
                    url_template: "https://query1.finance.yahoo.com/v8/finance/chart/AAPL?interval=1d&range=1mo",
                    method: "GET",
                    data_type: "stock_chart",
                    needs_auth: false,
                    min_level: "L1",
                },
            ],
            auth_required: false,
            notes: "Public JSON API. Replace AAPL with any ticker symbol.",
            antibot: None,
            fallback_message: None,
        },

        // ── Zillow ──
        KnownApi {
            domain_patterns: vec!["zillow.com"],
            name: "Zillow",
            api_type: ApiType::Blocked,
            endpoints: vec![
                ApiEndpoint {
                    url_template: "https://www.zillow.com/search/GetSearchPageState.htm",
                    method: "GET",
                    data_type: "listings",
                    needs_auth: false,
                    min_level: "L3",
                },
            ],
            auth_required: false,
            notes: "Cloudflare protected. Zestimate data available via unofficial endpoints.",
            antibot: Some("Cloudflare"),
            fallback_message: Some("Zillow uses Cloudflare. Use L3+ with cookie farm for listing data."),
        },

        // ── Reddit ──
        KnownApi {
            domain_patterns: vec!["reddit.com"],
            name: "Reddit",
            api_type: ApiType::PublicJson,
            endpoints: vec![
                ApiEndpoint {
                    url_template: "https://www.reddit.com/r/all.json?limit=25",
                    method: "GET",
                    data_type: "posts",
                    needs_auth: false,
                    min_level: "L1",
                },
            ],
            auth_required: false,
            notes: "Append .json to any Reddit URL. OAuth API at oauth.reddit.com for 100 req/min.",
            antibot: None,
            fallback_message: None,
        },

        // ── Amazon / Whole Foods ──
        KnownApi {
            domain_patterns: vec!["amazon.com", "wholefoodsmarket.com"],
            name: "Amazon",
            api_type: ApiType::Blocked,
            endpoints: vec![
                ApiEndpoint {
                    url_template: "https://www.amazon.com/s?k=grocery",
                    method: "GET",
                    data_type: "products",
                    needs_auth: false,
                    min_level: "L4",
                },
            ],
            auth_required: false,
            notes: "Heavy anti-bot. wholefoodsmarket.com 301s to Amazon.",
            antibot: Some("Amazon WAF"),
            fallback_message: Some("Amazon uses advanced WAF. Use L4 Full with residential proxy + browser."),
        },
    ]
}

/// Probe known APIs for a domain. Called during discovery alongside Shopify/sitemap probes.
pub async fn probe_known_apis(domain: &str, client: &Client) -> Vec<DataSource> {
    let known = get_known_apis();
    let mut sources = Vec::new();

    for api in &known {
        if !api.domain_patterns.iter().any(|p| domain.contains(p)) {
            continue;
        }

        // For blocked APIs, immediately report them without probing
        if matches!(api.api_type, ApiType::Blocked) {
            for endpoint in &api.endpoints {
                let msg = api.fallback_message.unwrap_or("API access blocked at this level.");
                sources.push(DataSource {
                    name: format!("{} -- BLOCKED", api.name),
                    url: endpoint.url_template.to_string(),
                    item_count: 0,
                    fields: vec![],
                    accessible: false,
                    sample_value: Some(format!(
                        "Requires {}. {}{}",
                        endpoint.min_level,
                        msg,
                        api.antibot.map(|a| format!(" Anti-bot: {a}.")).unwrap_or_default()
                    )),
                });
            }
            continue;
        }

        // For non-blocked APIs, try probing each endpoint
        for endpoint in &api.endpoints {
            let url = endpoint.url_template.to_string();

            let result = if endpoint.method == "POST" {
                // For POST endpoints (GraphQL, TradingView scanner), send a minimal body
                let body = match api.name {
                    "H-E-B GraphQL" => {
                        r#"{"operationName":"ProductSearch","variables":{"query":"milk","store":"166","limit":1},"query":"query ProductSearch($query:String!,$store:String!,$limit:Int){searchProducts(query:$query,storeId:$store,limit:$limit){products{name upc price{regular}}}}"}"#
                    }
                    "TradingView" => {
                        r#"{"filter":[{"left":"market_cap_basic","operation":"nempty"}],"symbols":{"query":{"types":["stock"]}},"columns":["name","close","market_cap_basic"],"range":[0,1]}"#
                    }
                    _ => "{}",
                };
                client
                    .post(&url)
                    .header("Content-Type", "application/json")
                    .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
                    .body(body.to_string())
                    .timeout(std::time::Duration::from_secs(10))
                    .send()
                    .await
            } else {
                client
                    .get(&url)
                    .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
                    .timeout(std::time::Duration::from_secs(10))
                    .send()
                    .await
            };

            match result {
                Ok(resp) if resp.status().is_success() => {
                    // API works -- try to extract item count and fields
                    let (item_count, fields, sample) = match resp.json::<serde_json::Value>().await {
                        Ok(json) => parse_api_response(&json, endpoint.data_type, api.name),
                        Err(_) => (0, vec![], None),
                    };

                    sources.push(DataSource {
                        name: format!("{} ({})", api.name, endpoint.data_type),
                        url: url.clone(),
                        item_count: if item_count > 0 { item_count } else { 1 },
                        fields,
                        accessible: true,
                        sample_value: sample.or_else(|| Some(format!(
                            "API Available at {}. {}",
                            endpoint.min_level,
                            api.notes
                        ))),
                    });
                }
                Ok(resp) => {
                    let status = resp.status();
                    let msg = api.fallback_message.unwrap_or("API returned non-success status.");
                    sources.push(DataSource {
                        name: format!("{} -- BLOCKED ({})", api.name, status.as_u16()),
                        url: url.clone(),
                        item_count: 0,
                        fields: vec![],
                        accessible: false,
                        sample_value: Some(format!(
                            "Try {} for access. {}{}",
                            endpoint.min_level,
                            msg,
                            api.antibot.map(|a| format!(" Anti-bot: {a}.")).unwrap_or_default()
                        )),
                    });
                }
                Err(e) => {
                    tracing::debug!("Known API probe failed for {}: {e}", api.name);
                    // Network error -- report as blocked
                    sources.push(DataSource {
                        name: format!("{} -- UNREACHABLE", api.name),
                        url: url.clone(),
                        item_count: 0,
                        fields: vec![],
                        accessible: false,
                        sample_value: Some(format!(
                            "Connection failed. Try {} with proxy.{}",
                            endpoint.min_level,
                            api.antibot.map(|a| format!(" Anti-bot: {a}.")).unwrap_or_default()
                        )),
                    });
                }
            }
        }
    }

    sources
}

/// Parse an API response to extract item count, field names, and a sample value.
fn parse_api_response(
    json: &serde_json::Value,
    data_type: &str,
    api_name: &str,
) -> (usize, Vec<String>, Option<String>) {
    // Try common response structures

    // H-E-B GraphQL: data.searchProducts.products[]
    if api_name.contains("H-E-B") {
        if let Some(products) = json
            .pointer("/data/searchProducts/products")
            .and_then(|v| v.as_array())
        {
            let count = products.len();
            let fields = products.first()
                .map(|p| extract_json_keys(p, ""))
                .unwrap_or_default();
            let sample = products.first()
                .and_then(|p| p.get("name"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            return (count, fields, sample);
        }
    }

    // Target Redsky: data.search.products[]
    if api_name.contains("Target") {
        if let Some(products) = json
            .pointer("/data/search/products")
            .and_then(|v| v.as_array())
        {
            let count = json.pointer("/data/search/search_response/typed_metadata/total_num_results")
                .and_then(|v| v.as_u64())
                .map(|n| n as usize)
                .unwrap_or(products.len());
            let fields = products.first()
                .map(|p| extract_json_keys(p, ""))
                .unwrap_or_default();
            let sample = products.first()
                .and_then(|p| p.pointer("/item/product_description/title"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            return (count, fields, sample);
        }
    }

    // TradingView scanner: data[]
    if api_name.contains("TradingView") {
        if let Some(data) = json.get("data").and_then(|v| v.as_array()) {
            let total = json.get("totalCount").and_then(|v| v.as_u64()).unwrap_or(data.len() as u64) as usize;
            let sample = data.first()
                .and_then(|d| d.get("d"))
                .and_then(|d| d.as_array())
                .and_then(|arr| arr.first())
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            return (total, vec!["name".into(), "close".into(), "market_cap".into()], sample);
        }
    }

    // Yahoo Finance: chart.result[]
    if api_name.contains("Yahoo") {
        if let Some(result) = json.pointer("/chart/result") .and_then(|v| v.as_array()) {
            let count = result.len();
            let fields = vec!["timestamp".into(), "open".into(), "high".into(), "low".into(), "close".into(), "volume".into()];
            let sample = result.first()
                .and_then(|r| r.pointer("/meta/symbol"))
                .and_then(|v| v.as_str())
                .map(|s| format!("Chart data for {s}"));
            return (count, fields, sample);
        }
    }

    // Reddit: data.children[]
    if api_name.contains("Reddit") {
        if let Some(children) = json.pointer("/data/children").and_then(|v| v.as_array()) {
            let count = children.len();
            let total = json.pointer("/data/dist").and_then(|v| v.as_u64()).unwrap_or(count as u64) as usize;
            let fields = vec!["title".into(), "author".into(), "score".into(), "num_comments".into(), "url".into(), "subreddit".into()];
            let sample = children.first()
                .and_then(|c| c.pointer("/data/title"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            return (total, fields, sample);
        }
    }

    // Generic: try to find an array in the top-level response
    if let Some(obj) = json.as_object() {
        for (key, val) in obj {
            if let Some(arr) = val.as_array() {
                if !arr.is_empty() {
                    let fields = arr.first()
                        .map(|item| extract_json_keys(item, ""))
                        .unwrap_or_default();
                    return (arr.len(), fields, Some(format!("{} items in '{key}'", arr.len())));
                }
            }
        }
    }

    // Single object response
    if json.is_object() {
        let fields = extract_json_keys(json, "");
        return (1, fields, None);
    }

    (0, vec![], None)
}

fn extract_origin(url: &str) -> String {
    // Given "https://example.com/some/path" → "https://example.com"
    if let Some(scheme_end) = url.find("://") {
        let after_scheme = &url[scheme_end + 3..];
        if let Some(slash) = after_scheme.find('/') {
            url[..scheme_end + 3 + slash].to_string()
        } else {
            url.to_string()
        }
    } else {
        format!("https://{url}")
    }
}
