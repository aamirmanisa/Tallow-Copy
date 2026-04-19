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

    // Run all probes concurrently
    let (robots, sitemap, shopify, wordpress) = tokio::join!(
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
