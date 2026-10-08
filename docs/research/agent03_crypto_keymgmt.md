# Tallow — Cryptography & Key-Management Audit + Improvement Research

**Agent:** agent03 (crypto / key-management)
**Date:** 2026-08-15
**Scope:** `/mnt/Personal/Nixe` (Rust, ~323K LOC)
**Method:** Direct source inspection of `src/stdlib/crypto.rs` (11,325 lines), `src/vault/*` (pqc, db, share, sync, ssh_agent, totp, entry, generate, health, audit), `src/signing.rs`, `src/sbom.rs`, `src/supply_chain.rs`, `src/zk_pass.rs`, `src/runtime/crypto_ffi.rs`, `src/crypto_policy_pass.rs`, and the `main.rs` vault/sign CLI paths. Every claim is grounded in a `file:line` citation. Items I could not fully verify are marked **`REQUIRES CODE VERIFICATION`**.
**Standards referenced:** NIST SP 800-38D (AES-GCM), RFC 8439 (ChaCha20-Poly1305), RFC 9180 (HPKE), RFC 5869 (HKDF), FIPS 203 (ML-KEM), FIPS 205 (SLH-DSA), Noise Protocol Framework (rev.34), Signal Double Ratchet (rev.4), `zeroize`/RustCrypto, sigstore spec.

---

## 1. Executive Summary

Tallow's cryptographic foundation is **strong on breadth and primitives, weak on integration, secret hygiene, and verification rigor**. The crate vendors a genuinely impressive, real primitive surface: RFC-8439 ChaCha20-Poly1305 and XChaCha20-Poly1305, AES-256-GCM (random nonces), a well-parameterized Argon2id KDF (64 MiB / t=3 / p=4), X25519 ECDH, ML-KEM-768/1024, SLH-DSA, FALCON, FrodoKEM, McEliece, BLS (BLS12-381), real PKCS#11 HSM via `cryptoki`, HMAC/SHA2/SHA3/HKDF, RFC-3394 AES key wrap, and a genuine Shamir GF(256) secret sharing — most via audited RustCrypto / `pqcrypto-*` / `ml_kem` crates. This is a real cryptographic library, not a collection of placeholders.

However, five systemic problems undercut that foundation:

1. **The single highest-impact gap is `zeroize`:** the crate is declared in `Cargo.toml:137` (`zeroize = { version = "1", features = ["derive"] }`) but **never used anywhere in `src/`**. Every private key, shared secret, chain key, and password lives in a plain `String`/`Vec<u8>` that is never scrubbed. Combined with `#[derive(Debug, Clone, Serialize, Deserialize)]` on secret-bearing structs, and raw private keys returned in *plaintext result structs* (e.g. `crypto.rs:1724-1725`, `crypto.rs:335/375`, `pqc.rs:211`, `ssh_agent.rs:55`), Tallow leaks secrets to swap, core dumps, `Debug` formatting, and serialization on a routine basis.

2. **The PQC vault is real but not wired.** `vault/pqc.rs` implements genuine ML-KEM-768 + AES-256-GCM hybrid encryption, yet `VaultDatabase.save()/open()` (`db.rs:300-334`, `241-295`) **never invoke it** — grep confirms zero references to `pqc` in `db.rs` beyond the `pqc_enabled: bool` flag (`db.rs:66`, default `false` at `db.rs:151`). `main.rs:7387` merely generates a keypair and flips the flag; the on-disk `.twv` file remains single-layer AES-GCM no matter what. Moreover, PQC's "second layer" is an **unauthenticated BLAKE3-keystream XOR** (`pqc.rs:117-138`, used at `:201`/`:257`) — a malleable stream cipher, not a second AEAD, so it adds no integrity and its own failure mode.

3. **Verification is frequently cosmetic.** `cert_verify_chain` (`crypto.rs:2508-2582`) returns `valid: true` after checking only that the PEM has BEGIN/END markers and the DER body decodes to ≥10 bytes — it ignores the CA, signature, validity, and hostname entirely. `sigstore_verify` (`signing.rs:391-411`) checks only the artifact hash and that the cert string contains a PEM marker; it never validates the Fulcio chain, the Ed25519 signature, the identity binding, or the Rekor inclusion proof (its own test accepts a fake `"MIIB..."` cert at `signing.rs:632`).

