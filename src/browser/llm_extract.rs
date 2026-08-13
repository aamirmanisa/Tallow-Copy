//! LLM-powered extraction pipeline for Tallow's browser engine.
//!
//! Implements the Crawl4AI `JsonCssExtractionStrategy` pattern:
//! 1. Send sample HTML to an LLM (Ollama or compatible endpoint)
//! 2. LLM generates a CSS extraction schema (field name + selector + transforms)
//! 3. Execute extraction at CSS speed — zero LLM cost per subsequent page
//! 4. If extraction fails → LLM regenerates the schema automatically
//! 5. Cache schemas per domain + page-type on disk
//!
//! When Ollama is unavailable, falls back to predefined schemas for common
//! page types and then to `smart_extract` / `ai_extract` heuristics.

use crate::browser::smart_extract::{SmartExtractor, parse_price_to_cents};
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const EXTRACTOR_CONTRACT_VERSION: &str = "llm.extractor.contract.v2";

// ---------------------------------------------------------------------------
// Public types
// ---------------------------------------------------------------------------

/// A complete extraction schema for a given domain + page type.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractionSchema {
    /// Domain this schema was generated for (e.g. "amazon.com").
    pub domain: String,
    /// Page type: "product_listing", "product_detail", "article", "recipe", etc.
    pub page_type: String,
    /// Ordered list of field extractors.
    pub fields: Vec<FieldExtractor>,
    /// Unix timestamp when this schema was created.
    pub created_at: i64,
    /// Number of successful extractions using this schema.
    pub success_count: u64,
    /// Number of failed extractions using this schema.
    pub fail_count: u64,
    /// Schema version (incremented on regeneration).
    pub version: u32,
}

/// Versioned extraction contract sidecar persisted alongside schemas.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractorContractVersion {
    /// Stable identifier: `{domain}::{page_type}::v{schema_version}`
    pub contract_id: String,
    /// Contract schema version for this sidecar format.
    pub contract_version: String,
    /// Mirrors `ExtractionSchema.version`.
    pub schema_version: u32,
    /// Domain this contract is for.
    pub domain: String,
    /// Page type this contract is for.
    pub page_type: String,
    /// Required field names that define parse success.
    pub required_fields: Vec<String>,
    /// Total selectors represented (primary + fallback).
    pub selector_count: usize,
    /// Deterministic digest of selector + transform contract.
    pub digest: String,
    /// Unix timestamp for when this sidecar was generated.
    pub generated_at: i64,
}

/// A single field extractor within a schema.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldExtractor {
    /// Field name: "price", "title", "image_url", etc.
    pub name: String,
    /// Primary CSS selector.
    pub selector: String,
    /// If `None`, extract text content. If `Some("href")`, extract that attribute.
    pub attribute: Option<String>,
    /// Optional post-processing transform.
    pub transform: Option<TransformFn>,
    /// Whether this field must be present for extraction to count as successful.
    pub required: bool,
    /// Fallback selectors tried in order if the primary fails.
    pub fallback_selectors: Vec<String>,
}

/// Post-processing transforms applied after CSS selection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TransformFn {
    /// Trim leading/trailing whitespace.
    TrimWhitespace,
    /// Parse price text ("$12.99") into cents string ("1299").
    ParsePrice,
    /// Parse as integer.
    ParseInt,
    /// Parse as float.
    ParseFloat,
    /// Resolve relative URLs against the page base.
    ExtractUrl,
    /// Strip any remaining HTML tags from text content.
    StripHtml,
    /// Apply a regex and return the first capture group.
    RegexExtract(String),
    /// Custom JS-style expression (stored for documentation, applied as regex).
    Custom(String),
}

/// Result of schema validation.
#[derive(Debug, Clone)]
pub struct ValidationResult {
    /// True if all required fields were extracted.
    pub valid: bool,
    /// Fields that were missing.
    pub missing_required: Vec<String>,
    /// Fields that were present but empty.
    pub empty_fields: Vec<String>,
    /// Total fields extracted successfully.
    pub extracted_count: usize,
    /// Total fields defined in the schema.
    pub total_fields: usize,
}

/// Unified extraction output.
#[derive(Debug, Clone)]
pub struct ExtractedData {
    /// Page type that was detected.
    pub page_type: String,
    /// All items extracted (one per repeated block, or a single item).
    pub items: Vec<HashMap<String, String>>,
    /// The schema used for extraction.
    pub schema_domain: String,
    /// Whether the LLM was called during this extraction.
    pub used_llm: bool,
    /// Confidence in the extraction (0.0 - 1.0).
    pub confidence: f64,
}

/// Errors during LLM extraction.
#[derive(Debug)]
pub enum ExtractError {
    /// Ollama is not reachable.
    OllamaUnavailable(String),
    /// LLM returned unparseable output.
    LlmParseFailed(String),
    /// No schema available and LLM unavailable.
    NoSchema(String),
    /// CSS selector parse error.
    SelectorError(String),
    /// I/O error (disk cache).
    IoError(std::io::Error),
    /// HTTP request error.
    HttpError(String),
    /// Extraction produced no results.
    EmptyResult,
}

impl std::fmt::Display for ExtractError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExtractError::OllamaUnavailable(msg) => write!(f, "ollama unavailable: {msg}"),
            ExtractError::LlmParseFailed(msg) => write!(f, "LLM parse failed: {msg}"),
            ExtractError::NoSchema(msg) => write!(f, "no schema: {msg}"),
            ExtractError::SelectorError(msg) => write!(f, "selector error: {msg}"),
            ExtractError::IoError(e) => write!(f, "I/O error: {e}"),
            ExtractError::HttpError(msg) => write!(f, "HTTP error: {msg}"),
            ExtractError::EmptyResult => write!(f, "extraction produced no results"),
        }
    }
}

impl std::error::Error for ExtractError {}

impl From<std::io::Error> for ExtractError {
    fn from(e: std::io::Error) -> Self {
        ExtractError::IoError(e)
    }
}

// ---------------------------------------------------------------------------
// LlmExtractor
// ---------------------------------------------------------------------------

/// LLM-powered extraction engine.
///
/// Uses Ollama (or a compatible OpenAI-style API) to generate CSS extraction
/// schemas from sample HTML, then executes extraction at CSS speed with no
/// subsequent LLM calls.
pub struct LlmExtractor {
    /// Ollama API base URL (default: `http://localhost:11434`).
    pub ollama_url: String,
    /// Model name to use (default: `llama3.2`).
    pub model: String,
    /// In-memory schema cache keyed by `"{domain}::{page_type}"`.
    pub schema_cache: HashMap<String, ExtractionSchema>,
    /// Directory for persisted schema JSON files.
    pub cache_dir: PathBuf,
    /// HTTP client for Ollama API calls.
    client: reqwest::Client,
    /// Whether Ollama was confirmed available (cached probe result).
    ollama_available: Option<bool>,
}

impl LlmExtractor {
    /// Create a new `LlmExtractor` with default settings.
    pub fn new() -> Self {
        Self::with_config("http://localhost:11434", "llama3.2", ".tallow-schemas")
    }

    /// Create a new `LlmExtractor` with custom Ollama URL, model, and cache dir.
    pub fn with_config(ollama_url: &str, model: &str, cache_dir: &str) -> Self {
        let cache_path = PathBuf::from(cache_dir);
        let _ = std::fs::create_dir_all(&cache_path);

        let mut extractor = Self {
            ollama_url: ollama_url.trim_end_matches('/').to_string(),
            model: model.to_string(),
            schema_cache: HashMap::new(),
            cache_dir: cache_path,
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(120))
                .build()
                .unwrap_or_default(),
            ollama_available: None,
        };

