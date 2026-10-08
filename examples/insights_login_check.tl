// insights_login_check.tl — READ-ONLY public availability/fingerprint check of
// the Insights login page.
//
// GET only. No POST, no credentials, no auth-flow interaction, no path
// enumeration. This is the same probe any browser or uptime monitor performs
// on a publicly published page.
//
// Run: TALLOW_TOR=1 ./target/debug/tallow run examples/insights_login_check.tl

@legal(
    basis: .public_data,
    purpose: "public availability and technology fingerprint of a publicly reachable login page",
    personal_data: false,
    rate_limit: 2.per_second
)
fn main() {
    let url = "https://insightsn.modisoft.com/account/login"

    print("== read-only probe: " + url)
    let p = modisoft_recon.probe(url).parse_json().unwrap()
    print("probe  status=" + p.get("status").to_string()
        + "  ct=" + p.get("content_type").to_string()
        + "  title=" + p.get("title").to_string())

    print("== Next.js RSC flight probe (GET) ==")
    let f = modisoft_recon.flight(url).parse_json().unwrap()
    print("flight status=" + f.get("status").to_string()
        + "  len=" + f.get("len").to_string())

    print("DONE")
}
