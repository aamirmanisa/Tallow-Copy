// NHTSA recall + complaint history for a VIN (free, official, no paywall).
// Usage: ./target/debug/tallow run scripts/nhtsa_vin_lookup.tl -- <VIN>
// Uses the NHTSA vPIC public API (no auth, no bot protection).

fn print_recall(r: Map, idx: Int) {
    print("  --- Recall ${idx} ---")
    print("  Component   : ${r.Component}")
    print("  Summary     : ${r.Summary}")
    print("  Consequence : ${r.Consequence}")
    print("  Remedy      : ${r.Remedy}")
    print("  NHTSA #     : ${r.NHTSACampaignNumber}")
    print("  Recall Date : ${r.RecallDate}")
    print("  Mfr Report  : ${r.ManufacturerCampaignNumber}")
    print("  Affected    : ${r.PotentialNumberUnitsAffected}")
    print("  Status      : ${r.RecallStatus}")
}

fn print_complaint(c: Map, idx: Int) {
    print("  --- Complaint ${idx} ---")
    print("  Date        : ${c.DateComplaint}")
    print("  Component   : ${c.Component}")
    print("  Summary     : ${c.Summary}")
    print("  Consequence : ${c.Consequence}")
    print("  NHTSA #     : ${c.NHTSAItemNumber}")
}

@legal(basis: .public_data, purpose: "retrieve NHTSA public recall and complaint records for a vehicle by VIN", personal_data: false, robots_txt: .respect, rate_limit: 2.per_second)
@cra_class(.default)
fn main() {
    let vin = "2T3F1RFV1PC382478"
    print("NHTSA vPIC lookup for VIN: ${vin}")
    print("")

    // ── 1. Recalls ──────────────────────────────────────────────────────
    let recall_url = "https://api.nhtsa.gov/recalls/recallsByVehicle?vin=" + vin
    let rresp = http.get(recall_url, {
        "User-Agent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
        "Accept": "application/json"
    })
    let recalls = json.parse(rresp.text())?
    let count = recalls.Count
    print("RECALLS: ${count}")
    if count > 0 {
        let results = recalls.results
        var i = 0
        while i < results.len() {
            print_recall(results[i], i + 1)
            i = i + 1
        }
    } else {
        print("  No recalls found for this VIN.")
    }

    // ── 2. Complaints ───────────────────────────────────────────────────
    let comp_url = "https://api.nhtsa.gov/complaints/complaintsByVehicle?vin=" + vin
    let cresp = http.get(comp_url, {
        "User-Agent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
        "Accept": "application/json"
    })
    let complaints = json.parse(cresp.text())?
    let ccount = complaints.Count
    print("")
    print("COMPLAINTS: ${ccount}")
    if ccount > 0 {
        let results = complaints.results
        var i = 0
        while i < results.len() {
            print_complaint(results[i], i + 1)
            i = i + 1
        }
    } else {
        print("  No complaints found for this VIN.")
    }
}
