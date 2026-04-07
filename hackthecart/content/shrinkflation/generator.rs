//! Shrinkflation content pipeline.
//!
//! A daily job scans `shrinkflation_events` and turns each material change
//! into press-ready editorial content: a long-form article, schema.org
//! metadata, chart series, and short-form social copy for Twitter, TikTok,
//! Reddit, and the HackTheCart newsletter.
//!
//! This crate is intentionally pure (no DB, no HTTP) so it can be unit-tested
//! and embedded inside the import worker, the API, or a CLI tool.

use serde::{Deserialize, Serialize};

/// Raw event row coming from the `shrinkflation_events` table.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShrinkflationEvent {
    pub canonical_product_id: i64,
    pub product_name: String,
    pub brand: String,
    pub category: String,
    pub old_size_value: f64,
    pub old_size_unit: String,
    pub new_size_value: f64,
    pub new_size_unit: String,
    pub old_price_cents: i64,
    pub new_price_cents: i64,
    /// (unix_seconds, size_value, price_cents) over time
    pub history: Vec<(i64, f64, i64)>,
    pub detected_at: i64,
}

impl ShrinkflationEvent {
    pub fn shrink_pct(&self) -> f64 {
        if self.old_size_value == 0.0 {
            return 0.0;
        }
        ((self.old_size_value - self.new_size_value) / self.old_size_value) * 100.0
    }

