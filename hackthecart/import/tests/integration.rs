//! Integration tests with small synthetic samples.

use std::fs;
use std::io::Write;
use tempfile::tempdir;

#[path = "../src/db.rs"]
mod db;
#[path = "../src/models/mod.rs"]
mod models;
#[path = "../src/usda.rs"]
mod usda;
#[path = "../src/off.rs"]
mod off;
#[path = "../src/canonical_merger.rs"]
mod canonical_merger;

const USDA_CSV: &str = "fdc_id,brand_owner,brand_name,subbrand_name,gtin_upc,ingredients,not_a_significant_source_of,serving_size,serving_size_unit,household_serving_fulltext,branded_food_category,data_source,package_weight,modified_date,available_date,market_country,discontinued_date,preparation_state_code,trade_channel,short_description
1,Acme Foods,Acme Cookies,,012345678905,sugar; flour,,30,g,2 cookies,Cookies,LI,,2024-01-01,2024-01-01,United States,,,,
2,BetaCorp,Beta Bars,,012345000001,oats,,40,g,1 bar,Bars,LI,,2024-01-02,2024-01-02,United States,,,,
3,Cee Inc,Cee Chips,,012345000002,potato,,28,g,1 oz,Chips,LI,,2024-01-03,2024-01-03,United States,,,,
4,Dee Co,Dee Drink,,012345000003,water,,250,ml,1 cup,Beverages,LI,,2024-01-04,2024-01-04,United States,,,,
5,Eee Ltd,Eee Eggs,,012345000004,egg,,50,g,1 egg,Eggs,LI,,2024-01-05,2024-01-05,United States,,,,
6,Foo,Foo Flour,,012345000005,wheat,,100,g,1 cup,Baking,LI,,2024-01-06,2024-01-06,United States,,,,
7,Goo,Goo Gum,,012345000006,sugar,,2,g,1 piece,Gum,LI,,2024-01-07,2024-01-07,United States,,,,
8,Hoo,Hoo Honey,,012345000007,honey,,21,g,1 tbsp,Sweeteners,LI,,2024-01-08,2024-01-08,United States,,,,
9,Ioo,Ioo Ice,,012345000008,milk,,80,g,1 scoop,Frozen,LI,,2024-01-09,2024-01-09,United States,,,,
10,Joo,Joo Juice,,012345000009,apple,,240,ml,1 cup,Beverages,LI,,2024-01-10,2024-01-10,United States,,,,
";

fn off_jsonl() -> String {
    let mut s = String::new();
    for i in 0..10 {
        // Make the first OFF entry collide with USDA UPC 12345678905 (post leading-zero strip).
        let code = if i == 0 {
            "12345678905".to_string()
        } else {
            format!("999000000{:03}", i)
        };
        let line = serde_json::json!({
            "code": code,
            "product_name": format!("OFF Product {}", i),
            "brands": format!("Brand{}", i),
            "categories": "snacks",
            "quantity": "100 g",
            "countries_tags": ["en:united-states"],
            "image_url": format!("https://img/{}.jpg", i),
            "ingredients_text": "stuff",
            "nutriments": { "energy-kcal_100g": 100.0 }
        });
        s.push_str(&line.to_string());
        s.push('\n');
    }
    s
}

#[test]
fn usda_imports_ten_rows() {
    let dir = tempdir().unwrap();
    let dump = dir.path().join("usda");
    fs::create_dir_all(&dump).unwrap();
    fs::write(dump.join("branded_food.csv"), USDA_CSV).unwrap();
    let db_path = dir.path().join("test.db");

    let imp = usda::UsdaImporter::new(&db_path, &dump);
    let stats = imp.import_branded().unwrap();
    assert_eq!(stats.rows_inserted, 10, "expected 10 inserted, got {:?}", stats);

    let conn = db::open(&db_path).unwrap();
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM usda_branded_raw", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 10);
}

#[test]
fn off_imports_ten_rows_with_country_filter() {
    let dir = tempdir().unwrap();
    let dump_path = dir.path().join("off.jsonl");
    let mut f = fs::File::create(&dump_path).unwrap();
    f.write_all(off_jsonl().as_bytes()).unwrap();
    drop(f);

    let db_path = dir.path().join("test.db");
    let imp = off::OffImporter::new(&db_path, &dump_path)
        .with_countries(vec!["en:united-states".to_string()]);
    let stats = imp.run().unwrap();
    assert_eq!(stats.rows_inserted, 10, "stats={:?}", stats);
}

#[test]
fn merge_combines_usda_and_off() {
    let dir = tempdir().unwrap();
    let dump = dir.path().join("usda");
    fs::create_dir_all(&dump).unwrap();
    fs::write(dump.join("branded_food.csv"), USDA_CSV).unwrap();
    let off_path = dir.path().join("off.jsonl");
    fs::write(&off_path, off_jsonl()).unwrap();

    let db_path = dir.path().join("test.db");
    usda::UsdaImporter::new(&db_path, &dump).import_branded().unwrap();
    off::OffImporter::new(&db_path, &off_path)
        .with_countries(vec!["en:united-states".to_string()])
        .run()
        .unwrap();

    let stats = canonical_merger::CanonicalMerger::new(&db_path).merge().unwrap();
    // Expect 10 USDA rows processed + 9 OFF orphans (1 collided).
    assert_eq!(stats.merged, 1, "stats={:?}", stats);
    assert_eq!(stats.usda_only, 9);
    assert_eq!(stats.off_only, 9);

    let conn = db::open(&db_path).unwrap();
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM canonical_products", [], |r| r.get(0))
        .unwrap();
    // 10 USDA inserts + 9 OFF orphans = 19
    assert_eq!(n, 19);
}

#[test]
fn canonical_id_is_stable() {
    let a = canonical_merger::CanonicalMerger::canonical_id("Acme", "Cookies", 30.0, "g");
    let b = canonical_merger::CanonicalMerger::canonical_id("  acme ", "  COOKIES  ", 30.0, "G");
    assert_eq!(a, b);
    assert_eq!(a.len(), 16);
}

#[test]
fn parse_quantity_handles_common_formats() {
    assert_eq!(off::OffImporter::parse_quantity("500 g"), Some((500.0, "g".into())));
    assert_eq!(off::OffImporter::parse_quantity("12 fl oz"), Some((12.0, "fl oz".into())));
    assert_eq!(off::OffImporter::parse_quantity("1.5 L"), Some((1.5, "l".into())));
    assert_eq!(off::OffImporter::parse_quantity(""), None);
}
