use anyhow::{Context, Result, bail};
use semver::Version;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::pkg::cache::GlobalCache;
use crate::pkg::lockfile::{generate_lockfile, write_lockfile, read_lockfile};
use crate::pkg::manifest::parse_manifest;
use crate::pkg::registry::LocalRegistry;
use crate::pkg::resolver::{PackageRegistry, resolve_dependencies};

/// Find the project root by walking up from `start` looking for nixe.toml.
pub fn find_project_root(start: &Path) -> Result<PathBuf> {
    let mut current = start.to_path_buf();
    loop {
        if current.join("nixe.toml").exists() {
            return Ok(current);
        }
        if !current.pop() {
            bail!("could not find nixe.toml in {} or any parent directory", start.display());
        }
    }
}

/// Return platform-appropriate default registry path.
pub fn default_registry_path() -> PathBuf {
    let base = if cfg!(windows) {
        dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."))
    } else {
        dirs::home_dir()
            .map(|h| h.join(".nixe"))
            .unwrap_or_else(|| PathBuf::from(".nixe"))
    };

    if cfg!(windows) {
        base.join("nixe").join("registry")
    } else {
        base.join("registry")
    }
}

/// Build content hashes map from registry metadata for all resolved packages.
fn get_content_hashes(
    registry: &LocalRegistry,
    resolved: &HashMap<String, Version>,
) -> HashMap<String, String> {
    let mut hashes = HashMap::new();
    for (name, version) in resolved {
        let version_str = version.to_string();
        let metadata_path = registry.metadata_path(name, &version_str);
        if let Ok(content) = fs::read_to_string(&metadata_path) {
            if let Ok(meta) = serde_json::from_str::<crate::pkg::registry::PackageMetadata>(&content) {
                hashes.insert(name.clone(), meta.content_hash);
            }
        }
    }
    hashes
}

/// Resolve, fetch, lock, and link all dependencies for a project.
fn resolve_and_link(
    project_dir: &Path,
    registry: &LocalRegistry,
    cache: &GlobalCache,
) -> Result<HashMap<String, Version>> {
    let toml_path = project_dir.join("nixe.toml");
    let toml_content = fs::read_to_string(&toml_path)
        .with_context(|| format!("failed to read {}", toml_path.display()))?;
    let manifest = parse_manifest(&toml_content)
        .context("failed to parse nixe.toml")?;

    let resolved = resolve_dependencies(&manifest, registry)
        .context("dependency resolution failed")?;

    // Fetch all resolved packages into cache
    for (name, version) in &resolved {
        registry.fetch_package(name, version)
            .with_context(|| format!("failed to fetch {} {}", name, version))?;
    }

    // Build content hashes and generate lockfile
    let content_hashes = get_content_hashes(registry, &resolved);
    let lockfile = generate_lockfile(&resolved, registry, &content_hashes);
    write_lockfile(&lockfile, &project_dir.join("nixe.lock"))?;

    // Link into nixe_modules/
    cache.link_all(&lockfile, project_dir)?;

    Ok(resolved)
}

/// Add a dependency to nixe.toml, resolve, lock, and link.
pub fn pkg_add(
    pkg_name: &str,
    version_req: Option<&str>,
    project_dir: &Path,
    registry_path: &Path,
) -> Result<()> {
    let toml_path = project_dir.join("nixe.toml");
    let toml_content = fs::read_to_string(&toml_path)
        .with_context(|| format!("failed to read {}", toml_path.display()))?;

    // Use toml_edit to preserve formatting
    let mut doc: toml_edit::DocumentMut = toml_content.parse::<toml_edit::DocumentMut>()
        .context("failed to parse nixe.toml")?;

    // Ensure [dependencies] table exists
    if doc.get("dependencies").is_none() {
        doc["dependencies"] = toml_edit::Item::Table(toml_edit::Table::new());
    }

    // Determine version constraint
    let version_str = if let Some(req) = version_req {
        req.to_string()
    } else {
        // Try to find latest version in registry to use ^latest
        let cache = GlobalCache::new(registry_path.join(".cache"));
        let registry = LocalRegistry::open(registry_path.to_path_buf(), cache);
        match registry.available_versions(pkg_name) {
            Ok(versions) if !versions.is_empty() => {
                let latest = versions.last().unwrap();
                format!("^{}", latest)
            }
            _ => "*".to_string(),
        }
    };

    // Add dependency
    doc["dependencies"][pkg_name] = toml_edit::value(&version_str);

    // Write back
    fs::write(&toml_path, doc.to_string())
        .context("failed to write nixe.toml")?;

    // Resolve, fetch, lock, link
    let cache = GlobalCache::new(registry_path.join(".cache"));
    let registry = LocalRegistry::open(registry_path.to_path_buf(), cache.clone());
    let resolved = resolve_and_link(project_dir, &registry, &cache)?;

    // Print summary
    if let Some(version) = resolved.get(pkg_name) {
        eprintln!("added {} {}", pkg_name, version);
    } else {
        eprintln!("added {} (version constraint: {})", pkg_name, version_str);
    }
    if resolved.len() > 1 {
        eprintln!("resolved {} total dependencies", resolved.len());
    }

    Ok(())
}

