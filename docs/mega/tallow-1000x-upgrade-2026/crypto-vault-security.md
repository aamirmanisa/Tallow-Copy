# Tallow Crypto / Vault / Security Stack — Audit

Read-only audit of the actual Rust source. Classification: **REAL** (real algorithm via a real crate),
**STUB/SIMULATED** (placeholder or a different algorithm standing in), **FEATURE-GATED / NOT-WIRED** (implemented
but not integrated). Every claim cites `file:line`.

Scope: `src/stdlib/crypto.rs` (11,325 LOC), `src/vault/` (14 modules, ~22k LOC), `src/signing.rs`,
`src/sbom.rs`, `src/merkle_audit.rs`, `src/supply_chain.rs`.

---

## 1. Algorithms: REAL vs STUB

| Algorithm | Verdict | Evidence |
|---|---|---|
| ChaCha20-Poly1305 | **REAL** | `crypto.rs:341-378` (`encrypt_chacha20` uses `chacha20poly1305` crate, `ChaCha20Poly1305::new`), decrypt `crypto.rs:420-433` |
| XChaCha20-Poly1305 | **REAL** | `crypto.rs:1044-1055` (`XChaCha20Poly1305`), dispatch `crypto.rs:35-36,180-181` |
| X25519 (ECDH) | **REAL** | `share.rs:105-123,193-195` (`x25519_dalek::StaticSecret::diffie_hellman`); hybrid KE `crypto.rs:1696-1707` |
| ML-KEM-768 (Kyber / FIPS 203) | **REAL** | `pqc.rs:145-156,170-212` (`ml_kem::MlKem768`); `crypto.rs:1684-1728,7062-7111` (ML-KEM-1024) |
| Legacy "Kyber" name | **ABSENT** | No `kyber` symbol in crypto.rs; ML-KEM is the NIST-standardized Kyber (FIPS 203). ML-KEM-768 = NIST Level 3. |
| Shamir Secret Sharing | **REAL** (GF(256)) | `share.rs:372-533` (`gf256_mul`/`gf256_inv`/`gf256_eval`, `split_master_key`, Lagrange `recover_master_key`); also `crypto.rs:101-103` |
| SLH-DSA / SPHINCS+ | **REAL** | `crypto.rs:1091-1147` (`pqcrypto_sphincsplus`) |
| FALCON, FrodoKEM, McEliece | **REAL** | dispatch `crypto.rs:42-52` (pqcrypto crates); McEliece decap `crypto.rs:1663-1670` |
| BLS (BLS12-381) | **REAL** | `crypto.rs:110-115` (blst) |
| SPAKE2, Noise (snow) | **REAL** | `crypto.rs:89-96` |
| AES-256-GCM / AES-GCM-SIV | **REAL** | `crypto.rs:301-340`; db.rs:188-206; pqc.rs:90-108 |
| Argon2id / scrypt / PBKDF2 | **REAL** | `crypto.rs:450-522,189`; db.rs:162-182; pqc.rs:72-84; share.rs:270 |
| GOST Kuznyechik | **REAL** | `crypto.rs:7297-7341` (`kuznyechik` crate) — despite **stale** "Simulation backend" comment at `crypto.rs:7293` |
| SM4 / SM3 | **REAL** | `crypto.rs:7510-7531` (sm4 crate); SM3 real per dispatch `crypto.rs:203-208` |
| **SM2** | **STUB / SIMULATED** | `crypto.rs:7535-7566` — "SM2 backed by Ed25519 (equivalent security level)"; not real SM2 (no EC-SM2 math) |
| HSM / PKCS#11 | **REAL** | `crypto.rs:2238-2298` loads real module via `cryptoki::Pkcs11` (C_Initialize/C_GetSlotList). **Stale** "simulated" comment at `crypto.rs:61`. |
| FPE (FF1), OPRF, VRF, FROST, blind sig, Feldman VSS, Double Ratchet | **REAL** (own impls) | dispatch `crypto.rs:73-125` |

Net: the crypto stdlib is overwhelmingly **REAL**. Only two real gaps: **SM2 is an Ed25519 stand-in** (honestly
labelled), and several "Simulation backend" / "simulated" comments (`crypto.rs:61,7293,7419,7535`) are **stale
documentation drift** — 7293/7419 describe GOST/SM4 which are now real crates, while 7535 (SM2) is accurate.

---

## 2. PQC-hybrid vault: implemented but NOT wired in

- The PQC module `src/vault/pqc.rs` is **fully implemented and REAL**: ML-KEM-768 keygen `pqc.rs:145`,
  hybrid encrypt/decrypt `pqc.rs:170-273`, with passing roundtrip tests `pqc.rs:315-411`.
- **However it is orphaned.** The vault database (`db.rs`) does **not** use it. `VaultSettings.pqc_enabled`
  defaults to `false` (`db.rs:151`), and there is **no call site** for `encrypt_entry_pqc`/`decrypt_entry_pqc`
  anywhere in `db.rs` or the rest of `src/vault/` (grep across `src/vault/` finds PQC symbols only inside
  `pqc.rs` itself). The actual `.twv` format is **AES-256-GCM + Argon2id only** (`db.rs:162-206`, header comment
  `db.rs:7-8`).
- **Cryptographic design caveat** (worth a hardening pass): the "hybrid" second layer is *not* a second AEAD — it
  XORs the AES-GCM ciphertext with a BLAKE3-expanded keystream derived from the ML-KEM shared secret
  (`pqc.rs:117-138,200-201,256-257`). The PQC layer is an **unauthenticated stream XOR**; integrity/auth comes only
  from the inner AES-GCM. The ML-KEM KEM itself is real (`encapsulate`/`decapsulate`, `pqc.rs:194-252`), but the
  "double encryption" is AES-GCM + keystream, not two independent AEADs (e.g. a proper ML-KEM+ChaCha/AES composite KEM).

