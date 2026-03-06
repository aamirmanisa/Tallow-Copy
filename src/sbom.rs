//! SBOM (Software Bill of Materials) generation for Nixe.
//!
//! Generates CycloneDX 1.6 JSON SBOMs from Cargo.lock and nixe.lock files.
//! Used by the `nixe sbom` CLI command.

use serde_json::{json, Value};

/// A single component in the SBOM.
#[derive(Debug, Clone, PartialEq)]
pub struct SbomComponent {
    /// Package name
    pub name: String,
    /// Package version string
    pub version: String,
    /// Package URL (PURL) — e.g. `pkg:cargo/serde@1.0.210`
    pub purl: String,
    /// SHA-256 hash (from Cargo.lock checksum or nixe.lock integrity)
    pub hash_sha256: String,
    /// Component type: "library" for dependencies, "application" for root
    pub component_type: String,
}

/// Parse a Cargo.lock file (TOML format) and extract components.
///
/// Each `[[package]]` entry becomes an `SbomComponent` with:
/// - PURL: `pkg:cargo/{name}@{version}`
/// - SHA-256 hash from the `checksum` field
/// - Component type: "library" for external deps, "application" for root package (no source)
pub fn parse_cargo_lock(content: &str) -> Vec<SbomComponent> {
    // Cargo.lock is TOML with [[package]] arrays
    let parsed: toml::Value = match toml::from_str(content) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };

    let packages = match parsed.get("package").and_then(|p| p.as_array()) {
        Some(arr) => arr,
        None => return Vec::new(),
    };

    let mut components = Vec::new();

    for pkg in packages {
        let name = match pkg.get("name").and_then(|v| v.as_str()) {
            Some(n) => n.to_string(),
            None => continue,
        };
        let version = match pkg.get("version").and_then(|v| v.as_str()) {
            Some(v) => v.to_string(),
            None => continue,
        };

        let checksum = pkg
            .get("checksum")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        // Packages without a "source" field are the root project
        let has_source = pkg.get("source").is_some();
        let component_type = if has_source { "library" } else { "application" };

        let purl = format!("pkg:cargo/{name}@{version}");

        components.push(SbomComponent {
            name,
            version,
            purl,
            hash_sha256: checksum,
            component_type: component_type.to_string(),
        });
    }

    components
}

/// Parse a nixe.lock file and extract components.
///
/// The nixe.lock format uses `[[package]]` blocks with `name`, `version`,
/// `integrity` (blake3:hash), and `dependencies` fields.
pub fn parse_nixe_lock(content: &str) -> Vec<SbomComponent> {
    // nixe.lock is a custom text format, not pure TOML
    // We reuse the existing lockfile parser logic
    let mut components = Vec::new();
    let mut current_name: Option<String> = None;
    let mut current_version: Option<String> = None;
    let mut current_hash: Option<String> = None;

    for line in content.lines() {
        let trimmed = line.trim();

        if trimmed == "[[package]]" {
            // Flush previous package
            if let (Some(name), Some(version)) = (current_name.take(), current_version.take()) {
                let hash = current_hash.take().unwrap_or_default();
                let purl = format!("pkg:nixe/{name}@{version}");
                components.push(SbomComponent {
                    name,
                    version,
                    purl,
                    hash_sha256: hash,
                    component_type: "library".to_string(),
                });
            }
            current_name = None;
            current_version = None;
            current_hash = None;
            continue;
        }

        if trimmed.starts_with('#') || trimmed.is_empty() || trimmed.starts_with("lockfile-version") {
            continue;
        }

        // Parse key = "value"
        if let Some((key, value)) = trimmed.split_once('=') {
            let key = key.trim();
            let value = value.trim().trim_matches('"');

            match key {
                "name" => current_name = Some(value.to_string()),
                "version" => current_version = Some(value.to_string()),
                "integrity" => {
                    let hash = value.strip_prefix("blake3:").unwrap_or(value);
                    current_hash = Some(hash.to_string());
                }
                _ => {}
            }
        }
    }

    // Flush last package
    if let (Some(name), Some(version)) = (current_name, current_version) {
        let hash = current_hash.unwrap_or_default();
        let purl = format!("pkg:nixe/{name}@{version}");
        components.push(SbomComponent {
            name,
            version,
            purl,
            hash_sha256: hash,
            component_type: "library".to_string(),
        });
    }

    components
}

/// Generate a CycloneDX 1.6 JSON SBOM from components.
///
/// Produces a valid CycloneDX 1.6 BOM with:
/// - `bomFormat`: "CycloneDX"
/// - `specVersion`: "1.6"
/// - `version`: 1
/// - `metadata.tools`: nixe tool info
/// - `metadata.component`: root project info
/// - `components`: array of dependency components
pub fn generate_cyclonedx(
    components: &[SbomComponent],
    project_name: &str,
    project_version: &str,
) -> Value {
    let nixe_version = env!("CARGO_PKG_VERSION");

    let comp_array: Vec<Value> = components
        .iter()
        .map(|c| {
            let mut comp = json!({
                "type": c.component_type,
                "name": c.name,
                "version": c.version,
                "purl": c.purl,
            });
            if !c.hash_sha256.is_empty() {
                comp["hashes"] = json!([{
                    "alg": "SHA-256",
                    "content": c.hash_sha256,
                }]);
            }
            comp
        })
        .collect();

    json!({
        "bomFormat": "CycloneDX",
        "specVersion": "1.6",
        "version": 1,
        "metadata": {
            "tools": [{
                "vendor": "nixe-lang",
                "name": "nixe",
                "version": nixe_version,
            }],
            "component": {
                "type": "application",
                "name": project_name,
                "version": project_version,
            },
        },
        "components": comp_array,
    })
}

