use serde_json::Value;
use std::fs;
use std::path::PathBuf;

fn rules_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/clustering_rules")
}

#[test]
fn test_index_lists_all_rules() {
    let idx: Value = serde_json::from_str(
        &fs::read_to_string(rules_dir().join("index.json")).unwrap()
    ).unwrap();
    let rules = idx["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 15, "expected 15 rule files");
    for r in rules {
        let path = rules_dir().join(r.as_str().unwrap());
        assert!(path.exists(), "missing rule file: {:?}", path);
    }
}

#[test]
fn test_every_rule_has_required_fields() {
    let idx: Value = serde_json::from_str(
        &fs::read_to_string(rules_dir().join("index.json")).unwrap()
    ).unwrap();
    for r in idx["rules"].as_array().unwrap() {
        let path = rules_dir().join(r.as_str().unwrap());
        let rule: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(rule["category"].is_string(), "{:?} missing category", path);
        assert!(rule["defining_attrs"].is_array(), "{:?} missing defining_attrs", path);
        assert!(rule["ignore_attrs"].is_array(), "{:?} missing ignore_attrs", path);
        assert!(rule["normalizations"].is_object(), "{:?} missing normalizations", path);
    }
}