/// Remove a dependency from nixe.toml, re-resolve, and update lockfile.
pub fn pkg_remove(
    pkg_name: &str,
    project_dir: &Path,
    registry_path: &Path,
) -> Result<()> {
    let toml_path = project_dir.join("nixe.toml");
    let toml_content = fs::read_to_string(&toml_path)
        .with_context(|| format!("failed to read {}", toml_path.display()))?;

    let mut doc: toml_edit::DocumentMut = toml_content.parse::<toml_edit::DocumentMut>()
        .context("failed to parse nixe.toml")?;

    // Check dependency exists
    let deps = doc.get_mut("dependencies")
        .and_then(|d| d.as_table_like_mut());
    match deps {
        Some(table) => {
            if table.get(pkg_name).is_none() {
                bail!("package '{}' is not in [dependencies]", pkg_name);
            }
            table.remove(pkg_name);
        }
        None => {
            bail!("package '{}' is not in [dependencies] (no [dependencies] section)", pkg_name);
        }
    }

    // Write back
    fs::write(&toml_path, doc.to_string())
        .context("failed to write nixe.toml")?;

    // Re-resolve remaining deps
    let cache = GlobalCache::new(registry_path.join(".cache"));
    let registry = LocalRegistry::open(registry_path.to_path_buf(), cache.clone());
    let _resolved = resolve_and_link(project_dir, &registry, &cache)?;

    // Remove from nixe_modules/ if present
    let modules_path = project_dir.join("nixe_modules").join(pkg_name);
    if modules_path.exists() || modules_path.symlink_metadata().is_ok() {
        #[cfg(windows)]
        {
            if modules_path.is_dir() {
                let _ = fs::remove_dir(&modules_path);
            }
        }
        #[cfg(unix)]
        {
            let _ = fs::remove_file(&modules_path);
            let _ = fs::remove_dir(&modules_path);
        }
    }

    eprintln!("removed {}", pkg_name);
    Ok(())
}

/// Re-resolve all dependencies to latest compatible versions.
pub fn pkg_update(
    project_dir: &Path,
    registry_path: &Path,
) -> Result<()> {
    let cache = GlobalCache::new(registry_path.join(".cache"));
    let registry = LocalRegistry::open(registry_path.to_path_buf(), cache.clone());
    let resolved = resolve_and_link(project_dir, &registry, &cache)?;

    if resolved.is_empty() {
        eprintln!("no dependencies to update");
    } else {
        eprintln!("updated {} dependencies:", resolved.len());
        let mut sorted: Vec<_> = resolved.iter().collect();
        sorted.sort_by_key(|(name, _)| (*name).clone());
        for (name, version) in sorted {
            eprintln!("  {} {}", name, version);
        }
    }
    Ok(())
}

/// Auto-install missing dependencies before running a program.
///
/// Checks if nixe.toml exists in the project root. If it has dependencies:
/// 1. If nixe.lock exists, checks if nixe_modules/ has all packages. If any missing, runs pkg_install.
/// 2. If nixe.lock does NOT exist, runs pkg_update (full resolution) then install.
///
/// This is a no-op if:
/// - No nixe.toml is found (standalone script, no project)
/// - nixe.toml has no [dependencies] section or it's empty
/// - nixe_modules/ already exists and has all expected packages
pub fn auto_install_if_needed(source_file: &Path) -> Result<()> {
    auto_install_with_registry(source_file, &default_registry_path())
}

