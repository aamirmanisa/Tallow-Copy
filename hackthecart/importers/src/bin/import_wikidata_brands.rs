//! Import brand entities from Wikidata via SPARQL.
//!
//! Pulls everything that is (transitively) an instance of brand (Q431289)
//! along with logo, parent company, country, founding date, and GS1 prefix.

use anyhow::{Context, Result};
use clap::Parser;
use hackthecart_importers::Database;
use indicatif::{ProgressBar, ProgressStyle};
use serde::Deserialize;

const ENDPOINT: &str = "https://query.wikidata.org/sparql";
const PAGE_SIZE: u32 = 1000;

#[derive(Parser, Debug)]
struct Args {
    #[arg(long, default_value = "postgres://localhost/hackthecart")]
    db: String,
    #[arg(long, default_value_t = false)]
    dry_run: bool,
    /// Stop after this many pages (0 = no limit)
    #[arg(long, default_value_t = 0)]
    max_pages: u32,
}

#[derive(Debug, Deserialize)]
struct SparqlResponse {
    results: SparqlResults,
}

#[derive(Debug, Deserialize)]
struct SparqlResults {
    bindings: Vec<serde_json::Value>,
}

fn build_query(limit: u32, offset: u32) -> String {
    format!(
        r#"
SELECT ?brand ?brandLabel ?logo ?parent ?parentLabel ?country ?countryLabel ?founded ?gs1 WHERE {{
  ?brand wdt:P31/wdt:P279* wd:Q431289 .
  OPTIONAL {{ ?brand wdt:P154 ?logo. }}
  OPTIONAL {{ ?brand wdt:P749 ?parent. }}
  OPTIONAL {{ ?brand wdt:P17  ?country. }}
  OPTIONAL {{ ?brand wdt:P571 ?founded. }}
  OPTIONAL {{ ?brand wdt:P3066 ?gs1. }}
  SERVICE wikibase:label {{ bd:serviceParam wikibase:language "en". }}
}}
LIMIT {limit} OFFSET {offset}
"#
    )
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let db = if args.dry_run {
        None
    } else {
        Some(Database::connect(&args.db).await.context("db connect")?)
    };

    let client = reqwest::Client::builder()
        .user_agent("hackthecart-importers/0.1 (https://hackthecart.local)")
        .build()?;

    let pb = ProgressBar::new_spinner();
    pb.set_style(ProgressStyle::with_template("{spinner} page {pos} · {elapsed}").unwrap());

    let mut page = 0u32;
    loop {
        let q = build_query(PAGE_SIZE, page * PAGE_SIZE);
        let resp = client
            .get(ENDPOINT)
            .header("Accept", "application/sparql-results+json")
            .query(&[("query", q.as_str())])
            .send()
            .await?;

        if !resp.status().is_success() {
            anyhow::bail!("wikidata returned {}", resp.status());
        }

        let body: SparqlResponse = resp.json().await?;
        let n = body.results.bindings.len();
        if n == 0 {
            break;
        }

        for b in &body.results.bindings {
            let brand_uri = pluck(b, "brand").unwrap_or_default();
            let label = pluck(b, "brandLabel").unwrap_or_default();
            if label.is_empty() {
                continue;
            }
            let qid = brand_uri.rsplit('/').next().unwrap_or("").to_string();

            if let Some(db) = &db {
                sqlx::query(
                    r#"
                    INSERT INTO brands (qid, label, logo_url, parent_company, country, founded, gs1_prefix)
                    VALUES ($1,$2,$3,$4,$5,$6,$7)
                    ON CONFLICT (qid) DO UPDATE SET
                        label = EXCLUDED.label,
                        logo_url = COALESCE(EXCLUDED.logo_url, brands.logo_url),
                        parent_company = COALESCE(EXCLUDED.parent_company, brands.parent_company),
                        country = COALESCE(EXCLUDED.country, brands.country),
                        founded = COALESCE(EXCLUDED.founded, brands.founded),
                        gs1_prefix = COALESCE(EXCLUDED.gs1_prefix, brands.gs1_prefix)
                    "#,
                )
                .bind(&qid)
                .bind(&label)
                .bind(pluck(b, "logo"))
                .bind(pluck(b, "parentLabel"))
                .bind(pluck(b, "countryLabel"))
                .bind(pluck(b, "founded"))
                .bind(pluck(b, "gs1"))
                .execute(&db.pool)
                .await?;
            }
        }

        page += 1;
        pb.set_position(page as u64);

        if (n as u32) < PAGE_SIZE {
            break;
        }
        if args.max_pages > 0 && page >= args.max_pages {
            break;
        }
    }

    pb.finish_with_message(format!("done — {page} pages"));
    Ok(())
}

fn pluck(binding: &serde_json::Value, key: &str) -> Option<String> {
    binding
        .get(key)?
        .get("value")?
        .as_str()
        .map(|s| s.to_string())
}
