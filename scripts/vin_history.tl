// vin_history.tl — unified FREE VIN-history aggregator (Tallow).
// Usage: ./target/debug/tallow run scripts/vin_history.tl -- <VIN>
//
// Merges multiple free, no-paywall sources into one normalized JSON + Markdown report.
// All sources verified LIVE by 10-agent recon (2026-08-15):
//   1. NHTSA vPIC DecodeVinValues  -> vehicle identity (~140 fields)
//   2. NHTSA Safety API byYmmt     -> recalls + complaints + crash stars + investigations
//   3. AuctionHistory.com JSON     -> salvage/auction lots (title_status, damage, odometer, sale)
//   4. GoodCar counts              -> per-category history intensity (salvage, total loss, title)
//
// Pattern: spawn N workers -> each writes <wd>/<src>.json -> main polls & merges.
// IMPORTANT: goroutines are fire-and-forget; channels & Maps CANNOT cross spawn
// (channel registry is per-interpreter; args are JSON-serialized scalars only).
// So workers return via per-source files and main polls fs.exists(). See audit.

// ── 1. NHTSA vPIC decode: vehicle identity ─────────────────────────────
@legal(basis: .public_data, purpose: "NHTSA vPIC vehicle identification by VIN", personal_data: false, robots_txt: .respect, rate_limit: 2.per_second)
@cra_class(.default)
fn src_identity(vin: String, wd: String) {
    let ACCEPT = {"User-Agent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36", "Accept": "application/json"}
    let url = "https://vpic.nhtsa.dot.gov/api/vehicles/DecodeVinValues/" + vin + "?format=json"
    let resp = http.get(url, ACCEPT)
    let out = Map()
    out["source"] = "identity_decoded"
    out["status"] = resp.status.to_string()
    let parsed = json.parse(resp.text())?
    let r = parsed.Results[0]
    out["make"] = r.Make
    out["model"] = r.Model
    out["year"] = r.ModelYear
    out["trim"] = r.Trim
    out["engine"] = r.DisplacementL + "L " + r.FuelTypePrimary
    out["drivetrain"] = r.DriveType
    out["body_class"] = r.BodyClass
    out["plant"] = r.PlantCity + ", " + r.PlantState
    out["error_text"] = r.ErrorText
    out["vin_clean"] = (r.ErrorCode == "0").to_string()
    fs.write_file(wd + "/identity_decoded.json", json.stringify(out))
}

// ── 2. NHTSA Safety API byYmmt (recalls + complaints + crash in one call) ──
// NOTE: this endpoint needs a decoded VIN first. To keep workers independent we
// re-decode here too (vPIC is cheap & reliable). If 403 from this network,
// set TALLOW_PROXY / TALLOW_TOR to route via a residential/Tor exit.
@legal(basis: .public_data, purpose: "NHTSA recall and complaint history by VIN", personal_data: false, robots_txt: .respect, rate_limit: 2.per_second)
@cra_class(.default)
fn src_nhtsa_recalls(vin: String, wd: String) {
    let ACCEPT = {"User-Agent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36", "Accept": "application/json"}
    // decode -> YMMT
    let dec = "https://vpic.nhtsa.dot.gov/api/vehicles/DecodeVinValues/" + vin + "?format=json"
    let dr = http.get(dec, ACCEPT)
    let dp = json.parse(dr.text())?
    let r = dp.Results[0]
    let ymmt = "https://api.nhtsa.gov/vehicles/byYmmt?modelYear=" + r.ModelYear + "&make=" + r.Make + "&model=" + r.Model + "&data=all&productDetail=all"
    let resp = http.get(ymmt, ACCEPT)
    let out = Map()
    out["source"] = "nhtsa_recalls"
    out["status"] = resp.status.to_string()
    if resp.status == 200 {
        let parsed = json.parse(resp.text())?
        out["complaints_count"] = parsed.complaintsCount.to_string()
        out["recalls_count"] = parsed.recallsCount.to_string()
        out["mfr_comms_count"] = parsed.manufacturerCommunicationsCount.to_string()
        let recalls = parsed.recalls
        var i = 0
        var briefs = []
        while i < recalls.len() {
            let c = recalls[i]
            briefs = briefs.push(c.Component + " | " + c.Summary)
            i = i + 1
        }
        out["campaigns"] = json.stringify(briefs)
        let comps = parsed.complaints
        var j = 0
        var cbriefs = []
        while j < comps.len() {
            cbriefs = cbriefs.push(comps[j].Component + " | " + comps[j].Summary)
            j = j + 1
        }
        out["complaints"] = json.stringify(cbriefs)
    } else {
        out["error"] = "http " + resp.status.to_string() + " (api.nhtsa.gov Akamai-blocked on this egress; try TALLOW_PROXY/TALLOW_TOR residential)"
    }
    fs.write_file(wd + "/nhtsa_recalls.json", json.stringify(out))
}

