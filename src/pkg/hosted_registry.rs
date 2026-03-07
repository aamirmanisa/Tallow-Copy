use anyhow::{Context, Result, bail};
use semver::Version;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::pkg::registry::{LocalRegistry, PackageMetadata};
use crate::pkg::resolver::PackageRegistry;
use crate::pkg::semver_req::VersionReq;

/// Search result from the hosted registry.
#[derive(Debug, Clone)]
pub struct SearchResult {
    pub name: String,
    pub latest_version: String,
    pub version_count: usize,
}

/// Hosted package registry that wraps a LocalRegistry and exposes REST-like API methods.
///
/// This simulates the `pkg.nixe-lang.org` hosted registry contract without an actual HTTP server.
/// Methods mirror the API: publish, search, get_versions, download.
pub struct HostedRegistry {
    inner: LocalRegistry,
}

// Placeholder - will be fully implemented in Task 26-01-02
impl HostedRegistry {
    /// Create a new hosted registry backed by the given local registry.
    pub fn new(inner: LocalRegistry) -> Self {
        Self { inner }
    }
}

impl PackageRegistry for HostedRegistry {
    fn available_versions(&self, package: &str) -> Result<Vec<Version>> {
        self.inner.available_versions(package)
    }

    fn dependencies(&self, package: &str, version: &Version) -> Result<HashMap<String, VersionReq>> {
        self.inner.dependencies(package, version)
    }
}