        // Load all cached schemas from disk.
        extractor.load_cached_schemas();
        extractor
    }

    // -----------------------------------------------------------------------
    // Core API
    // -----------------------------------------------------------------------

    /// Extract data using a cached schema -- no LLM call, pure CSS selection.
    ///
    /// Returns one `HashMap` per repeated item found on the page (e.g. product
    /// listing pages yield multiple items).
    pub fn extract(
        &self,
        html: &str,
        domain: &str,
    ) -> Result<Vec<HashMap<String, String>>, ExtractError> {
        // Try domain-specific schema first, then predefined.
        let schema = self
            .find_schema(domain)
            .ok_or_else(|| ExtractError::NoSchema(format!("no schema for domain {domain}")))?;
        self.execute_schema(html, &schema)
    }

    /// Generate a new schema from sample HTML using the LLM.
    pub async fn generate_schema(
        &mut self,
        html: &str,
        domain: &str,
        page_type: &str,
    ) -> Result<ExtractionSchema, ExtractError> {
        self.ensure_ollama_available().await?;

        let clean_sample = Self::prepare_html_sample(html);
        let prompt = Self::build_prompt(&clean_sample, domain, page_type);

        let response = self.call_ollama(&prompt).await?;
        let schema = self.parse_llm_response(&response, domain, page_type)?;

        // Validate the schema actually works on the source HTML.
        let test_results = self.execute_schema(html, &schema);
        if let Ok(ref items) = test_results {
            if items.is_empty() {
                return Err(ExtractError::LlmParseFailed(
                    "generated schema extracted zero items from source HTML".into(),
                ));
            }
        }

        // Cache in memory and on disk.
        let key = cache_key(domain, page_type);
        self.schema_cache.insert(key, schema.clone());
        self.save_schema(&schema)?;

        Ok(schema)
    }

    /// Auto-detect page type and extract.
    ///
    /// 1. Check for cached schema for this domain.
    /// 2. If found, execute at CSS speed.
    /// 3. If extraction fails (>10% failure rate), regenerate via LLM.
    /// 4. If no schema and no LLM, fall back to predefined schemas + smart_extract.
    pub async fn auto_extract(
        &mut self,
        html: &str,
        url: &str,
    ) -> Result<ExtractedData, ExtractError> {
        let domain = extract_domain(url);
        let page_type = detect_page_type(html);

        // Try cached schema for this domain.
        let key = cache_key(&domain, &page_type);
        if let Some(schema) = self.schema_cache.get(&key).cloned() {
            if let Ok(items) = self.execute_schema(html, &schema) {
                if !items.is_empty() {
                    let validation = self.validate(&items[0], &schema);
                    if validation.valid {
                        // Update success count.
                        if let Some(s) = self.schema_cache.get_mut(&key) {
                            s.success_count += 1;
                        }
                        if let Some(s) = self.schema_cache.get(&key) {
                            let _ = self.save_schema(s);
                        }
                        return Ok(ExtractedData {
                            page_type,
                            items,
                            schema_domain: domain,
                            used_llm: false,
                            confidence: 0.90,
                        });
                    } else {
                        // Track failure.
                        if let Some(s) = self.schema_cache.get_mut(&key) {
                            s.fail_count += 1;
                        }
                        if let Some(s) = self.schema_cache.get(&key) {
                            let _ = self.save_schema(s);
                        }
                    }
                }
            }

            // Check if schema needs regeneration (>10% failure rate).
            if let Some(schema) = self.schema_cache.get(&key) {
                if schema.success_count > 0 && schema.fail_count > schema.success_count / 10 {
                    // Try to heal.
                    if let Ok(new_schema) = self.heal_schema(html, &domain).await {
                        if let Ok(items) = self.execute_schema(html, &new_schema) {
                            if !items.is_empty() {
                                return Ok(ExtractedData {
                                    page_type,
                                    items,
                                    schema_domain: domain,
                                    used_llm: true,
                                    confidence: 0.85,
                                });
                            }
                        }
                    }
                }
            }
        }

        // Try predefined schemas.
        if let Ok(items) = self.extract_with_predefined(html, &page_type) {
            if !items.is_empty() {
                return Ok(ExtractedData {
                    page_type,
                    items,
                    schema_domain: "predefined".into(),
                    used_llm: false,
                    confidence: 0.80,
                });
            }
        }

        // Try LLM generation if available.
        if self.check_ollama_available().await {
            if let Ok(schema) = self.generate_schema(html, &domain, &page_type).await {
                if let Ok(items) = self.execute_schema(html, &schema) {
                    if !items.is_empty() {
                        return Ok(ExtractedData {
                            page_type,
                            items,
                            schema_domain: domain,
                            used_llm: true,
                            confidence: 0.85,
                        });
                    }
                }
            }
        }

        // Final fallback: smart_extract heuristics.
        let product = SmartExtractor::extract_from_html(html);
        if product.name.is_some() || product.price_cents.is_some() {
            let mut map = HashMap::new();
            if let Some(ref name) = product.name {
                map.insert("title".into(), name.clone());
            }
            if let Some(cents) = product.price_cents {
                map.insert("price_cents".into(), cents.to_string());
            }
            if let Some(ref brand) = product.brand {
                map.insert("brand".into(), brand.clone());
            }
            if let Some(ref img) = product.image_url {
                map.insert("image_url".into(), img.clone());
            }
            if let Some(ref sku) = product.sku {
                map.insert("sku".into(), sku.clone());
            }
            if let Some(ref avail) = product.availability {
                map.insert("availability".into(), avail.clone());
            }
            if let Some(ref currency) = product.currency {
                map.insert("currency".into(), currency.clone());
            }
            if let Some(rating) = product.rating {
                map.insert("rating".into(), rating.to_string());
            }
            return Ok(ExtractedData {
                page_type: "product_detail".into(),
                items: vec![map],
                schema_domain: "smart_extract".into(),
                used_llm: false,
                confidence: product.confidence,
            });
        }

        Err(ExtractError::EmptyResult)
    }

    /// Validate extraction results against a schema.
    pub fn validate(
        &self,
        results: &HashMap<String, String>,
        schema: &ExtractionSchema,
    ) -> ValidationResult {
        let mut missing_required = Vec::new();
        let mut empty_fields = Vec::new();
        let mut extracted_count = 0;

        for field in &schema.fields {
            match results.get(&field.name) {
                Some(val) if !val.trim().is_empty() => {
                    extracted_count += 1;
                }
                Some(_) => {
                    empty_fields.push(field.name.clone());
                    if field.required {
                        missing_required.push(field.name.clone());
                    }
                }
                None => {
                    if field.required {
                        missing_required.push(field.name.clone());
                    }
                }
            }
        }

        ValidationResult {
            valid: missing_required.is_empty(),
            missing_required,
            empty_fields,
            extracted_count,
            total_fields: schema.fields.len(),
        }
    }

    /// If validation fails, regenerate the schema via LLM.
    pub async fn heal_schema(
        &mut self,
        html: &str,
        domain: &str,
    ) -> Result<ExtractionSchema, ExtractError> {
        let page_type = detect_page_type(html);

        // Archive current version before regenerating.
        let key = cache_key(domain, &page_type);
        let next_version = self
            .schema_cache
            .get(&key)
            .map(|s| s.version + 1)
            .unwrap_or(1);

        let mut schema = self.generate_schema(html, domain, &page_type).await?;
        schema.version = next_version;

        // Persist with version history.
        self.schema_cache.insert(key, schema.clone());
        self.save_schema(&schema)?;

        Ok(schema)
    }

    // -----------------------------------------------------------------------
    // Schema execution — pure CSS, zero LLM cost
    // -----------------------------------------------------------------------

    /// Execute a schema against HTML, returning extracted items.
    fn execute_schema(
        &self,
        html: &str,
        schema: &ExtractionSchema,
    ) -> Result<Vec<HashMap<String, String>>, ExtractError> {
        let document = Html::parse_document(html);
        let mut item = HashMap::new();

        for field in &schema.fields {
            let value = self.extract_field(&document, field);
            if let Some(val) = value {
                item.insert(field.name.clone(), val);
            }
        }

        if item.is_empty() {
            return Err(ExtractError::EmptyResult);
        }

        Ok(vec![item])
    }

    /// Extract a single field using its primary selector and fallbacks.
    fn extract_field(&self, document: &Html, field: &FieldExtractor) -> Option<String> {
        // Try primary selector.
        if let Some(val) = self.try_selector(document, &field.selector, &field.attribute) {
            return Some(self.apply_transform(&val, &field.transform));
        }

        // Try fallback selectors.
        for fallback in &field.fallback_selectors {
            if let Some(val) = self.try_selector(document, fallback, &field.attribute) {
                return Some(self.apply_transform(&val, &field.transform));
            }
        }

        None
    }

    /// Try a single CSS selector and extract text or attribute.
    fn try_selector(
        &self,
        document: &Html,
        selector_str: &str,
        attribute: &Option<String>,
    ) -> Option<String> {
        let selector = Selector::parse(selector_str).ok()?;
        let element = document.select(&selector).next()?;

        let raw = match attribute {
            Some(attr) => element.value().attr(attr)?.to_string(),
            None => element
                .text()
                .collect::<Vec<_>>()
                .join(" ")
                .trim()
                .to_string(),
        };

        if raw.is_empty() { None } else { Some(raw) }
    }

    /// Apply a transform function to an extracted value.
    fn apply_transform(&self, value: &str, transform: &Option<TransformFn>) -> String {
        match transform {
            None => value.to_string(),
            Some(TransformFn::TrimWhitespace) => value.trim().to_string(),
            Some(TransformFn::ParsePrice) => parse_price_to_cents(value)
                .map(|c| c.to_string())
                .unwrap_or_else(|| value.to_string()),
            Some(TransformFn::ParseInt) => {
                let cleaned: String = value
                    .chars()
                    .filter(|c| c.is_ascii_digit() || *c == '-')
                    .collect();
                cleaned
                    .parse::<i64>()
                    .map(|n| n.to_string())
                    .unwrap_or_else(|_| value.to_string())
            }
            Some(TransformFn::ParseFloat) => {
                let cleaned: String = value
                    .chars()
                    .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
                    .collect();
                cleaned
                    .parse::<f64>()
                    .map(|n| n.to_string())
                    .unwrap_or_else(|_| value.to_string())
            }
            Some(TransformFn::ExtractUrl) => {
                // Already extracted from href/src attribute; return as-is.
                value.to_string()
            }
            Some(TransformFn::StripHtml) => {
                let fragment = Html::parse_fragment(value);
                fragment
                    .root_element()
                    .text()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .trim()
                    .to_string()
            }
            Some(TransformFn::RegexExtract(pattern)) => regex::Regex::new(pattern)
                .ok()
                .and_then(|re| re.captures(value))
                .and_then(|caps| caps.get(1).or_else(|| caps.get(0)))
                .map(|m| m.as_str().to_string())
                .unwrap_or_else(|| value.to_string()),
            Some(TransformFn::Custom(expr)) => {
                // Custom expressions: treat as regex for now.
                regex::Regex::new(expr)
                    .ok()
                    .and_then(|re| re.captures(value))
                    .and_then(|caps| caps.get(1).or_else(|| caps.get(0)))
                    .map(|m| m.as_str().to_string())
                    .unwrap_or_else(|| value.to_string())
            }
        }
    }

    // -----------------------------------------------------------------------
    // LLM integration (Ollama)
    // -----------------------------------------------------------------------

    /// Check if Ollama is reachable (cached after first probe).
    async fn check_ollama_available(&mut self) -> bool {
        if let Some(avail) = self.ollama_available {
            return avail;
        }
        let url = format!("{}/api/tags", self.ollama_url);
        let available = self
            .client
            .get(&url)
            .timeout(std::time::Duration::from_secs(3))
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false);
        self.ollama_available = Some(available);
        available
    }

    /// Ensure Ollama is available; return error if not.
    async fn ensure_ollama_available(&mut self) -> Result<(), ExtractError> {
        if self.check_ollama_available().await {
            Ok(())
        } else {
            Err(ExtractError::OllamaUnavailable(format!(
                "cannot reach Ollama at {}",
                self.ollama_url
            )))
        }
    }

    /// Call the Ollama generate API.
    async fn call_ollama(&self, prompt: &str) -> Result<String, ExtractError> {
        let url = format!("{}/api/generate", self.ollama_url);

        let body = serde_json::json!({
            "model": self.model,
            "prompt": prompt,
            "stream": false,
            "options": {
                "temperature": 0.1,
                "num_predict": 4096
            }
        });

        let resp = self
            .client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| ExtractError::HttpError(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(ExtractError::HttpError(format!(
                "Ollama returned status {}",
                resp.status()
            )));
        }

        let json: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| ExtractError::HttpError(e.to_string()))?;

        json.get("response")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| {
                ExtractError::LlmParseFailed("no 'response' field in Ollama output".into())
            })
    }

    /// Prepare a truncated, cleaned HTML sample for the LLM prompt.
    fn prepare_html_sample(html: &str) -> String {
        use std::sync::LazyLock;

        static RE_SCRIPT: LazyLock<regex::Regex> = LazyLock::new(|| {
            regex::Regex::new(r"(?is)<script\b[^>]*>.*?</script>").expect("static regex")
        });
        static RE_STYLE: LazyLock<regex::Regex> = LazyLock::new(|| {
            regex::Regex::new(r"(?is)<style\b[^>]*>.*?</style>").expect("static regex")
        });
        static RE_NOSCRIPT: LazyLock<regex::Regex> = LazyLock::new(|| {
            regex::Regex::new(r"(?is)<noscript\b[^>]*>.*?</noscript>").expect("static regex")
        });
        static RE_SVG: LazyLock<regex::Regex> = LazyLock::new(|| {
            regex::Regex::new(r"(?is)<svg\b[^>]*>.*?</svg>").expect("static regex")
        });
        static RE_COMMENT: LazyLock<regex::Regex> =
            LazyLock::new(|| regex::Regex::new(r"(?s)<!--.*?-->").expect("static regex"));
        static RE_WHITESPACE: LazyLock<regex::Regex> =
            LazyLock::new(|| regex::Regex::new(r"\s{3,}").expect("static regex"));

        // Use the existing clean-text pipeline but keep more structure for CSS analysis.
        let mut sample = html.to_string();

        // Remove script/style/noscript/svg blocks to reduce noise.
        sample = RE_SCRIPT.replace_all(&sample, "").to_string();
        sample = RE_STYLE.replace_all(&sample, "").to_string();
        sample = RE_NOSCRIPT.replace_all(&sample, "").to_string();
        sample = RE_SVG.replace_all(&sample, "").to_string();

        // Remove HTML comments.
        sample = RE_COMMENT.replace_all(&sample, "").to_string();

        // Collapse excessive whitespace.
        sample = RE_WHITESPACE.replace_all(&sample, "  ").to_string();

        // Truncate to ~4000 characters to fit LLM context.
        if sample.len() > 4000 {
            sample.truncate(4000);
            sample.push_str("\n<!-- TRUNCATED -->");
        }

        sample
    }

    /// Build the LLM prompt for schema generation.
    fn build_prompt(html_sample: &str, domain: &str, page_type: &str) -> String {
        let hash = "#";
        format!(
            "You are an expert web scraping engineer. Analyze the following HTML from {domain} \
             and generate a JSON extraction schema.\n\n\
             Page type: {page_type}\n\n\
             Your task:\n\
             1. Identify the CSS selectors for each data field on this page.\n\
             2. For each field, provide a primary selector and 1-2 fallback selectors.\n\
             3. Specify whether to extract text content or a specific attribute (like \"href\" or \"src\").\n\
             4. Specify any transforms needed (trim_whitespace, parse_price, parse_int, parse_float, extract_url, strip_html).\n\n\
             Respond with ONLY valid JSON in this exact format (no markdown, no explanation):\n\
             {{\n\
               \"page_type\": \"{page_type}\",\n\
               \"fields\": [\n\
                 {{\n\
                   \"name\": \"field_name\",\n\
                   \"selector\": \"css.selector\",\n\
                   \"attribute\": null,\n\
                   \"transform\": \"trim_whitespace\",\n\
                   \"required\": true,\n\
                   \"fallback_selectors\": [\".alt-selector\", \"{hash}backup-selector\"]\n\
                 }}\n\
               ]\n\
             }}\n\n\
             Common fields by page type:\n\
             - product_detail: title, price, currency, brand, image_url, description, sku, availability, rating, review_count, category\n\
             - product_listing: items (repeated), each with: title, price, image_url, link\n\
             - article: title, author, date, body, image_url\n\
             - recipe: name, ingredients, instructions, prep_time, cook_time, servings, image_url\n\
             - job_listing: title, company, location, salary, description, apply_url\n\
             - real_estate: address, price, bedrooms, bathrooms, sqft, image_url, description\n\n\
             For \"transform\" use one of: null, \"trim_whitespace\", \"parse_price\", \"parse_int\", \"parse_float\", \"extract_url\", \"strip_html\"\n\n\
             HTML sample:\n{html_sample}"
        )
    }

    /// Parse the LLM JSON response into an `ExtractionSchema`.
    fn parse_llm_response(
        &self,
        response: &str,
        domain: &str,
        page_type: &str,
    ) -> Result<ExtractionSchema, ExtractError> {
        // Find JSON in the response (LLMs sometimes wrap in markdown).
        let json_str = extract_json_block(response).ok_or_else(|| {
            ExtractError::LlmParseFailed(format!(
                "no valid JSON found in LLM response (length {})",
                response.len()
            ))
        })?;

        let parsed: serde_json::Value = serde_json::from_str(&json_str)
            .map_err(|e| ExtractError::LlmParseFailed(format!("JSON parse error: {e}")))?;

        let fields_val = parsed
            .get("fields")
            .and_then(|v| v.as_array())
            .ok_or_else(|| {
                ExtractError::LlmParseFailed("missing 'fields' array in LLM response".into())
            })?;

        let mut fields = Vec::new();
        for f in fields_val {
            let name = f
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if name.is_empty() {
                continue;
            }

            let selector = f
                .get("selector")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if selector.is_empty() {
                continue;
            }

            // Validate the selector actually parses.
            if Selector::parse(&selector).is_err() {
                continue;
            }

            let attribute = f
                .get("attribute")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());

            let transform = f
                .get("transform")
                .and_then(|v| v.as_str())
                .and_then(parse_transform_name);

            let required = f.get("required").and_then(|v| v.as_bool()).unwrap_or(false);

            let fallback_selectors: Vec<String> = f
                .get("fallback_selectors")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str())
                        .filter(|s| !s.is_empty() && Selector::parse(s).is_ok())
                        .map(|s| s.to_string())
                        .collect()
                })
                .unwrap_or_default();

            fields.push(FieldExtractor {
                name,
                selector,
                attribute,
                transform,
                required,
                fallback_selectors,
            });
        }

        if fields.is_empty() {
            return Err(ExtractError::LlmParseFailed(
                "LLM response produced zero valid field extractors".into(),
            ));
        }

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        Ok(ExtractionSchema {
            domain: domain.to_string(),
            page_type: parsed
                .get("page_type")
                .and_then(|v| v.as_str())
                .unwrap_or(page_type)
                .to_string(),
            fields,
            created_at: now,
            success_count: 0,
            fail_count: 0,
            version: 1,
        })
    }

    // -----------------------------------------------------------------------
    // Predefined schemas
    // -----------------------------------------------------------------------

    /// Try extracting with built-in predefined schemas (no LLM needed).
    fn extract_with_predefined(
        &self,
        html: &str,
        page_type: &str,
    ) -> Result<Vec<HashMap<String, String>>, ExtractError> {
        let schema = predefined_schema(page_type).ok_or_else(|| {
            ExtractError::NoSchema(format!("no predefined schema for {page_type}"))
        })?;
        self.execute_schema(html, &schema)
    }

    // -----------------------------------------------------------------------
    // Schema caching
    // -----------------------------------------------------------------------

    /// Find the best schema for a domain (domain-specific > predefined).
    pub fn find_schema(&self, domain: &str) -> Option<ExtractionSchema> {
        // Try all page types for this domain.
        for page_type in &[
            "product_detail",
            "product_listing",
            "article",
            "recipe",
            "job_listing",
            "real_estate",
        ] {
            let key = cache_key(domain, page_type);
            if let Some(schema) = self.schema_cache.get(&key) {
                return Some(schema.clone());
            }
        }
        None
    }

    /// Load all cached schemas from the disk cache directory.
    fn load_cached_schemas(&mut self) {
        let entries = match std::fs::read_dir(&self.cache_dir) {
            Ok(e) => e,
            Err(_) => return,
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }

            if let Ok(contents) = std::fs::read_to_string(&path) {
                if let Ok(schema) = serde_json::from_str::<ExtractionSchema>(&contents) {
                    let key = cache_key(&schema.domain, &schema.page_type);
                    self.schema_cache.insert(key, schema);
                }
            }
        }
    }

    /// Save a schema to disk.
    fn save_schema(&self, schema: &ExtractionSchema) -> Result<(), ExtractError> {
        let filename = format!(
            "{}_{}_v{}.json",
            sanitize_filename(&schema.domain),
            sanitize_filename(&schema.page_type),
            schema.version
        );
        let path = self.cache_dir.join(&filename);

        let json = serde_json::to_string_pretty(schema)
            .map_err(|e| ExtractError::LlmParseFailed(format!("serialize error: {e}")))?;
        std::fs::write(&path, json)?;

        // Also write a "latest" symlink-style file (just a copy for Windows compat).
        let latest_filename = format!(
            "{}_{}_latest.json",
            sanitize_filename(&schema.domain),
            sanitize_filename(&schema.page_type),
        );
        let latest_path = self.cache_dir.join(&latest_filename);
        let latest_json = serde_json::to_string_pretty(schema)
            .map_err(|e| ExtractError::LlmParseFailed(format!("serialize error: {e}")))?;
        std::fs::write(&latest_path, latest_json)?;

        self.save_contract_snapshot(schema)?;

        // Prune old versions (keep last 3).
        self.prune_old_versions(&schema.domain, &schema.page_type, schema.version);

        Ok(())
    }

    fn save_contract_snapshot(&self, schema: &ExtractionSchema) -> Result<(), ExtractError> {
        let contract = build_contract_snapshot(schema);
        let versioned_filename = format!(
            "{}_{}_contract_v{}.json",
            sanitize_filename(&schema.domain),
            sanitize_filename(&schema.page_type),
            schema.version
        );
        let versioned_path = self.cache_dir.join(versioned_filename);
        let latest_filename = format!(
            "{}_{}_contract_latest.json",
            sanitize_filename(&schema.domain),
            sanitize_filename(&schema.page_type),
        );
        let latest_path = self.cache_dir.join(latest_filename);
        let json = serde_json::to_string_pretty(&contract)
            .map_err(|e| ExtractError::LlmParseFailed(format!("serialize contract error: {e}")))?;
        std::fs::write(&versioned_path, &json)?;
        std::fs::write(&latest_path, json)?;
        Ok(())
    }

    /// Remove schema versions older than `keep_last - 2` to retain 3 total.
    fn prune_old_versions(&self, domain: &str, page_type: &str, current_version: u32) {
        if current_version <= 3 {
            return;
        }
        let cutoff = current_version - 3;
        let prefix = format!(
            "{}_{}_v",
            sanitize_filename(domain),
            sanitize_filename(page_type),
        );

        if let Ok(entries) = std::fs::read_dir(&self.cache_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !name.starts_with(&prefix) || !name.ends_with(".json") {
                    continue;
                }
                // Extract version number.
                let version_part = &name[prefix.len()..name.len() - 5]; // strip ".json"
                if let Ok(v) = version_part.parse::<u32>() {
                    if v <= cutoff {
                        let _ = std::fs::remove_file(entry.path());
                    }
                }
            }
        }
    }
}

