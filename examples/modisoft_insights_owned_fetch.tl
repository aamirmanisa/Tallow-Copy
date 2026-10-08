// modisoft_insights_owned_fetch.tl — OWNER-AUTHORIZED demo of the fail-closed
// Modisoft Insights connector (tallow.modisoft_insights).
//
// Ownership requirement (non-negotiable): this script only works for stores
// listed in YOUR owned-stores registry. Prepare, once:
//   1. cp examples/owned_stores.example.json ~/.config/tallow/owned_stores.json
//      (or export TALLOW_OWNED_STORES=...)  — replace with YOUR (client_code,
//      store_id) rows; the 109490/23 sample below is a PLACEHOLDER.
//   2. cp examples/modisoft_insights.secrets.example.json \
//        ~/.config/tallow/modisoft_insights.secrets.json
//      (or export TALLOW_MODISOFT_SECRETS=...) — insert YOUR owner credentials
//      for that store, then: chmod 600 <that file>   (mandatory; module refuses
//      looser perms). Credentials never appear in this script or its output.
//
// Run:
//   ./target/debug/tallow run examples/modisoft_insights_owned_fetch.tl
//
// Flow: load registry -> assert owned -> login -> ONE GET fetch -> logout.
// The GET below uses /reports-service/api/business-types (a documented
// auth-gated GET route). Data routes behind the other allowlisted services
// (/account-service/, /fuel-service/, /bank-service/) work the same way.
// Note: the Insights menu-items route is a POST and is therefore out of scope
// for this GET-only connector surface.
//
// Any failure (unowned store, missing/bad-perm secrets, bad creds, network)
// surfaces as a modisoft_insights:* interpreter error — fail-closed by design.

@legal(
    basis: .consent,
    consent_ref: "owner-authorized Modisoft store account: operator-supplied credentials, owned-stores-registry gated",
    purpose: "store owner pulls their own store's Modisoft Insights data",
    personal_data: false,
    rate_limit: 1.per_second
)
fn main() {
    // 1. Load the owned-stores registry (env override or default path).
    let count = modisoft_insights.load_registry(env.get("TALLOW_OWNED_STORES"))
    print("owned stores in registry: " + count.to_string())

    // 2. Pick ONE owned store. The sample below is the PLACEHOLDER from
    //    examples/owned_stores.example.json — replace cc/sid with your store.
    let cc = 109490
    let sid = 23

    // 3. Fail-closed ownership assertion: unowned -> refuse, attempt nothing.
    if !modisoft_insights.is_owned(cc, sid) {
        print("REFUSED: store " + cc.to_string() + ":" + sid.to_string() + " is not in the owned-stores registry — no login, no fetch")
        return
    }
    print("ownership gate passed for store " + cc.to_string() + ":" + sid.to_string())

    // 4. Login for this exact store (reads the 0600 secrets file internally;
    //    credentials never enter this script). 401 -> false.
    let ok = modisoft_insights.login(cc, sid)
    if !ok {
        print("login returned false (bad credentials for store " + cc.to_string() + ":" + sid.to_string() + ")")
        return
    }
    print("logged in: " + modisoft_insights.logged_in(cc, sid).to_string())

    // 5. One GET on an allowlisted data route. params Map values are urlencoded
    //    by the module; the map below is empty for this route.
    let no_params = Map()
    let raw = modisoft_insights.fetch(cc, sid, "/reports-service/api/business-types", no_params)
    var shown = raw
    if raw.len() > 600 {
        shown = raw.substring(0, 600)
    }
    print("---FETCH_BODY (first 600 chars)---")
    print(shown)
    print("---END---")

    // 6. Drop the in-memory session token.
    modisoft_insights.logout(cc, sid)
    print("logged out: " + modisoft_insights.logged_in(cc, sid).to_string())
    print("DONE")
}