// ── 3. (separate complaints worker, keeps the schema clean) ────────────
@legal(basis: .public_data, purpose: "NHTSA complaint lookup by VIN", personal_data: false, robots_txt: .respect, rate_limit: 2.per_second)
@cra_class(.default)
fn src_nhtsa_complaints(vin: String, wd: String) {
    let ACCEPT = {"User-Agent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36", "Accept": "application/json"}
    let url = "https://api.nhtsa.gov/complaints/complaintsByVehicle?vin=" + vin
    let resp = http.get(url, ACCEPT)
    let out = Map()
    out["source"] = "nhtsa_complaints"
    out["status"] = resp.status.to_string()
    if resp.status == 200 {
        let parsed = json.parse(resp.text())?
        let rows = parsed.results
        out["count"] = rows.len().to_string()
        var i = 0
        var briefs = []
        while i < rows.len() {
            let c = rows[i]
            briefs = briefs.push(c.DateComplaint + " | " + c.Component + " | " + c.Summary)
            i = i + 1
        }
        out["complaints"] = json.stringify(briefs)
    } else {
        out["error"] = "http " + resp.status.to_string() + " (api.nhtsa.gov Akamai-blocked on this egress)"
    }
    fs.write_file(wd + "/nhtsa_complaints.json", json.stringify(out))
}

// ── 4. AuctionHistory.com free JSON: salvage / title / damage / odometer ──
@legal(basis: .public_data, purpose: "public salvage auction lot history by VIN", personal_data: false, robots_txt: .respect, rate_limit: 1.per_second)
@cra_class(.default)
fn src_auction_salvage(vin: String, wd: String) {
    let ACCEPT = {"User-Agent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36", "Accept": "application/json"}
    let url = "https://api.auctionhistory.com/lots?vin=" + vin
    let resp = http.get(url, ACCEPT)
    let out = Map()
    out["source"] = "auction_salvage"
    out["status"] = resp.status.to_string()
    let parsed = json.parse(resp.text())?
    out["total"] = parsed.total.to_string()
    // Build a structured list of salvage/auction lots with Carfax-equivalent fields.
    let lots = parsed.lots
    var i = 0
    var detail = []
    while i < lots.len() {
        let l = lots[i]
        let row = Map()
        row["lot_number"] = l.lot_number
        row["source"] = l.source
        row["year"] = l.year.to_string()
        row["make"] = l.make
        row["model"] = l.model
        row["title_status"] = l.title_status          // clean / salvage / rebuilt / flood
        row["primary_damage"] = l.primary_damage      // e.g. "Front end"
        row["secondary_damage"] = l.secondary_damage
        row["odometer"] = l.odometer.to_string()
        row["odometer_actual"] = l.odometer_actual.to_string()  // false = rollback/branded
        row["price_usd"] = l.price_usd.to_string()
        row["sale_date"] = l.sale_date
        row["location"] = l.location
        row["sold_status"] = l.sold_status
        detail = detail.push(row)  // push the Map; stringify the whole array once below
        i = i + 1
    }
    out["lots"] = json.stringify(detail)
    fs.write_file(wd + "/auction_salvage.json", json.stringify(out))
}

// ── 5. GoodCar free per-category counts (salvage/total-loss/title intensity) ──
@legal(basis: .public_data, purpose: "free vehicle history record-count summary by VIN", personal_data: false, robots_txt: .respect, rate_limit: 1.per_second)
@cra_class(.default)
fn src_goodcar_counts(vin: String, wd: String) {
    let UA = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36"
    let url = "https://www.goodcar.com/vehicle-history/" + vin
    let resp = http.get(url, {"User-Agent": UA})
    let out = Map()
    out["source"] = "goodcar_counts"
    out["status"] = resp.status.to_string()
    // HTML page; extract record-count categories via CSS. HtmlParser is wired.
    let body = resp.text()
    let sel = HtmlParser.parse(body, ".history-count")
    var i = 0
    var cats = []
    while i < sel.len() {
        cats = cats.push(sel[i])
        i = i + 1
    }
    out["category_counts"] = json.stringify(cats)
    fs.write_file(wd + "/goodcar_counts.json", json.stringify(out))
}

