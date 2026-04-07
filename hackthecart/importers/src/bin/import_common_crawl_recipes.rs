//! Download a single Common Crawl WAT file and import every Schema.org
//! Recipe JSON-LD object found inside.
//!
//! Usage:
//!     import_common_crawl_recipes \
//!         --crawl CC-MAIN-2025-08 \
//!         --database-url postgres://... \
//!         [--wat-path /path/to/local.warc.wat.gz] \
//!         [--limit 1]

use anyhow::{anyhow, Context, Result};
use clap::Parser;
use flate2::read::GzDecoder;
use futures_util::StreamExt;
use hackthecart_importers::recipe::ingredient_matcher::IngredientMatcher;
use hackthecart_importers::recipe::store::RecipeStore;
use hackthecart_importers::recipe::wat_reader::WatReader;
use hackthecart_importers::Database;
use std::fs::File;
use std::io::{Read, Write};
use std::path::PathBuf;

#[derive(Parser, Debug)]
struct Args {
    /// Common Crawl crawl id, e.g. "CC-MAIN-2025-08".
    #[arg(long, default_value = "CC-MAIN-2025-08")]
    crawl: String,

    #[arg(long)]
    database_url: Option<String>,

    /// Skip download and use a local WAT file instead.
    #[arg(long)]
    wat_path: Option<PathBuf>,

    /// How many WAT files to process from the paths list.
    #[arg(long, default_value_t = 1usize)]
    limit: usize,

    /// Where to cache downloaded WAT files.
    #[arg(long, default_value = "./.cc-cache")]
    cache_dir: PathBuf,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    std::fs::create_dir_all(&args.cache_dir).ok();

    let wat_files: Vec<PathBuf> = if let Some(p) = args.wat_path.clone() {
        vec![p]
    } else {
        let paths = fetch_wat_paths(&args.crawl).await?;
        let mut out = Vec::new();
        for path in paths.into_iter().take(args.limit) {
            let local = args.cache_dir.join(
                std::path::Path::new(&path)
                    .file_name()
                    .ok_or_else(|| anyhow!("bad WAT path: {path}"))?,
            );
            if !local.exists() {
                let url = format!("https://data.commoncrawl.org/{path}");
                println!("downloading {url}");
                download_to(&url, &local).await?;
            }
            out.push(local);
        }
        out
    };

    let db = if let Some(url) = args.database_url.as_deref() {
        Some(Database::connect(url).await?)
    } else {
        None
    };

    // Build the canonical product catalog once and feed it to the
    // ingredient matcher so each recipe's ingredients can be linked to a
    // canonical_product_id at insert time. Jaccard is the bootstrap matcher;
    // a BGE-embedding matcher will replace it once the ML crate is wired in.
    let matcher: Option<IngredientMatcher> = if let Some(db) = db.as_ref() {
        let rows: Vec<(i64, String)> = sqlx::query_as(
            "SELECT id, name FROM canonical_products WHERE name IS NOT NULL LIMIT 100000",
        )
        .fetch_all(&db.pool)
        .await
        .unwrap_or_default();
        println!(
            "loaded {} canonical products for ingredient matching",
            rows.len()
        );
        let catalog: Vec<(String, String)> =
            rows.into_iter().map(|(id, name)| (id.to_string(), name)).collect();
        Some(IngredientMatcher::new(catalog))
    } else {
        None
    };

    let mut total = 0usize;
    for wat in &wat_files {
        println!("processing {}", wat.display());
        let mut reader = WatReader::open(wat)?;
        let recipes = reader.extract_recipes()?;
        println!("  extracted {} recipes", recipes.len());
        total += recipes.len();

        if let Some(db) = db.as_ref() {
            let mut store = RecipeStore::new(&db.pool);
            if let Some(m) = matcher.as_ref() {
                store = store.with_matcher(m);
            }
            for r in &recipes {
                if let Err(e) = store.upsert(r).await {
                    eprintln!("  upsert failed for {}: {e}", r.name);
                }
            }
        }
    }

    println!("done: {total} recipes");
    Ok(())
}

async fn fetch_wat_paths(crawl: &str) -> Result<Vec<String>> {
    let url = format!("https://data.commoncrawl.org/crawl-data/{crawl}/wat.paths.gz");
    let bytes = reqwest::get(&url).await?.error_for_status()?.bytes().await?;
    let mut dec = GzDecoder::new(&bytes[..]);
    let mut s = String::new();
    dec.read_to_string(&mut s)?;
    Ok(s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
}

async fn download_to(url: &str, dest: &std::path::Path) -> Result<()> {
    let resp = reqwest::get(url).await?.error_for_status()?;
    let mut stream = resp.bytes_stream();
    let tmp = dest.with_extension("part");
    let mut f = File::create(&tmp).context("create cache file")?;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        f.write_all(&chunk)?;
    }
    drop(f);
    std::fs::rename(&tmp, dest)?;
    Ok(())
}
