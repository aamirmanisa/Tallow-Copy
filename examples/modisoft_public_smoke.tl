// modisoft_public_smoke.tl — ONE-store demo of the public Modisoft extraction
// module (tallow.modisoft). GET-only, anonymous, no auth, no credentials.
//
// Store under test: cc 109490 / sid 23 (the wave7 Izzi Market working store).
//
// Run:
//   ./target/debug/tallow run examples/modisoft_public_smoke.tl
//
// Flow: liveness probe -> weekly net (1 week) -> department report ->
// top movers. Every fn returns raw JSON; we print compact digests.

@legal(
    basis: .public_data,
    purpose: "business research on publicly listed store analytics",
    personal_data: false,
    rate_limit: 2.per_second
)
fn main() {
    let cc = 109490
    let sid = 23

    print("== modisoft public smoke: cc=" + cc.to_string() + " sid=" + sid.to_string())

    // 1. Liveness probe (num_weeks=1, 200+parseable -> true).
    let live = modisoft.is_live_store(cc, sid)
    print("is_live_store: " + live.to_string())
    if !live {
        print("STORE NOT LIVE — stopping (no further calls)")
        return
    }

    // 2. Weekly net sales (1 week window).
    let wk = modisoft.sales_by_week(cc, sid, 1).parse_json().unwrap()
    print("weekly anchor: " + wk.get("anchor_date").to_string())
    print("weekly total_net_sales: " + wk.get("total_net_sales").to_string())
    print("weekly currency: " + wk.get("currency").to_string())

    // 3. Department report (real server vocabulary: department).
    let dept = modisoft.sales_by_department(cc, sid, "department", 100).parse_json().unwrap()
    print("dept anchor: " + dept.get("anchor_date").to_string())
    print("dept total_sales: " + dept.get("total_sales").to_string())
    print("dept overall_gp_percent: " + dept.get("overall_gp_percent").to_string())
    print("dept rows: " + dept.get("count").to_string())

    // 4. Top movers (current month, top 10).
    let top = modisoft.top_movers(cc, sid, 10).parse_json().unwrap()
    print("top-movers comparison: " + top.get("comparison_label").to_string())
    print("top-movers count: " + top.get("count").to_string())

    print("DONE")
}
