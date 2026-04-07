# hackthecart-import

Bootstrap importers for the HackTheCart canonical product catalog. Pulls public-domain
USDA FoodData Central and ODbL Open Food Facts dumps into a SQLite database
matching `hackthecart/schema/001_canonical_product.sql`.

## Build

```bash
cd hackthecart/import
cargo build --release
```

## Downloading dumps

### USDA FoodData Central (public domain)

1. Visit https://fdc.nal.usda.gov/download-datasets
2. Download "Full Download of All Data Types" (CSV).
3. Unzip into a directory, e.g. `./data/usda/`. You should have:
   - `branded_food.csv` (~450K rows)
   - `food.csv`
   - `food_nutrient.csv`

### Open Food Facts (ODbL)

```bash
mkdir -p ./data/off
curl -L -o ./data/off/products.jsonl.gz \
    https://static.openfoodfacts.org/data/openfoodfacts-products.jsonl.gz
```

The dump is ~9 GB compressed and contains ~3M products. The importer streams
it line-by-line, so memory usage stays low.

> **License note:** OFF data is ODbL. Attribution is required when
> redistributing derived data.

## Usage

```bash
# 1. Stage USDA branded foods.
hackthecart-import usda --dump-dir ./data/usda --db ./hackthecart.db

# 2. Stage Open Food Facts (US only by default).
hackthecart-import off \
    --dump-path ./data/off/products.jsonl.gz \
    --db ./hackthecart.db \
    --countries en:united-states

# 3. Merge into canonical_products.
hackthecart-import merge --db ./hackthecart.db
```

The first two commands populate staging tables (`usda_branded_raw`,
`off_products_raw`). The merge step joins on UPC, prefers USDA for nutrition
and brand metadata, prefers OFF for images and categories, and emits stable
`canonical_id`s = `sha256(brand|name|size|unit)[..16]`.

## Performance notes

- SQLite is opened with `journal_mode=WAL`, `synchronous=NORMAL`, 200 MB cache.
- Inserts batched at 1000 rows per transaction.
- OFF dump is read with a 1 MB buffered reader over `MultiGzDecoder`.
- Expect ~5 minutes for USDA, ~30-60 minutes for full OFF on a modern SSD.

## Testing

```bash
cargo test
```

Integration tests use small synthetic samples (10 USDA rows, 10 OFF rows) and
verify the merge collision logic, canonical-ID stability, and quantity parser.