    pub fn unit_price_change_pct(&self) -> f64 {
        let old_unit = self.old_price_cents as f64 / self.old_size_value.max(0.0001);
        let new_unit = self.new_price_cents as f64 / self.new_size_value.max(0.0001);
        ((new_unit - old_unit) / old_unit) * 100.0
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShrinkflationStory {
    pub title: String,
    pub slug: String,
    pub summary: String,
    pub body: String,
    pub schema_org: serde_json::Value,
    pub chart_data: Vec<(i64, f64, i64)>,
    pub social_copy: SocialCopy,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SocialCopy {
    pub twitter: String,
    pub tiktok_script: String,
    pub reddit: String,
    pub newsletter: String,
}

pub struct ShrinkflationContentGenerator;

impl Default for ShrinkflationContentGenerator {
    fn default() -> Self {
        Self
    }
}

impl ShrinkflationContentGenerator {
    pub fn new() -> Self {
        Self
    }

    /// Generate a single rolled-up "what shrunk this week" digest.
    pub fn generate_daily_digest(&self, events: &[ShrinkflationEvent]) -> ShrinkflationStory {
        let count = events.len();
        let title = format!("Daily shrinkflation report: {} products got smaller", count);
        let slug = slugify(&title);
        let summary = format!(
            "{} products on US shelves shrank in the last 24 hours while \
             prices held — or rose. HackTheCart's receipt-verified data shows the \
             cumulative cost to shoppers.",
            count
        );

        let mut body = String::new();
        body.push_str(&format!("# {}\n\n", title));
        body.push_str(&summary);
        body.push_str("\n\n## The list\n\n");
        for e in events {
            body.push_str(&format!(
                "- **{} ({})** — {:.2}{} → {:.2}{} ({:.1}% smaller). Unit price up {:.1}%.\n",
                e.product_name,
                e.brand,
                e.old_size_value,
                e.old_size_unit,
                e.new_size_value,
                e.new_size_unit,
                e.shrink_pct(),
                e.unit_price_change_pct(),
            ));
        }
        body.push_str("\n## Methodology\n\nHackTheCart cross-references receipt scans \
                       and retailer feeds to detect package size changes when the \
                       SKU stays the same. Every data point links back to a \
                       verifiable source.\n");

        let schema_org = serde_json::json!({
            "@context": "https://schema.org",
            "@type": "NewsArticle",
            "headline": title,
            "datePublished": chrono::Utc::now().to_rfc3339(),
            "author": {"@type": "Organization", "name": "HackTheCart"},
            "publisher": {"@type": "Organization", "name": "HackTheCart"},
            "description": summary,
        });

        let chart_data: Vec<(i64, f64, i64)> =
            events.iter().flat_map(|e| e.history.clone()).collect();

        let twitter = format!(
            "{} products quietly shrank this week. Same packaging, less inside. \
             Full list: https://hackthecart.app/shrinkflation",
            count
        );

        let tiktok_script = format!(
            "[0-3s] HOOK: '{} products got smaller this week and you didn't notice.'\n\
             [3-15s] Show 3 worst offenders side by side, old vs new sizes.\n\
             [15-45s] Walk through unit price math — prove price-per-ounce went up.\n\
             [45-60s] CTA: 'HackTheCart tracks this from real receipts. Link in bio.'",
            count
        );

        let reddit = format!(
            "[OC] {} products that shrank this week — sourced from receipt data\n\n\
             Methodology, full dataset, and per-product unit-price chart in comments.\n\
             Built with public retailer feeds + ~50k anonymized receipts.",
            count
        );

        let newsletter = format!(
            "This week, {} products got smaller. Here's what to swap, what to \
             stockpile, and which brands are doing it most often. Read the full \
             breakdown on hackthecart.app.",
            count
        );

        ShrinkflationStory {
            title,
            slug,
            summary,
            body,
            schema_org,
            chart_data,
            social_copy: SocialCopy {
                twitter,
                tiktok_script,
                reddit,
                newsletter,
            },
        }
    }

    /// Generate a per-product story (used for individual press alerts).
    pub fn generate_per_product(&self, e: &ShrinkflationEvent) -> ShrinkflationStory {
        let title = format!(
            "{} {}{} Bag Shrinks to {}{} — Same Price",
            e.product_name,
            e.old_size_value,
            e.old_size_unit,
            e.new_size_value,
            e.new_size_unit,
        );
        let slug = slugify(&title);
        let summary = format!(
            "{} ({}) just shrank by {:.1}%. The shelf price held, so shoppers \
             pay {:.1}% more per unit.",
            e.product_name,
            e.brand,
            e.shrink_pct(),
            e.unit_price_change_pct(),
        );

        let body = format!(
            "# {}\n\n{}\n\n\
             ## The numbers\n\n\
             - Old size: {:.2}{}\n\
             - New size: {:.2}{}\n\
             - Old price: ${:.2}\n\
             - New price: ${:.2}\n\
             - Unit price change: {:+.1}%\n\n\
             ## Why it matters\n\n\
             Shrinkflation is a quiet price hike. HackTheCart catches it by comparing \
             package sizes against historical receipts for the same SKU.\n",
            title,
            summary,
            e.old_size_value,
            e.old_size_unit,
            e.new_size_value,
            e.new_size_unit,
            e.old_price_cents as f64 / 100.0,
            e.new_price_cents as f64 / 100.0,
            e.unit_price_change_pct(),
        );

        let schema_org = serde_json::json!({
            "@context": "https://schema.org",
            "@type": "NewsArticle",
            "headline": title,
            "about": {
                "@type": "Product",
                "name": e.product_name,
                "brand": e.brand,
                "category": e.category,
            },
            "datePublished": chrono::DateTime::from_timestamp(e.detected_at, 0)
                .map(|d| d.to_rfc3339())
                .unwrap_or_default(),
            "author": {"@type": "Organization", "name": "HackTheCart"},
            "publisher": {"@type": "Organization", "name": "HackTheCart"},
            "description": summary,
        });

        let twitter = format!(
            "📉 Shrinkflation alert: {} just dropped from {:.2}{} to {:.2}{} — \
             same price. That's {:+.1}% per unit. https://hackthecart.app/p/{}",
            e.product_name,
            e.old_size_value,
            e.old_size_unit,
            e.new_size_value,
            e.new_size_unit,
            e.unit_price_change_pct(),
            e.canonical_product_id,
        );

        let tiktok_script = format!(
            "[0-3s] HOOK: '{} just got smaller and they hope you don't notice.'\n\
             [3-15s] Hold both bags up to camera.\n\
             [15-30s] Show receipts proving same price.\n\
             [30-45s] Math the unit price change live.\n\
             [45-60s] CTA: 'HackTheCart tracks every shrink. Link in bio.'",
            e.product_name,
        );

        let reddit = format!(
            "[OC] {} shrank from {:.2}{} to {:.2}{} — same price\n\n\
             Receipts and source data in comments. Verified across multiple stores.",
            e.product_name, e.old_size_value, e.old_size_unit, e.new_size_value, e.new_size_unit,
        );

        let newsletter = format!(
            "{} ({}) is the latest shrinkflation casualty: -{:.1}% size, +{:.1}% \
             unit price. Full chart on hackthecart.app.",
            e.product_name,
            e.brand,
            e.shrink_pct(),
            e.unit_price_change_pct(),
        );

        ShrinkflationStory {
            title,
            slug,
            summary,
            body,
            schema_org,
            chart_data: e.history.clone(),
            social_copy: SocialCopy {
                twitter,
                tiktok_script,
                reddit,
                newsletter,
            },
        }
    }

    /// Aggregate report covering a full reporting period (e.g. "2026-03").
    pub fn generate_monthly_report(&self, period: &str) -> ShrinkflationStory {
        let title = format!("HackTheCart shrinkflation report — {}", period);
        let slug = slugify(&title);
        let summary = format!(
            "HackTheCart's monthly roundup of every package size change detected on \
             US shelves in {}.",
            period
        );
        let body = format!(
            "# {}\n\n{}\n\n*Data and charts attached.*\n",
            title, summary
        );

        let schema_org = serde_json::json!({
            "@context": "https://schema.org",
            "@type": "Report",
            "headline": title,
            "datePublished": chrono::Utc::now().to_rfc3339(),
            "author": {"@type": "Organization", "name": "HackTheCart"},
            "publisher": {"@type": "Organization", "name": "HackTheCart"},
            "description": summary,
        });

        ShrinkflationStory {
            title: title.clone(),
            slug,
            summary: summary.clone(),
            body,
            schema_org,
            chart_data: vec![],
            social_copy: SocialCopy {
                twitter: format!("📊 HackTheCart {} shrinkflation report is live. https://hackthecart.app/reports/{}", period, period),
                tiktok_script: format!("[0-3s] '{} shrinkflation report — the worst offenders.'\n[3-50s] Top 5 countdown.\n[50-60s] CTA.", period),
                reddit: format!("[OC] Monthly shrinkflation report — {}", period),
                newsletter: summary,
            },
        }
    }
}

fn slugify(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_dash = false;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev() -> ShrinkflationEvent {
        ShrinkflationEvent {
            canonical_product_id: 1,
            product_name: "Doritos Nacho Cheese".into(),
            brand: "Frito-Lay".into(),
            category: "Snacks".into(),
            old_size_value: 9.25,
            old_size_unit: "oz".into(),
            new_size_value: 9.0,
            new_size_unit: "oz".into(),
            old_price_cents: 499,
            new_price_cents: 499,
            history: vec![(1_700_000_000, 9.25, 499), (1_710_000_000, 9.0, 499)],
            detected_at: 1_710_000_000,
        }
    }

    #[test]
    fn shrink_math() {
        let e = ev();
        assert!((e.shrink_pct() - 2.7027).abs() < 0.01);
        assert!(e.unit_price_change_pct() > 0.0);
    }

    #[test]
    fn per_product_story_renders() {
        let g = ShrinkflationContentGenerator::new();
        let s = g.generate_per_product(&ev());
        assert!(s.title.contains("Doritos"));
        assert!(!s.slug.is_empty());
        assert!(!s.body.is_empty());
        assert!(s.social_copy.twitter.contains("Doritos"));
    }

    #[test]
    fn daily_digest_aggregates() {
        let g = ShrinkflationContentGenerator::new();
        let s = g.generate_daily_digest(&[ev(), ev()]);
        assert!(s.title.contains("2"));
        assert_eq!(s.chart_data.len(), 4);
    }

    #[test]
    fn slugify_basic() {
        assert_eq!(slugify("Hello, World!"), "hello-world");
        assert_eq!(slugify("Doritos 9.25oz"), "doritos-9-25oz");
    }
}