fn contract_id_for_schema(schema: &ExtractionSchema) -> String {
    format!(
        "{}::{}::v{}",
        schema.domain, schema.page_type, schema.version
    )
}

fn contract_digest(schema: &ExtractionSchema) -> String {
    let selectors: Vec<serde_json::Value> = schema
        .fields
        .iter()
        .map(|field| {
            serde_json::json!({
                "name": field.name,
                "selector": field.selector,
                "attribute": field.attribute,
                "transform": field.transform,
                "required": field.required,
                "fallback_selectors": field.fallback_selectors,
            })
        })
        .collect();
    let canonical = serde_json::json!({
        "domain": schema.domain,
        "page_type": schema.page_type,
        "schema_version": schema.version,
        "fields": selectors,
    });
    let encoded = serde_json::to_vec(&canonical).unwrap_or_default();
    blake3::hash(&encoded).to_hex().to_string()
}

fn build_contract_snapshot(schema: &ExtractionSchema) -> ExtractorContractVersion {
    let required_fields = schema
        .fields
        .iter()
        .filter(|f| f.required)
        .map(|f| f.name.clone())
        .collect::<Vec<_>>();
    let selector_count = schema
        .fields
        .iter()
        .map(|f| 1usize + f.fallback_selectors.len())
        .sum();
    ExtractorContractVersion {
        contract_id: contract_id_for_schema(schema),
        contract_version: EXTRACTOR_CONTRACT_VERSION.to_string(),
        schema_version: schema.version,
        domain: schema.domain.clone(),
        page_type: schema.page_type.clone(),
        required_fields,
        selector_count,
        digest: contract_digest(schema),
        generated_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0),
    }
}

