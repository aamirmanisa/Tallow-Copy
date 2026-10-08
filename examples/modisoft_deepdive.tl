// modisoft_deepdive.tl — READ-ONLY Modisoft estate deep-dive driver (module C).
//
// Encodes the wave9 a2_autharch playbook as a runnable .tl:
//   1. estate manifest   -> families/roles (dead slots marked for skipping)
//   2. probe()           -> fingerprint key live hosts
//   3. routes()          -> GET route oracles on API hosts (405/404/login-catch-all)
//   4. flight()          -> Next.js RSC probe on the Insights SPA
//   5. wayback_cdx()     -> endpoint-history for modisoft.com
//
// GET-only by module policy. No POSTs, no credentials, no resets.
// Run: ./target/debug/tallow run examples/modisoft_deepdive.tl

@legal(
    basis: .public_data,
    purpose: "read-only estate architecture research on publicly reachable hosts",
    personal_data: false,
    rate_limit: 2.per_second
)
fn main() {
    print("== modisoft estate deep-dive (read-only) ==")

    // 1. Curated host manifest.
    let hosts = modisoft_recon.estate_hosts().parse_json().unwrap()
    print("estate manifest hosts: " + hosts.len().to_string())

    // 2. Fingerprint the key live surfaces.
    let probes = [
        "https://cartzie.com/",
        "https://insightsbackn.modisoft.com/account-service/api/login",
        "https://insights.modisoft.com/account/logon",
        "https://back6.modisoft.com/",
        "https://clsapiprodback.modisoft.com/health",
        "https://digitmenuapiprodback.modisoft.com/health"
    ]
    for u in probes {
        let p = modisoft_recon.probe(u).parse_json().unwrap()
        print("probe " + u + " -> status=" + p.get("status").to_string()
            + " ct=" + p.get("content_type").to_string()
            + " title=" + p.get("title").to_string())
    }

    // 3. GET route oracle on the Insights account-service host.
    //    Expect: /account-service/api/login -> 405 (POST-only route published);
    //    swagger/health -> 404. The 405 IS the finding (never POST).
    let oracle_paths = [
        "/",
        "/account-service/api/login",
        "/account-service/api/page-tabs",
        "/swagger/v1/swagger.json",
        "/health"
    ]
    let or = modisoft_recon.routes("https://insightsbackn.modisoft.com", oracle_paths).parse_json().unwrap()
    for r in or {
        print("oracle " + r.get("path").to_string() + " -> " + r.get("status").to_string()
            + " ct=" + r.get("ct").to_string()
            + " hint=" + r.get("hint").to_string())
    }

    // 4. RSC flight probe on the Insights SPA (may be CF-blocked on Tor exits).
    let fl = modisoft_recon.flight("https://insightsn.modisoft.com/account/login").parse_json().unwrap()
    print("flight insightsn status=" + fl.get("status").to_string() + " len=" + fl.get("len").to_string())

    // 5. Wayback endpoint history for the marketing root.
    let wb = modisoft_recon.wayback_cdx("modisoft.com", 5).parse_json().unwrap()
    print("wayback snapshots: " + wb.len().to_string())
    for row in wb {
        print("  wb " + row.to_string())
    }

    print("DONE")
}
