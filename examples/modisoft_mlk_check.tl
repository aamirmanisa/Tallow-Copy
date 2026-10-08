// modisoft_mlk_check.tl — address -> Modisoft store identity, via tallow.modisoft.
//
// Target address (house-level Nominatim geocode, verified):
//   4509 E Martin Luther King Jr Blvd, Austin, TX 78721
//   lat 30.2855044, lng -97.6832333
//
// Read-only, anonymous, GET/POST-public only. No auth, no credentials.
// Run (from the Nixe tree root, Tor enforced):
//   TALLOW_TOR=1 ./target/debug/tallow run examples/modisoft_mlk_check.tl

@legal(
    basis: .public_data,
    purpose: "public store identity check for a supplied street address",
    personal_data: false,
    rate_limit: 2.per_second
)
fn main() {
    let lat = 30.2855044
    let lng = -97.6832333

    print("== tallow.modisoft :: locate @ 4509 E Martin Luther King Jr Blvd, Austin TX 78721")

    let raw = modisoft.locate(lat, lng)
    let hits = raw.parse_json().unwrap()
    print("locator rows: " + hits.len().to_string())

    // Print every row nearest-first (the server returns them ordered by Miles).
    for h in hits {
        print("ROW " + h.get("Miles").to_string()
            + " | cc=" + h.get("ClientCode").to_string()
            + " sid=" + h.get("StoreId").to_string()
            + " | " + h.get("StoreName").to_string()
            + " | " + h.get("Street").to_string()
            + ", " + h.get("City").to_string()
            + " " + h.get("Zip").to_string()
            + " | closed=" + h.get("IsStoreClosed").to_string())
    }

    print("== nearest row (this is the closest Cartzie-listed store, NOT the queried address) ==")
    let top = hits[0]
    print("nearest cc=" + top.get("ClientCode").to_string()
        + " sid=" + top.get("StoreId").to_string()
        + " at " + top.get("Miles").to_string() + " mi")

    print("DONE")
}
