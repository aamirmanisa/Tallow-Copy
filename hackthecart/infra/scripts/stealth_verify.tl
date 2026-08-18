// Verify wreq Chrome TLS fingerprint works
// Tests against TLS fingerprint checker sites

@legal(basis: .public_data, purpose: "tls fingerprint verification", personal_data: false, jurisdiction: [.us])
fn main() {
    print("=== TLS FINGERPRINT VERIFICATION ===")

    // Test 1: TLS fingerprint checker
    let resp = stealth_fetch("https://tls.peet.ws/api/all")
    print("tls.peet.ws status: {resp.status}")
    let size = resp.body.len()
    print("Response: {size} bytes")
    // Show JA3/JA4 fingerprint
    let preview = resp.body.slice(0, 800)
    print(preview)

    print("")
    print("=== DONE ===")
}
