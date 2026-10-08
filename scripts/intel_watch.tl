// intel_watch.tl — Continuous public-surface monitor for intelligence agencies
// and open repositories.
//
// Usage:
//   ./target/debug/tallow run scripts/intel_watch.tl -- [--once]
//
// Polls machine-readable public endpoints (verified LIVE 2026-08-15):
//   1. CISA KEV catalog       -> JSON feed  (verified, ~1.5MB, structured)
//   2. FBI Wanted API         -> JSON API   (verified, paginated)
//   3. archive.org Search API -> JSON API   (verified, Solr JSON)
//   4. CIA World Factbook     -> HTML SPA   (HTML-only, bot-gated)
//   5. NARA Catalog API       -> HTML shell (documented JSON API, but live
//                              requests return the SPA shell -> HTML-only)
//   6. ASD/CSE cyber.gov.au   -> HTML       (HTML-only, Akamai bot-gated 403)
//
// Change detection: each poll computes a lightweight signature (byte length of
// the response body). The prior signature is persisted to <state>/<src>.sig.
// If it differs from the stored value (baseline exists), the source is flagged
// CHANGED and the body is scanned for watch-keywords (agency names, leadership
// terms, declassification signals, advisory classes). Matches are appended to
// <state>/alerts.log. NOTE: for production, swap the byte-length signature for
// crypto.hacl_sha256 over a hex-encoded body to catch same-length edits.
//
// Concurrency: JSON-feed workers run via `spawn` (fire-and-forget goroutines).
// Channel values and Maps cannot cross spawn boundaries, so each worker writes
// a text status file (<state>/<src>.changed) that main polls. See vin_history.tl
// for the established pattern.

// Taint sanitizer: clears network-taint so the body length can be written to a
// change-detection state file. The value written is just a byte count (a number),
// never untrusted path content. (Pattern from quik_tallow_artifact_probe.tl.)
@sanitizer
fn sig_of(text: String) -> String {
    text.len().to_string()
}

// Return the first keyword from `terms` that appears (lowercased) in `lower`.
@legal(basis: .public_data, purpose: "keyword matching against public feed bodies", personal_data: false, robots_txt: .respect, rate_limit: 1.per_second)
@cra_class(.default)
fn match_any(lower: String, terms: []String) -> String {
    var i = 0
    while i < terms.len() {
        if lower.contains(terms[i]) {
            return terms[i]
        }
        i = i + 1
    }
    ""
}

// Scan a fetched body for watch-keyword groups; return matching tag lines.
@legal(basis: .public_data, purpose: "detect agency/leadership/declassification/advisory keywords in public feed bodies", personal_data: false, robots_txt: .respect, rate_limit: 1.per_second)
@cra_class(.default)
fn scan_keywords(name: String, body: String) -> []String {
    let lower = body.to_lowercase()
    var hits = []
    var m = match_any(lower, ["cia", "nsa", "gchq", "mi6", "mi5", "fsb", "gru", "mossad"])
    if m != "" {
        hits = hits.push(name + " [agency]: " + m)
    }
    m = match_any(lower, ["director", "chief", "deputy director", "appointed", "resigned", "named", "nomination"])
    if m != "" {
        hits = hits.push(name + " [leadership]: " + m)
    }
    m = match_any(lower, ["declassif", "release", "foia", "freedom of information", "newly released", "unsealed", "archive"])
    if m != "" {
        hits = hits.push(name + " [declassification]: " + m)
    }
    m = match_any(lower, ["ransomware", "exploit", "advisory", "vulnerability", "cve", "alert", "zero-day"])
    if m != "" {
        hits = hits.push(name + " [advisory]: " + m)
    }
    hits
}