/// Testable variant of auto_install_if_needed that accepts an explicit registry path.
pub fn auto_install_with_registry(source_file: &Path, registry_path: &Path) -> Result<()> {
    // Find project root -- if none, this is a standalone script
    let parent = source_file.parent().unwrap_or(Path::new("."));
    let project_dir = match find_project_root(parent) {
        Ok(dir) => dir,
        Err(_) => return Ok(()), // standalone script, no project
    };

    // Check if nixe.toml has dependencies
    let toml_path = project_dir.join("nixe.toml");
    let manifest = match crate::pkg::manifest::parse_manifest_file(&toml_path) {
        Ok(m) => m,
        Err(_) => return Ok(()), // can't parse, skip silently
    };

    if manifest.dependencies.is_empty() {
        return Ok(()); // no deps, nothing to do
    }

    let lock_path = project_dir.join("nixe.lock");

    if lock_path.exists() {
        // Fast path: check if all locked packages exist in nixe_modules/
        let lockfile = read_lockfile(&lock_path)?;
        let modules_dir = project_dir.join("nixe_modules");
        let mut missing = 0usize;

        for name in lockfile.packages.keys() {
            if !modules_dir.join(name).exists() {
                missing += 1;
            }
        }

        if missing == 0 {
            return Ok(()); // everything already installed
        }

        // Some packages missing -- install from lockfile
        pkg_install(&project_dir, registry_path, false)?;
        eprintln!("auto-installed {} dependenc{}", missing, if missing == 1 { "y" } else { "ies" });
    } else {
        // No lockfile -- do full resolution
        pkg_update(&project_dir, registry_path)?;
        let dep_count = manifest.dependencies.len();
        eprintln!("auto-installed {} dependenc{}", dep_count, if dep_count == 1 { "y" } else { "ies" });
    }

    Ok(())
}

/// Install dependencies from nixe.lock.
pub fn pkg_install(
    project_dir: &Path,
    registry_path: &Path,
    offline: bool,
) -> Result<()> {
    let lock_path = project_dir.join("nixe.lock");
    if !lock_path.exists() {
        bail!("no nixe.lock found, run 'nixe add' first");
    }

    let lockfile = read_lockfile(&lock_path)?;
    let cache = GlobalCache::new(registry_path.join(".cache"));
    let registry = LocalRegistry::open(registry_path.to_path_buf(), cache.clone());

    for (name, pkg) in &lockfile.packages {
        if offline {
            if !cache.is_cached(&pkg.content_hash) {
                bail!(
                    "package {} {} not in cache, cannot install offline",
                    name, pkg.version
                );
            }
        } else {
            // Fetch into cache if not already there
            if !cache.is_cached(&pkg.content_hash) {
                registry.fetch_package(name, &pkg.version)
                    .with_context(|| format!("failed to fetch {} {}", name, pkg.version))?;
            }
        }
    }

    // Link all into nixe_modules/
    cache.link_all(&lockfile, project_dir)?;

    let count = lockfile.packages.len();
    eprintln!("installed {} package{}", count, if count == 1 { "" } else { "s" });
    Ok(())
}

/// Generate a .nxi interface file for the project.
///
/// Parses the main source file, generates an interface containing only
/// public API surface (signatures, types, constants), and writes it to
/// `{project_dir}/pkg.nxi`.
pub fn pkg_generate_interface(project_dir: &Path) -> Result<PathBuf> {
    // Look for src/main.nx or main.nx
    let source_path = if project_dir.join("src").join("main.nx").exists() {
        project_dir.join("src").join("main.nx")
    } else if project_dir.join("main.nx").exists() {
        project_dir.join("main.nx")
    } else {
        bail!("no main.nx found in {} or {}/src/", project_dir.display(), project_dir.display());
    };

    let source = fs::read_to_string(&source_path)
        .with_context(|| format!("failed to read {}", source_path.display()))?;

    let (tokens, _) = crate::lexer::tokenize(&source);
    let program = crate::parser::Parser::parse(tokens)
        .map_err(|e| anyhow::anyhow!("parse error: {:?}", e))?;

    let output_path = project_dir.join("pkg.nxi");
    crate::pkg::interface_gen::write_interface(&program.items, &output_path)
        .with_context(|| format!("failed to write {}", output_path.display()))?;

    Ok(output_path)
}