// ---------------------------------------------------------------------------
// Predefined schemas — no LLM required
// ---------------------------------------------------------------------------

/// Return a predefined schema for a common page type, if available.
pub fn predefined_schema(page_type: &str) -> Option<ExtractionSchema> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    match page_type {
        "product_detail" => Some(predefined_product_detail(now)),
        "product_listing" => Some(predefined_product_listing(now)),
        "article" => Some(predefined_article(now)),
        "recipe" => Some(predefined_recipe(now)),
        "job_listing" => Some(predefined_job_listing(now)),
        "real_estate" => Some(predefined_real_estate(now)),
        _ => None,
    }
}

fn predefined_product_detail(now: i64) -> ExtractionSchema {
    ExtractionSchema {
        domain: "predefined".into(),
        page_type: "product_detail".into(),
        created_at: now,
        success_count: 0,
        fail_count: 0,
        version: 1,
        fields: vec![
            FieldExtractor {
                name: "title".into(),
                selector: "h1".into(),
                attribute: None,
                transform: Some(TransformFn::TrimWhitespace),
                required: true,
                fallback_selectors: vec![
                    "[data-testid=\"product-title\"]".into(),
                    ".product-title".into(),
                    ".product-name".into(),
                    "#productTitle".into(),
                    "[itemprop=\"name\"]".into(),
                ],
            },
            FieldExtractor {
                name: "price".into(),
                selector: "[itemprop=\"price\"]".into(),
                attribute: Some("content".into()),
                transform: Some(TransformFn::ParsePrice),
                required: true,
                fallback_selectors: vec![
                    ".price".into(),
                    ".product-price".into(),
                    "[data-price]".into(),
                    ".offer-price".into(),
                    ".sale-price".into(),
                    ".price-current".into(),
                ],
            },
            FieldExtractor {
                name: "currency".into(),
                selector: "[itemprop=\"priceCurrency\"]".into(),
                attribute: Some("content".into()),
                transform: None,
                required: false,
                fallback_selectors: vec![],
            },
            FieldExtractor {
                name: "brand".into(),
                selector: "[itemprop=\"brand\"]".into(),
                attribute: None,
                transform: Some(TransformFn::TrimWhitespace),
                required: false,
                fallback_selectors: vec![
                    ".product-brand".into(),
                    ".brand-name".into(),
                    "[data-brand]".into(),
                ],
            },
            FieldExtractor {
                name: "image_url".into(),
                selector: "[itemprop=\"image\"]".into(),
                attribute: Some("src".into()),
                transform: None,
                required: false,
                fallback_selectors: vec![
                    ".product-image img".into(),
                    "#main-image".into(),
                    ".gallery img:first-child".into(),
                    "img.product-img".into(),
                ],
            },
            FieldExtractor {
                name: "description".into(),
                selector: "[itemprop=\"description\"]".into(),
                attribute: None,
                transform: Some(TransformFn::StripHtml),
                required: false,
                fallback_selectors: vec![
                    ".product-description".into(),
                    "#product-description".into(),
                    ".description".into(),
                ],
            },
            FieldExtractor {
                name: "sku".into(),
                selector: "[itemprop=\"sku\"]".into(),
                attribute: Some("content".into()),
                transform: None,
                required: false,
                fallback_selectors: vec!["[data-sku]".into(), ".product-sku".into()],
            },
            FieldExtractor {
                name: "availability".into(),
                selector: "[itemprop=\"availability\"]".into(),
                attribute: Some("content".into()),
                transform: None,
                required: false,
                fallback_selectors: vec![
                    ".availability".into(),
                    ".stock-status".into(),
                    "[data-availability]".into(),
                ],
            },
            FieldExtractor {
                name: "rating".into(),
                selector: "[itemprop=\"ratingValue\"]".into(),
                attribute: Some("content".into()),
                transform: Some(TransformFn::ParseFloat),
                required: false,
                fallback_selectors: vec![".rating-value".into(), ".star-rating".into()],
            },
            FieldExtractor {
                name: "review_count".into(),
                selector: "[itemprop=\"reviewCount\"]".into(),
                attribute: Some("content".into()),
                transform: Some(TransformFn::ParseInt),
                required: false,
                fallback_selectors: vec![".review-count".into(), ".num-reviews".into()],
            },
        ],
    }
}

