//! Package signing (Ed25519) and SLSA provenance generation/verification.
//!
//! Provides cryptographic package integrity:
//! - Ed25519 keypair generation for package signing
//! - Artifact signing and verification
//! - SLSA Provenance v1 (in-toto Statement v1) generation
//! - Combined sign/verify workflow for .tar.zst package archives

use ed25519_dalek::{Signer, Verifier, SigningKey, VerifyingKey, Signature};
use sha2::{Sha256, Digest};

// ── Types ──────────────────────────────────────────────────────────────────

/// A complete package signature bundle: hash, signature bytes, and SLSA provenance.
#[derive(Debug, Clone)]
pub struct PackageSignature {
    /// Hex-encoded SHA-256 of the artifact bytes.
    pub artifact_sha256: String,
    /// Raw Ed25519 signature bytes (64 bytes).
    pub signature_bytes: Vec<u8>,
    /// SLSA Provenance v1 as in-toto Statement v1 JSON.
    pub provenance: serde_json::Value,
}

// ── Keypair ────────────────────────────────────────────────────────────────

/// Generate a random Ed25519 signing keypair.
pub fn generate_keypair() -> (SigningKey, VerifyingKey) {
    let signing_key = SigningKey::generate(&mut rand_core_06::OsRng);
    let verifying_key = signing_key.verifying_key();
    (signing_key, verifying_key)
}

// ── Artifact signing ───────────────────────────────────────────────────────

/// Compute SHA-256 of `data`, then sign that hash with Ed25519.
/// Returns the 64-byte signature.
pub fn sign_artifact(data: &[u8], key: &SigningKey) -> Vec<u8> {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let hash = hasher.finalize();
    let signature = key.sign(&hash);
    signature.to_bytes().to_vec()
}

/// Verify an Ed25519 signature over the SHA-256 hash of `data`.
pub fn verify_artifact(data: &[u8], signature_bytes: &[u8], pub_key: &VerifyingKey) -> Result<bool, String> {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let hash = hasher.finalize();

    let sig = Signature::from_bytes(
        signature_bytes.try_into().map_err(|_| "invalid signature length (expected 64 bytes)".to_string())?
    );

    pub_key.verify(&hash, &sig)
        .map(|_| true)
        .map_err(|e| format!("signature verification failed: {e}"))
}

// ── SLSA Provenance ────────────────────────────────────────────────────────

/// Generate an in-toto Statement v1 with SLSA Provenance v1 predicate.
pub fn generate_slsa_provenance(
    artifact_name: &str,
    sha256_hex: &str,
    nixe_version: &str,
) -> serde_json::Value {
    serde_json::json!({
        "_type": "https://in-toto.io/Statement/v1",
        "subject": [{
            "name": artifact_name,
            "digest": {
                "sha256": sha256_hex
            }
        }],
        "predicateType": "https://slsa.dev/provenance/v1",
        "predicate": {
            "buildDefinition": {
                "buildType": "https://nixe-lang.org/NixePackageBuild/v1",
                "externalParameters": {
                    "source": artifact_name
                },
                "internalParameters": {},
                "resolvedDependencies": []
            },
            "runDetails": {
                "builder": {
                    "id": format!("https://nixe-lang.org/builder/v1/{nixe_version}"),
                    "version": {
                        "nixe": nixe_version
                    }
                },
                "metadata": {
                    "invocationId": format!("{}-{}", artifact_name, sha256_hex.get(..8).unwrap_or(sha256_hex)),
                    "startedOn": chrono_now_iso()
                }
            }
        }
    })
}

/// Get current UTC time as ISO 8601 string (without chrono dependency).
fn chrono_now_iso() -> String {
    use std::time::SystemTime;
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    // Simple ISO 8601 without full chrono — good enough for provenance
    let secs = now.as_secs();
    let days = secs / 86400;
    let rem = secs % 86400;
    let hours = rem / 3600;
    let mins = (rem % 3600) / 60;
    let s = rem % 60;

    // Compute date from days since epoch (1970-01-01)
    let (year, month, day) = days_to_ymd(days);
    format!("{year:04}-{month:02}-{day:02}T{hours:02}:{mins:02}:{s:02}Z")
}

