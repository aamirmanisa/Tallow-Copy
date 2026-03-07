use anyhow::{Context, Result, bail};
use semver::Version;
use std::collections::HashMap;
use std::path::Path;

use crate::pkg::semver_req::{VersionReq, parse_version_req};

/// Parsed nixe.toml manifest.
#[derive(Debug, Clone)]
pub struct Manifest {
    pub name: String,
    pub version: Version,
    pub author: Option<String>,
    pub license: Option<String>,
    pub dependencies: HashMap<String, DependencySpec>,
    /// Workspace configuration, if this is a workspace root manifest.
    pub workspace: Option<WorkspaceConfig>,
}

/// A single dependency specification from [dependencies].
#[derive(Debug, Clone)]
pub struct DependencySpec {
    /// Raw version requirement string as written in nixe.toml (e.g., "^1.2")
    pub version_req_raw: String,
    /// Parsed version requirement
    pub parsed: VersionReq,
    /// Optional path dependency (e.g., `foo = { path = "../foo" }`)
    pub path: Option<String>,
}

/// Workspace configuration from [workspace] section.
#[derive(Debug, Clone)]
pub struct WorkspaceConfig {
    /// Glob patterns for member packages (e.g., ["packages/*", "tools/*"])
    pub members: Vec<String>,
}

/// Parse a nixe.toml manifest from its string content.
pub fn parse_manifest(content: &str) -> Result<Manifest> {
    let doc: toml::Table = content.parse::<toml::Table>()
        .context("failed to parse nixe.toml as TOML")?;

    // Parse [workspace] section if present
    let workspace = if let Some(ws) = doc.get("workspace").and_then(|v| v.as_table()) {
        let members = ws.get("members")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        Some(WorkspaceConfig { members })
    } else {
        None
    };

    // Parse [package] section -- optional if [workspace] is present
    let package = doc.get("package").and_then(|v| v.as_table());

    if package.is_none() && workspace.is_none() {
        bail!("missing [package] section in nixe.toml");
    }

    let (name, version, author, license) = if let Some(package) = package {
        let name = package.get("name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("missing 'name' field in [package] section"))?
            .to_string();

        let version_str = package.get("version")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("missing 'version' field in [package] section"))?;

        let version = version_str.parse::<Version>()
            .map_err(|e| anyhow::anyhow!("invalid version '{}' in [package]: {}", version_str, e))?;

        let author = package.get("author")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());

        let license = package.get("license")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());

        (name, version, author, license)
    } else {
        // Workspace-only root (no [package]): use synthetic values
        ("workspace-root".to_string(), Version::new(0, 0, 0), None, None)
    };

    // Parse [dependencies] section
    let mut dependencies = HashMap::new();
    if let Some(deps) = doc.get("dependencies").and_then(|v| v.as_table()) {
        for (pkg_name, value) in deps {
            let (version_req_raw, path) = match value {
                toml::Value::String(s) => (s.clone(), None),
                toml::Value::Table(t) => {
                    let path = t.get("path")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    let ver = if let Some(v) = t.get("version").and_then(|v| v.as_str()) {
                        v.to_string()
                    } else if path.is_some() {
                        // Path dependencies don't require a version
                        "*".to_string()
                    } else {
                        bail!(
                            "dependency '{}': table form requires 'version' or 'path' field", pkg_name
                        );
                    };
                    (ver, path)
                }
                _ => bail!(
                    "dependency '{}': expected string or table, got {}",
                    pkg_name,
                    value.type_str()
                ),
            };

            let parsed = parse_version_req(&version_req_raw)
                .with_context(|| format!("dependency '{}': invalid version constraint '{}'", pkg_name, version_req_raw))?;

            dependencies.insert(pkg_name.clone(), DependencySpec {
                version_req_raw,
                parsed,
                path,
            });
        }
    }

    Ok(Manifest {
        name,
        version,
        author,
        license,
        dependencies,
        workspace,
    })
}