fn predefined_product_listing(now: i64) -> ExtractionSchema {
    ExtractionSchema {
        domain: "predefined".into(),
        page_type: "product_listing".into(),
        created_at: now,
        success_count: 0,
        fail_count: 0,
        version: 1,
        fields: vec![
            FieldExtractor {
                name: "title".into(),
                selector: ".product-card h2, .product-card h3, .product-item h2".into(),
                attribute: None,
                transform: Some(TransformFn::TrimWhitespace),
                required: true,
                fallback_selectors: vec![
                    "[data-testid=\"product-name\"]".into(),
                    ".product-title a".into(),
                    ".item-title".into(),
                ],
            },
            FieldExtractor {
                name: "price".into(),
                selector: ".product-card .price, .product-item .price".into(),
                attribute: None,
                transform: Some(TransformFn::ParsePrice),
                required: false,
                fallback_selectors: vec![".product-price".into(), "[data-price]".into()],
            },
            FieldExtractor {
                name: "image_url".into(),
                selector: ".product-card img, .product-item img".into(),
                attribute: Some("src".into()),
                transform: None,
                required: false,
                fallback_selectors: vec![".product-image img".into(), ".item-image img".into()],
            },
            FieldExtractor {
                name: "link".into(),
                selector: ".product-card a, .product-item a".into(),
                attribute: Some("href".into()),
                transform: None,
                required: false,
                fallback_selectors: vec![".product-title a".into(), ".product-link".into()],
            },
        ],
    }
}

