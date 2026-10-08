// ============================================================================
// GasBuddy Turbo Max Parallel JSON Scraper (Headless)
// ============================================================================
// Purpose:
//   Pull full GasBuddy GraphQL JSON payloads headlessly for target ZIP codes
//   using max-parallel batching, then fan out to per-station detail queries.
//
// Targets:
//   77406, 77471, 77479
//
// Outputs:
//   gasbuddy_turbo_parallel_<ts>_full.json
//   gasbuddy_turbo_parallel_<ts>_locations.jsonl
//   gasbuddy_turbo_parallel_<ts>_stations.jsonl
//   gasbuddy_turbo_parallel_<ts>_location_status.csv
//   gasbuddy_turbo_parallel_<ts>_station_status.csv
//   gasbuddy_turbo_parallel_<ts>_summary.txt
//
// Note:
//   gbcsrf is set to "1.fake" because GasBuddy's GraphQL endpoint currently
//   accepts any non-empty token value for this header.
// ============================================================================

@legal(basis: .public_data, purpose: "collect public GasBuddy station pricing JSON by ZIP")
fn build_location_url(zip: String, location_query_enc: String, zip_vars_template: String) -> String {
    let vars = zip_vars_template.replace("__ZIP__", zip)
    "https://www.gasbuddy.com/graphql?operationName=LocationBySearchTerm&query=" + location_query_enc + "&variables=" + vars
}

fn build_station_url(station_id: String, station_query_enc: String, id_vars_template: String) -> String {
    let vars = id_vars_template.replace("__ID__", station_id)
    "https://www.gasbuddy.com/graphql?operationName=GetStation&query=" + station_query_enc + "&variables=" + vars
}

fn extract_station_ids(raw_json: String) -> []String {
    // Pull station IDs directly from location payload text.
    var ids = ["__init__"]
    let chunks = raw_json.split("\"id\":\"")
    var i = 1
    while i < chunks.len {
        let candidate = chunks[i].split("\"")[0].trim()
        if candidate.len > 0 && !ids.contains(candidate) {
            ids = ids.push(candidate)
        }
        i = i + 1
    }
    ids.slice(1, ids.len)
}

