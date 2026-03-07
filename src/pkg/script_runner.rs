//! Script runner with inline dependency declarations.
//!
//! Supports running standalone `.nx` scripts that declare dependencies
//! inline via a comment header block:
//!
//! ```nx
//! //! [dependencies]
//! //! nixe-html = "^0.3"
//! //! nixe-db = "^0.2"
//!
//! fn main() {
//!     // ...
//! }
//! ```
//!
//! The script runner:
//! 1. Detects inline dependency declarations
//! 2. Creates a temporary project directory
//! 3. Generates a nixe.toml with the declared dependencies
//! 4. Installs dependencies via the package manager
//! 5. Returns the path to run the script from the temp project

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Parsed inline manifest from a script's comment header.
#[derive(Debug, Clone)]
pub struct ScriptManifest {
    pub dependencies: HashMap<String, String>,
}

/// Parse inline dependency declarations from a script's source code.
///
/// Looks for lines starting with `//!` that form a TOML `[dependencies]` section:
/// ```text
/// //! [dependencies]
/// //! nixe-html = "^0.3"
/// //! nixe-db = "^0.2"
/// ```
///
/// Returns `None` if no inline deps block is found.
pub fn parse_script_manifest(source: &str) -> Option<ScriptManifest> {
    let mut toml_lines = Vec::new();
    let mut in_block = false;

    for line in source.lines() {
        let trimmed = line.trim();
        if let Some(content) = trimmed.strip_prefix("//!") {
            let content = content.strip_prefix(' ').unwrap_or(content);
            if content.trim() == "[dependencies]" {
                in_block = true;
                toml_lines.push("[dependencies]".to_string());
                continue;
            }
            if in_block {
                if content.trim().is_empty() {
                    // Empty line in block -- end of deps section
                    break;
                }
                if content.trim().starts_with('[') {
                    // New section -- end of deps
                    break;
                }
                toml_lines.push(content.to_string());
            }
        } else if in_block {
            // Non-comment line after block started -- end of block
            break;
        } else if !trimmed.is_empty() && !trimmed.starts_with("//") {
            // Non-comment, non-empty line before finding block -- stop searching
            break;
        }
    }

    if !in_block {
        return None;
    }

    let toml_str = toml_lines.join("\n");
    let table: toml::Table = toml_str.parse().ok()?;
    let deps_table = table.get("dependencies")?.as_table()?;

    let mut dependencies = HashMap::new();
    for (key, value) in deps_table {
        if let Some(v) = value.as_str() {
            dependencies.insert(key.clone(), v.to_string());
        }
    }

    Some(ScriptManifest { dependencies })
}

/// Prepare a script for execution by setting up a temp project if needed.
///
/// If the script has no inline dependencies, returns the original path unchanged.
/// If it has inline deps:
/// 1. Creates a temp project at `{temp}/nixe-script-{hash}/`
/// 2. Generates nixe.toml with declared dependencies
/// 3. Copies script to temp project as main.nx
/// 4. Runs auto_install to fetch dependencies
/// 5. Returns path to main.nx in temp project
pub fn prepare_script(script_path: &Path, registry_path: &Path) -> Result<PathBuf, String> {
    let source = std::fs::read_to_string(script_path)
        .map_err(|e| format!("failed to read {}: {}", script_path.display(), e))?;

    let manifest = match parse_script_manifest(&source) {
        Some(m) if !m.dependencies.is_empty() => m,
        _ => return Ok(script_path.to_path_buf()), // no deps, pass through
    };

    // Create temp project directory with a hash-based name for caching
    let hash = {
        let path_str = script_path.to_string_lossy();
        let mut h: u64 = 0;
        for b in path_str.bytes() {
            h = h.wrapping_mul(31).wrapping_add(b as u64);
        }
        format!("{:016x}", h)
    };

    let temp_dir = std::env::temp_dir().join(format!("nixe-script-{}", hash));
    std::fs::create_dir_all(&temp_dir)
        .map_err(|e| format!("failed to create temp dir: {}", e))?;

    // Generate nixe.toml
    let mut toml_content = String::new();
    toml_content.push_str("[package]\n");
    toml_content.push_str("name = \"script\"\n");
    toml_content.push_str("version = \"0.0.0\"\n");
    toml_content.push_str("\n[dependencies]\n");
    for (name, version) in &manifest.dependencies {
        toml_content.push_str(&format!("{} = \"{}\"\n", name, version));
    }

    std::fs::write(temp_dir.join("nixe.toml"), &toml_content)
        .map_err(|e| format!("failed to write nixe.toml: {}", e))?;

    // Copy script to temp project
    let main_path = temp_dir.join("main.nx");
    std::fs::copy(script_path, &main_path)
        .map_err(|e| format!("failed to copy script: {}", e))?;

    // Install dependencies
    crate::pkg::cli::auto_install_with_registry(&main_path, registry_path)
        .map_err(|e| format!("failed to install script dependencies: {}", e))?;

    Ok(main_path)
}