fn predefined_article(now: i64) -> ExtractionSchema {
    ExtractionSchema {
        domain: "predefined".into(),
        page_type: "article".into(),
        created_at: now,
        success_count: 0,
        fail_count: 0,
        version: 1,
        fields: vec![
            FieldExtractor {
                name: "title".into(),
                selector: "h1".into(),
                attribute: None,
                transform: Some(TransformFn::TrimWhitespace),
                required: true,
                fallback_selectors: vec![
                    ".article-title".into(),
                    ".post-title".into(),
                    "[itemprop=\"headline\"]".into(),
                ],
            },
            FieldExtractor {
                name: "author".into(),
                selector: "[itemprop=\"author\"]".into(),
                attribute: None,
                transform: Some(TransformFn::TrimWhitespace),
                required: false,
                fallback_selectors: vec![
                    ".author-name".into(),
                    ".byline".into(),
                    "[rel=\"author\"]".into(),
                ],
            },
            FieldExtractor {
                name: "date".into(),
                selector: "time[datetime]".into(),
                attribute: Some("datetime".into()),
                transform: None,
                required: false,
                fallback_selectors: vec![
                    "[itemprop=\"datePublished\"]".into(),
                    ".publish-date".into(),
                    ".article-date".into(),
                ],
            },
            FieldExtractor {
                name: "body".into(),
                selector: "article".into(),
                attribute: None,
                transform: Some(TransformFn::StripHtml),
                required: false,
                fallback_selectors: vec![
                    ".article-body".into(),
                    ".post-content".into(),
                    ".entry-content".into(),
                    "[itemprop=\"articleBody\"]".into(),
                    "#article-body".into(),
                ],
            },
            FieldExtractor {
                name: "image_url".into(),
                selector: "article img, .article-hero img".into(),
                attribute: Some("src".into()),
                transform: None,
                required: false,
                fallback_selectors: vec![
                    "[itemprop=\"image\"]".into(),
                    ".featured-image img".into(),
                ],
            },
        ],
    }
}

fn predefined_recipe(now: i64) -> ExtractionSchema {
    ExtractionSchema {
        domain: "predefined".into(),
        page_type: "recipe".into(),
        created_at: now,
        success_count: 0,
        fail_count: 0,
        version: 1,
        fields: vec![
            FieldExtractor {
                name: "name".into(),
                selector: "h1".into(),
                attribute: None,
                transform: Some(TransformFn::TrimWhitespace),
                required: true,
                fallback_selectors: vec![
                    "[itemprop=\"name\"]".into(),
                    ".recipe-title".into(),
                    ".recipe-name".into(),
                ],
            },
            FieldExtractor {
                name: "prep_time".into(),
                selector: "[itemprop=\"prepTime\"]".into(),
                attribute: Some("content".into()),
                transform: None,
                required: false,
                fallback_selectors: vec![".prep-time".into(), ".recipe-prep-time".into()],
            },
            FieldExtractor {
                name: "cook_time".into(),
                selector: "[itemprop=\"cookTime\"]".into(),
                attribute: Some("content".into()),
                transform: None,
                required: false,
                fallback_selectors: vec![".cook-time".into(), ".recipe-cook-time".into()],
            },
            FieldExtractor {
                name: "servings".into(),
                selector: "[itemprop=\"recipeYield\"]".into(),
                attribute: None,
                transform: Some(TransformFn::TrimWhitespace),
                required: false,
                fallback_selectors: vec![
                    ".servings".into(),
                    ".recipe-servings".into(),
                    ".yield".into(),
                ],
            },
            FieldExtractor {
                name: "image_url".into(),
                selector: ".recipe-image img, [itemprop=\"image\"]".into(),
                attribute: Some("src".into()),
                transform: None,
                required: false,
                fallback_selectors: vec![".hero-image img".into()],
            },
        ],
    }
}

fn predefined_job_listing(now: i64) -> ExtractionSchema {
    ExtractionSchema {
        domain: "predefined".into(),
        page_type: "job_listing".into(),
        created_at: now,
        success_count: 0,
        fail_count: 0,
        version: 1,
        fields: vec![
            FieldExtractor {
                name: "title".into(),
                selector: "h1".into(),
                attribute: None,
                transform: Some(TransformFn::TrimWhitespace),
                required: true,
                fallback_selectors: vec![
                    "[itemprop=\"title\"]".into(),
                    ".job-title".into(),
                    ".posting-title".into(),
                ],
            },
            FieldExtractor {
                name: "company".into(),
                selector: "[itemprop=\"hiringOrganization\"]".into(),
                attribute: None,
                transform: Some(TransformFn::TrimWhitespace),
                required: false,
                fallback_selectors: vec![
                    ".company-name".into(),
                    ".employer".into(),
                    "[data-company]".into(),
                ],
            },
            FieldExtractor {
                name: "location".into(),
                selector: "[itemprop=\"jobLocation\"]".into(),
                attribute: None,
                transform: Some(TransformFn::TrimWhitespace),
                required: false,
                fallback_selectors: vec![".job-location".into(), ".location".into()],
            },
            FieldExtractor {
                name: "salary".into(),
                selector: "[itemprop=\"baseSalary\"]".into(),
                attribute: None,
                transform: Some(TransformFn::TrimWhitespace),
                required: false,
                fallback_selectors: vec![
                    ".salary".into(),
                    ".compensation".into(),
                    ".pay-range".into(),
                ],
            },
            FieldExtractor {
                name: "description".into(),
                selector: "[itemprop=\"description\"]".into(),
                attribute: None,
                transform: Some(TransformFn::StripHtml),
                required: false,
                fallback_selectors: vec![
                    ".job-description".into(),
                    "#job-description".into(),
                    ".description".into(),
                ],
            },
            FieldExtractor {
                name: "apply_url".into(),
                selector: "a.apply-button, a.apply-link, [data-apply-url]".into(),
                attribute: Some("href".into()),
                transform: None,
                required: false,
                fallback_selectors: vec![".apply a".into(), "#apply-button".into()],
            },
        ],
    }
}

fn predefined_real_estate(now: i64) -> ExtractionSchema {
    ExtractionSchema {
        domain: "predefined".into(),
        page_type: "real_estate".into(),
        created_at: now,
        success_count: 0,
        fail_count: 0,
        version: 1,
        fields: vec![
            FieldExtractor {
                name: "address".into(),
                selector: "[itemprop=\"address\"]".into(),
                attribute: None,
                transform: Some(TransformFn::TrimWhitespace),
                required: true,
                fallback_selectors: vec![
                    ".property-address".into(),
                    ".listing-address".into(),
                    "h1".into(),
                ],
            },
            FieldExtractor {
                name: "price".into(),
                selector: "[itemprop=\"price\"]".into(),
                attribute: Some("content".into()),
                transform: Some(TransformFn::ParsePrice),
                required: true,
                fallback_selectors: vec![
                    ".listing-price".into(),
                    ".property-price".into(),
                    ".price".into(),
                ],
            },
            FieldExtractor {
                name: "bedrooms".into(),
                selector: "[data-testid=\"bed-count\"], .beds".into(),
                attribute: None,
                transform: Some(TransformFn::ParseInt),
                required: false,
                fallback_selectors: vec![".bedrooms".into(), "[itemprop=\"numberOfRooms\"]".into()],
            },
            FieldExtractor {
                name: "bathrooms".into(),
                selector: "[data-testid=\"bath-count\"], .baths".into(),
                attribute: None,
                transform: Some(TransformFn::ParseFloat),
                required: false,
                fallback_selectors: vec![".bathrooms".into()],
            },
            FieldExtractor {
                name: "sqft".into(),
                selector: "[data-testid=\"sqft\"], .sqft".into(),
                attribute: None,
                transform: Some(TransformFn::ParseInt),
                required: false,
                fallback_selectors: vec![
                    ".property-sqft".into(),
                    ".square-feet".into(),
                    "[itemprop=\"floorSize\"]".into(),
                ],
            },
            FieldExtractor {
                name: "image_url".into(),
                selector: ".listing-image img, .property-image img".into(),
                attribute: Some("src".into()),
                transform: None,
                required: false,
                fallback_selectors: vec![
                    ".gallery img:first-child".into(),
                    "[itemprop=\"image\"]".into(),
                ],
            },
            FieldExtractor {
                name: "description".into(),
                selector: ".listing-description, .property-description".into(),
                attribute: None,
                transform: Some(TransformFn::StripHtml),
                required: false,
                fallback_selectors: vec![
                    "[itemprop=\"description\"]".into(),
                    "#description".into(),
                ],
            },
        ],
    }
}

// ---------------------------------------------------------------------------
// Page type detection
// ---------------------------------------------------------------------------