/// Parse a nixe.toml manifest from a file path.
pub fn parse_manifest_file(path: &Path) -> Result<Manifest> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read manifest file: {}", path.display()))?;
    parse_manifest(&content)
        .with_context(|| format!("failed to parse manifest: {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_basic_manifest() {
        let toml = r#"
[package]
name = "my-app"
version = "0.1.0"
author = "Test User"
license = "MIT"

[dependencies]
"#;
        let manifest = parse_manifest(toml).unwrap();
        assert_eq!(manifest.name, "my-app");
        assert_eq!(manifest.version, Version::new(0, 1, 0));
        assert_eq!(manifest.author.as_deref(), Some("Test User"));
        assert_eq!(manifest.license.as_deref(), Some("MIT"));
        assert!(manifest.dependencies.is_empty());
    }

    #[test]
    fn test_parse_with_dependencies() {
        let toml = r#"
[package]
name = "my-app"
version = "1.0.0"

[dependencies]
foo = "^1.2"
bar = "~0.3.0"
baz = "=2.0.0"
qux = "*"
plain = "1.5.0"
"#;
        let manifest = parse_manifest(toml).unwrap();
        assert_eq!(manifest.dependencies.len(), 5);

        let foo = &manifest.dependencies["foo"];
        assert_eq!(foo.version_req_raw, "^1.2");
        assert!(foo.parsed.matches(&Version::new(1, 9, 0)));
        assert!(!foo.parsed.matches(&Version::new(2, 0, 0)));

        let bar = &manifest.dependencies["bar"];
        assert_eq!(bar.version_req_raw, "~0.3.0");

        let baz = &manifest.dependencies["baz"];
        assert!(baz.parsed.matches(&Version::new(2, 0, 0)));
        assert!(!baz.parsed.matches(&Version::new(2, 0, 1)));

        let qux = &manifest.dependencies["qux"];
        assert!(qux.parsed.matches(&Version::new(99, 0, 0)));
    }

    #[test]
    fn test_parse_table_dependency() {
        let toml = r#"
[package]
name = "my-app"
version = "1.0.0"

[dependencies]
foo = { version = "^1.0" }
"#;
        let manifest = parse_manifest(toml).unwrap();
        assert_eq!(manifest.dependencies.len(), 1);
        let foo = &manifest.dependencies["foo"];
        assert_eq!(foo.version_req_raw, "^1.0");
    }

    #[test]
    fn test_missing_package_section() {
        let toml = r#"
[dependencies]
foo = "^1.0"
"#;
        let err = parse_manifest(toml).unwrap_err();
        assert!(err.to_string().contains("[package]"));
    }

    #[test]
    fn test_missing_name() {
        let toml = r#"
[package]
version = "1.0.0"
"#;
        let err = parse_manifest(toml).unwrap_err();
        assert!(err.to_string().contains("name"));
    }

    #[test]
    fn test_invalid_version() {
        let toml = r#"
[package]
name = "test"
version = "not.valid"
"#;
        let err = parse_manifest(toml).unwrap_err();
        assert!(err.to_string().contains("invalid version"));
    }

    #[test]
    fn test_invalid_dependency_constraint() {
        let toml = r#"
[package]
name = "test"
version = "1.0.0"

[dependencies]
foo = "^not.valid"
"#;
        let err = parse_manifest(toml).unwrap_err();
        assert!(err.to_string().contains("foo"));
    }

    #[test]
    fn test_no_dependencies_section() {
        let toml = r#"
[package]
name = "my-app"
version = "1.0.0"
"#;
        let manifest = parse_manifest(toml).unwrap();
        assert!(manifest.dependencies.is_empty());
    }

    #[test]
    fn test_empty_author_treated_as_none() {
        let toml = r#"
[package]
name = "test"
version = "1.0.0"
author = ""
"#;
        let manifest = parse_manifest(toml).unwrap();
        assert!(manifest.author.is_none());
    }
}