4. **Several "advanced" algorithms are mislabeled stand-ins.** SM2 (`crypto.rs:7535`) is Ed25519; FROST (`crypto.rs:3288`) and BBS (`crypto.rs:2956`) are plain Ed25519 under a threshold/anonymous-signature label; the Double Ratchet (`crypto.rs:4720-4825`) is a simplified chain-derivation without a proper DH-ratchet or X3DH init and returns its `dh_secret` in the result; `hybrid_kem` (`crypto.rs:7173`) "simulates the peer" by generating both keypairs in-process. None of these are novel cryptography — they are *insufficiently-implemented* standard constructions that should be either implemented to spec or clearly labeled non-production.

5. **No forward-secrecy / authenticated handshake layer.** There is no Noise, TLS 1.3, or X3DH-style key agreement driving a transport. Sharing uses ephemeral X25519 + AES-GCM (`share.rs:105-159`) — good forward secrecy — but **authenticates neither party** (no sender signature), enabling a MITM who substitutes keys. No replay protection, no nonce counter for the long-lived GCM keys, no AAD binding of headers anywhere in the codebase.

**Bottom line:** the primitives are trustworthy; the *systems* built on them (key storage, the PQC path, certificate/sigstore verification, handshake/auth) are not yet production-grade. Fixing these is a hardening effort on top of good foundations, not a rewrite.

---

## 2. Audited Findings (Real vs Stub vs Unwired)

### 2.1 REAL — verified working implementations

| # | Primitive | Location | Notes |
|---|---|---|---|
| R1 | ChaCha20-Poly1305 (AEAD) | `crypto.rs:341-379` | RFC 8439. Random 96-bit nonce (`generate_nonce(OsRng)`, `:364`). Returns raw `key` in result struct (`:375`). |
| R2 | XChaCha20-Poly1305 | `crypto.rs:1030-1056` | 24-byte nonce enforced (`:1040-1042`). |
| R3 | AES-256-GCM (stdlib) | `crypto.rs:322-339` | Random 96-bit nonce (`:324`). Returns raw `key` (`:335`). |
| R4 | AES-256-GCM vault DB | `db.rs:187-295`, `300-334` | Single AEAD layer; fresh 32-byte salt + 12-byte nonce every save (`:308-311`); header versioned (`TWV1`). |
| R5 | Argon2id KDF | `db.rs:162-180`, `pqc.rs:72-84`, `sync.rs:74-85`, `transfer.rs:464-470` | 64 MiB / t=3 / p=4 (`db.rs:22-24`) — strong OWASP-class params. |
| R6 | X25519 ECDH | `share.rs:105-159` | Ephemeral `StaticSecret`; BLAKE3 as key-stretch (`:122-123`) rather than HKDF; **no sender auth**; **no AAD**. |
| R7 | Shamir GF(256) SS | `share.rs:372-533` | Real Lagrange interpolation; coefficients from `rand::random::<u8>()` (CSPRNG-backed). `split_master_key` `:420`, `recover_master_key` `:473`. |
| R8 | ML-KEM-768/1024 | `pqc.rs:145-156`, `crypto.rs` hybrid paths | Real via `ml_kem` crate; FIPS 203. |
| R9 | SLH-DSA (SPHINCS+) | `crypto.rs:1091-1283` | Real via `pqcrypto-sphincsplus`; multi-level (`:1168-1203`). |
| R10 | FALCON | `crypto.rs:1287+` | Real via `pqcrypto-falcon`. |
| R11 | FrodoKEM | `crypto.rs` dispatch `:45-48` | Real via `pqcrypto-frodo`. |
| R12 | Classic McEliece | `crypto.rs` dispatch `:49-52` | Real via `pqcrypto-classicmceliece`. |
| R13 | BLS (BLS12-381) | `crypto.rs` dispatch `:110-115` | Real via `blst`; aggregate/aggregate-verify present. |
| R14 | GOST R 34.12 (Kuznyechik) | `crypto.rs:7297-7531` | Real via `kuznyechik` crate, **CBC+PKCS7 (unauthenticated)**. Header comment says "AES simulation" (`:7293`) but code is real Kuznyechik. |
| R15 | SM4 | `crypto.rs:7423-7531` | Real via `sm4` crate, **CBC+PKCS7 (unauthenticated)**. Same stale "AES simulation" header (`:7419`). |
| R16 | SM3 | `crypto.rs` `sm3_hash` | Real via `sm3` crate. |
| R17 | HSM / PKCS#11 | `crypto.rs:2246-2366` | Real `cryptoki`; loads actual `.so` (`pkcs11_module_path` `:2252-2280`), opens session, C_Sign (`:2358-2361`). Signed with `Sha256RsaPkcs` or `RsaPkcs` (PKCS#1 v1.5 — see gap G10). |
| R18 | HMAC / SHA2 / SHA3 / HKDF | `crypto_ffi.rs:23-325` | Real; `tallow_hkdf_sha256` at `:279`. |
| R19 | AES key wrap | `crypto.rs:6910` | Real via `aes_kw` (RFC 3394). |
| R20 | Ed25519 package signing | `signing.rs:28-59` | Real; signs SHA-256 pre-hash (valid hash-then-sign). |
| R21 | Sigstore keyless signing | `signing.rs:282-387` | Real Fulcio + Rekor network protocol; honest `Err` without OIDC token (`:284-288`). Verification is shallow (see S8). |
| R22 | TOTP | `vault/totp.rs` | RFC 6238, SHA-1/256/512 + Steam. `REQUIRES CODE VERIFICATION` on nonce/time-step edge handling (not read in full). |

