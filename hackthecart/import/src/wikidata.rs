//! Wikidata SPARQL importer for brand entities.
//!
//! Endpoint: <https://query.wikidata.org/sparql>
//! We pull every entity that is (transitively) an instance of `Q431289`
//! (brand) and pull a small set of useful properties.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use rusqlite::{params, Connection};
use serde::Deserialize;

use crate::models::ImportStats;

#[derive(Debug, Clone)]
pub struct WikidataBrand {
    pub qid: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub logo_url: Option<String>,
    pub parent_company: Option<String>,
    pub country: Option<String>,
    pub founded_year: Option<i32>,
    pub website: Option<String>,
    pub gs1_prefix: Option<String>,
}

pub struct WikidataImporter {
    pub db_path: PathBuf,
    pub endpoint: String,
}

impl WikidataImporter {
    pub fn new(db_path: impl AsRef<Path>) -> Self {
        Self {
            db_path: db_path.as_ref().to_path_buf(),
            endpoint: "https://query.wikidata.org/sparql".to_string(),
        }
    }

    /// Build the SPARQL query that enumerates brand entities.
    /// Pure function — unit-tested without network access.
    pub fn brands_query() -> String {
        r#"SELECT ?brand ?brandLabel ?logo ?parent ?country ?website ?inception WHERE {
  ?brand wdt:P31/wdt:P279* wd:Q431289 .
  OPTIONAL { ?brand wdt:P154 ?logo }
  OPTIONAL { ?brand wdt:P749 ?parent }
  OPTIONAL { ?brand wdt:P17 ?country }
  OPTIONAL { ?brand wdt:P856 ?website }
  OPTIONAL { ?brand wdt:P571 ?inception }
  SERVICE wikibase:label { bd:serviceParam wikibase:language "en" }
}
LIMIT 10000"#
            .to_string()
    }

    pub fn fetch_all_brands(&self) -> Result<Vec<WikidataBrand>> {
        let client = reqwest::blocking::Client::builder()
            .user_agent("hackthecart-import/0.1 (+https://hackthecart.local)")
            .timeout(Duration::from_secs(180))
            .build()?;
        let resp = client
            .get(&self.endpoint)
            .query(&[("query", Self::brands_query()), ("format", "json".into())])
            .header("Accept", "application/sparql-results+json")
            .send()?;
        if !resp.status().is_success() {
            return Err(anyhow!("wikidata http {}", resp.status()));
        }
        let parsed: SparqlResults = resp.json()?;
        Ok(parsed.into_brands())
    }

    /// Build a lowercase alias → canonical name index for fuzzy matching.
    pub fn build_alias_map(&self, brands: &[WikidataBrand]) -> HashMap<String, String> {
        let mut map = HashMap::new();
        for b in brands {
            map.insert(b.name.to_ascii_lowercase(), b.name.clone());
            for a in &b.aliases {
                map.insert(a.to_ascii_lowercase(), b.name.clone());
            }
        }
        map
    }

    pub fn run(&self) -> Result<ImportStats> {
        let start = Instant::now();
        let mut conn = Connection::open(&self.db_path)?;
        let brands = self.fetch_all_brands()?;
        let mut stats = ImportStats::default();
        stats.rows_read = brands.len() as u64;
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO brands
                    (name, aliases, logo_url, parent_company, country,
                     wikidata_qid, gs1_prefix, website)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for b in &brands {
                let aliases = serde_json::to_string(&b.aliases).unwrap_or_else(|_| "[]".into());
                let n = stmt.execute(params![
                    b.name,
                    aliases,
                    b.logo_url,
                    b.parent_company,
                    b.country,
                    b.qid,
                    b.gs1_prefix,
                    b.website,
                ])?;
                if n > 0 {
                    stats.rows_inserted += 1;
                } else {
                    stats.rows_skipped += 1;
                }
            }
        }
        tx.commit()?;
        stats.duration_seconds = start.elapsed().as_secs_f64();
        Ok(stats)
    }
}

// ---------- SPARQL JSON DTOs ----------

#[derive(Debug, Deserialize)]
struct SparqlResults {
    results: SparqlInner,
}

#[derive(Debug, Deserialize)]
struct SparqlInner {
    bindings: Vec<HashMap<String, SparqlValue>>,
}

#[derive(Debug, Deserialize)]
struct SparqlValue {
    value: String,
}

impl SparqlResults {
    fn into_brands(self) -> Vec<WikidataBrand> {
        self.results
            .bindings
            .into_iter()
            .filter_map(|row| {
                let brand_uri = row.get("brand")?.value.clone();
                let qid = brand_uri
                    .rsplit('/')
                    .next()
                    .unwrap_or(&brand_uri)
                    .to_string();
                let name = row.get("brandLabel").map(|v| v.value.clone())?;
                let inception = row
                    .get("inception")
                    .and_then(|v| v.value.get(0..4).and_then(|s| s.parse::<i32>().ok()));
                Some(WikidataBrand {
                    qid,
                    name,
                    aliases: Vec::new(),
                    logo_url: row.get("logo").map(|v| v.value.clone()),
                    parent_company: row.get("parent").map(|v| v.value.clone()),
                    country: row.get("country").map(|v| v.value.clone()),
                    founded_year: inception,
                    website: row.get("website").map(|v| v.value.clone()),
                    gs1_prefix: None,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparql_query_includes_required_clauses() {
        let q = WikidataImporter::brands_query();
        assert!(q.contains("wd:Q431289"), "must filter by brand class");
        assert!(q.contains("wdt:P31/wdt:P279*"), "must use subclass walk");
        assert!(q.contains("wdt:P154"), "must request logo");
        assert!(q.contains("wdt:P749"), "must request parent");
        assert!(q.contains("LIMIT"));
    }

    #[test]
    fn parses_sparql_response() {
        let body = r#"{
            "head": {"vars": ["brand","brandLabel"]},
            "results": {
                "bindings": [
                    {
                        "brand":      {"type":"uri","value":"http://www.wikidata.org/entity/Q24"},
                        "brandLabel": {"type":"literal","value":"Coca-Cola"},
                        "website":    {"type":"uri","value":"https://coca-cola.com"}
                    }
                ]
            }
        }"#;
        let r: SparqlResults = serde_json::from_str(body).unwrap();
        let brands = r.into_brands();
        assert_eq!(brands.len(), 1);
        assert_eq!(brands[0].qid, "Q24");
        assert_eq!(brands[0].name, "Coca-Cola");
        assert_eq!(brands[0].website.as_deref(), Some("https://coca-cola.com"));
    }

    #[test]
    fn alias_map_is_case_insensitive() {
        let imp = WikidataImporter::new("/tmp/x.db");
        let brands = vec![WikidataBrand {
            qid: "Q1".into(),
            name: "Coca-Cola".into(),
            aliases: vec!["Coke".into()],
            logo_url: None,
            parent_company: None,
            country: None,
            founded_year: None,
            website: None,
            gs1_prefix: None,
        }];
        let m = imp.build_alias_map(&brands);
        assert_eq!(m.get("coca-cola").map(|s| s.as_str()), Some("Coca-Cola"));
        assert_eq!(m.get("coke").map(|s| s.as_str()), Some("Coca-Cola"));
    }
}
