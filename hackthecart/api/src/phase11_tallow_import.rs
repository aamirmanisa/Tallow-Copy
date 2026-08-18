use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TallowProductRow {
    pub source_artifact_path: String,
    pub source_artifact_sha256: String,
    pub tallow_job_id: String,
    pub target_id: String,
    pub source_url: String,
    pub observed_at_unix: i64,
    pub equivalence_group_id: String,
    pub name: String,
    pub category_path: String,
    pub store_id: String,
    pub store_name: String,
    pub price_cents: i64,
    pub on_sale: bool,
    pub brand: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoreBreakdownPreview {
    pub store_id: String,
    pub store_name: String,
    pub price_cents: i64,
    pub on_sale: bool,
    pub last_seen_unix: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductProvenance {
    pub source_scope: String,
    pub source_artifact_path: String,
    pub source_artifact_sha256: String,
    pub tallow_job_id: String,
    pub target_id: String,
    pub source_url: String,
    pub match_method: String,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductDocumentPreview {
    pub equivalence_group_id: String,
    pub name: String,
    pub category_path: String,
    pub brand_tags: Vec<String>,
    pub dietary_tags: Vec<String>,
    pub allergens: Vec<String>,
    pub synonyms: Vec<String>,
    pub min_price_cents: i64,
    pub max_price_cents: i64,
    pub snap_eligible: bool,
    pub on_sale_stores: Vec<String>,
    pub freshness_tier: String,
    pub trending_delta_7d: f64,
    pub popularity_score: f64,
    pub last_updated_unix: i64,
    pub image_url: Option<String>,
    pub store_breakdown: Vec<StoreBreakdownPreview>,
    pub department: Option<String>,
    pub description: Option<String>,
    pub brand: Option<String>,
    pub has_image: bool,
    pub data_quality_score: i32,
    pub provenance: ProductProvenance,
    pub field_sources: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuarantineRecord {
    pub target_id: String,
    pub source_url: String,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportSideEffects {
    pub database_writes: bool,
    pub search_index_writes: bool,
    pub remote_calls: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportPreviewReport {
    pub schema_version: String,
    pub proof_id: String,
    pub generated_at_utc: String,
    pub source_scope: String,
    pub side_effects: ImportSideEffects,
    pub products: Vec<ProductDocumentPreview>,
    pub quarantined: Vec<QuarantineRecord>,
    pub non_claims: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactFileEntry {
    pub path: String,
    pub artifact_class: String,
    pub exists: bool,
    pub size_bytes: u64,
    pub sha256: String,
    pub redaction_status: String,
}

pub fn fixture_tallow_rows() -> Vec<TallowProductRow> {
    vec![
        TallowProductRow {
            source_artifact_path: "artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/tallow-search/route_mix_report.json".to_string(),
            source_artifact_sha256: "8ed1cb7bb599d2568e2cfaa2933a110f7bf4d0e3c9d9ec2fe42f0214be9f8f59".to_string(),
            tallow_job_id: "phase11-local-job-001".to_string(),
            target_id: "ts-fixture-api-apple".to_string(),
            source_url: "fixture://tallow-search/products/apple".to_string(),
            observed_at_unix: 1_780_000_000,
            equivalence_group_id: "phase11-eg-local-apples".to_string(),
            name: "Phase 11 Local Apples".to_string(),
            category_path: "produce/fruit/apples".to_string(),
            store_id: "fixture-store-a".to_string(),
            store_name: "Fixture Store A".to_string(),
            price_cents: 399,
            on_sale: false,
            brand: Some("Phase11 Farms".to_string()),
        },
        TallowProductRow {
            source_artifact_path: "artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/tallow-search/route_mix_report.json".to_string(),
            source_artifact_sha256: "8ed1cb7bb599d2568e2cfaa2933a110f7bf4d0e3c9d9ec2fe42f0214be9f8f59".to_string(),
            tallow_job_id: "phase11-local-job-001".to_string(),
            target_id: "ts-fixture-invalid-price".to_string(),
            source_url: "fixture://tallow-search/products/invalid-price".to_string(),
            observed_at_unix: 1_780_000_001,
            equivalence_group_id: "phase11-eg-invalid".to_string(),
            name: "Invalid Fixture Price".to_string(),
            category_path: "fixture/invalid".to_string(),
            store_id: "fixture-store-a".to_string(),
            store_name: "Fixture Store A".to_string(),
            price_cents: 0,
            on_sale: false,
            brand: None,
        },
    ]
}

pub fn build_import_preview(
    proof_id: &str,
    generated_at_utc: &str,
    rows: Vec<TallowProductRow>,
) -> ImportPreviewReport {
    let mut products = Vec::new();
    let mut quarantined = Vec::new();

    for row in rows {
        let reasons = validate_row(&row);
        if !reasons.is_empty() {
            quarantined.push(QuarantineRecord {
                target_id: row.target_id,
                source_url: row.source_url,
                reasons,
            });
            continue;
        }
        products.push(product_from_row(row));
    }

    ImportPreviewReport {
        schema_version: "nixe.phase11.hackthecart_import_preview.v1".to_string(),
        proof_id: proof_id.to_string(),
        generated_at_utc: generated_at_utc.to_string(),
        source_scope: "fixture-only".to_string(),
        side_effects: ImportSideEffects {
            database_writes: false,
            search_index_writes: false,
            remote_calls: false,
        },
        products,
        quarantined,
        non_claims: vec![
            "no_live_external_scraping".to_string(),
            "no_production_db_writes".to_string(),
            "no_search_index_writes".to_string(),
            "no_full_catalog_rollout".to_string(),
            "no_invented_dietary_nutrition_allergen_claims".to_string(),
            "no_production_readiness".to_string(),
        ],
    }
}

pub fn validate_import_preview(
    report: &ImportPreviewReport,
) -> std::result::Result<(), Vec<String>> {
    let mut errors = Vec::new();

    if report.schema_version != "nixe.phase11.hackthecart_import_preview.v1" {
        errors
            .push("schema_version must be nixe.phase11.hackthecart_import_preview.v1".to_string());
    }
    if report.source_scope != "fixture-only" {
        errors.push("source_scope must be fixture-only".to_string());
    }
    if report.side_effects.database_writes {
        errors.push("database_writes must remain false".to_string());
    }
    if report.side_effects.search_index_writes {
        errors.push("search_index_writes must remain false".to_string());
    }
    if report.side_effects.remote_calls {
        errors.push("remote_calls must remain false".to_string());
    }
    if report.products.is_empty() {
        errors.push("at least one accepted product fixture is required".to_string());
    }

    for product in &report.products {
        if product.equivalence_group_id.trim().is_empty() {
            errors.push("equivalence_group_id is required".to_string());
        }
        if product.name.trim().is_empty() {
            errors.push("name is required".to_string());
        }
        if product.category_path.trim().is_empty() {
            errors.push("category_path is required".to_string());
        }
        if product.min_price_cents <= 0 || product.max_price_cents <= 0 {
            errors.push(format!(
                "{} has non-positive min/max price",
                product.equivalence_group_id
            ));
        }
        if product.min_price_cents > product.max_price_cents {
            errors.push(format!(
                "{} has min_price_cents > max_price_cents",
                product.equivalence_group_id
            ));
        }
        if product.store_breakdown.is_empty() {
            errors.push(format!(
                "{} must include store_breakdown",
                product.equivalence_group_id
            ));
        }
        if !product.provenance.source_url.starts_with("fixture://") {
            errors.push(format!(
                "{} has non-fixture URL {}",
                product.equivalence_group_id, product.provenance.source_url
            ));
        }
        if !is_sha256_hex(&product.provenance.source_artifact_sha256) {
            errors.push(format!(
                "{} has invalid source_artifact_sha256",
                product.equivalence_group_id
            ));
        }
        if !product.dietary_tags.is_empty() || !product.allergens.is_empty() {
            errors.push(format!(
                "{} contains invented dietary/allergen facts",
                product.equivalence_group_id
            ));
        }
        for store in &product.store_breakdown {
            if store.store_id.trim().is_empty() || store.store_name.trim().is_empty() {
                errors.push(format!(
                    "{} has incomplete store_breakdown entry",
                    product.equivalence_group_id
                ));
            }
            if store.price_cents <= 0 {
                errors.push(format!(
                    "{} has non-positive store price",
                    product.equivalence_group_id
                ));
            }
        }
    }

    for required_claim in [
        "no_live_external_scraping",
        "no_production_db_writes",
        "no_search_index_writes",
        "no_full_catalog_rollout",
        "no_invented_dietary_nutrition_allergen_claims",
    ] {
        if !report
            .non_claims
            .iter()
            .any(|claim| claim == required_claim)
        {
            errors.push(format!("missing non-claim {required_claim}"));
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

pub fn write_import_preview_artifacts(
    root: &Path,
    report: &ImportPreviewReport,
) -> Result<Vec<ArtifactFileEntry>> {
    validate_import_preview(report).map_err(|errors| anyhow!(errors.join("; ")))?;

    let proof_root = root.join("hackthecart");
    fs::create_dir_all(&proof_root)?;

    let preview_path = proof_root.join("tallow_import_preview.json");
    write_json(&preview_path, report)?;

    let fixture_path = proof_root.join("import_contract_fixture.json");
    let fixture = serde_json::json!({
        "schema_version": "nixe.phase11.hackthecart_import_fixture.v1",
        "proof_id": report.proof_id,
        "source_scope": "fixture-only",
        "accepted_products": report.products,
        "quarantined": report.quarantined,
        "non_claims": report.non_claims,
    });
    write_json(&fixture_path, &fixture)?;

    let command_log_path = proof_root.join("command-log.txt");
    let mut command_log = fs::File::create(&command_log_path)?;
    writeln!(
        command_log,
        "Phase 11 HackTheCart import preview generated from local fixture Tallow rows only."
    )?;
    writeln!(command_log, "database_writes=false")?;
    writeln!(command_log, "search_index_writes=false")?;
    writeln!(command_log, "remote_calls=false")?;

    Ok(vec![
        artifact_entry(root, &preview_path, "normalized_rows")?,
        artifact_entry(root, &fixture_path, "manifest")?,
        artifact_entry(root, &command_log_path, "logs")?,
    ])
}

fn product_from_row(row: TallowProductRow) -> ProductDocumentPreview {
    let brand_tags = row
        .brand
        .as_ref()
        .map(|brand| vec![brand.to_ascii_lowercase()])
        .unwrap_or_default();
    let on_sale_stores = if row.on_sale {
        vec![row.store_id.clone()]
    } else {
        Vec::new()
    };
    let mut field_sources = BTreeMap::new();
    field_sources.insert(
        "equivalence_group_id".to_string(),
        "tallow_fixture_row".to_string(),
    );
    field_sources.insert("name".to_string(), "tallow_fixture_row".to_string());
    field_sources.insert(
        "category_path".to_string(),
        "tallow_fixture_row".to_string(),
    );
    field_sources.insert(
        "min_price_cents".to_string(),
        "tallow_fixture_row".to_string(),
    );
    field_sources.insert(
        "max_price_cents".to_string(),
        "tallow_fixture_row".to_string(),
    );
    field_sources.insert(
        "store_breakdown".to_string(),
        "tallow_fixture_row".to_string(),
    );
    field_sources.insert(
        "snap_eligible".to_string(),
        "default_not_claimed:false".to_string(),
    );
    field_sources.insert("dietary_tags".to_string(), "empty_not_claimed".to_string());
    field_sources.insert("allergens".to_string(), "empty_not_claimed".to_string());

    ProductDocumentPreview {
        equivalence_group_id: row.equivalence_group_id,
        name: row.name,
        category_path: row.category_path,
        brand_tags,
        dietary_tags: Vec::new(),
        allergens: Vec::new(),
        synonyms: Vec::new(),
        min_price_cents: row.price_cents,
        max_price_cents: row.price_cents,
        snap_eligible: false,
        on_sale_stores,
        freshness_tier: "shelf_stable".to_string(),
        trending_delta_7d: 0.0,
        popularity_score: 0.0,
        last_updated_unix: row.observed_at_unix,
        image_url: None,
        store_breakdown: vec![StoreBreakdownPreview {
            store_id: row.store_id,
            store_name: row.store_name,
            price_cents: row.price_cents,
            on_sale: row.on_sale,
            last_seen_unix: row.observed_at_unix,
        }],
        department: None,
        description: None,
        brand: row.brand,
        has_image: false,
        data_quality_score: 65,
        provenance: ProductProvenance {
            source_scope: "fixture-only".to_string(),
            source_artifact_path: row.source_artifact_path,
            source_artifact_sha256: row.source_artifact_sha256,
            tallow_job_id: row.tallow_job_id,
            target_id: row.target_id,
            source_url: row.source_url,
            match_method: "exact_fixture_equivalence_group".to_string(),
            confidence: 1.0,
        },
        field_sources,
    }
}

fn validate_row(row: &TallowProductRow) -> Vec<String> {
    let mut reasons = Vec::new();
    if !row.source_url.starts_with("fixture://") {
        reasons.push(format!("non-fixture URL rejected: {}", row.source_url));
    }
    if row.price_cents <= 0 {
        reasons.push(format!(
            "price_cents must be positive, got {}",
            row.price_cents
        ));
    }
    for (field, value) in [
        ("equivalence_group_id", row.equivalence_group_id.as_str()),
        ("name", row.name.as_str()),
        ("category_path", row.category_path.as_str()),
        ("store_id", row.store_id.as_str()),
        ("store_name", row.store_name.as_str()),
    ] {
        if value.trim().is_empty() {
            reasons.push(format!("{field} is required"));
        }
    }
    if !is_sha256_hex(&row.source_artifact_sha256) {
        reasons.push("source_artifact_sha256 must be 64 lowercase hex chars".to_string());
    }
    reasons
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.as_bytes().iter().all(|b| b.is_ascii_hexdigit())
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value)?;
    fs::write(path, [bytes.as_slice(), b"\n"].concat())?;
    Ok(())
}

fn artifact_entry(root: &Path, path: &Path, artifact_class: &str) -> Result<ArtifactFileEntry> {
    let metadata = fs::metadata(path)?;
    let rel_path = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
    Ok(ArtifactFileEntry {
        path: rel_path,
        artifact_class: artifact_class.to_string(),
        exists: true,
        size_bytes: metadata.len(),
        sha256: sha256_file(path)?,
        redaction_status: "not_applicable".to_string(),
    })
}

fn sha256_file(path: &Path) -> Result<String> {
    let bytes = fs::read(PathBuf::from(path))?;
    let digest = Sha256::digest(bytes);
    Ok(format!("{digest:x}"))
}
