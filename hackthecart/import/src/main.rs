//! hackthecart-import: bootstrap canonical product catalog from public datasets.

mod bls_cpi;
mod canonical_merger;
mod db;
mod foursquare;
mod models;
mod off;
mod overpass;
mod usda;
mod wikidata;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "hackthecart-import", version, about = "Bootstrap HackTheCart catalog from USDA + OFF")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Import USDA FoodData Central branded foods CSV.
    Usda {
        #[arg(long)]
        dump_dir: PathBuf,
        #[arg(long, default_value = "hackthecart.db")]
        db: PathBuf,
    },
    /// Import Open Food Facts JSONL gzip dump.
    Off {
        #[arg(long)]
        dump_path: PathBuf,
        #[arg(long, default_value = "hackthecart.db")]
        db: PathBuf,
        /// Comma-separated country tags to keep, e.g. "en:united-states".
        #[arg(long, default_value = "en:united-states")]
        countries: String,
    },
    /// Merge staged USDA + OFF rows into canonical_products.
    Merge {
        #[arg(long, default_value = "hackthecart.db")]
        db: PathBuf,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Usda { dump_dir, db } => {
            let imp = usda::UsdaImporter::new(&db, &dump_dir);
            let s = imp.run()?;
            s.print("usda");
        }
        Cmd::Off { dump_path, db, countries } => {
            let countries: Vec<String> = countries
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let imp = off::OffImporter::new(&db, &dump_path).with_countries(countries);
            let s = imp.run()?;
            s.print("off");
        }
        Cmd::Merge { db } => {
            let m = canonical_merger::CanonicalMerger::new(&db);
            let s = m.merge()?;
            s.print();
        }
    }
    Ok(())
}