/// Check if a source file has inline dependency declarations.
pub fn has_inline_deps(source: &str) -> bool {
    parse_script_manifest(source)
        .map(|m| !m.dependencies.is_empty())
        .unwrap_or(false)
}

// ── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_script_manifest_present() {
        let source = r#"//! [dependencies]
//! foo = "^1.0"
//! bar = "~2.3"

fn main() {
    print("hello")
}
"#;
        let manifest = parse_script_manifest(source).unwrap();
        assert_eq!(manifest.dependencies.len(), 2);
        assert_eq!(manifest.dependencies.get("foo").unwrap(), "^1.0");
        assert_eq!(manifest.dependencies.get("bar").unwrap(), "~2.3");
    }

    #[test]
    fn test_parse_script_manifest_absent() {
        let source = r#"fn main() {
    print("hello")
}
"#;
        assert!(parse_script_manifest(source).is_none());
    }

    #[test]
    fn test_parse_script_manifest_empty_deps() {
        let source = r#"//! [dependencies]

fn main() {}
"#;
        let manifest = parse_script_manifest(source).unwrap();
        assert!(manifest.dependencies.is_empty());
    }

    #[test]
    fn test_parse_script_manifest_with_comments_before() {
        let source = r#"// This is a regular comment
// Another comment
//! [dependencies]
//! mylib = "^3.0"

fn main() {}
"#;
        let manifest = parse_script_manifest(source).unwrap();
        assert_eq!(manifest.dependencies.len(), 1);
        assert_eq!(manifest.dependencies.get("mylib").unwrap(), "^3.0");
    }

    #[test]
    fn test_prepare_script_no_deps() {
        let tmp = tempfile::tempdir().unwrap();
        let script = tmp.path().join("test.nx");
        std::fs::write(&script, "fn main() { print(\"hello\") }").unwrap();

        let reg = tmp.path().join("registry");
        std::fs::create_dir_all(&reg).unwrap();

        let result = prepare_script(&script, &reg).unwrap();
        assert_eq!(result, script, "script without deps should return original path");
    }

    #[test]
    fn test_prepare_script_with_deps() {
        let tmp = tempfile::tempdir().unwrap();
        let script = tmp.path().join("test.nx");
        std::fs::write(
            &script,
            r#"//! [dependencies]
//! nixe-html = "^0.3"

fn main() { print("hello") }
"#,
        )
        .unwrap();

        let reg = tmp.path().join("registry");
        std::fs::create_dir_all(&reg).unwrap();

        let result = prepare_script(&script, &reg);
        // The actual auto_install may fail since there's no real registry,
        // but we can verify the temp project was created
        match result {
            Ok(path) => {
                // If it succeeds (no deps to actually fetch), verify temp dir
                assert!(path.parent().unwrap().join("nixe.toml").exists());
            }
            Err(e) => {
                // Expected: registry doesn't have the package
                // Verify the temp dir WAS created with nixe.toml
                let hash = {
                    let path_str = script.to_string_lossy();
                    let mut h: u64 = 0;
                    for b in path_str.bytes() {
                        h = h.wrapping_mul(31).wrapping_add(b as u64);
                    }
                    format!("{:016x}", h)
                };
                let temp_dir = std::env::temp_dir().join(format!("nixe-script-{}", hash));
                assert!(
                    temp_dir.join("nixe.toml").exists(),
                    "temp nixe.toml should exist even if install fails: {}",
                    e
                );
                let toml_content = std::fs::read_to_string(temp_dir.join("nixe.toml")).unwrap();
                assert!(toml_content.contains("nixe-html"));
            }
        }
    }

    #[test]
    fn test_has_inline_deps() {
        assert!(has_inline_deps("//! [dependencies]\n//! foo = \"^1.0\"\n\nfn main() {}"));
        assert!(!has_inline_deps("fn main() {}"));
        assert!(!has_inline_deps("//! [dependencies]\n\nfn main() {}")); // empty deps
    }
}