### 2.2 STUB / SIMPLIFIED / MISLABELED (present, but not what they claim)

| # | Item | Location | Status |
|---|---|---|---|
| S1 | **SM2** | `crypto.rs:7535-7565` | **STUB** — Ed25519 stand-in. Returns `algo: "SM2"` + `note: "SM2 backed by Ed25519"` (`:7563`). Seed derived from `BLAKE3(seed_string)` (`:7548`). |
| S2 | **FROST** | `crypto.rs:3288+` | **MISLABELED** — `use ed25519_dalek`; signs directly with Ed25519 given a "secret_share", no FROST threshold/shamir/nonce-coefficient protocol. |
| S3 | **BBS** | `crypto.rs:2956+` | **MISLABELED** — `use ed25519_dalek`; plain Ed25519 issue/prove, not BBS+ signatures (no pairings/selective-disclosure). |
| S4 | **cert_verify_chain** | `crypto.rs:2508-2582` | **PSEUDO-VERIFY** — only PEM-marker + DER-length checks (`:2515-2556`); returns `valid:true` without verifying CA chain, signature, validity, hostname; `ca_pem` arg ignored (`:2561` only sets chain_length). |
| S5 | **FIDO2 register/authenticate** | `crypto.rs:5937-5975` | **HONEST-ERROR / UNUSABLE** — probes for authenticator, marshals CTAP2 request, then returns `Err` ("transaction not completed in this build", `:5969-5974`). |
| S6 | **enclave_attest_remote** | `crypto.rs:6302-6328` | **HONEST-ERROR / UNUSABLE** — requires live SGX/AESM, returns `Err` (`:6323-6327`). |
| S7 | **hybrid_kem** | `crypto.rs:7173+` | **SELF-TEST** — "Simulate peer" by generating both keypairs in-process (`:7180-7184`); no peer input; returns shared secret in struct. |
| S8 | **sigstore_verify** | `signing.rs:391-411` | **SHALLOW** — checks hash + PEM marker only; does NOT verify Fulcio chain/trust root, Ed25519 sig, identity binding (stored `identity` never checked), or Rekor inclusion proof. Comment admits this (`:408-409`); test uses fake `"MIIB..."` cert (`:632`). |

### 2.3 UNWIRED / DEAD / NOT INTEGRATED