/// Publish a package to a registry.
///
/// Wraps `HostedRegistry::publish`, prints "published {name} {version}".
pub fn pkg_publish(project_dir: &Path, registry_path: &Path) -> Result<()> {
    let cache = GlobalCache::new(registry_path.join(".cache"));
    let local = LocalRegistry::open(registry_path.to_path_buf(), cache);
    let hosted = crate::pkg::hosted_registry::HostedRegistry::new(local);

    let metadata = hosted.publish(project_dir)?;
    eprintln!("published {} {}", metadata.name, metadata.version);
    Ok(())
}

/// Search for packages in the registry.
///
/// Wraps `HostedRegistry::search`, prints a results table.
pub fn pkg_search(query: &str, registry_path: &Path) -> Result<()> {
    let cache = GlobalCache::new(registry_path.join(".cache"));
    let local = LocalRegistry::open(registry_path.to_path_buf(), cache);
    let hosted = crate::pkg::hosted_registry::HostedRegistry::new(local);

    let results = hosted.search(query)?;
    if results.is_empty() {
        eprintln!("no packages found matching '{}'", query);
    } else {
        eprintln!("{:<30} {:<15} {}", "NAME", "VERSION", "VERSIONS");
        eprintln!("{}", "-".repeat(55));
        for r in &results {
            eprintln!("{:<30} {:<15} {}", r.name, r.latest_version, r.version_count);
        }
        eprintln!("\n{} package{} found", results.len(), if results.len() == 1 { "" } else { "s" });
    }
    Ok(())
}

/// Find workspace root by walking up from `start` looking for nixe.toml with [workspace].
pub fn find_workspace_root(start: &Path) -> Option<PathBuf> {
    let mut current = start.to_path_buf();
    loop {
        let toml_path = current.join("nixe.toml");
        if toml_path.exists() {
            if let Ok(content) = fs::read_to_string(&toml_path) {
                if content.contains("[workspace]") {
                    return Some(current);
                }
            }
        }
        if !current.pop() {
            return None;
        }
    }
}