/// Generate a full SBOM by reading Cargo.lock and optionally nixe.lock from a directory.
pub fn generate_sbom(
    project_dir: &std::path::Path,
    project_name: &str,
    project_version: &str,
) -> Result<Value, String> {
    let mut all_components = Vec::new();

    // Read Cargo.lock
    let cargo_lock_path = project_dir.join("Cargo.lock");
    if cargo_lock_path.exists() {
        let content = std::fs::read_to_string(&cargo_lock_path)
            .map_err(|e| format!("failed to read Cargo.lock: {e}"))?;
        all_components.extend(parse_cargo_lock(&content));
    }

    // Read nixe.lock if present
    let nixe_lock_path = project_dir.join("nixe.lock");
    if nixe_lock_path.exists() {
        let content = std::fs::read_to_string(&nixe_lock_path)
            .map_err(|e| format!("failed to read nixe.lock: {e}"))?;
        all_components.extend(parse_nixe_lock(&content));
    }

    if all_components.is_empty() {
        return Err("no Cargo.lock or nixe.lock found".to_string());
    }

    Ok(generate_cyclonedx(&all_components, project_name, project_version))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_CARGO_LOCK: &str = r#"
# This file is automatically @generated by Cargo.
# It is not intended for manual editing.
version = 4

[[package]]
name = "adler2"
version = "2.0.1"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "320119579fcad9c21884f5c4861d16174d0e06250625266f50fe6898340abefa"

[[package]]
name = "aes"
version = "0.8.4"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "b169f7a6d4742236a0a00c541b845991d0ac43e546831af1249753ab4c3aa3a0"
dependencies = [
 "cfg-if",
 "cipher",
]

[[package]]
name = "nixe"
version = "0.2.0"
dependencies = [
 "adler2",
 "aes",
]
"#;

    const SAMPLE_NIXE_LOCK: &str = r#"# nixe.lock — generated by nixe
# Do not edit manually.
lockfile-version = 1

[[package]]
name = "my-lib"
version = "1.2.3"
integrity = "blake3:abc123def456"
dependencies = ["other-lib"]

[[package]]
name = "other-lib"
version = "0.5.0"
integrity = "blake3:789xyz000111"
dependencies = []
"#;

    #[test]
    fn sbom_parse_cargo_lock_extracts_components() {
        let components = parse_cargo_lock(SAMPLE_CARGO_LOCK);
        // Should find 3 packages (adler2, aes, nixe root)
        assert!(
            components.len() >= 2,
            "Expected at least 2 dependency components, got {}",
            components.len()
        );
        let adler = components.iter().find(|c| c.name == "adler2").expect("adler2 not found");
        assert_eq!(adler.version, "2.0.1");
        assert_eq!(
            adler.hash_sha256,
            "320119579fcad9c21884f5c4861d16174d0e06250625266f50fe6898340abefa"
        );
    }

    #[test]
    fn sbom_cyclonedx_format() {
        let components = parse_cargo_lock(SAMPLE_CARGO_LOCK);
        let bom = generate_cyclonedx(&components, "test-project", "0.1.0");
        assert_eq!(bom["bomFormat"], "CycloneDX");
        assert_eq!(bom["specVersion"], "1.6");
        assert!(bom["metadata"]["tools"].is_array(), "metadata.tools should be array");
        assert!(bom["components"].is_array(), "components should be array");
    }

    #[test]
    fn sbom_purl_format() {
        let components = parse_cargo_lock(SAMPLE_CARGO_LOCK);
        let adler = components.iter().find(|c| c.name == "adler2").expect("adler2 not found");
        assert_eq!(adler.purl, "pkg:cargo/adler2@2.0.1");
    }

    #[test]
    fn sbom_parse_nixe_lock_components() {
        let components = parse_nixe_lock(SAMPLE_NIXE_LOCK);
        assert_eq!(components.len(), 2, "Expected 2 nixe packages");
        let mylib = components.iter().find(|c| c.name == "my-lib").expect("my-lib not found");
        assert_eq!(mylib.version, "1.2.3");
        assert_eq!(mylib.purl, "pkg:nixe/my-lib@1.2.3");
        assert_eq!(mylib.hash_sha256, "abc123def456");
    }

    #[test]
    fn sbom_metadata_includes_nixe_info() {
        let components = parse_cargo_lock(SAMPLE_CARGO_LOCK);
        let bom = generate_cyclonedx(&components, "test-project", "0.1.0");
        let tools = &bom["metadata"]["tools"];
        let tool = &tools[0];
        assert_eq!(tool["vendor"], "nixe-lang");
        assert_eq!(tool["name"], "nixe");
        // Root component
        let root = &bom["metadata"]["component"];
        assert_eq!(root["type"], "application");
        assert_eq!(root["name"], "test-project");
        assert_eq!(root["version"], "0.1.0");
    }
}