| # | Item | Location | Status |
|---|---|---|---|
| U1 | **PQC hybrid vault** | `pqc.rs` vs `db.rs` | **NOT WIRED into persistence.** `db.rs:66` flag, default `false` `db.rs:151`. `VaultDatabase.save/open` (`db.rs:300-334`, `241-295`) never call PQC. `encrypt_entry_pqc`/`pqc_hybrid_encrypt` (`pqc.rs:278`, `:170`) have zero call sites outside `#[cfg(test)]`. `main.rs:7387` only generates a keypair + flips flag on `tallow vault pqc-enable`. **Flipping the flag does not change how the vault is encrypted on disk.** |
| U2 | **PQC "second layer" is unauthenticated XOR** | `pqc.rs:117-138`, used `:201`,`:257` | **NOT a 2nd AEAD.** `xor_with_blake3_stream` is a malleable keystream XOR with no integrity tag. (Confirms GROUND-TRUTH `pqc.rs:117-138`.) |
| U3 | **Double Ratchet** | `crypto.rs:4720-4825` | **Simplified/naive** — not wired to any transport; `init` derives root/chain keys from a shared secret and returns `dh_secret` plaintext (`:4759-4760`); no peer DH public key consumed at init (no X3DH / proper DH-ratchet). Not the Signal spec (rev.4). |
| U4 | **`crypto_policy_pass` / `pec_pass`** | per GROUND-TRUTH `:122,126` | **Dead passes** — implemented + tested, declared in `lib.rs`, but zero references. **`REQUIRES CODE VERIFICATION`** (not re-inspected in this pass). |
| U5 | **ZK (`@zk`)** | `zk_pass.rs` | **Annotation-only compiler pass** (purity validation, E1500-E1503). No real proof generation/verification (no groth16/plonk/stark backend). |

### 2.4 HARDENING GAPS (verified)

| # | Gap | Location |
|---|---|---|
| G1 | **No `zeroize` usage** despite `zeroize = { version="1", features=["derive"] }` in `Cargo.toml:137`. Only a doc-string literal "zeroize of sensitive buffers" at `crypto.rs:6515` — no actual call. | `Cargo.toml:137`; `crypto.rs:6515` |
| G2 | **Raw private keys / secrets in plaintext result structs.** ML-KEM decapsulation key `ml_kem_secret` + `x25519_static_secret` (`crypto.rs:1724-1725`); AES/ChaCha `key` field (`crypto.rs:335`, `:375`); double-ratchet `dh_secret` (`crypto.rs:4759`); `hybrid_kem` shared secret; PQC returns decapsulation key with blob (`pqc.rs:211`). | `crypto.rs:1724-1725,335,375,4759`; `pqc.rs:211` |
| G3 | **`#[derive(Debug, Clone, Serialize, Deserialize)]` on secret structs** → `Debug`/serialization can dump secrets. | `PQCKeyPair` `pqc.rs:27-33`; `PQCEncryptedBlob` `pqc.rs:12-24`; SshKey `ssh_agent.rs:48-55`; `PackageSignature` `signing.rs:15`; `SigstoreSigningResult` `signing.rs:216` |
| G4 | **`ssh_agent.rs:55` `private_key: String`** with `Serialize` — SSH private key held as plaintext `String`, persisted. | `ssh_agent.rs:48,55,89` |
| G5 | **No AAD / associated-data binding anywhere.** `grep -n "aad"` across db/pqc/share/crypto/ffi = 0. GCM headers (version, salt, costs, nonce) are not authenticated → active tampering of the format header is undetected. | `db.rs`, `pqc.rs`, `share.rs`, `crypto.rs`, `crypto_ffi.rs` |
| G6 | **Unauthenticated CBC modes** (SM4, GOST) with PKCS7 — ciphertext malleable, no integrity. If used for confidentiality, must be wrapped in a MAC/AEAD. | `crypto.rs:7297-7531` |
| G7 | **No replay protection / nonce counter** for long-lived GCM keys; random 96-bit nonces (acceptable, counter preferred). `crypto_ffi` AES-GCM takes caller-supplied nonce (`crypto_ffi.rs:60`) with no reuse check. | `crypto.rs:324,364,4800`; `crypto_ffi.rs:58-133` |
| G8 | **HSM signs with RSA-PKCS#1 v1.5** (`Sha256RsaPkcs`/`RsaPkcs`, `crypto.rs:2359-2360`) — deprecated vs RSA-PSS/Ed25519. HSM funcs re-open the module every call and ignore the `session_id` from `hsm_connect`. | `crypto.rs:2345-2364` |
| G9 | **`KeyPinStore` is in-memory only** — TOFU pins (`supply_chain.rs:34-44`) never persisted; lost on restart; first-pin-wins vulnerable to TOFU poisoning on first use. | `supply_chain.rs:34-82` |
| G10 | **Stale/misleading audit text:** `supply_chain.rs:330` claims "Sigstore simulation" but Sigstore signing is real (`signing.rs:282`). | `supply_chain.rs:330` |
| G11 | **Secret key material returned to language callers as hex `Value::String`** — every `crypto.*` function that generates or unwraps a key hands the raw secret to the script layer as a hex string. There is no `SealedSecret`/zeroizable type boundary between the crypto layer and the interpreter. | throughout `crypto.rs` |

