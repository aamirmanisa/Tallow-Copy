# hackthecart-importers

Bootstrap data importers for the HackTheCart canonical product catalog.

All sources are free / public domain / open license.

## Import order

```
1. cargo run --bin import_usda -- --csv branded_food.csv
2. cargo run --bin import_openfoodfacts -- --gz products.jsonl.gz
3. cargo run --bin import_wikidata_brands
4. cargo run --bin import_bls_cpi
5. cargo run --bin import_common_crawl_recipes -- --jsonl recipes.jsonl
```

USDA goes first because it has the highest trust score (1.0) — subsequent
importers merge into it rather than overwriting it.

## Sources

| Source            | Trust | License      | Notes                                  |
| ----------------- | ----- | ------------ | -------------------------------------- |
| `usda_fdc`        | 1.00  | Public domain| FoodData Central Branded Foods         |
| `open_food_facts` | 0.85  | ODbL         | Filtered to `en:united-states`         |
| `wikidata`        | 0.80  | CC0          | Brand entities + GS1 prefixes          |
| `retailer_api`    | 0.95  | varies       | First-party APIs (separate importer)   |
| `scraped`         | 0.70  | varies       | Browser-scraped pages                  |
| `user_reported`   | 0.75  | n/a          | User submissions                       |

## Workspace

This crate is currently standalone (the Tallow root `Cargo.toml` is a package,
not a workspace, matching the convention used by `crates/tallow-net`,
`crates/tallow-crypto`, and `crates/tallow-protocol`). Build it from inside
`hackthecart/importers/` directly. If a top-level workspace is introduced later,
add `hackthecart/importers` to its `members` list.

## Database

All importers expect a Postgres connection string via `--db`. Pass `--dry-run`
to parse and map without writing. The `import_bls_cpi` importer creates the
`cpi_trends` table automatically if it does not exist; the rest assume the
schema in `hackthecart/schema/` has already been migrated.

## Downloads

- USDA FDC: https://fdc.nal.usda.gov/fdc-datasets/FoodData_Central_branded_food_csv_2024-10-31.zip
- Open Food Facts: https://static.openfoodfacts.org/data/openfoodfacts-products.jsonl.gz
- Wikidata: queried live via SPARQL (no download)
- BLS CPI: queried live via API v2 (no download, no key required)
- Common Crawl recipes: pre-extract schema.org `Recipe` JSON-LD blobs into
  a JSONL file using the separate Athena/Spark job.