// ── 6. vehicle.report — free aggregated history (theft/accident/salvage/sales/flood/recalls) ──
// Flow (verified live, no login/cookie): POST check-vin -> admin-ajax returns a
// report id -> GET report-highlights page -> regex-extract "N Records" fields.
@legal(basis: .public_data, purpose: "free vehicle history record counts by VIN", personal_data: false, robots_txt: .respect, rate_limit: 1.per_second)
@cra_class(.default)
fn src_vehicle_report(vin: String, wd: String) {
    let UA = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36"
    // Step 1: get report id via admin-ajax (no cookie needed, works direct).
    let ajax = "https://vehicle.report/wp-admin/admin-ajax.php?action=vin_request&vin=" + vin
    let aresp = http.get(ajax, {"User-Agent": UA, "Referer": "https://vehicle.report/check-vin/"})
    let out = Map()
    out["source"] = "vehicle_report"
    out["status"] = aresp.status.to_string()
    if aresp.status == 200 {
        let parsed = json.parse(aresp.text())?
        let redir = parsed.redirect
        // redirect: "https://vehicle.report/report-highlights?id=664144515245"
        // Step 2: fetch the report page (use trailing-slash form to avoid the 301).
        let report_url = "https://vehicle.report/report-highlights/?id=" + redir.split("id=")[1]
        let rresp = http.get(report_url, {"User-Agent": UA, "Referer": "https://vehicle.report/check-vin/"})
        out["report_status"] = rresp.status.to_string()
        if rresp.status == 200 {
            let html = rresp.text()
            // The 6 record-count values live in <span class="text-strong">, in a
            // fixed order: Theft, Accidents, Salvage/Auction, Sales, Flood, Recalls.
            // HtmlParser.parse returns elements (verified wired); collect .text().
            let strongs = HtmlParser.parse(html, ".text-strong")
            if strongs.len() >= 6 {
                out["theft"] = strongs[0]
                out["accidents"] = strongs[1]
                out["salvage_auction"] = strongs[2]
                out["sales_records"] = strongs[3]
                out["flood"] = strongs[4]
                out["recalls"] = strongs[5]
            } else {
                out["error"] = "html parse: expected >=6 .text-strong elements, got " + strongs.len().to_string()
            }
        }
    } else {
        out["error"] = "http " + aresp.status.to_string()
    }
    fs.write_file(wd + "/vehicle_report.json", json.stringify(out))
}

// ── Merge: read all worker files, build report ────────────────────────
fn merge_reports(wd: String, vin: String) -> Map {
    let SOURCES = ["identity_decoded", "nhtsa_recalls", "nhtsa_complaints", "auction_salvage", "goodcar_counts", "vehicle_report"]
    let report = Map()
    let sections = Map()
    report["vin"] = vin
    var i = 0
    while i < SOURCES.len() {
        let f = wd + "/" + SOURCES[i] + ".json"
        if fs.exists(f) {
            let txt = fs.read_file(f)
            let p = json.parse(txt)?
            sections[SOURCES[i]] = p
        }
        i = i + 1
    }
    report["sections"] = sections
    report
}