---

## 3. Primitive & Library Inventory (consolidated)

- **AEAD:** AES-256-GCM (RustCrypto `aes-gcm`), ChaCha20-Poly1305 + XChaCha20-Poly1305 (RustCrypto `chacha20poly1305`), AES-GCM-SIV exposed (`aes_gcm_siv_encrypt/decrypt` — real, RustCrypto).
- **KDF/Password:** Argon2id (`argon2`), HKDF-SHA256 (FFI), RFC-3394 AES key wrap (`aes_kw`), BLAKE3 used as key-stretch in several places (share, hybrid) in place of HKDF.
- **Hashes:** BLAKE3 (dominant), SHA2-256/384/512, SHA3-256, SM3, GOST Streebog-256.
- **Signatures:** Ed25519 (`ed25519-dalek`), SLH-DSA (`pqcrypto-sphincsplus`), FALCON (`pqcrypto-falcon`), BLS12-381 (`blst`), RSA-PKCS#1 v1.5 via HSM.
- **KEM / key agreement:** X25519 (`x25519-dalek`), ML-KEM-768/1024 (`ml_kem`), FrodoKEM, Classic McEliece (both `pqcrypto-*`).
- **Secret sharing:** Shamir GF(256) + Feldman VSS (`feldman_split/verify` — real), DKG exposed (`frost_dkg` — mislabeled Ed25519).
- **Block ciphers:** AES-256 (GCM/CBC), SM4 (CBC), GOST Kuznyechik (CBC).
- **HSM / hardware:** PKCS#11 via `cryptoki` (real); FIDO2/CTAP2 (probe-only); SGX attestation (probe-only); SecureBoot PCR/UEFI efivar reads (`crypto.rs:6331+`).
- **RNG:** `rand::rng()` (rand 0.9 CSPRNG) and `rand_core_06::OsRng` — both acceptable CSPRNG sources. `rand::random::<u8>()` used for nonce/poly-coeff bytes (CSPRNG-backed). No `thread_rng` (non-CSPRNG) misuse found in crypto paths.
- **Certificate handling:** `cert_generate`/`cert_verify_chain` (`crypto.rs:2443`, `:2508`) — generation real-ish (self-signed), **verification cosmetic (S4)**; no `webpki`/`rustls-pki-types`/`x509-parser` trust-chain validation anywhere. Sigstore certs are PEM strings, never parsed/validated.

---

## 4. Top 5 Crypto Improvements (prioritized)

1. **Wire the real PQC hybrid vault into persistence AND replace the unauthenticated XOR layer with a real second AEAD (HPKE).**
   `VaultDatabase.save()/open()` must actually apply ML-KEM-768 hybrid encryption when `pqc_enabled`, or drop the misleading flag. Use **RFC 9180 HPKE** (ML-KEM + X25519 + HKDF + AES-GCM) instead of the BLAKE3-keystream XOR (`pqc.rs:117-138`) so the post-quantum layer is authenticated like the classical layer. This both realizes the existing investment and closes a malleability hole. *References: FIPS 203, RFC 9180, NIST SP 800-38D.*

2. **Add `zeroize` everywhere and stop exposing secrets in plaintext results.**
   Derive `Zeroize` on secret types (already enabled in `Cargo.toml:137`), replace `#[derive(Debug, Serialize)]` on `PQCKeyPair`/`PQCEncryptedBlob`/SshKey with manual non-leaking impls, introduce a `SealedSecret`/`SecretBytes` wrapper at the crypto→interpreter boundary, and stop returning `ml_kem_secret`/`x25519_static_secret`/`dh_secret`/AES `key` in result structs (`crypto.rs:1724-1725,335,375,4759`; `pqc.rs:211`). This is the cheapest, highest-impact hardening.

3. **Make verification real: fix `sigstore_verify` and `cert_verify_chain`.**
   Use a proper x509/trust-chain validator (e.g. `webpki`/`rustls-pki-types` or `x509-parser` + `rcgen` for generation) to validate the Fulcio chain to the Sigstore trust root, verify the Ed25519 signature, enforce the OIDC identity/email binding, and check the Rekor inclusion proof (entry exists in the log). Until then, `sigstore_verify` (`signing.rs:391-411`) and `cert_verify_chain` (`crypto.rs:2508-2582`) must **not** report success they cannot substantiate — return "unverified" rather than `valid:true`.