fn days_to_ymd(days: u64) -> (u64, u64, u64) {
    // Simplified civil date from days since epoch
    let mut y = 1970;
    let mut remaining = days;
    loop {
        let days_in_year = if is_leap(y) { 366 } else { 365 };
        if remaining < days_in_year {
            break;
        }
        remaining -= days_in_year;
        y += 1;
    }
    let months: [u64; 12] = if is_leap(y) {
        [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    } else {
        [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    };
    let mut m = 1;
    for &dm in &months {
        if remaining < dm {
            break;
        }
        remaining -= dm;
        m += 1;
    }
    (y, m, remaining + 1)
}

fn is_leap(y: u64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

// ── Package-level sign/verify ──────────────────────────────────────────────

/// Sign a package archive: compute SHA-256, sign, generate SLSA provenance.
pub fn sign_package(
    archive: &[u8],
    name: &str,
    nixe_version: &str,
    key: &SigningKey,
) -> PackageSignature {
    let mut hasher = Sha256::new();
    hasher.update(archive);
    let hash_bytes = hasher.finalize();
    let sha256_hex = hex::encode(hash_bytes);

    let signature_bytes = sign_artifact(archive, key);
    let provenance = generate_slsa_provenance(name, &sha256_hex, nixe_version);

    PackageSignature {
        artifact_sha256: sha256_hex,
        signature_bytes,
        provenance,
    }
}

/// Verify a package signature: check Ed25519 signature and SLSA provenance subject digest.
pub fn verify_package(
    archive: &[u8],
    sig: &PackageSignature,
    pub_key: &VerifyingKey,
) -> Result<bool, String> {
    // 1. Verify Ed25519 signature
    verify_artifact(archive, &sig.signature_bytes, pub_key)?;

    // 2. Verify provenance subject digest matches actual archive hash
    let mut hasher = Sha256::new();
    hasher.update(archive);
    let actual_sha256 = hex::encode(hasher.finalize());

    let provenance_sha256 = sig.provenance["subject"][0]["digest"]["sha256"]
        .as_str()
        .ok_or_else(|| "provenance missing subject digest".to_string())?;

    if actual_sha256 != provenance_sha256 {
        return Err(format!(
            "provenance subject digest mismatch: expected {actual_sha256}, got {provenance_sha256}"
        ));
    }

    Ok(true)
}

// ── Hex encoding (minimal, no extra dep) ───────────────────────────────────

mod hex {
    pub fn encode(bytes: impl AsRef<[u8]>) -> String {
        bytes.as_ref().iter().map(|b| format!("{b:02x}")).collect()
    }
}

// ── Tests ──────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_keypair() {
        let (signing_key, verifying_key) = generate_keypair();
        // Ed25519 signing key is 32 bytes, verifying key is 32 bytes
        assert_eq!(signing_key.to_bytes().len(), 32);
        assert_eq!(verifying_key.to_bytes().len(), 32);
        // Verify they are a matching pair
        let msg = b"test message";
        let sig = signing_key.sign(msg);
        assert!(verifying_key.verify(msg, &sig).is_ok());
    }

    #[test]
    fn test_sign_artifact_verifies() {
        let (signing_key, verifying_key) = generate_keypair();
        let data = b"hello nixe package data";
        let sig_bytes = sign_artifact(data, &signing_key);
        assert_eq!(sig_bytes.len(), 64);
        // Should verify successfully
        let result = verify_artifact(data, &sig_bytes, &verifying_key);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), true);
    }

    #[test]
    fn test_slsa_provenance_structure() {
        let prov = generate_slsa_provenance("my-pkg-1.0.0.tar.zst", "abcdef1234567890", "0.2.0");

        assert_eq!(prov["_type"], "https://in-toto.io/Statement/v1");
        assert_eq!(prov["predicateType"], "https://slsa.dev/provenance/v1");

        // Subject
        let subject = &prov["subject"][0];
        assert_eq!(subject["name"], "my-pkg-1.0.0.tar.zst");
        assert_eq!(subject["digest"]["sha256"], "abcdef1234567890");

        // Build definition
        let build_def = &prov["predicate"]["buildDefinition"];
        assert!(build_def["buildType"].as_str().unwrap().contains("NixePackageBuild"));

        // Run details
        let run_details = &prov["predicate"]["runDetails"];
        assert!(run_details["builder"]["id"].as_str().unwrap().contains("0.2.0"));
        assert_eq!(run_details["builder"]["version"]["nixe"], "0.2.0");
    }

    #[test]
    fn test_sign_package_roundtrip() {
        let (signing_key, verifying_key) = generate_keypair();
        let archive = b"fake archive content for testing purposes";

        let pkg_sig = sign_package(archive, "test-pkg-1.0.0.tar.zst", "0.2.0", &signing_key);

        // artifact_sha256 should be a hex string
        assert_eq!(pkg_sig.artifact_sha256.len(), 64); // 32 bytes = 64 hex chars
        assert_eq!(pkg_sig.signature_bytes.len(), 64); // Ed25519 sig
        assert!(pkg_sig.provenance["_type"].is_string());

        // Should verify
        let result = verify_package(archive, &pkg_sig, &verifying_key);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), true);
    }

    #[test]
    fn test_verify_package_tampered_data() {
        let (signing_key, verifying_key) = generate_keypair();
        let archive = b"original archive data";

        let pkg_sig = sign_package(archive, "test.tar.zst", "0.2.0", &signing_key);

        // Tamper with archive data
        let tampered = b"tampered archive data";
        let result = verify_package(tampered, &pkg_sig, &verifying_key);
        assert!(result.is_err());
    }

    #[test]
    fn test_verify_package_provenance_digest_mismatch() {
        let (signing_key, verifying_key) = generate_keypair();
        let archive = b"archive data here";

        let mut pkg_sig = sign_package(archive, "test.tar.zst", "0.2.0", &signing_key);

        // Tamper with provenance digest (but keep signature matching archive)
        // Create a new provenance with wrong digest
        pkg_sig.provenance = generate_slsa_provenance("test.tar.zst", "0000000000000000000000000000000000000000000000000000000000000000", "0.2.0");

        // Re-sign the archive so the Ed25519 signature passes, but provenance digest is wrong
        // Actually verify_package checks signature first, then provenance.
        // For this test, we need signature to pass but provenance to fail.
        // The signature is over the archive hash, so it will still pass for the original archive.
        let result = verify_package(archive, &pkg_sig, &verifying_key);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("provenance subject digest mismatch"));
    }
}
