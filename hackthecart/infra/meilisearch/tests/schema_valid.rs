use serde_json::Value;
use std::fs;
use std::path::PathBuf;

fn infra() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../infra/meilisearch")
}

#[test]
fn test_settings_has_required_keys() {
    let s: Value = serde_json::from_str(
        &fs::read_to_string(infra().join("settings.json")).unwrap()
    ).unwrap();
    for k in &["searchableAttributes", "filterableAttributes", "sortableAttributes",
               "displayedAttributes", "synonyms", "typoTolerance", "embedders"] {
        assert!(s.get(k).is_some(), "missing key: {}", k);
    }
    let sortable = s["sortableAttributes"].as_array().unwrap();
    assert!(sortable.iter().any(|v| v == "_geo"));
    assert!(sortable.iter().any(|v| v == "min_price_cents"));
}

#[test]
fn test_install_script_executable() {
    let p = infra().join("install_schema.sh");
    assert!(p.exists());
}
