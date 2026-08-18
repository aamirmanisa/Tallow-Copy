use std::fs;

use hackthecart_api::phase11_tallow_import::{
    build_import_preview, fixture_tallow_rows, validate_import_preview,
    write_import_preview_artifacts,
};

const PROOF_ID: &str = "phase11-controlled-local-proof-001";
const GENERATED_AT: &str = "2026-06-13T13:00:00Z";

fn temp_proof_root(name: &str) -> std::path::PathBuf {
    if let Ok(root) = std::env::var("PHASE11_PROOF_ROOT") {
        return std::path::PathBuf::from(root);
    }
    std::env::temp_dir().join(format!(
        "phase11-hackthecart-import-{name}-{}-{}",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ))
}

fn should_cleanup_proof_root() -> bool {
    std::env::var_os("PHASE11_PROOF_ROOT").is_none()
}

#[test]
fn phase11_hackthecart_import_maps_fixture_to_product_contract() {
    let preview = build_import_preview(PROOF_ID, GENERATED_AT, fixture_tallow_rows());

    validate_import_preview(&preview).expect("fixture import preview should validate");
    assert_eq!(
        preview.schema_version,
        "nixe.phase11.hackthecart_import_preview.v1"
    );
    assert_eq!(preview.source_scope, "fixture-only");
    assert!(!preview.side_effects.database_writes);
    assert!(!preview.side_effects.search_index_writes);
    assert!(!preview.side_effects.remote_calls);
    assert_eq!(preview.products.len(), 1);
    assert_eq!(
        preview.quarantined.len(),
        1,
        "invalid fixture row should be quarantined"
    );

    let product = &preview.products[0];
    assert_eq!(product.equivalence_group_id, "phase11-eg-local-apples");
    assert_eq!(product.name, "Phase 11 Local Apples");
    assert_eq!(product.category_path, "produce/fruit/apples");
    assert_eq!(product.min_price_cents, 399);
    assert_eq!(product.max_price_cents, 399);
    assert_eq!(product.store_breakdown.len(), 1);
    assert_eq!(product.store_breakdown[0].store_id, "fixture-store-a");
    assert_eq!(product.store_breakdown[0].price_cents, 399);
    assert!(product.data_quality_score >= 60);
    assert!(
        product.dietary_tags.is_empty(),
        "do not invent dietary tags"
    );
    assert!(product.allergens.is_empty(), "do not invent allergen facts");
    assert_eq!(product.provenance.source_scope, "fixture-only");
    assert!(product.provenance.source_url.starts_with("fixture://"));
    assert!(product.field_sources["snap_eligible"].contains("default_not_claimed"));
}

#[test]
fn phase11_hackthecart_import_rejects_live_or_invalid_product_rows() {
    let mut rows = fixture_tallow_rows();
    rows[0].source_url = "https://example.com/live-product".to_string();
    rows[0].price_cents = 0;
    let preview = build_import_preview(PROOF_ID, GENERATED_AT, rows);

    assert!(
        preview.products.is_empty(),
        "live/zero-price row must not be accepted"
    );
    assert_eq!(preview.quarantined.len(), 2);
    assert!(preview.quarantined.iter().any(|row| row
        .reasons
        .iter()
        .any(|reason| reason.contains("non-fixture URL"))));
    assert!(preview.quarantined.iter().any(|row| row
        .reasons
        .iter()
        .any(|reason| reason.contains("price_cents"))));
}

#[test]
fn phase11_hackthecart_import_writes_hash_checked_local_artifacts() {
    let root = temp_proof_root("write");
    let preview = build_import_preview(PROOF_ID, GENERATED_AT, fixture_tallow_rows());
    let written =
        write_import_preview_artifacts(&root, &preview).expect("write import proof artifacts");

    let preview_path = root.join("hackthecart").join("tallow_import_preview.json");
    let fixture_path = root
        .join("hackthecart")
        .join("import_contract_fixture.json");
    let command_log_path = root.join("hackthecart").join("command-log.txt");

    assert!(preview_path.exists(), "import preview should be written");
    assert!(fixture_path.exists(), "fixture rows should be written");
    assert!(command_log_path.exists(), "command log should be written");
    assert_eq!(written.len(), 3);
    assert!(written.iter().all(|entry| entry.sha256.len() == 64));
    assert!(written.iter().all(|entry| entry.exists));

    let preview_json: serde_json::Value =
        serde_json::from_slice(&fs::read(&preview_path).unwrap()).unwrap();
    assert_eq!(preview_json["side_effects"]["database_writes"], false);
    assert_eq!(preview_json["side_effects"]["search_index_writes"], false);
    assert_eq!(
        preview_json["products"][0]["store_breakdown"][0]["price_cents"],
        399
    );

    if should_cleanup_proof_root() {
        let _ = fs::remove_dir_all(root);
    }
}
