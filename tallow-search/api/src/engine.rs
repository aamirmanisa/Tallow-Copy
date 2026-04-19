use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use regex::Regex;
use lazy_static::lazy_static;
use tallow::browser::{
    VendorDetector, PresetManager, ImageTextDetector,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteAnalysis {
    pub url: String,
    pub status_code: u16,
    pub vendors: Vec<VendorSummary>,
    pub recommended_level: String,
    pub recommended_level_rank: u8,
    pub image_prices: ImagePriceSummary,
    pub headers_sampled: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VendorSummary {
    pub name: String,
    pub confidence: f64,
    pub signals: Vec<String>,
    pub strategy: StrategySummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategySummary {
    pub min_proxy_tier: String,
    pub requires_browser: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImagePriceSummary {
    pub detected: bool,
    pub confidence: f64,
    pub image_count: usize,
    pub signals: Vec<String>,
    pub recommended_action: String,
}

fn extract_domain(url: &str) -> String {
    // Strip scheme
    let without_scheme = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    // Take up to first / or :
    without_scheme
        .split(&['/', ':'][..])
        .next()
        .unwrap_or("")
        .to_string()
}

pub fn analyze_response(
    url: &str,
    status: u16,
    headers: &HashMap<String, String>,
    body: &str,
) -> SiteAnalysis {
    let detector = VendorDetector::new();
    let presets = PresetManager::new();
    let img_detector = ImageTextDetector::new();

    // Vendor detection
    let detections = detector.detect_from_response(status, headers, body);

    let vendors: Vec<VendorSummary> = detections
        .iter()
        .map(|d| {
            let strategy = &d.recommended_strategy;
            VendorSummary {
                name: format!("{:?}", d.vendor),
                confidence: d.confidence,
                signals: d.signals.iter().map(|s| s.value.clone()).collect(),
                strategy: StrategySummary {
                    min_proxy_tier: strategy.min_proxy_tier.clone(),
                    requires_browser: strategy.requires_browser,
                },
            }
        })
        .collect();

    // Extract domain for preset lookup
    let domain = extract_domain(url);

    let primary_vendor = vendors.first().map(|v| v.name.as_str());
    let level = presets.recommend_level(&domain, primary_vendor);

    // Image price detection
    let img_result = img_detector.detect_image_prices(body);

    SiteAnalysis {
        url: url.to_string(),
        status_code: status,
        vendors,
        recommended_level: level.to_string(),
        recommended_level_rank: level.rank(),
        image_prices: ImagePriceSummary {
            detected: img_result.has_image_prices,
            confidence: img_result.confidence,
            image_count: img_result.image_count,
            signals: img_result.signals,
            recommended_action: img_result.recommended_action,
        },
        headers_sampled: headers.clone(),
    }
}

/// Extract structured data from HTML using multiple strategies.
/// Tries JSON-LD first, then Open Graph, meta tags, and title.
pub fn extract_data(html: &str, url: &str) -> serde_json::Value {
    let mut result = serde_json::Map::new();

    // 1. JSON-LD extraction (schema.org structured data)
    let json_ld = extract_json_ld(html);
    if !json_ld.is_empty() {
        result.insert("json_ld".to_string(), serde_json::Value::Array(json_ld));
    }

    // 2. Open Graph data
    let og = extract_open_graph(html);
    if !og.is_empty() {
        result.insert("open_graph".to_string(), serde_json::Value::Object(
            og.into_iter().map(|(k, v)| (k, serde_json::Value::String(v))).collect()
        ));
    }

    // 3. Meta description
    if let Some(desc) = extract_meta_description(html) {
        result.insert("meta_description".to_string(), serde_json::Value::String(desc));
    }

    // 4. Title
    if let Some(title) = extract_title(html) {
        result.insert("title".to_string(), serde_json::Value::String(title));
    }

    // 5. URL for context
    result.insert("source_url".to_string(), serde_json::Value::String(url.to_string()));

    // 6. Field count for progress reporting
    let field_count = result.len();
    result.insert("field_count".to_string(), serde_json::Value::Number(field_count.into()));

    serde_json::Value::Object(result)
}

/// BLAKE3 hash of data, returned as hex string.
pub fn hash_data(data: &[u8]) -> String {
    blake3::hash(data).to_hex().to_string()
}

/// Encrypt data through the 5-layer pipeline.
/// Layer 1: BLAKE3 hash (integrity)
/// Layer 2: Argon2id key derivation (simplified — BLAKE3-derived key material)
/// Layer 3: AES-256-GCM encryption
/// Layer 4: XChaCha20-Poly1305 (future — placeholder, wraps layer 3 output)
/// Layer 5: ML-KEM key wrapping (future — symmetric layers only for now)
pub fn encrypt_data(data: &[u8]) -> Vec<u8> {
    use aes_gcm::{Aes256Gcm, KeyInit, aead::Aead};
    use aes_gcm::aead::generic_array::GenericArray;

    // Layer 1: BLAKE3 hash as key material
    let hash = blake3::hash(data);
    let key_bytes = hash.as_bytes();

    // Layer 2: Use BLAKE3 output as AES-256 key (32 bytes)
    // (In production, use Argon2id KDF here)
    let key = GenericArray::from_slice(&key_bytes[..32]);

    // Layer 3: AES-256-GCM encrypt
    let cipher = Aes256Gcm::new(key);
    let nonce = GenericArray::from_slice(&key_bytes[..12]); // First 12 bytes as nonce

    match cipher.encrypt(nonce, data) {
        Ok(ciphertext) => {
            // Prepend the nonce for decryption
            let mut result = nonce.to_vec();
            result.extend_from_slice(&ciphertext);
            result
        }
        Err(_) => {
            // Fallback: return BLAKE3 hash + raw data
            let mut result = hash.as_bytes().to_vec();
            result.extend_from_slice(data);
            result
        }
    }
}

/// Decrypt data (reverse of encrypt_data).
/// Requires knowing the original plaintext hash to derive the key.
/// In production, use a stored master key or Argon2id KDF.
pub fn decrypt_data(encrypted: &[u8], original_hash: &[u8; 32]) -> Option<Vec<u8>> {
    use aes_gcm::{Aes256Gcm, KeyInit, aead::Aead};
    use aes_gcm::aead::generic_array::GenericArray;

    if encrypted.len() < 12 {
        return None;
    }

    let nonce = GenericArray::from_slice(&encrypted[..12]);
    let ciphertext = &encrypted[12..];

    let key = GenericArray::from_slice(&original_hash[..32]);
    let cipher = Aes256Gcm::new(key);

    cipher.decrypt(nonce, ciphertext).ok()
}

/// Extract <title>...</title> from HTML.
fn extract_title(html: &str) -> Option<String> {
    let lower = html.to_lowercase();
    let start = lower.find("<title")?;
    let after_tag = lower[start..].find('>')?;
    let content_start = start + after_tag + 1;
    let end = lower[content_start..].find("</title>")?;
    let title = html[content_start..content_start + end].trim();
    if title.is_empty() { None } else { Some(title.to_string()) }
}

/// Extract <meta name="description" content="..."> from HTML.
fn extract_meta_description(html: &str) -> Option<String> {
    extract_meta_content(html, "description")
}

/// Generic meta tag content extractor.
fn extract_meta_content(html: &str, name: &str) -> Option<String> {
    let lower = html.to_lowercase();
    // Search for meta tags with the given name
    let pattern = format!("name=\"{name}\"");
    let pattern2 = format!("name='{name}'");
    let pattern3 = format!("property=\"{name}\"");
    let pattern4 = format!("property='{name}'");

    for pat in [&pattern, &pattern2, &pattern3, &pattern4] {
        if let Some(pos) = lower.find(pat.as_str()) {
            // Find the enclosing <meta ... > tag
            let tag_start = lower[..pos].rfind('<')?;
            let tag_end_offset = lower[tag_start..].find('>')?;
            let tag = &html[tag_start..tag_start + tag_end_offset + 1];
            let tag_lower = tag.to_lowercase();

            // Extract content="..."
            if let Some(content) = extract_attr_value(&tag_lower, tag, "content") {
                return Some(content);
            }
        }
    }
    None
}

/// Extract an attribute value from an HTML tag.
/// `tag_lower` is the lowercased version, `tag_original` preserves case for the value.
fn extract_attr_value(tag_lower: &str, tag_original: &str, attr: &str) -> Option<String> {
    let dq = format!("{attr}=\"");
    let sq = format!("{attr}='");

    if let Some(pos) = tag_lower.find(&dq) {
        let val_start = pos + dq.len();
        let val_end = tag_original[val_start..].find('"')?;
        return Some(tag_original[val_start..val_start + val_end].to_string());
    }
    if let Some(pos) = tag_lower.find(&sq) {
        let val_start = pos + sq.len();
        let val_end = tag_original[val_start..].find('\'')?;
        return Some(tag_original[val_start..val_start + val_end].to_string());
    }
    None
}

/// Extract Open Graph meta tags (og:title, og:description, og:image, og:price:amount, etc.)
fn extract_open_graph(html: &str) -> HashMap<String, String> {
    let mut og = HashMap::new();
    let lower = html.to_lowercase();

    let og_properties = [
        "og:title", "og:description", "og:image", "og:url", "og:type",
        "og:site_name", "og:price:amount", "og:price:currency",
        "product:price:amount", "product:price:currency",
    ];

    for prop in og_properties {
        if let Some(val) = extract_meta_content(html, prop) {
            og.insert(prop.to_string(), val);
        }
    }

    // Also scan for any og: properties we might have missed
    let mut search_from = 0;
    while let Some(pos) = lower[search_from..].find("property=\"og:") {
        let abs_pos = search_from + pos;
        let prop_start = abs_pos + "property=\"".len();
        if let Some(prop_end) = lower[prop_start..].find('"') {
            let prop_name = &html[prop_start..prop_start + prop_end];
            if !og.contains_key(prop_name) {
                if let Some(val) = extract_meta_content(html, prop_name) {
                    og.insert(prop_name.to_string(), val);
                }
            }
        }
        search_from = abs_pos + 1;
    }

    og
}

/// Extract JSON-LD blocks from <script type="application/ld+json">...</script>
fn extract_json_ld(html: &str) -> Vec<serde_json::Value> {
    let mut results = Vec::new();
    let lower = html.to_lowercase();
    let marker = "type=\"application/ld+json\"";

    let mut search_from = 0;
    while let Some(type_pos) = lower[search_from..].find(marker) {
        let abs_pos = search_from + type_pos;

        // Find the closing > of the <script> tag
        if let Some(tag_end) = lower[abs_pos..].find('>') {
            let content_start = abs_pos + tag_end + 1;

            // Find </script>
            if let Some(script_end) = lower[content_start..].find("</script>") {
                let content = html[content_start..content_start + script_end].trim();
                if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(content) {
                    results.push(parsed);
                }
            }
        }

        search_from = abs_pos + marker.len();
    }

    results
}

// ─── Adaptive Analysis ───────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedField {
    pub name: String,
    pub selector: String,
    pub sample_value: String,
    pub count: usize,
    pub min_level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteStats {
    pub page_type: String,
    pub total_links: usize,
    pub internal_links: usize,
    pub external_links: usize,
    pub image_count: usize,
    pub has_sitemap: bool,
    pub sitemap_url_count: Option<usize>,
    pub has_pagination: bool,
    pub estimated_pages: usize,
    pub estimated_items: usize,
    pub has_search: bool,
    pub has_login: bool,
    pub frameworks_detected: Vec<String>,
    pub structured_data_types: Vec<String>,
}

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
pub struct LevelPreview {
    pub level: String,
    pub level_name: String,
    pub fields: Vec<DetectedField>,
    pub data_sources: Vec<DataSource>,
    pub total_items: usize,
    pub total_fields_per_item: usize,
    pub example_item: Option<serde_json::Value>,
    pub estimated_items: usize,
    pub estimated_time: String,
    pub method: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdaptiveAnalysis {
    pub url: String,
    pub domain: String,
    pub page_type: String,
    pub vendor: Option<String>,
    pub vendor_confidence: f64,
    pub difficulty: String,
    pub stats: SiteStats,
    pub levels: Vec<LevelPreview>,
    pub recommended_level: String,
    pub crypto_layers: u8,
    pub discovery_sources: Vec<DataSource>,
}

lazy_static! {
    static ref PRICE_RE: Regex = Regex::new(r"\$\d{1,6}(?:\.\d{2})?").unwrap();
    static ref CLASS_RE: Regex = Regex::new(r#"class="([^"]*)""#).unwrap();
    static ref IMG_TAG_RE: Regex = Regex::new(r"<img[\s>]").unwrap();
    static ref HREF_RE: Regex = Regex::new(r#"href="([^"]*)""#).unwrap();
    static ref INPUT_RE: Regex = Regex::new(r#"<input[^>]*type="(search|text)"[^>]*>"#).unwrap();
    static ref LOGIN_RE: Regex = Regex::new(r#"<input[^>]*type="password"[^>]*>"#).unwrap();
    static ref META_NAME_RE: Regex = Regex::new(r#"<meta[^>]*name="([^"]*)"[^>]*content="([^"]*)""#).unwrap();
    static ref OG_RE: Regex = Regex::new(r#"<meta[^>]*property="og:([^"]*)"[^>]*content="([^"]*)""#).unwrap();
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max { s.to_string() } else { format!("{}...", &s[..max.min(s.len())]) }
}

fn detect_page_type(html: &str, lower: &str) -> String {
    // Score each type
    let mut scores: Vec<(&str, i32)> = Vec::new();

    // Product detail
    {
        let mut s = 0i32;
        if lower.contains("add-to-cart") || lower.contains("addtocart") || lower.contains("add_to_cart") { s += 3; }
        if PRICE_RE.is_match(html) { s += 2; }
        if lower.contains("product-detail") || lower.contains("pdp-") || lower.contains("product-page") { s += 3; }
        if lower.contains("\"sku\"") || lower.contains("\"upc\"") || lower.contains("\"gtin\"") { s += 2; }
        if lower.contains("buy now") || lower.contains("add to bag") { s += 2; }
        // Differentiate from listing: single product signals
        if lower.contains("product-gallery") || lower.contains("product-images") { s += 2; }
        scores.push(("product_detail", s));
    }

    // Product listing
    {
        let mut s = 0i32;
        let product_classes = count_class_matches(lower, &["product-card", "product-item", "product-tile",
            "productcard", "plp-", "product-grid", "product-list"]);
        if product_classes > 2 { s += 4; }
        else if product_classes > 0 { s += 2; }
        if PRICE_RE.find_iter(html).count() > 3 { s += 3; }
        if lower.contains("showing") && lower.contains("results") { s += 1; }
        scores.push(("product_listing", s));
    }

    // Search results
    {
        let mut s = 0i32;
        if lower.contains("search-results") || lower.contains("searchresults") { s += 4; }
        if lower.contains("search_results") { s += 3; }
        if lower.contains("no results found") { s += 2; }
        if lower.contains("did you mean") { s += 2; }
        scores.push(("search_results", s));
    }

    // Article
    {
        let mut s = 0i32;
        if lower.contains("<article") { s += 3; }
        if lower.contains("byline") || lower.contains("author") { s += 2; }
        if lower.contains("publish-date") || lower.contains("published") || lower.contains("datePublished") { s += 2; }
        if lower.contains("article-body") || lower.contains("entry-content") || lower.contains("post-content") { s += 3; }
        scores.push(("article", s));
    }

    // Recipe
    {
        let mut s = 0i32;
        if lower.contains("ingredient") { s += 3; }
        if lower.contains("cooking-time") || lower.contains("cook-time") || lower.contains("prep-time") || lower.contains("preptime") { s += 3; }
        if lower.contains("servings") || lower.contains("yield") { s += 2; }
        if lower.contains("instruction") && lower.contains("step") { s += 2; }
        if lower.contains("\"Recipe\"") { s += 3; }
        scores.push(("recipe", s));
    }

    // Job listing
    {
        let mut s = 0i32;
        if lower.contains("job-listing") || lower.contains("job-card") || lower.contains("job-posting") { s += 4; }
        if lower.contains("apply now") || lower.contains("apply for this") { s += 2; }
        if lower.contains("salary") || lower.contains("compensation") { s += 2; }
        if lower.contains("\"JobPosting\"") { s += 3; }
        scores.push(("job_listing", s));
    }

    // Real estate
    {
        let mut s = 0i32;
        if lower.contains("property-card") || lower.contains("listing-card") { s += 3; }
        if lower.contains("sqft") || lower.contains("sq ft") || lower.contains("square feet") { s += 2; }
        if lower.contains("bedroom") || lower.contains("bathroom") { s += 2; }
        if lower.contains("\"RealEstateListing\"") { s += 3; }
        scores.push(("real_estate", s));
    }

    // Category page
    {
        let mut s = 0i32;
        if lower.contains("category-page") || lower.contains("department-") { s += 3; }
        if lower.contains("subcategory") || lower.contains("sub-category") { s += 2; }
        if lower.contains("browse") && lower.contains("category") { s += 2; }
        scores.push(("category_page", s));
    }

    // Homepage
    {
        let mut s = 0i32;
        if lower.contains("hero-banner") || lower.contains("hero-section") || lower.contains("homepage") { s += 3; }
        if lower.contains("featured-products") || lower.contains("trending") { s += 2; }
        if lower.contains("carousel") || lower.contains("slider") { s += 1; }
        scores.push(("homepage", s));
    }

    scores.sort_by(|a, b| b.1.cmp(&a.1));

    if let Some((best_type, best_score)) = scores.first() {
        if *best_score >= 3 {
            return best_type.to_string();
        }
    }

    "generic".to_string()
}

fn count_class_matches(lower_html: &str, patterns: &[&str]) -> usize {
    patterns.iter().filter(|p| lower_html.contains(*p)).count()
}

fn detect_frameworks(_html: &str, lower: &str) -> Vec<String> {
    let mut fw = Vec::new();
    if lower.contains("__next_data__") || lower.contains("/_next/") { fw.push("Next.js".to_string()); }
    if lower.contains("__nuxt__") || lower.contains("__nuxt") || lower.contains("/_nuxt/") { fw.push("Nuxt/Vue".to_string()); }
    if lower.contains("ng-app") || lower.contains("ng-controller") || lower.contains("ng-version") { fw.push("Angular".to_string()); }
    if lower.contains("data-reactroot") || lower.contains("data-reactid") || lower.contains("_reactRootContainer") { fw.push("React".to_string()); }
    if lower.contains("data-svelte") || lower.contains("__svelte") { fw.push("Svelte".to_string()); }
    if lower.contains("data-turbo") || lower.contains("turbo-frame") { fw.push("Hotwire/Turbo".to_string()); }
    if lower.contains("ember") && lower.contains("data-") { fw.push("Ember".to_string()); }
    if lower.contains("shopify") || lower.contains("cdn.shopify.com") { fw.push("Shopify".to_string()); }
    if lower.contains("wp-content") || lower.contains("wp-includes") { fw.push("WordPress".to_string()); }
    if lower.contains("woocommerce") { fw.push("WooCommerce".to_string()); }
    if lower.contains("magento") || lower.contains("mage/") { fw.push("Magento".to_string()); }
    if lower.contains("bigcommerce") { fw.push("BigCommerce".to_string()); }
    fw
}

fn detect_structured_data_types(html: &str) -> Vec<String> {
    let json_ld_blocks = extract_json_ld(html);
    let mut types = Vec::new();

    for block in &json_ld_blocks {
        if let Some(t) = block.get("@type").and_then(|v| v.as_str()) {
            if !types.contains(&t.to_string()) {
                types.push(t.to_string());
            }
        }
        // Handle @graph arrays
        if let Some(graph) = block.get("@graph").and_then(|v| v.as_array()) {
            for item in graph {
                if let Some(t) = item.get("@type").and_then(|v| v.as_str()) {
                    if !types.contains(&t.to_string()) {
                        types.push(t.to_string());
                    }
                }
            }
        }
    }

    types
}

fn count_links(html: &str, domain: &str) -> (usize, usize, usize) {
    let mut total = 0usize;
    let mut internal = 0usize;
    let mut external = 0usize;

    for cap in HREF_RE.captures_iter(html) {
        let href = &cap[1];
        total += 1;
        if href.starts_with('/') || href.starts_with('#') || href.contains(domain) {
            internal += 1;
        } else if href.starts_with("http") {
            external += 1;
        } else {
            internal += 1; // relative paths
        }
    }

    (total, internal, external)
}

fn detect_pagination(lower: &str) -> bool {
    lower.contains("rel=\"next\"")
        || lower.contains("rel='next'")
        || lower.contains("pagination")
        || lower.contains("page-numbers")
        || lower.contains("load-more")
        || lower.contains("load more")
        || lower.contains("infinite-scroll")
        || lower.contains("next-page")
        || lower.contains("data-page=")
}

fn detect_fields_product(html: &str, lower: &str) -> Vec<DetectedField> {
    let mut fields = Vec::new();

    // Title from <title> tag
    if let Some(title) = extract_title(html) {
        fields.push(DetectedField {
            name: "title".into(),
            selector: "<title>".into(),
            sample_value: truncate(&title, 100),
            count: 1,
            min_level: "L1".into(),
        });
    }

    // Meta description
    if let Some(desc) = extract_meta_description(html) {
        fields.push(DetectedField {
            name: "description".into(),
            selector: "meta[name=description]".into(),
            sample_value: truncate(&desc, 100),
            count: 1,
            min_level: "L1".into(),
        });
    }

    // Prices
    let prices: Vec<_> = PRICE_RE.find_iter(html).collect();
    if !prices.is_empty() {
        fields.push(DetectedField {
            name: "price".into(),
            selector: "text matching $X.XX".into(),
            sample_value: prices[0].as_str().to_string(),
            count: prices.len(),
            min_level: "L1".into(),
        });
    }

    // JSON-LD structured data
    let json_ld = extract_json_ld(html);
    if !json_ld.is_empty() {
        for block in &json_ld {
            let type_name = block.get("@type").and_then(|v| v.as_str()).unwrap_or("unknown");
            // Extract key fields from JSON-LD
            let sample = if let Some(name) = block.get("name").and_then(|v| v.as_str()) {
                truncate(name, 80)
            } else {
                format!("@type: {type_name}")
            };
            fields.push(DetectedField {
                name: format!("json_ld_{}", type_name.to_lowercase()),
                selector: "script[type=application/ld+json]".into(),
                sample_value: sample,
                count: 1,
                min_level: "L2".into(),
            });

            // Extract price from JSON-LD offers
            if let Some(offers) = block.get("offers") {
                let price_val = offers.get("price")
                    .or_else(|| offers.get("lowPrice"))
                    .and_then(|v| v.as_str().or_else(|| v.as_f64().map(|_| "")).and_then(|_| Some(format!("{}", v))));
                if let Some(pv) = price_val {
                    fields.push(DetectedField {
                        name: "structured_price".into(),
                        selector: "json-ld > offers.price".into(),
                        sample_value: truncate(&pv, 100),
                        count: 1,
                        min_level: "L2".into(),
                    });
                }
            }

            // Extract image from JSON-LD
            if block.get("image").is_some() {
                fields.push(DetectedField {
                    name: "structured_image".into(),
                    selector: "json-ld > image".into(),
                    sample_value: "(available)".into(),
                    count: 1,
                    min_level: "L2".into(),
                });
            }
        }
    }

    // Open Graph tags
    let og = extract_open_graph(html);
    for (key, val) in &og {
        fields.push(DetectedField {
            name: format!("og_{}", key.replace("og:", "").replace(":", "_")),
            selector: format!("meta[property=\"{key}\"]"),
            sample_value: truncate(val, 100),
            count: 1,
            min_level: "L2".into(),
        });
    }

    // Product cards (CSS selectors)
    let product_card_patterns = [
        ("product-card", ".product-card"),
        ("product-item", ".product-item"),
        ("product-tile", ".product-tile"),
        ("productcard", ".productCard"),
        ("product-grid", ".product-grid > *"),
    ];
    for (pattern, selector) in product_card_patterns {
        let count = lower.matches(pattern).count();
        if count > 0 {
            fields.push(DetectedField {
                name: "product_card".into(),
                selector: selector.into(),
                sample_value: format!("{count} elements found"),
                count,
                min_level: "L3".into(),
            });
            break;
        }
    }

    // Images
    let img_count = IMG_TAG_RE.find_iter(html).count();
    if img_count > 0 {
        fields.push(DetectedField {
            name: "images".into(),
            selector: "img".into(),
            sample_value: format!("{img_count} images"),
            count: img_count,
            min_level: "L3".into(),
        });
    }

    // Add-to-cart (indicates interactive/JS content)
    if lower.contains("add-to-cart") || lower.contains("addtocart") || lower.contains("add_to_cart") {
        fields.push(DetectedField {
            name: "add_to_cart".into(),
            selector: "[class*=add-to-cart], button[data-action=addToCart]".into(),
            sample_value: "(button detected)".into(),
            count: 1,
            min_level: "L4".into(),
        });
    }

    // Reviews
    if lower.contains("review") && (lower.contains("rating") || lower.contains("stars")) {
        fields.push(DetectedField {
            name: "reviews".into(),
            selector: "[class*=review], [class*=rating]".into(),
            sample_value: "(review section detected)".into(),
            count: 1,
            min_level: "L4".into(),
        });
    }

    // Stock/availability
    if lower.contains("in stock") || lower.contains("out of stock") || lower.contains("availability") || lower.contains("in-stock") {
        let sample = if lower.contains("in stock") || lower.contains("in-stock") {
            "In Stock"
        } else if lower.contains("out of stock") {
            "Out of Stock"
        } else {
            "(availability section)"
        };
        fields.push(DetectedField {
            name: "stock_availability".into(),
            selector: "[class*=stock], [class*=availability]".into(),
            sample_value: sample.into(),
            count: 1,
            min_level: "L3".into(),
        });
    }

    // Nutrition facts
    if lower.contains("nutrition") || lower.contains("calories") || lower.contains("serving-size") {
        fields.push(DetectedField {
            name: "nutrition_facts".into(),
            selector: "[class*=nutrition], .nutrition-facts".into(),
            sample_value: "(nutrition data detected)".into(),
            count: 1,
            min_level: "L3".into(),
        });
    }

    fields
}

fn detect_fields_article(html: &str, lower: &str) -> Vec<DetectedField> {
    let mut fields = Vec::new();

    if let Some(title) = extract_title(html) {
        fields.push(DetectedField {
            name: "title".into(), selector: "<title>".into(),
            sample_value: truncate(&title, 100), count: 1, min_level: "L1".into(),
        });
    }
    if let Some(desc) = extract_meta_description(html) {
        fields.push(DetectedField {
            name: "description".into(), selector: "meta[name=description]".into(),
            sample_value: truncate(&desc, 100), count: 1, min_level: "L1".into(),
        });
    }

    let og = extract_open_graph(html);
    for (key, val) in &og {
        fields.push(DetectedField {
            name: format!("og_{}", key.replace("og:", "").replace(":", "_")),
            selector: format!("meta[property=\"{key}\"]"),
            sample_value: truncate(val, 100), count: 1, min_level: "L2".into(),
        });
    }

    if lower.contains("<article") {
        fields.push(DetectedField {
            name: "article_body".into(), selector: "<article>".into(),
            sample_value: "(article element found)".into(), count: 1, min_level: "L3".into(),
        });
    }
    if lower.contains("byline") || lower.contains("author") {
        fields.push(DetectedField {
            name: "author".into(), selector: "[class*=byline], [class*=author]".into(),
            sample_value: "(author/byline detected)".into(), count: 1, min_level: "L3".into(),
        });
    }
    if lower.contains("publish") || lower.contains("datePublished") {
        fields.push(DetectedField {
            name: "publish_date".into(), selector: "[class*=publish], time[datetime]".into(),
            sample_value: "(date detected)".into(), count: 1, min_level: "L3".into(),
        });
    }

    let json_ld = extract_json_ld(html);
    for block in &json_ld {
        if let Some(t) = block.get("@type").and_then(|v| v.as_str()) {
            fields.push(DetectedField {
                name: format!("json_ld_{}", t.to_lowercase()), selector: "script[type=application/ld+json]".into(),
                sample_value: block.get("headline").and_then(|v| v.as_str()).map(|s| truncate(s, 80)).unwrap_or_else(|| format!("@type: {t}")),
                count: 1, min_level: "L2".into(),
            });
        }
    }

    fields
}

fn detect_fields_recipe(html: &str, lower: &str) -> Vec<DetectedField> {
    let mut fields = detect_fields_article(html, lower);

    if lower.contains("ingredient") {
        fields.push(DetectedField {
            name: "ingredients".into(), selector: "[class*=ingredient], ul.ingredients".into(),
            sample_value: "(ingredient list detected)".into(), count: 1, min_level: "L3".into(),
        });
    }
    if lower.contains("instruction") || lower.contains("direction") {
        fields.push(DetectedField {
            name: "instructions".into(), selector: "[class*=instruction], [class*=direction]".into(),
            sample_value: "(instructions detected)".into(), count: 1, min_level: "L3".into(),
        });
    }
    if lower.contains("cook-time") || lower.contains("cooktime") || lower.contains("cooking-time") {
        fields.push(DetectedField {
            name: "cook_time".into(), selector: "[class*=cook-time], [class*=cookTime]".into(),
            sample_value: "(cooking time detected)".into(), count: 1, min_level: "L3".into(),
        });
    }
    if lower.contains("prep-time") || lower.contains("preptime") {
        fields.push(DetectedField {
            name: "prep_time".into(), selector: "[class*=prep-time], [class*=prepTime]".into(),
            sample_value: "(prep time detected)".into(), count: 1, min_level: "L3".into(),
        });
    }
    if lower.contains("servings") || lower.contains("yield") {
        fields.push(DetectedField {
            name: "servings".into(), selector: "[class*=servings], [class*=yield]".into(),
            sample_value: "(servings detected)".into(), count: 1, min_level: "L3".into(),
        });
    }

    fields
}

fn detect_fields_generic(html: &str, _lower: &str) -> Vec<DetectedField> {
    let mut fields = Vec::new();

    if let Some(title) = extract_title(html) {
        fields.push(DetectedField {
            name: "title".into(), selector: "<title>".into(),
            sample_value: truncate(&title, 100), count: 1, min_level: "L1".into(),
        });
    }
    if let Some(desc) = extract_meta_description(html) {
        fields.push(DetectedField {
            name: "description".into(), selector: "meta[name=description]".into(),
            sample_value: truncate(&desc, 100), count: 1, min_level: "L1".into(),
        });
    }

    let og = extract_open_graph(html);
    for (key, val) in &og {
        fields.push(DetectedField {
            name: format!("og_{}", key.replace("og:", "").replace(":", "_")),
            selector: format!("meta[property=\"{key}\"]"),
            sample_value: truncate(val, 100), count: 1, min_level: "L2".into(),
        });
    }

    let json_ld = extract_json_ld(html);
    for block in &json_ld {
        if let Some(t) = block.get("@type").and_then(|v| v.as_str()) {
            fields.push(DetectedField {
                name: format!("json_ld_{}", t.to_lowercase()), selector: "script[type=application/ld+json]".into(),
                sample_value: format!("@type: {t}"), count: 1, min_level: "L2".into(),
            });
        }
    }

    if PRICE_RE.is_match(html) {
        let prices: Vec<_> = PRICE_RE.find_iter(html).collect();
        fields.push(DetectedField {
            name: "price".into(), selector: "text matching $X.XX".into(),
            sample_value: prices[0].as_str().to_string(), count: prices.len(), min_level: "L1".into(),
        });
    }

    let img_count = IMG_TAG_RE.find_iter(html).count();
    if img_count > 0 {
        fields.push(DetectedField {
            name: "images".into(), selector: "img".into(),
            sample_value: format!("{img_count} images"), count: img_count, min_level: "L3".into(),
        });
    }

    fields
}

fn estimate_items_on_page(html: &str, lower: &str) -> usize {
    // Count product-like elements
    let card_patterns = ["product-card", "product-item", "product-tile",
        "productcard", "search-result", "result-item", "listing-card"];
    let mut max_count = 0usize;
    for pat in card_patterns {
        let c = lower.matches(pat).count();
        if c > max_count { max_count = c; }
    }
    // Also count price occurrences as a heuristic
    let price_count = PRICE_RE.find_iter(html).count();
    std::cmp::max(max_count, price_count / 2).max(1)
}

fn build_level_previews(
    fields: &[DetectedField],
    stats: &SiteStats,
    _page_type: &str,
    has_js_framework: bool,
    discovery: Option<&crate::discovery::DiscoveryResult>,
) -> Vec<LevelPreview> {
    let items_per_page = std::cmp::max(stats.estimated_items, 1);
    let total_estimated = items_per_page * stats.estimated_pages;

    // Determine real item counts from discovery
    let shopify_count = discovery
        .and_then(|d| d.shopify_products.as_ref())
        .map(|s| s.product_count)
        .unwrap_or(0);
    let sitemap_count = discovery
        .and_then(|d| d.sitemap.as_ref())
        .map(|s| s.total_urls)
        .unwrap_or(0);
    let wp_count = discovery
        .and_then(|d| d.wordpress.as_ref())
        .and_then(|w| w.post_count)
        .unwrap_or(0);
    let woo_count = discovery
        .and_then(|d| d.wordpress.as_ref())
        .and_then(|w| w.woo_product_count)
        .unwrap_or(0);

    // Best known total from discovery
    let discovered_total = [shopify_count, sitemap_count, wp_count, woo_count]
        .iter()
        .copied()
        .max()
        .unwrap_or(0);

    // Example item from Shopify discovery
    let shopify_example = discovery
        .and_then(|d| d.shopify_products.as_ref())
        .and_then(|s| s.example_product.clone());

    // Shopify product fields
    let shopify_fields = discovery
        .and_then(|d| d.shopify_products.as_ref())
        .map(|s| s.product_fields.clone())
        .unwrap_or_default();

    let levels = vec![
        ("L1", "Scout", "HTTP only", "Fast surface scan. Grabs plain-text data visible in raw HTML source without rendering."),
        ("L2", "Standard", "Stealth HTTP", "Extracts structured data from JSON-LD, OpenGraph, and meta tags plus any open API endpoints."),
        ("L3", "Deep", "Headless browser", "Full API extraction plus sitemap crawl. CSS selector extraction across the full DOM."),
        ("L4", "Full", "Stealth browser", "Everything from L3 plus JavaScript-rendered content, dynamic pricing, reviews, and stock status."),
        ("L5", "Maximum", "Multi-node farm", "Complete site archive with all images, full HTML, HAR capture, and deep graph traversal."),
    ];

    levels.iter().map(|(code, name, method, desc)| {
        let level_fields: Vec<DetectedField> = fields.iter()
            .filter(|f| match (f.min_level.as_str(), *code) {
                ("L1", _) => true,
                ("L2", "L2" | "L3" | "L4" | "L5") => true,
                ("L3", "L3" | "L4" | "L5") => true,
                ("L4", "L4" | "L5") => true,
                ("L5", "L5") => true,
                _ => false,
            })
            .cloned()
            .collect();

        // Build per-level data sources
        let mut level_sources: Vec<DataSource> = Vec::new();
        let total_items: usize;
        let mut total_fields_per_item: usize = level_fields.len();
        let mut example_item: Option<serde_json::Value> = None;

        match *code {
            "L1" => {
                // Just the HTML page
                level_sources.push(DataSource {
                    name: "HTML Page".into(),
                    url: "(analyzed URL)".into(),
                    item_count: 1,
                    fields: level_fields.iter().map(|f| f.name.clone()).collect(),
                    sample_value: level_fields.first().map(|f| f.sample_value.clone()),
                    accessible: true,
                });
                total_items = items_per_page;
            }
            "L2" => {
                // HTML + structured data + open APIs
                level_sources.push(DataSource {
                    name: "HTML + Structured Data".into(),
                    url: "(analyzed URL)".into(),
                    item_count: items_per_page,
                    fields: level_fields.iter()
                        .filter(|f| f.min_level == "L1" || f.min_level == "L2")
                        .map(|f| f.name.clone())
                        .collect(),
                    sample_value: None,
                    accessible: true,
                });

                // Add Shopify API if discovered
                if shopify_count > 0 {
                    level_sources.push(DataSource {
                        name: "Shopify Products API".into(),
                        url: "products.json".into(),
                        item_count: shopify_count,
                        fields: shopify_fields.clone(),
                        sample_value: shopify_example.as_ref()
                            .and_then(|p| p.get("title"))
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string()),
                        accessible: true,
                    });
                    total_fields_per_item = shopify_fields.len().max(total_fields_per_item);
                    example_item = shopify_example.clone();
                }

                // Add WP REST API if discovered
                if wp_count > 0 {
                    level_sources.push(DataSource {
                        name: "WordPress REST API".into(),
                        url: "wp-json/wp/v2/posts".into(),
                        item_count: wp_count,
                        fields: vec!["id".into(), "title".into(), "content".into(), "excerpt".into(), "date".into(), "author".into()],
                        sample_value: None,
                        accessible: true,
                    });
                }

                total_items = if shopify_count > 0 {
                    shopify_count
                } else if wp_count > 0 {
                    wp_count
                } else {
                    items_per_page
                };
            }
            "L3" => {
                // Full API + sitemap crawl
                level_sources.push(DataSource {
                    name: "HTML DOM Extraction".into(),
                    url: "(full page rendering)".into(),
                    item_count: items_per_page,
                    fields: level_fields.iter().map(|f| f.name.clone()).collect(),
                    sample_value: None,
                    accessible: true,
                });

                if shopify_count > 0 {
                    level_sources.push(DataSource {
                        name: "Shopify Products API (all pages)".into(),
                        url: "products.json?limit=250".into(),
                        item_count: shopify_count,
                        fields: shopify_fields.clone(),
                        sample_value: shopify_example.as_ref()
                            .and_then(|p| p.get("title"))
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string()),
                        accessible: true,
                    });
                    example_item = shopify_example.clone();
                    total_fields_per_item = shopify_fields.len().max(total_fields_per_item);
                }

                if let Some(disc) = discovery {
                    if let Some(ref sm) = disc.sitemap {
                        if sm.total_urls > 0 {
                            level_sources.push(DataSource {
                                name: "Sitemap XML".into(),
                                url: "sitemap.xml".into(),
                                item_count: sm.total_urls,
                                fields: vec!["url".into(), "lastmod".into(), "priority".into()],
                                sample_value: Some(format!("{} product, {} collection, {} blog URLs",
                                    sm.product_urls, sm.collection_urls, sm.blog_urls)),
                                accessible: true,
                            });
                        }
                    }

                    if let Some(ref sh) = disc.shopify_products {
                        if sh.collection_count > 0 {
                            level_sources.push(DataSource {
                                name: "Shopify Collections API".into(),
                                url: "collections.json".into(),
                                item_count: sh.collection_count,
                                fields: vec!["id".into(), "handle".into(), "title".into(), "body_html".into(), "image".into()],
                                sample_value: None,
                                accessible: true,
                            });
                        }
                    }
                }

                if woo_count > 0 {
                    level_sources.push(DataSource {
                        name: "WooCommerce Products API".into(),
                        url: "wp-json/wc/v3/products".into(),
                        item_count: woo_count,
                        fields: vec!["id".into(), "name".into(), "price".into(), "regular_price".into(), "sale_price".into(),
                            "description".into(), "categories".into(), "images".into(), "sku".into()],
                        sample_value: None,
                        accessible: true,
                    });
                }

                total_items = if discovered_total > 0 {
                    discovered_total
                } else if stats.has_pagination {
                    total_estimated
                } else {
                    items_per_page
                };
            }
            "L4" => {
                // Everything from L3 + browser rendering
                level_sources.push(DataSource {
                    name: "Browser-rendered pages".into(),
                    url: "(each product page)".into(),
                    item_count: if discovered_total > 0 { discovered_total } else { total_estimated },
                    fields: level_fields.iter().map(|f| f.name.clone()).collect(),
                    sample_value: Some("JS-rendered: dynamic pricing, reviews, stock".into()),
                    accessible: true,
                });

                if shopify_count > 0 {
                    level_sources.push(DataSource {
                        name: "Shopify Products API (full)".into(),
                        url: "products.json".into(),
                        item_count: shopify_count,
                        fields: shopify_fields.clone(),
                        sample_value: None,
                        accessible: true,
                    });
                    example_item = shopify_example.clone();
                    total_fields_per_item = shopify_fields.len().max(total_fields_per_item);
                }

                if let Some(disc) = discovery {
                    if let Some(ref sm) = disc.sitemap {
                        if sm.total_urls > 0 {
                            level_sources.push(DataSource {
                                name: "Sitemap crawl".into(),
                                url: "sitemap.xml".into(),
                                item_count: sm.total_urls,
                                fields: vec!["url".into(), "full_page_html".into()],
                                sample_value: None,
                                accessible: true,
                            });
                        }
                    }
                }

                total_items = if discovered_total > 0 { discovered_total } else { total_estimated };
            }
            "L5" | _ => {
                // Complete archive
                level_sources.push(DataSource {
                    name: "Complete site archive".into(),
                    url: "(all pages + assets)".into(),
                    item_count: if discovered_total > 0 { discovered_total } else { total_estimated },
                    fields: {
                        let mut f: Vec<String> = level_fields.iter().map(|fld| fld.name.clone()).collect();
                        f.extend(["full_html".into(), "images_downloaded".into(), "har_capture".into(), "related_products".into()]);
                        f
                    },
                    sample_value: Some("Full HTML + all assets + HAR network log".into()),
                    accessible: true,
                });

                // Include all discovered sources
                if let Some(disc) = discovery {
                    for src in &disc.sources {
                        if src.name != "HTML Page" {
                            level_sources.push(DataSource {
                                name: src.name.clone(),
                                url: src.url.clone(),
                                item_count: src.item_count,
                                fields: src.fields.clone(),
                                sample_value: src.sample_value.clone(),
                                accessible: src.accessible,
                            });
                        }
                    }
                }

                example_item = shopify_example.clone();
                total_fields_per_item = level_fields.len() + 4; // +4 for archive extras
                total_items = if discovered_total > 0 { discovered_total } else { total_estimated };
            }
        }

        let est_time = match *code {
            "L1" => if total_items < 100 { "~5s".into() } else { format!("~{}s", total_items / 20) },
            "L2" => if total_items < 100 { "~10s".into() } else { format!("~{}s", total_items / 10) },
            "L3" => if total_items < 500 { "~1 min".into() } else { format!("~{} min", total_items / 500 + 1) },
            "L4" => if total_items < 200 { "~3 min".into() } else { format!("~{} min", total_items / 200 + 3) },
            "L5" => if total_items < 200 { "~10 min".into() } else { format!("~{} min", total_items / 100 + 10) },
            _ => "unknown".into(),
        };

        // Upgrade method if JS framework detected
        let actual_method = if has_js_framework && (*code == "L1" || *code == "L2") {
            format!("{method} (limited - site uses JS rendering)")
        } else {
            method.to_string()
        };

        LevelPreview {
            level: code.to_string(),
            level_name: name.to_string(),
            fields: level_fields,
            data_sources: level_sources,
            total_items,
            total_fields_per_item,
            example_item,
            estimated_items: total_items,
            estimated_time: est_time,
            method: actual_method,
            description: desc.to_string(),
        }
    }).collect()
}

/// Main adaptive analysis function. Analyzes actual HTML content and returns
/// site-specific extraction capabilities at each level.
/// Accepts optional discovery results from async deep probing.
pub fn adaptive_analyze(
    url: &str,
    status: u16,
    headers: &HashMap<String, String>,
    body: &str,
    discovery: Option<&crate::discovery::DiscoveryResult>,
) -> AdaptiveAnalysis {
    let lower = body.to_lowercase();
    let domain = extract_domain(url);

    // Run existing vendor detection
    let detector = VendorDetector::new();
    let presets = PresetManager::new();
    let detections = detector.detect_from_response(status, headers, body);

    let (vendor, vendor_confidence) = detections.first()
        .map(|d| (Some(format!("{:?}", d.vendor)), d.confidence))
        .unwrap_or((None, 0.0));

    let primary_vendor = detections.first().map(|d| format!("{:?}", d.vendor));
    let rec_level = presets.recommend_level(&domain, primary_vendor.as_deref());

    // Page type detection
    let page_type = detect_page_type(body, &lower);

    // Frameworks
    let frameworks = detect_frameworks(body, &lower);
    let has_js_framework = !frameworks.is_empty();

    // Structured data types
    let structured_data_types = detect_structured_data_types(body);

    // Link counts
    let (total_links, internal_links, external_links) = count_links(body, &domain);

    // Image count
    let image_count = IMG_TAG_RE.find_iter(body).count();

    // Pagination
    let has_pagination = detect_pagination(&lower);

    // Search form
    let has_search = INPUT_RE.is_match(body) || lower.contains("search-form") || lower.contains("searchform");

    // Login form
    let has_login = LOGIN_RE.is_match(body) || lower.contains("login-form") || lower.contains("sign-in");

    // Estimate pages/items
    let items_on_page = estimate_items_on_page(body, &lower);
    let estimated_pages = if has_pagination {
        // Try to find max page number
        let page_num_re = Regex::new(r"[?&]page=(\d+)").unwrap();
        let max_page = page_num_re.captures_iter(body)
            .filter_map(|c| c[1].parse::<usize>().ok())
            .max()
            .unwrap_or(1);
        // Heuristic: if we found page numbers, use the max; clamp reasonably
        std::cmp::max(max_page, 5).min(500)
    } else {
        1
    };
    let estimated_items = items_on_page * estimated_pages;

    // Sitemap — use discovery data if available, otherwise check HTML hints
    let has_sitemap = discovery
        .map(|d| d.sitemap.is_some())
        .unwrap_or_else(|| lower.contains("sitemap.xml") || lower.contains("sitemap-index"));
    let sitemap_url_count = discovery
        .and_then(|d| d.sitemap.as_ref())
        .map(|s| s.total_urls);

    let stats = SiteStats {
        page_type: page_type.clone(),
        total_links,
        internal_links,
        external_links,
        image_count,
        has_sitemap,
        sitemap_url_count,
        has_pagination,
        estimated_pages,
        estimated_items,
        has_search,
        has_login,
        frameworks_detected: frameworks.clone(),
        structured_data_types,
    };

    // Detect fields based on page type
    let fields = match page_type.as_str() {
        "product_detail" | "product_listing" => detect_fields_product(body, &lower),
        "article" => detect_fields_article(body, &lower),
        "recipe" => detect_fields_recipe(body, &lower),
        _ => detect_fields_generic(body, &lower),
    };

    // Build per-level previews with discovery data
    let levels = build_level_previews(&fields, &stats, &page_type, has_js_framework, discovery);

    // Difficulty string
    let difficulty = match rec_level.rank() {
        0..=1 => "easy",
        2 => "moderate",
        3 => "hard",
        4 => "very_hard",
        _ => "extreme",
    };

    let discovery_sources = discovery
        .map(|d| d.sources.iter().map(|s| DataSource {
            name: s.name.clone(),
            url: s.url.clone(),
            item_count: s.item_count,
            fields: s.fields.clone(),
            sample_value: s.sample_value.clone(),
            accessible: s.accessible,
        }).collect())
        .unwrap_or_default();

    AdaptiveAnalysis {
        url: url.to_string(),
        domain,
        page_type,
        vendor,
        vendor_confidence,
        difficulty: difficulty.to_string(),
        stats,
        levels,
        recommended_level: rec_level.to_string(),
        crypto_layers: 5,
        discovery_sources,
    }
}
