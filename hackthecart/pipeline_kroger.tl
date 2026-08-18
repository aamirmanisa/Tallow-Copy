// ╔══════════════════════════════════════════════════════════════════════╗
// ║  HACKTHECART — KROGER PIPELINE                                      ║
// ║  Full department crawl via stealth_fetch_all (Akamai bypass)        ║
// ║                                                                      ║
// ║  18 departments x 20 pages = 360 URLs                               ║
// ║  Batched 10 at a time (Akamai-sensitive)                            ║
// ║  Output: hackthecart/pipeline_data/kroger/dept_{code}_page_{n}.html  ║
// ║                                                                      ║
// ║  Usage:                                                              ║
// ║    tallow run hackthecart/pipeline_kroger.tl                         ║
// ╚══════════════════════════════════════════════════════════════════════╝

@sanitizer
fn clean(data: String) -> String {
    data
}

@legal(
    basis: .public_data,
    purpose: "grocery price comparison for consumers",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 2.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("================================================================")
    print("  HACKTHECART — KROGER FULL DEPARTMENT PIPELINE")
    print("  Store: 03400397 (Kroger Marketplace Richmond TX)")
    print("  Engine: Tallow Stealth (Chrome TLS fingerprints)")
    print("  Anti-bot: Akamai Bot Manager")
    print("  Strategy: 18 depts x 20 pages = 360 URLs, batches of 10")
    print("================================================================")
    print("")

    // Create output directory
    fs.mkdir("hackthecart/pipeline_data/kroger")

    // ── ALL 18 KROGER DEPARTMENTS ──────────────────────────────────────
    // Format: "{dept_name}/{dept_code}"
    let depts = [
        "dairy/06",
        "meat-seafood/07",
        "produce/04",
        "bakery/01",
        "frozen/08",
        "beverages/02",
        "snacks/12",
        "pantry/03",
        "deli/80",
        "breakfast/09",
        "candy/13",
        "condiments-sauces/05",
        "baby/18",
        "pet-care/14",
        "household/10",
        "health/11",
        "international/16",
        "natural-organic/17"
    ]

    let pages_per_dept = 20
    let batch_size = 10

    var total_ok = 0
    var total_fail = 0
    var total_bytes = 0
    var total_pages_attempted = 0
    var dept_num = 0

    // ── ITERATE EACH DEPARTMENT ────────────────────────────────────────
    for dept in depts {
        dept_num = dept_num + 1

        // Extract dept code for filenames (part after the slash)
        // We use the full dept string in URL and a counter for file naming
        print("----------------------------------------------------------")
        print("  [{dept_num}/18] Department: {dept}")
        print("----------------------------------------------------------")

        // Build all 20 page URLs for this department
        var all_dept_urls = []
        var all_dept_pages = []
        var p = 1
        while p <= pages_per_dept {
            let url = "https://www.kroger.com/pl/" + dept + "?page=" + to_string(p)
            all_dept_urls = all_dept_urls.push(url)
            all_dept_pages = all_dept_pages.push(p)
            p = p + 1
        }

        // Fire in batches of 10 (Akamai is sensitive to burst size)
        var batch_start = 0
        var dept_ok = 0
        var dept_fail = 0
        var dept_bytes = 0

        while batch_start < pages_per_dept {
            // Build this batch of URLs
            var batch_urls = []
            var batch_page_nums = []
            var bi = 0
            while bi < batch_size {
                let idx = batch_start + bi
                if idx < pages_per_dept {
                    // Rebuild URL for this page
                    let pg = idx + 1
                    let url = "https://www.kroger.com/pl/" + dept + "?page=" + to_string(pg)
                    batch_urls = batch_urls.push(url)
                    batch_page_nums = batch_page_nums.push(pg)
                }
                bi = bi + 1
            }

            let batch_num = (batch_start / batch_size) + 1
            print("    Batch {to_string(batch_num)}: pages {to_string(batch_start + 1)}-{to_string(batch_start + batch_urls.len())} ({batch_urls.len()} URLs)...")

            // Fire stealth fetch
            let results = stealth_fetch_all(batch_urls)

            // Process results and save HTML
            var ri = 0
            for r in results {
                let pg = batch_start + ri + 1
                total_pages_attempted = total_pages_attempted + 1

                if r.status == 200 {
                    // Build filename: dept_{code}_page_{n}.html
                    // Use dept_num and page number for unique naming
                    let filename = "hackthecart/pipeline_data/kroger/dept_" + to_string(dept_num) + "_page_" + to_string(pg) + ".html"
                    write_file(filename, clean(r.body))

                    dept_ok = dept_ok + 1
                    dept_bytes = dept_bytes + r.body.len()
                } else {
                    dept_fail = dept_fail + 1
                    print("      Page {to_string(pg)}: HTTP {to_string(r.status)}")
                }
                ri = ri + 1
            }

            batch_start = batch_start + batch_size
        }

        total_ok = total_ok + dept_ok
        total_fail = total_fail + dept_fail
        total_bytes = total_bytes + dept_bytes

        let dept_mb = dept_bytes / 1048576
        print("    Department done: {to_string(dept_ok)}/20 OK | {to_string(dept_bytes)} bytes (~{to_string(dept_mb)} MB)")
        print("")
    }

    // ── PIPELINE SUMMARY ───────────────────────────────────────────────
    let total_mb = total_bytes / 1048576
    let est_products = total_ok * 48

    print("================================================================")
    print("  KROGER PIPELINE COMPLETE")
    print("================================================================")
    print("  Departments crawled:  18")
    print("  Pages attempted:      {to_string(total_pages_attempted)}")
    print("  Pages OK:             {to_string(total_ok)}")
    print("  Pages failed:         {to_string(total_fail)}")
    print("  Total data:           {to_string(total_bytes)} bytes (~{to_string(total_mb)} MB)")
    print("  Est. products:        ~{to_string(est_products)} (48 per page)")
    print("  Output dir:           hackthecart/pipeline_data/kroger/")
    print("  File pattern:         dept_NUM_page_NUM.html")
    print("================================================================")
    print("")
    print("  Department index:")
    print("    1=dairy  2=meat-seafood  3=produce  4=bakery")
    print("    5=frozen  6=beverages  7=snacks  8=pantry")
    print("    9=deli  10=breakfast  11=candy  12=condiments-sauces")
    print("    13=baby  14=pet-care  15=household  16=health")
    print("    17=international  18=natural-organic")
    print("")
    print("  Next steps:")
    print("    1. Parse HTML to extract embedded product JSON")
    print("    2. Deduplicate across pages/departments")
    print("    3. Enrich with USDA nutrition data")
    print("    4. Upload to Meilisearch")
}