Conclusion: **ML-KEM PQC is real and working, but the "PQC-hybrid vault" is not actually a PQC-hybrid vault** — the
shipping vault is classical AES-GCM; PQC is a parallel, unintegrated module.

---

## 3. Signing / SBOM / Merkle / Supply-chain — mostly real, some shallow

- **signing.rs — REAL core, partial verify.**
  - Ed25519 sign/verify of artifacts: real (`signing.rs:28-59`, ed25519_dalek + SHA-256).
  - SLSA provenance (in-toto Statement v1): real generation, honestly claims **Level 1** with
    `simulation: true` (`signing.rs:431-499`).
  - Sigstore keyless signing: **REAL network protocol** — Fulcio cert + Rekor hashedrekord log entry
    (`signing.rs:282-387`), honest `Err` without an OIDC token (`signing.rs:284-288`).
  - **`sigstore_verify` is shallow** (`signing.rs:391-411`): only checks artifact-hash match and that the cert
    string "contains `-----BEGIN CERTIFICATE-----`". It does **not** verify the Fulcio chain, the SCT, or the Rekor
    inclusion proof — explicitly admitted in the comment at `signing.rs:408-409`.
- **sbom.rs — REAL.** CycloneDX 1.6 (`sbom.rs:159`), SPDX 2.3 (`sbom.rs:235`), SPDX 3.0 JSON-LD (`sbom.rs:427`),
  CRA variant (`sbom.rs:307`), Cargo.lock/tallow.lock parsers (`sbom.rs:31,83`).
- **merkle_audit.rs — REAL but in-memory only.** BLAKE3 hash-chain + Merkle inclusion proofs are correct
  (`merkle_audit.rs:43-241`), with passing tamper tests. No persistence and **no external anchor** for the root
  (`AuditLog` holds `Vec` in RAM, `merkle_audit.rs:28-33`), so it is tamper-*evident* locally but not tamper-*proof*
  across restarts.
- **supply_chain.rs — REAL logic, in-memory + hardcoded flags.** TOFU key pinning (`supply_chain.rs:48-88`) and the
  audit (`supply_chain.rs:241-355`) are real, but `KeyPinStore` is in-memory only (`supply_chain.rs:35-37`, no
  persistence), and `signing_available = true` is **hardcoded** (`supply_chain.rs:326`).

---

## 4. Privacy / security hardening gaps

1. **No zeroization of secrets.** Passwords, private keys, and decapsulation keys are plain `String`/`Vec<u8>` with
   no `zeroize`/`zeroize_on_drop`/`secrecy`. e.g. `LoginData.password: String` (`entry.rs:55-57`), ML-KEM
   decapsulation key returned as hex `String` (`pqc.rs:211`), shared X25519 private key as hex `String`
   (`share.rs:163-179`). No `zeroize` usage anywhere in `src/vault/`.
2. **`#[derive(Debug)]` on every secret struct** — `VaultEntry`/`LoginData`/`SSHKeyData`/`APIKeyData`
   (`entry.rs:9,34,54,100,108`), `PQCEncryptedBlob`/`PQCKeyPair` (`pqc.rs:12,27`), `SharedEntry`/`EphemeralSend`/
   `KeyShare` (`share.rs:35,54,77`). Passwords and private keys are printable via `{:?}` (and panic/log paths).
3. **Plaintext private keys in result structs.** `key_exchange_hybrid` returns `ml_kem_secret` and
   `x25519_static_secret` in the result (`crypto.rs:1723-1725`), with a comment admitting "in a real system, these
   would be kept private". PQC `pqc_hybrid_encrypt` likewise hands the caller the raw decapsulation key hex
   (`pqc.rs:211`).
4. **SM2 is simulated** via Ed25519 (`crypto.rs:7535-7566`) — not a real SM2 implementation; if SM2 interop is a
   requirement it must be replaced (e.g. a real SM2 crate) or clearly removed.
5. **`sigstore_verify` doesn't verify the certificate chain or Rekor inclusion proof** (`signing.rs:391-411`) —
   an attacker with a valid-looking PEM + matching SHA-256 passes. Needs real Fulcio-chain + SCT + Rekor
   SET/inclusion-proof validation.
6. **No tamper-evident persistence / external anchoring** for the audit log (`merkle_audit.rs:28-33`) or the
   supply-chain pin store (`supply_chain.rs:35-37`) — both are RAM-only and reset on restart.
7. **Stale "simulated" comments** (`crypto.rs:61,7293,7419`) mislabel now-real code (HSM PKCS#11, GOST, SM4) — doc
   drift that obscures the true security posture.

---

## Bottom line

- **Chacha20-Poly1305, X25519, ML-KEM (Kyber/FIPS 203), and Shamir GF(256) are all REAL.** No stubs in the core
  cryptographic primitives.
- **The PQC-hybrid vault is NOT wired in** — `pqc.rs` is real but orphaned; the shipping vault is AES-256-GCM only,
  and the PQC "second layer" is an unauthenticated keystream XOR rather than a true second AEAD.
- **Signing/SBOM/merkle/supply-chain are real** in their core logic, but `sigstore_verify` is shallow, and the
  audit-log/pin-store are in-memory with no external anchor.
- **Main hardening targets:** zeroize all key material, drop `Debug` from secret types, stop returning raw private/
  decapsulation keys in result structs, replace the SM2 stand-in, make `sigstore_verify` verify the chain + Rekor
  proof, wire the PQC module into `db.rs`, and persist + anchor the audit log and pin store.