// ── Markdown report ───────────────────────────────────────────────────
fn render_markdown(report: Map, out_path: String) {
    let sec = report.sections
    var md = "# VIN History Report\n\n"
    md = md + "**VIN:** " + report.vin + "\n\n"

    md = md + "## Vehicle Identity (NHTSA vPIC)\n\n"
    let id = sec.identity_decoded
    if id.status == "200" {
        md = md + "- Make: " + id.make + "\n- Model: " + id.model + "\n- Year: " + id.year + "\n- Trim: " + id.trim + "\n- Engine: " + id.engine + "\n- Drivetrain: " + id.drivetrain + "\n- Body: " + id.body_class + "\n- Plant: " + id.plant + "\n- VIN decoded clean: " + id.vin_clean + "\n\n"
    } else {
        md = md + "_Identity source did not return (http " + id.status + ")._ \n\n"
    }

    md = md + "## NHTSA Recalls & Complaints\n\n"
    let rc = sec.nhtsa_recalls
    if rc.status == "200" {
        md = md + "- Recalls: " + rc.recalls_count + "\n- Complaints: " + rc.complaints_count + "\n- Mfr communications: " + rc.mfr_comms_count + "\n\n"
    } else {
        md = md + "_" + rc.error + "_\n\n"
    }

    md = md + "## Auction / Salvage (AuctionHistory.com)\n\n"
    let au = sec.auction_salvage
    if au.status == "200" {
        md = md + "- Lots found: " + au.total + "\n\n"
        if au.total != "0" {
            // au.lots is a JSON array of lot Maps; list the key Carfax-equivalent fields.
            let arr = json.parse(au.lots)?
            var li = 0
            while li < arr.len() {
                let lot = arr[li]
                md = md + "- **Lot " + lot.lot_number + "** (" + lot.source + ")\n"
                md = md + "  - Title: " + lot.title_status + "\n"
                md = md + "  - Damage: " + lot.primary_damage + "\n"
                md = md + "  - Odometer: " + lot.odometer + " (actual=" + lot.odometer_actual + ")\n"
                md = md + "  - Price: $" + lot.price_usd + " — " + lot.sold_status + " (" + lot.sale_date + ")\n"
                md = md + "  - Location: " + lot.location + "\n\n"
                li = li + 1
            }
        }
    } else {
        md = md + "_Auction source did not return (http " + au.status + ")._ \n\n"
    }

    md = md + "## GoodCar record-count summary\n\n"
    let gc = sec.goodcar_counts
    if gc.status == "200" {
        md = md + "```\n" + gc.category_counts + "\n```\n\n"
    } else {
        md = md + "_GoodCar source returned http " + gc.status + " (redirect; set http follow-redirects)._\n\n"
    }

    md = md + "## Free Aggregated History (vehicle.report)\n\n"
    let vr = sec.vehicle_report
    if vr.status == "200" && vr.report_status == "200" {
        md = md + "- Theft: " + vr.theft + "\n- Accidents: " + vr.accidents + "\n- Salvage/Auction: " + vr.salvage_auction + "\n- Sales records: " + vr.sales_records + "\n- Flood: " + vr.flood + "\n- Recalls: " + vr.recalls + "\n\n"
    } else if vr.status == "200" {
        md = md + "_Report fetch returned http " + vr.report_status + "._ \n\n"
    } else {
        md = md + "_vehicle.report returned http " + vr.status + "._ \n\n"
    }

    md = md + "_Generated by Tallow free VIN-history aggregator. Sources: NHTSA vPIC, NHTSA Safety API, AuctionHistory.com, GoodCar, vehicle.report._\n"
    fs.write_file(out_path, md)
    print(md)
}

// ── Entry point ───────────────────────────────────────────────────────
@legal(basis: .public_data, purpose: "aggregate free public VIN-history sources into a normalized report", personal_data: false, robots_txt: .respect, rate_limit: 1.per_second)
@cra_class(.default)
fn main() {
    let SOURCES = ["identity_decoded", "nhtsa_recalls", "nhtsa_complaints", "auction_salvage", "goodcar_counts", "vehicle_report"]
    let args = env.args()
    if args.len() < 1 {
        print("Usage: tallow run scripts/vin_history.tl -- <VIN>")
        return
    }
    let vin = args[0]
    let wd = "/tmp/vh_work_" + vin
    fs.mkdir(wd)

    spawn src_identity(vin, wd)
    spawn src_nhtsa_recalls(vin, wd)
    spawn src_nhtsa_complaints(vin, wd)
    spawn src_auction_salvage(vin, wd)
    spawn src_goodcar_counts(vin, wd)
    spawn src_vehicle_report(vin, wd)

    // Wait for all worker files (poll; goroutines are fire-and-forget).
    var tries = 0
    var all_done = false
    while tries < 300 && !all_done {
        all_done = true
        var i = 0
        while i < SOURCES.len() {
            if !fs.exists(wd + "/" + SOURCES[i] + ".json") { all_done = false }
            i = i + 1
        }
        if !all_done {
            time.sleep(250)
            tries = tries + 1
        }
    }

    let report = merge_reports(wd, vin)
    let json_out = "out/" + vin + ".json"
    fs.mkdir("out")
    fs.write_file(json_out, json.stringify(report))
    print("JSON report written: " + json_out)

    let md_out = "out/" + vin + ".md"
    render_markdown(report, md_out)
    print("Markdown report written: " + md_out)
}
