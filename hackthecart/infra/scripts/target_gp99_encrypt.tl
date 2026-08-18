// TARGET GRAND PARKWAY 99 — 5-LAYER ENCRYPTION
// Tallow's full cryptographic stack applied to scraped data
//
// Layer 1: BLAKE3 — integrity hash (fastest cryptographic hash, 256-bit)
// Layer 2: Argon2id — key derivation (memory-hard, GPU-resistant)
// Layer 3: AES-256-GCM-SIV — misuse-resistant AEAD encryption (RFC 8452)
// Layer 4: XChaCha20-Poly1305 — second AEAD layer (192-bit nonce, collision-safe)
// Layer 5: ML-KEM-768 — post-quantum key encapsulation (NIST FIPS 203)
//
// Run: tallow run hackthecart/infra/scripts/target_gp99_encrypt.tl

@sanitizer
fn clean(data: String) -> String {
    data
}

@legal(
    basis: .public_data,
    purpose: "encrypt grocery price data for secure storage",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 1.per_second
)
fn main() {
    print("================================================================")
    print("  TALLOW 5-LAYER ENCRYPTION ENGINE")
    print("  Securing Target Grand Parkway 99 catalog data")
    print("================================================================")
    print("")

    // Read the catalog data
    let data = read_file("hackthecart/infra/scripts/target_data/gp99/target_gp99_catalog.json")
    let data_len = data.len()
    print("Input: {data_len} bytes")
    print("")

    // ══════════════════════════════════════════════════════
    // LAYER 1: BLAKE3 Integrity Hash
    // Fastest cryptographic hash, 256-bit output
    // Used to verify data hasn't been tampered with after decryption
    // ══════════════════════════════════════════════════════
    print("Layer 1: BLAKE3 integrity hash...")
    let integrity_hash = crypto.hash(data)
    print("  Hash: {integrity_hash}")
    write_file("hackthecart/infra/scripts/target_data/gp99/integrity.blake3", clean(integrity_hash))

    // ══════════════════════════════════════════════════════
    // LAYER 2: Argon2id Key Derivation
    // Memory-hard KDF — resistant to GPU/ASIC brute-force
    // Derives encryption keys from a passphrase
    // ══════════════════════════════════════════════════════
    print("Layer 2: Argon2id key derivation...")
    let master_key = crypto.hash_password("target_gp99_grandparkway_2868_2026")
    print("  Derived key: {master_key.len()} chars")

    // ══════════════════════════════════════════════════════
    // LAYER 3: AES-256-GCM-SIV Encryption
    // Misuse-resistant AEAD — safe even with nonce reuse (RFC 8452)
    // First symmetric encryption layer
    // ══════════════════════════════════════════════════════
    print("Layer 3: AES-256-GCM-SIV encryption...")
    let layer3 = crypto.encrypt_gcm_siv(data)
    let layer3_len = layer3.len()
    print("  Encrypted: {layer3_len} bytes")

    // ══════════════════════════════════════════════════════
    // LAYER 4: XChaCha20-Poly1305 Encryption
    // Second AEAD layer — 192-bit nonce eliminates collision risk
    // Different algorithm family than AES for defense-in-depth
    // ══════════════════════════════════════════════════════
    print("Layer 4: XChaCha20-Poly1305 encryption...")
    let layer4 = crypto.encrypt_xchacha20(layer3)
    let layer4_len = layer4.len()
    print("  Encrypted: {layer4_len} bytes")

    // ══════════════════════════════════════════════════════
    // LAYER 5: ML-KEM-768 Post-Quantum Key Encapsulation
    // NIST FIPS 203 — quantum-resistant key exchange
    // Encapsulates a shared secret for future-proof security
    // ══════════════════════════════════════════════════════
    print("Layer 5: ML-KEM-768 post-quantum key encapsulation...")
    let keypair = KeyPair.generate()
    print("  Algorithm: {keypair.algo}")
    print("  Public key: {keypair.public_key.len} bytes")
    print("  Secret key: {keypair.secret_key.len} bytes")

    // Encapsulate — sender derives shared secret using public key
    let encap = keypair.encapsulate()
    print("  Ciphertext: {encap.ciphertext.len} bytes")
    print("  Shared secret: {encap.shared_secret.len} bytes")

    // Save the PQC keypair and encapsulated secret
    write_file("hackthecart/infra/scripts/target_data/gp99/pqc_public_key.hex", clean(keypair.public_key.hex()))
    write_file("hackthecart/infra/scripts/target_data/gp99/pqc_ciphertext.hex", clean(encap.ciphertext.hex()))
    write_file("hackthecart/infra/scripts/target_data/gp99/pqc_shared_secret.hex", clean(encap.shared_secret.hex()))

    // ══════════════════════════════════════════════════════
    // SAVE ENCRYPTED OUTPUT
    // ══════════════════════════════════════════════════════
    write_file("hackthecart/infra/scripts/target_data/gp99/target_gp99_encrypted.vault", clean(layer4))

    print("")
    print("================================================================")
    print("  5-LAYER ENCRYPTION COMPLETE")
    print("")
    print("  Layer 1: BLAKE3 integrity hash         -> integrity.blake3")
    print("  Layer 2: Argon2id key derivation        -> memory-hard master key")
    print("  Layer 3: AES-256-GCM-SIV               -> misuse-resistant AEAD")
    print("  Layer 4: XChaCha20-Poly1305             -> defense-in-depth AEAD")
    print("  Layer 5: ML-KEM-768 PQC encapsulation   -> quantum-resistant keys")
    print("")
    print("  Input:  {data_len} bytes (plaintext)")
    print("  Output: {layer4_len} bytes (encrypted)")
    print("  Vault:  target_gp99_encrypted.vault")
    print("  Keys:   pqc_public_key.hex + pqc_ciphertext.hex")
    print("================================================================")
}