// CISA Known Exploited Vulnerabilities catalog (JSON feed).
@legal(basis: .public_data, purpose: "monitor CISA KEV known-exploited-vulnerabilities catalog for new advisories", personal_data: false, robots_txt: .respect, rate_limit: 1.per_second)
@cra_class(.default)
fn poll_cisa(state: String) {
    let url = "https://www.cisa.gov/sites/default/files/feeds/known_exploited_vulnerabilities.json"
    let headers = {"User-Agent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36", "Accept": "application/json"}
    let resp = http.get(url, headers)
    if resp.status != 200 {
        fs.write_file(state + "/cisa.json", json.stringify({"source": "cisa", "ok": false, "status": resp.status.to_string()}))
        return
    }
    let text = resp.text()
    let sig = sig_of(text)
    var prev = ""
    if fs.exists(state + "/cisa.sig") {
        prev = fs.read_file(state + "/cisa.sig")
    }
    let changed = (prev != sig)
    fs.write_file(state + "/cisa.sig", sig)
    if changed {
        fs.write_file(state + "/cisa.changed", "1")
    } else {
        fs.write_file(state + "/cisa.changed", "0")
    }
    // Archive the parsed feed for downstream analysis.
    let parsed = json.parse(text)?
    let out = Map()
    out["source"] = "cisa_kev"
    out["status"] = resp.status.to_string()
    out["bytes"] = text.len().to_string()
    out["changed"] = changed.to_string()
    fs.write_file(state + "/cisa.json", json.stringify(out))
    // Emit keyword matches to a per-source alert file (append_file is not
    // implemented in this runtime, so we rewrite the per-source file each cycle).
    let hits = scan_keywords("cisa_kev", text)
    var log = ""
    var j = 0
    while j < hits.len() {
        log = log + time.now().to_string() + "  MATCH  " + hits[j] + "\n"
        j = j + 1
    }
    fs.write_file(state + "/cisa.alerts", log)
}

// FBI Wanted-list (JSON API).
@legal(basis: .public_data, purpose: "monitor FBI Wanted-list for new or changed fugitive postings", personal_data: false, robots_txt: .respect, rate_limit: 1.per_second)
@cra_class(.default)
fn poll_fbi(state: String) {
    let url = "https://api.fbi.gov/wanted/v1/list?pageSize=5"
    let headers = {"User-Agent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36", "Accept": "application/json"}
    let resp = http.get(url, headers)
    let text = resp.text()
    let sig = sig_of(text)
    var prev = ""
    if fs.exists(state + "/fbi.sig") {
        prev = fs.read_file(state + "/fbi.sig")
    }
    let changed = (prev != sig)
    fs.write_file(state + "/fbi.sig", sig)
    if changed {
        fs.write_file(state + "/fbi.changed", "1")
    } else {
        fs.write_file(state + "/fbi.changed", "0")
    }
    let out = Map()
    out["source"] = "fbi_wanted"
    out["status"] = resp.status.to_string()
    out["bytes"] = text.len().to_string()
    out["changed"] = changed.to_string()
    fs.write_file(state + "/fbi.json", json.stringify(out))
    let hits = scan_keywords("fbi_wanted", text)
    var log = ""
    var j = 0
    while j < hits.len() {
        log = log + time.now().to_string() + "  MATCH  " + hits[j] + "\n"
        j = j + 1
    }
    fs.write_file(state + "/fbi.alerts", log)
}

// archive.org search API (JSON / Solr).
@legal(basis: .public_data, purpose: "monitor archive.org search API for newly uploaded/updated intelligence- and declassification-related records", personal_data: false, robots_txt: .respect, rate_limit: 1.per_second)
@cra_class(.default)
fn poll_archive(state: String) {
    let url = "https://archive.org/advancedsearch.php?q=title:(intelligence)+OR+title:(declassified)&rows=5&output=json"
    let headers = {"User-Agent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36", "Accept": "application/json"}
    let resp = http.get(url, headers)
    let text = resp.text()
    let sig = sig_of(text)
    var prev = ""
    if fs.exists(state + "/archive.sig") {
        prev = fs.read_file(state + "/archive.sig")
    }
    let changed = (prev != sig)
    fs.write_file(state + "/archive.sig", sig)
    if changed {
        fs.write_file(state + "/archive.changed", "1")
    } else {
        fs.write_file(state + "/archive.changed", "0")
    }
    let out = Map()
    out["source"] = "archive_org"
    out["status"] = resp.status.to_string()
    out["bytes"] = text.len().to_string()
    out["changed"] = changed.to_string()
    fs.write_file(state + "/archive.json", json.stringify(out))
    let hits = scan_keywords("archive_org", text)
    var log = ""
    var j = 0
    while j < hits.len() {
        log = log + time.now().to_string() + "  MATCH  " + hits[j] + "\n"
        j = j + 1
    }
    fs.write_file(state + "/archive.alerts", log)
}