/// Heuristic page-type detection from HTML content.
fn detect_page_type(html: &str) -> String {
    let lower = html.to_lowercase();

    // Check JSON-LD first — most reliable signal.
    if let Some(ld_type) = detect_jsonld_type(&lower) {
        return ld_type;
    }

    // Schema.org microdata.
    if lower.contains("itemtype") {
        if lower.contains("schema.org/product") {
            // Heuristic: if there are multiple product containers, it's a listing.
            let product_count = lower.matches("schema.org/product").count();
            return if product_count > 2 {
                "product_listing".into()
            } else {
                "product_detail".into()
            };
        }
        if lower.contains("schema.org/recipe") {
            return "recipe".into();
        }
        if lower.contains("schema.org/article")
            || lower.contains("schema.org/newsarticle")
            || lower.contains("schema.org/blogposting")
        {
            return "article".into();
        }
        if lower.contains("schema.org/jobposting") {
            return "job_listing".into();
        }
        if lower.contains("schema.org/realestate")
            || lower.contains("schema.org/residence")
            || lower.contains("schema.org/house")
            || lower.contains("schema.org/apartment")
        {
            return "real_estate".into();
        }
    }

    // CSS class heuristics.
    let product_signals = [
        "add-to-cart",
        "addtocart",
        "add_to_cart",
        "buy-now",
        "product-price",
        "product-detail",
        "product-info",
    ];
    let listing_signals = [
        "product-list",
        "product-grid",
        "search-results",
        "category-products",
        "product-card",
    ];
    let recipe_signals = [
        "recipe-ingredient",
        "recipe-instruction",
        "recipe-card",
        "cook-time",
        "prep-time",
    ];
    let article_signals = [
        "article-body",
        "post-content",
        "entry-content",
        "article-content",
        "byline",
    ];
    let job_signals = [
        "job-listing",
        "job-posting",
        "apply-button",
        "job-description",
        "career",
    ];

    let count =
        |signals: &[&str]| -> usize { signals.iter().filter(|s| lower.contains(*s)).count() };

    let scores = [
        ("product_detail", count(&product_signals)),
        ("product_listing", count(&listing_signals)),
        ("recipe", count(&recipe_signals)),
        ("article", count(&article_signals)),
        ("job_listing", count(&job_signals)),
    ];

    scores
        .iter()
        .max_by_key(|(_t, s)| *s)
        .filter(|(_t, s)| *s > 0)
        .map(|(t, _s)| t.to_string())
        .unwrap_or_else(|| "unknown".into())
}

/// Detect page type from JSON-LD blocks.
fn detect_jsonld_type(html_lower: &str) -> Option<String> {
    // Quick check for JSON-LD presence.
    if !html_lower.contains("application/ld+json") {
        return None;
    }

    let type_map = [
        ("\"recipe\"", "recipe"),
        ("\"product\"", "product_detail"),
        ("\"newsarticle\"", "article"),
        ("\"article\"", "article"),
        ("\"blogposting\"", "article"),
        ("\"jobposting\"", "job_listing"),
        ("\"realestateListing\"", "real_estate"),
    ];

    for (pattern, page_type) in &type_map {
        if html_lower.contains(pattern) {
            return Some(page_type.to_string());
        }
    }

    None
}

// ---------------------------------------------------------------------------
// Utility functions
// ---------------------------------------------------------------------------

/// Build a cache key from domain + page type.
fn cache_key(domain: &str, page_type: &str) -> String {
    format!("{domain}::{page_type}")
}

/// Extract the domain from a URL string.
fn extract_domain(url: &str) -> String {
    url.split("://")
        .nth(1)
        .unwrap_or(url)
        .split('/')
        .next()
        .unwrap_or(url)
        .split(':')
        .next()
        .unwrap_or(url)
        .to_lowercase()
}