4. **Add an authenticated, forward-secret handshake (Noise) and authenticate senders in sharing.**
   Adopt the **Noise Protocol Framework** (e.g. `snow` crate, `XX`/`XK` patterns) for any transport/Tallow-to-Tallow handshake — giving you authenticated forward secrecy + post-compromise security on ratchet per spec — rather than the current naive `key_exchange_hybrid`/`hybrid_kem`/Double-Ratchet stand-ins. For vault sharing, add a sender signature over the ciphertext in `share.rs:105-159` so an active MITM cannot substitute keys. *References: Noise rev.34, Signal Double Ratchet rev.4.*

5. **Use HKDF (RFC 5869) + counters everywhere a shared secret becomes a key, and add AAD + replay protection.**
   Replace the ad-hoc BLAKE3 key-stretching in `share.rs:122-123` and the hybrid KEMs with **HKDF-SHA256** (already available via FFI `crypto_ffi.rs:279`), bind all GCM ciphertexts to their headers via **AAD**, and manage GCM nonces with a monotonic counter (or 96-bit random with reuse detection) rather than unchecked caller-supplied nonces. This is the lowest-risk, standards-required hardening of the existing AEAD usage. *References: RFC 5869, NIST SP 800-38D.*

### Secondary / follow-on
- Real FROST + BBS or drop the mislabeled stand-ins (S2/S3) — threshold and anonymous credentials are security-critical, not cosmetic labels.
- HSM: switch signing to RSA-PSS or Ed25519 (`crypto.rs:2359-2360`); stop re-opening the module per call; persist `hsm_connect` sessions.
- Persist `KeyPinStore` TOFU pins to disk with a trust-on-first-use warning workflow (`supply_chain.rs:34-82`).
- Resolve/remove honest-error "stubs" FIDO2 (S5) and enclave (S6) or gate them behind real backends.
- Evaluate SLH-DSA / FALCON for a *post-quantum signing* path for package/sigstore signing (currently Ed25519 only — per FIPS 205, consider SLH-DSA as the conservative PQC signature for long-lived artifacts).

---

## 5. Flags / Risks

- **CRITICAL (high):** `cert_verify_chain` (`crypto.rs:2508`) and `sigstore_verify` (`signing.rs:391`) report success without real cryptographic verification — anyone relying on them believes an untrusted cert/signature is valid.
- **CRITICAL (high):** `zeroize` present-but-unused + secrets in `String`/plaintext result structs + `#[derive(Debug,Serialize)]` on secret structs — secrets persist in memory and can be dumped.
- **HIGH:** PQC hybrid vault not wired to persistence; `pqc_enabled` flag is cosmetic. Vault files are single-layer AES-GCM despite the PQC feature claim.
- **HIGH:** PQC "second layer" is an unauthenticated BLAKE3 XOR — malleable, no integrity.
- **MEDIUM:** Sharing (`share.rs`) has forward secrecy but no sender authentication (MITM key-substitution possible).
- **MEDIUM:** No Noise/handshake layer, no replay protection, no GCM nonce reuse detection for long-lived keys.
- **MEDIUM:** SM4/GOST are unauthenticated CBC; HSM uses deprecated PKCS#1 v1.5 RSA.
- **LOW/MEDIUM:** FROST/BBS/SM2 mislabeled stand-ins; `KeyPinStore` not persisted (TOFU poisoning); stale "Sigstore simulation" audit text (`supply_chain.rs:330`).
- **Note (defensive):** no novel cryptography is proposed anywhere; all recommendations use standardized, reviewed constructions (HPKE/RFC 9180, Noise, HKDF/RFC 5869, FIPS 203/205, AES-GCM/SP 800-38D, RFC 8439).

## 6. Verification Status

Line numbers were verified against the current working tree (2026-08-15). All `file:line` citations above were read directly. Items marked **`REQUIRES CODE VERIFICATION`**: U4 (`crypto_policy_pass`/`pec_pass` zero-ref claim — from GROUND-TRUTH), R22 (TOTP nonce/time-step edge handling — file not fully read), and the exact callsite of `hash_password` algorithm dispatch (`crypto.rs:483`, bcrypt/scrypt presence). Everything else is source-verified.