fn main() {
    print("=== GasBuddy Turbo Max Parallel JSON (Headless) ===")

    let zip_codes = ["77406", "77471", "77479"]
    let ts = time.now().to_string().replace(":", "-")
    let prefix = "gasbuddy_turbo_parallel_" + ts

    let location_query_enc = "query%20LocationBySearchTerm%28%24brandId%3A%20Int%2C%20%24cursor%3A%20String%2C%20%24fuel%3A%20Int%2C%20%24lat%3A%20Float%2C%20%24lng%3A%20Float%2C%20%24maxAge%3A%20Int%2C%20%24search%3A%20String%29%20%7B%20locationBySearchTerm%28lat%3A%20%24lat%2C%20lng%3A%20%24lng%2C%20search%3A%20%24search%29%20%7B%20stations%28brandId%3A%20%24brandId%20cursor%3A%20%24cursor%20fuel%3A%20%24fuel%20lat%3A%20%24lat%20lng%3A%20%24lng%20maxAge%3A%20%24maxAge%29%20%7B%20count%20results%20%7B%20address%20%7B%20line1%20%7D%20prices%20%7B%20cash%20%7B%20nickname%20postedTime%20price%20%7D%20credit%20%7B%20nickname%20postedTime%20price%20%7D%20fuelProduct%20longName%20%7D%20priceUnit%20currency%20id%20latitude%20longitude%20%7D%20%7D%20trends%20%7B%20areaName%20country%20today%20todayLow%20trend%20%7D%20%7D%20%7D"
    let station_query_enc = "query%20GetStation%28%24id%3A%20ID%21%29%20%7B%20station%28id%3A%20%24id%29%20%7B%20brands%20%7B%20imageUrl%20%7D%20prices%20%7B%20cash%20%7B%20nickname%20postedTime%20price%20%7D%20credit%20%7B%20nickname%20postedTime%20price%20%7D%20fuelProduct%20longName%20%7D%20priceUnit%20currency%20id%20latitude%20longitude%20%7D%20%7D"
    let zip_vars_template = "%7B%22search%22%3A%22__ZIP__%22%2C%22fuel%22%3A1%2C%22maxAge%22%3A0%7D"
    let id_vars_template = "%7B%22id%22%3A%22__ID__%22%7D"

    let gbcsrf = "1.fake"
    let headers = {
        "Content-Type": "application/json",
        "apollo-require-preflight": "true",
        "gbcsrf": gbcsrf,
        "Origin": "https://www.gasbuddy.com",
        "Referer": "https://www.gasbuddy.com/home",
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
        "Sec-Fetch-Dest": "",
        "Sec-Fetch-Mode": "cors",
        "Sec-Fetch-Site": "same-origin",
        "Priority": "u=0"
    }

    print("[1/4] Building location query URLs...")
    var location_urls = ["__init__"]
    for zip in zip_codes {
        location_urls = location_urls.push(build_location_url(zip, location_query_enc, zip_vars_template))
    }
    location_urls = location_urls.slice(1, location_urls.len)

    print("[2/4] Running location batch (concurrency=200)...")
    let location_responses = http.batch(location_urls, 200, headers)

    var location_payloads = ["__init__"]
    var location_jsonl = ["__init__"]
    var location_errors = ["__init__"]
    var location_status_rows = ["zip,status,body_len,station_ids_found"]
    var station_ids = ["__init__"]
    var location_ok = 0
    var location_fail = 0

    var i = 0
    while i < location_responses.len {
        let response = location_responses[i]
        let zip = zip_codes[i]

        if response.status == 200 {
            location_ok = location_ok + 1
        } else {
            location_fail = location_fail + 1
        }

        let parsed = response.body.parse_json()
        var ids_found = 0

        if parsed.is_err() {
            location_errors = location_errors.push({
                "zip": zip,
                "status": response.status,
                "error": "non_json_response",
                "body_sample": response.body.slice(0, 220)
            })
        } else {
            let payload = parsed.unwrap()
            location_payloads = location_payloads.push(payload)
            location_jsonl = location_jsonl.push(response.body)

            let extracted = extract_station_ids(response.body)
            ids_found = extracted.len
            for sid in extracted {
                if !station_ids.contains(sid) {
                    station_ids = station_ids.push(sid)
                }
            }
        }

        location_status_rows = location_status_rows.push(
            zip + "," + response.status.to_string() + "," + response.body.len().to_string() + "," + ids_found.to_string()
        )

        i = i + 1
    }

    location_payloads = location_payloads.slice(1, location_payloads.len)
    location_jsonl = location_jsonl.slice(1, location_jsonl.len)
    location_errors = location_errors.slice(1, location_errors.len)
    station_ids = station_ids.slice(1, station_ids.len)

    print("[3/4] Fanout station detail queries...")
    print("      unique station ids: " + station_ids.len.to_string())

    var station_urls = ["__init__"]
    for sid in station_ids {
        station_urls = station_urls.push(build_station_url(sid, station_query_enc, id_vars_template))
    }
    station_urls = station_urls.slice(1, station_urls.len)

    let station_responses = if station_urls.len > 0 {
        http.batch(station_urls, 200, headers)
    } else {
        []
    }

    var station_payloads = ["__init__"]
    var station_jsonl = ["__init__"]
    var station_errors = ["__init__"]
    var station_status_rows = ["station_id,status,body_len"]
    var station_ok = 0
    var station_fail = 0

    var j = 0
    while j < station_responses.len {
        let response = station_responses[j]
        let sid = station_ids[j]

        if response.status == 200 {
            station_ok = station_ok + 1
        } else {
            station_fail = station_fail + 1
        }

        let parsed = response.body.parse_json()
        if parsed.is_err() {
            station_errors = station_errors.push({
                "station_id": sid,
                "status": response.status,
                "error": "non_json_response",
                "body_sample": response.body.slice(0, 220)
            })
        } else {
            station_payloads = station_payloads.push(parsed.unwrap())
            station_jsonl = station_jsonl.push(response.body)
        }

        station_status_rows = station_status_rows.push(
            sid + "," + response.status.to_string() + "," + response.body.len().to_string()
        )

        j = j + 1
    }

    station_payloads = station_payloads.slice(1, station_payloads.len)
    station_jsonl = station_jsonl.slice(1, station_jsonl.len)
    station_errors = station_errors.slice(1, station_errors.len)

    print("[4/4] Writing artifacts...")
    write_file(prefix + "_locations.jsonl", location_jsonl.join("\n"))
    write_file(prefix + "_stations.jsonl", station_jsonl.join("\n"))
    write_file(prefix + "_location_status.csv", location_status_rows.join("\n"))
    write_file(prefix + "_station_status.csv", station_status_rows.join("\n"))

    let full = {
        "captured_at": ts,
        "zip_codes": zip_codes,
        "gbcsrf_used": gbcsrf,
        "location_payloads": location_payloads,
        "station_payloads": station_payloads,
        "location_errors": location_errors,
        "station_errors": station_errors
    }
    write_file(prefix + "_full.json", json.stringify(full))

    var summary = ["__init__"]
    summary = summary.push("zip_codes=" + zip_codes.join("|"))
    summary = summary.push("gbcsrf_used=" + gbcsrf)
    summary = summary.push("location_requests=" + location_responses.len.to_string())
    summary = summary.push("location_ok=" + location_ok.to_string())
    summary = summary.push("location_fail=" + location_fail.to_string())
    summary = summary.push("unique_station_ids=" + station_ids.len.to_string())
    summary = summary.push("station_requests=" + station_responses.len.to_string())
    summary = summary.push("station_ok=" + station_ok.to_string())
    summary = summary.push("station_fail=" + station_fail.to_string())
    summary = summary.slice(1, summary.len)
    write_file(prefix + "_summary.txt", summary.join("\n"))

    print("")
    print("=== DONE ===")
    print("Full JSON:        " + prefix + "_full.json")
    print("Locations JSONL:  " + prefix + "_locations.jsonl")
    print("Stations JSONL:   " + prefix + "_stations.jsonl")
    print("Summary:          " + prefix + "_summary.txt")
}