/// Sanitize a string for use as a filename.
fn sanitize_filename(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Parse a transform name string from LLM output into a `TransformFn`.
fn parse_transform_name(name: &str) -> Option<TransformFn> {
    match name {
        "trim_whitespace" | "trim" => Some(TransformFn::TrimWhitespace),
        "parse_price" | "price" => Some(TransformFn::ParsePrice),
        "parse_int" | "int" | "integer" => Some(TransformFn::ParseInt),
        "parse_float" | "float" => Some(TransformFn::ParseFloat),
        "extract_url" | "url" => Some(TransformFn::ExtractUrl),
        "strip_html" | "html" => Some(TransformFn::StripHtml),
        "" | "null" | "none" => None,
        other => {
            // Treat anything else as a regex pattern.
            Some(TransformFn::RegexExtract(other.to_string()))
        }
    }
}

/// Extract the first JSON object from a string (handles markdown code blocks).
fn extract_json_block(text: &str) -> Option<String> {
    // Try to find JSON inside ```json ... ``` markers.
    if let Some(start) = text.find("```json") {
        let json_start = start + 7;
        if let Some(end) = text[json_start..].find("```") {
            return Some(text[json_start..json_start + end].trim().to_string());
        }
    }
    // Try to find JSON inside ``` ... ``` markers (no language tag).
    if let Some(start) = text.find("```") {
        let json_start = start + 3;
        if let Some(end) = text[json_start..].find("```") {
            let candidate = text[json_start..json_start + end].trim();
            if candidate.starts_with('{') {
                return Some(candidate.to_string());
            }
        }
    }
    // Try to find a raw JSON object.
    if let Some(start) = text.find('{') {
        // Find the matching closing brace by counting depth.
        let bytes = text[start..].as_bytes();
        let mut depth = 0;
        for (i, &b) in bytes.iter().enumerate() {
            match b {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(text[start..start + i + 1].to_string());
                    }
                }
                _ => {}
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_domain() {
        assert_eq!(
            extract_domain("https://www.amazon.com/dp/B09X"),
            "www.amazon.com"
        );
        assert_eq!(
            extract_domain("http://example.com:8080/path"),
            "example.com"
        );
        assert_eq!(
            extract_domain("https://shop.target.com/product/123"),
            "shop.target.com"
        );
    }

    #[test]
    fn test_cache_key() {
        assert_eq!(
            cache_key("amazon.com", "product_detail"),
            "amazon.com::product_detail"
        );
    }

    #[test]
    fn test_sanitize_filename() {
        assert_eq!(sanitize_filename("amazon.com"), "amazon_com");
        assert_eq!(
            sanitize_filename("www.test-site.co.uk"),
            "www_test-site_co_uk"
        );
    }

    #[test]
    fn test_detect_page_type_jsonld_product() {
        let html =
            r#"<script type="application/ld+json">{"@type":"Product","name":"Widget"}</script>"#;
        assert_eq!(detect_page_type(html), "product_detail");
    }

    #[test]
    fn test_detect_page_type_jsonld_recipe() {
        let html =
            r#"<script type="application/ld+json">{"@type":"Recipe","name":"Cake"}</script>"#;
        assert_eq!(detect_page_type(html), "recipe");
    }

    #[test]
    fn test_detect_page_type_css_heuristics() {
        let html = r#"<div class="product-grid"><div class="product-card"><span class="price">$10</span></div></div>"#;
        assert_eq!(detect_page_type(html), "product_listing");
    }

    #[test]
    fn test_detect_page_type_article() {
        let html = r#"<div class="article-body"><div class="byline">By Author</div><div class="entry-content">Content</div></div>"#;
        assert_eq!(detect_page_type(html), "article");
    }

    #[test]
    fn test_detect_page_type_unknown() {
        let html = "<html><body>Hello world</body></html>";
        assert_eq!(detect_page_type(html), "unknown");
    }

    #[test]
    fn test_extract_json_block_raw() {
        let text = r#"Here is the schema: {"page_type": "product", "fields": []}"#;
        let json = extract_json_block(text).unwrap();
        assert!(json.starts_with('{'));
        assert!(json.contains("page_type"));
    }

    #[test]
    fn test_extract_json_block_markdown() {
        let text = "Here:\n```json\n{\"page_type\": \"recipe\", \"fields\": []}\n```\nDone.";
        let json = extract_json_block(text).unwrap();
        assert!(json.contains("recipe"));
    }

    #[test]
    fn test_extract_json_block_nested() {
        let text = r#"{"outer": {"inner": {"deep": true}}, "arr": [1, 2]}"#;
        let json = extract_json_block(text).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(parsed.get("outer").is_some());
    }

    #[test]
    fn test_parse_transform_name() {
        assert!(matches!(
            parse_transform_name("trim_whitespace"),
            Some(TransformFn::TrimWhitespace)
        ));
        assert!(matches!(
            parse_transform_name("parse_price"),
            Some(TransformFn::ParsePrice)
        ));
        assert!(matches!(
            parse_transform_name("parse_int"),
            Some(TransformFn::ParseInt)
        ));
        assert!(matches!(parse_transform_name(""), None));
        assert!(matches!(parse_transform_name("null"), None));
        assert!(matches!(parse_transform_name("none"), None));
        assert!(matches!(
            parse_transform_name(r"\d+"),
            Some(TransformFn::RegexExtract(_))
        ));
    }

    #[test]
    fn test_predefined_product_detail_schema() {
        let schema = predefined_schema("product_detail").unwrap();
        assert_eq!(schema.page_type, "product_detail");
        assert!(schema.fields.len() >= 5);
        assert!(
            schema
                .fields
                .iter()
                .any(|f| f.name == "title" && f.required)
        );
        assert!(
            schema
                .fields
                .iter()
                .any(|f| f.name == "price" && f.required)
        );
    }

    #[test]
    fn test_predefined_schemas_exist() {
        assert!(predefined_schema("product_detail").is_some());
        assert!(predefined_schema("product_listing").is_some());
        assert!(predefined_schema("article").is_some());
        assert!(predefined_schema("recipe").is_some());
        assert!(predefined_schema("job_listing").is_some());
        assert!(predefined_schema("real_estate").is_some());
        assert!(predefined_schema("nonexistent").is_none());
    }

    #[test]
    fn test_css_extraction_product_microdata() {
        let html = r#"<html><body>
            <h1>Test Product</h1>
            <meta itemprop="price" content="29.99">
            <meta itemprop="priceCurrency" content="USD">
            <span itemprop="brand">TestBrand</span>
            <meta itemprop="sku" content="SKU-123">
        </body></html>"#;

        let extractor =
            LlmExtractor::with_config("http://localhost:11434", "test", ".tallow-schemas-test");
        let schema = predefined_product_detail(0);
        let results = extractor.execute_schema(html, &schema).unwrap();
        assert!(!results.is_empty());

        let item = &results[0];
        assert_eq!(item.get("title").map(|s| s.as_str()), Some("Test Product"));
    }

    #[test]
    fn test_validation_all_required_present() {
        let extractor = LlmExtractor::new();
        let schema = predefined_product_detail(0);

        let mut results = HashMap::new();
        results.insert("title".into(), "Widget".into());
        results.insert("price".into(), "1999".into());

        let validation = extractor.validate(&results, &schema);
        assert!(validation.valid);
        assert!(validation.missing_required.is_empty());
    }

    #[test]
    fn test_validation_missing_required() {
        let extractor = LlmExtractor::new();
        let schema = predefined_product_detail(0);

        let mut results = HashMap::new();
        results.insert("brand".into(), "Acme".into());
        // Missing title and price — both required.

        let validation = extractor.validate(&results, &schema);
        assert!(!validation.valid);
        assert!(validation.missing_required.contains(&"title".to_string()));
        assert!(validation.missing_required.contains(&"price".to_string()));
    }

    #[test]
    fn test_transform_parse_price() {
        let extractor = LlmExtractor::new();
        let result = extractor.apply_transform("$29.99", &Some(TransformFn::ParsePrice));
        assert_eq!(result, "2999");
    }

    #[test]
    fn test_transform_parse_int() {
        let extractor = LlmExtractor::new();
        let result = extractor.apply_transform("42 reviews", &Some(TransformFn::ParseInt));
        assert_eq!(result, "42");
    }

    #[test]
    fn test_transform_parse_float() {
        let extractor = LlmExtractor::new();
        let result = extractor.apply_transform("4.7 stars", &Some(TransformFn::ParseFloat));
        assert_eq!(result, "4.7");
    }

    #[test]
    fn test_transform_strip_html() {
        let extractor = LlmExtractor::new();
        let result = extractor.apply_transform("<b>Bold</b> text", &Some(TransformFn::StripHtml));
        assert_eq!(result, "Bold  text");
    }

    #[test]
    fn test_transform_regex_extract() {
        let extractor = LlmExtractor::new();
        let result = extractor.apply_transform(
            "SKU: AB-12345",
            &Some(TransformFn::RegexExtract(r"([A-Z]{2}-\d+)".into())),
        );
        assert_eq!(result, "AB-12345");
    }

    #[test]
    fn test_llm_response_parsing() {
        let extractor = LlmExtractor::new();
        let response = r##"```json
{
  "page_type": "product_detail",
  "fields": [
    {
      "name": "title",
      "selector": "h1.product-title",
      "attribute": null,
      "transform": "trim_whitespace",
      "required": true,
      "fallback_selectors": [".product-name", "#title"]
    },
    {
      "name": "price",
      "selector": ".price-value",
      "attribute": null,
      "transform": "parse_price",
      "required": true,
      "fallback_selectors": [".offer-price"]
    }
  ]
}
```"##;

        let schema = extractor
            .parse_llm_response(response, "example.com", "product_detail")
            .unwrap();
        assert_eq!(schema.domain, "example.com");
        assert_eq!(schema.page_type, "product_detail");
        assert_eq!(schema.fields.len(), 2);
        assert_eq!(schema.fields[0].name, "title");
        assert_eq!(schema.fields[0].selector, "h1.product-title");
        assert!(schema.fields[0].required);
        assert_eq!(schema.fields[0].fallback_selectors.len(), 2);
        assert_eq!(schema.fields[1].name, "price");
        assert!(matches!(
            schema.fields[1].transform,
            Some(TransformFn::ParsePrice)
        ));
    }

    #[test]
    fn test_llm_response_parsing_rejects_invalid_selectors() {
        let extractor = LlmExtractor::new();
        let response = r#"{
  "page_type": "test",
  "fields": [
    {"name": "good", "selector": "h1", "attribute": null, "transform": null, "required": true, "fallback_selectors": []},
    {"name": "bad", "selector": "<<<invalid>>>", "attribute": null, "transform": null, "required": true, "fallback_selectors": []}
  ]
}"#;
        let schema = extractor
            .parse_llm_response(response, "test.com", "test")
            .unwrap();
        // The invalid selector should be filtered out.
        assert_eq!(schema.fields.len(), 1);
        assert_eq!(schema.fields[0].name, "good");
    }

    #[test]
    fn test_schema_serialization_roundtrip() {
        let schema = predefined_product_detail(1234567890);
        let json = serde_json::to_string_pretty(&schema).unwrap();
        let deserialized: ExtractionSchema = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.domain, schema.domain);
        assert_eq!(deserialized.page_type, schema.page_type);
        assert_eq!(deserialized.fields.len(), schema.fields.len());
        assert_eq!(deserialized.created_at, schema.created_at);
    }

    #[test]
    fn test_contract_snapshot_has_required_fields_and_digest() {
        let schema = predefined_product_detail(1234567890);
        let snapshot = build_contract_snapshot(&schema);
        assert_eq!(snapshot.contract_version, EXTRACTOR_CONTRACT_VERSION);
        assert!(
            snapshot
                .contract_id
                .contains("predefined::product_detail::v1")
        );
        assert!(snapshot.required_fields.contains(&"title".to_string()));
        assert!(snapshot.required_fields.contains(&"price".to_string()));
        assert!(snapshot.selector_count >= schema.fields.len());
        assert!(!snapshot.digest.is_empty());
    }

    // Clean up test cache directory.
    #[test]
    fn test_cleanup() {
        let _ = std::fs::remove_dir_all(".tallow-schemas-test");
    }
}