/// Workspace-aware auto-install. If within a workspace, resolves all members' deps together.
pub fn auto_install_workspace_aware(source_file: &Path, registry_path: &Path) -> Result<()> {
    let parent = source_file.parent().unwrap_or(Path::new("."));

    // Check for workspace root first
    if let Some(ws_root) = find_workspace_root(parent) {
        let ws = crate::pkg::workspace::load_workspace(&ws_root)
            .context("failed to load workspace")?;

        // Check if all members have their deps in nixe_modules/
        let lock_path = ws_root.join("nixe.lock");
        if lock_path.exists() {
            let lockfile = crate::pkg::lockfile::read_lockfile(&lock_path)?;
            let modules_dir = ws_root.join("nixe_modules");
            let missing: usize = lockfile.packages.keys()
                .filter(|name| !modules_dir.join(name).exists())
                .count();
            if missing == 0 {
                return Ok(()); // everything installed
            }
        }

        // Resolve workspace deps
        let cache = GlobalCache::new(registry_path.join(".cache"));
        let registry = LocalRegistry::open(registry_path.to_path_buf(), cache.clone());
        let resolved = crate::pkg::workspace::resolve_workspace(&ws, &registry)?;

        // Separate workspace members from external deps
        let member_names: std::collections::HashSet<String> = ws.members.iter()
            .map(|m| m.manifest.name.clone())
            .collect();

        // Generate shared lockfile at workspace root (external deps only)
        let external_resolved: HashMap<String, semver::Version> = resolved.iter()
            .filter(|(name, _)| !member_names.contains(*name))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();

        let content_hashes = HashMap::new();
        let lockfile = crate::pkg::workspace::generate_workspace_lockfile(
            &ws, &external_resolved, &registry, &content_hashes,
        );
        crate::pkg::lockfile::write_lockfile(&lockfile, &ws_root.join("nixe.lock"))?;

        // Fetch and link only external deps
        for (name, version) in &external_resolved {
            let _ = registry.fetch_package(name, version);
        }
        if !external_resolved.is_empty() {
            cache.link_all(&lockfile, &ws_root)?;
        }

        // Create symlinks for workspace members in nixe_modules/
        let modules_dir = ws_root.join("nixe_modules");
        if !ws.members.is_empty() {
            fs::create_dir_all(&modules_dir).ok();
            for member in &ws.members {
                let link_path = modules_dir.join(&member.manifest.name);
                if !link_path.exists() {
                    #[cfg(unix)]
                    { let _ = std::os::unix::fs::symlink(&member.path, &link_path); }
                    #[cfg(windows)]
                    { let _ = std::os::windows::fs::symlink_dir(&member.path, &link_path); }
                }
            }
        }

        let dep_count = resolved.len();
        eprintln!(
            "workspace: resolved {} dependenc{}",
            dep_count,
            if dep_count == 1 { "y" } else { "ies" }
        );
        return Ok(());
    }

    // Not in a workspace, fall back to normal auto-install
    auto_install_with_registry(source_file, registry_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_find_project_root() {
        let tmp = tempfile::tempdir().unwrap();
        let sub = tmp.path().join("a").join("b").join("c");
        fs::create_dir_all(&sub).unwrap();
        fs::write(tmp.path().join("nixe.toml"), "[package]\nname = \"test\"\nversion = \"1.0.0\"\n").unwrap();

        let root = find_project_root(&sub).unwrap();
        assert_eq!(root, tmp.path());
    }

    #[test]
    fn test_find_project_root_not_found() {
        let tmp = tempfile::tempdir().unwrap();
        let sub = tmp.path().join("empty");
        fs::create_dir_all(&sub).unwrap();
        assert!(find_project_root(&sub).is_err());
    }

    #[test]
    fn test_default_registry_path() {
        let path = default_registry_path();
        assert!(path.to_string_lossy().contains("nixe"));
    }

    #[test]
    fn test_find_workspace_root() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::write(root.join("nixe.toml"), "[workspace]\nmembers = [\"packages/*\"]\n").unwrap();
        let sub = root.join("packages").join("a");
        fs::create_dir_all(&sub).unwrap();

        let found = find_workspace_root(&sub);
        assert!(found.is_some());
        assert_eq!(found.unwrap(), root);
    }

    #[test]
    fn test_workspace_auto_install() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        // Workspace root
        fs::write(root.join("nixe.toml"), "[workspace]\nmembers = [\"packages/*\"]\n").unwrap();

        // Member a: no external deps
        let pkg_a = root.join("packages").join("a");
        fs::create_dir_all(pkg_a.join("src")).unwrap();
        fs::write(pkg_a.join("nixe.toml"), "[package]\nname = \"a\"\nversion = \"1.0.0\"\n").unwrap();
        fs::write(pkg_a.join("src").join("main.nx"), "fn main() {}\n").unwrap();

        // Member b: depends on a
        let pkg_b = root.join("packages").join("b");
        fs::create_dir_all(pkg_b.join("src")).unwrap();
        fs::write(pkg_b.join("nixe.toml"), "[package]\nname = \"b\"\nversion = \"2.0.0\"\n\n[dependencies]\na = { path = \"../a\" }\n").unwrap();
        fs::write(pkg_b.join("src").join("main.nx"), "fn main() {}\n").unwrap();

        // Create a registry (empty, since all deps are local)
        let reg_dir = tmp.path().join("test-registry");
        fs::create_dir_all(&reg_dir).unwrap();

        // Run workspace-aware auto-install from member b's source file
        let source = pkg_b.join("src").join("main.nx");
        let result = auto_install_workspace_aware(&source, &reg_dir);
        assert!(result.is_ok(), "workspace auto-install failed: {:?}", result.err());

        // Verify lockfile was created at workspace root
        assert!(root.join("nixe.lock").exists(), "nixe.lock should exist at workspace root");
    }
}