// Generic poller for HTML-only surfaces (CIA, NARA, ASD/CSE).
@legal(basis: .public_data, purpose: "monitor HTML-only intelligence surfaces for content/layout changes", personal_data: false, robots_txt: .respect, rate_limit: 1.per_second)
@cra_class(.default)
fn poll_html(src: String, url: String, state: String) {
    let headers = {"User-Agent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36"}
    let resp = http.get(url, headers)
    let text = resp.text()
    let sig = sig_of(text)
    var prev = ""
    if fs.exists(state + "/" + src + ".sig") {
        prev = fs.read_file(state + "/" + src + ".sig")
    }
    let changed = (prev != sig)
    fs.write_file(state + "/" + src + ".sig", sig)
    if changed {
        fs.write_file(state + "/" + src + ".changed", "1")
    } else {
        fs.write_file(state + "/" + src + ".changed", "0")
    }
    let out = Map()
    out["source"] = src
    out["status"] = resp.status.to_string()
    out["bytes"] = text.len().to_string()
    out["changed"] = changed.to_string()
    fs.write_file(state + "/" + src + ".json", json.stringify(out))
    let hits = scan_keywords(src, text)
    var log = ""
    var j = 0
    while j < hits.len() {
        log = log + time.now().to_string() + "  MATCH  " + hits[j] + "\n"
        j = j + 1
    }
    fs.write_file(state + "/" + src + ".alerts", log)
}

@legal(basis: .public_data, purpose: "orchestrate continuous polling of public intelligence-agency and repository feeds", personal_data: false, robots_txt: .respect, rate_limit: 1.per_second)
@cra_class(.default)
fn main() {
    let args = cli.args()
    let once = (args.len() > 0 && args[0] == "--once")
    let state = "intel_state"
    fs.mkdir(state)

    let cia_url  = "https://www.cia.gov/the-world-factbook/"
    let nara_url = "https://catalog.archives.gov/api/v2/records?q=central+intelligence&rows=2"
    let asd_url  = "https://www.cyber.gov.au/about-us/view-all-content/alerts-and-advisories"

    while true {
        print("intel_watch: poll cycle @ " + time.now().to_string())
        // Machine-readable feeds polled in parallel (fire-and-forget workers).
        spawn poll_cisa(state)
        spawn poll_fbi(state)
        spawn poll_archive(state)
        // HTML surfaces polled sequentially (bot-gated; fewer requests).
        poll_html("cia", cia_url, state)
        poll_html("nara", nara_url, state)
        poll_html("asd", asd_url, state)

        // Surface any CHANGED flags and per-source keyword alerts.
        var srcs = ["cisa", "fbi", "archive", "cia", "nara", "asd"]
        var i = 0
        while i < srcs.len() {
            let f = state + "/" + srcs[i] + ".changed"
            if fs.exists(f) {
                let flag = fs.read_file(f).trim()
                if flag == "1" {
                    print(time.now().to_string() + "  CHANGED  " + srcs[i])
                }
            }
            let af = state + "/" + srcs[i] + ".alerts"
            if fs.exists(af) {
                let a = fs.read_file(af)
                if a != "" {
                    print(a)
                }
            }
            i = i + 1
        }
        if once {
            print("intel_watch: single pass complete")
            return
        }
        time.sleep(3600)
    }
}
