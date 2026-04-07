use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataSource {
    UsdaFdc,
    OpenFoodFacts,
    Wikidata,
    BlsCpi,
    RetailerApi,
    ScrapedRetailer,
    UserSubmitted,
    UserReceiptOcr,
    FlippApi,
    InstacartScrape,
}

impl DataSource {
    pub fn trust_score(&self) -> f64 {
        match self {
            DataSource::UsdaFdc => 1.0,
            DataSource::BlsCpi => 1.0,
            DataSource::RetailerApi => 0.95,
            DataSource::UserReceiptOcr => 0.95,
            DataSource::FlippApi => 0.93,
            DataSource::OpenFoodFacts => 0.85,
            DataSource::ScrapedRetailer => 0.85,
            DataSource::Wikidata => 0.80,
            DataSource::UserSubmitted => 0.75,
            DataSource::InstacartScrape => 0.65,
        }
    }

    pub fn license(&self) -> &'static str {
        match self {
            DataSource::UsdaFdc => "public-domain",
            DataSource::BlsCpi => "public-domain",
            DataSource::OpenFoodFacts => "ODbL-1.0",
            DataSource::Wikidata => "CC0",
            _ => "proprietary",
        }
    }
}
