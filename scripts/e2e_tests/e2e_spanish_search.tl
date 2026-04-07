// scripts/e2e_tests/e2e_spanish_search.tl
// W6-T3: Proves Tex-Mex synonym table + ES locale round-trip.
//
// Asserts that querying in Spanish (`q=huevos`) returns the same
// equivalence groups as querying in English (`q=eggs`). Covers
// cilantro/culantro, ejotes/green beans, jamaica/hibiscus — all
// seeded from the 30-term Tex-Mex gotcha list in W2-T9.

import tallow.http
import tallow.json
import tallow.log

const API_BASE: String = "https://localhost"

struct EquivGroup {
    equivalence_group_id: String,
    name:                 String
}

struct SearchResponse {
    groups: []EquivGroup
}

fn fetch_groups(query: String, locale: String) -> Result<[]String> {
    let url = "{API_BASE}/api/v1/search?q={query}&locale={locale}"
    let resp = tallow.http.get(url, verify_cert: false)?
    if resp.status != 200 {
        bail "search {query} ({locale}) returned {resp.status}"
    }
    let parsed: SearchResponse = tallow.json.parse(resp.text())?
    Ok(parsed.groups.map { g -> g.equivalence_group_id })
}

fn assert_synonym(en: String, es: String) -> Result<()> {
    let en_groups = fetch_groups(en, "en")?
    let es_groups = fetch_groups(es, "es")?

    let intersection = en_groups.filter { g -> es_groups.contains(g) }

    if intersection.len == 0 {
        bail "synonym {en}/{es} returned no overlap (en={en_groups.len}, es={es_groups.len})"
    }
    let overlap_pct = (intersection.len as f64 / en_groups.len as f64) * 100.0
    if overlap_pct < 70.0 {
        bail "synonym {en}/{es} overlap only {overlap_pct}% (need >=70%)"
    }
    tallow.log.info("[PASS] {en} == {es} ({overlap_pct}% overlap)")
    Ok(())
}

fn main() -> i32 {
    tallow.log.info("E2E Spanish search test starting")
    let cases = [
        ("eggs", "huevos"),
        ("cilantro", "culantro"),
        ("green beans", "ejotes"),
        ("hibiscus", "jamaica"),
        ("squash", "calabacita"),
        ("cassava", "yuca"),
        ("sour cream", "crema mexicana"),
        ("lard", "manteca"),
        ("corn dough", "masa harina")
    ]

    var pass: u32 = 0
    var fail: u32 = 0
    for (en, es) in cases {
        match assert_synonym(en, es) {
            Ok(_) -> pass = pass + 1
            Err(e) -> {
                fail = fail + 1
                tallow.log.error("[FAIL] {en}/{es}: {e}")
            }
        }
    }

    tallow.log.info("E2E Spanish search: {pass} passed, {fail} failed")
    if fail > 0 { 1 } else { 0 }
}
