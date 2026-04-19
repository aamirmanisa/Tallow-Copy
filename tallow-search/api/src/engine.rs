use std::collections::HashMap;
use serde::{Deserialize, Serialize};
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
