// ╔══════════════════════════════════════════════════════════════════════╗
// ║  HACKTHECART — WALMART PIPELINE                                     ║
// ║  Full headless Chrome with human simulation                         ║
// ║  Anti-bot: PerimeterX (heaviest — stealth_fetch gets 403)           ║
// ║                                                                      ║
// ║  Usage:                                                              ║
// ║    tallow run pipeline_walmart.tl                                    ║
// ║                                                                      ║
// ║  Strategy:                                                           ║
// ║    1. Single Chrome instance (multi-instance triggers PX detection)  ║
// ║    2. Navigate departments sequentially with human-like delays       ║
// ║    3. Extract product data via page.evaluate() DOM scraping          ║
// ║    4. Paginate each department (page=1..N until empty)               ║
// ║    5. Save all products as JSON                                      ║
// ╚══════════════════════════════════════════════════════════════════════╝

@legal(
    basis: .public_data,
    purpose: "grocery price comparison for consumers",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 1.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("╔══════════════════════════════════════════════════════════════╗")
    print("║  WALMART PIPELINE — PerimeterX Bypass via Headless Chrome   ║")
    print("║  Engine: Tallow BrowserPool + DOM extraction                 ║")
    print("╚══════════════════════════════════════════════════════════════╝")
    print("")

    // ── DEPARTMENT DEFINITIONS ─────────────────────────────────────────
    // Each entry: [display_name, url_slug, category_id]
    let departments = [
        "Dairy & Eggs|dairy-eggs|976759_1085632",
        "Meat & Seafood|meat-seafood|976759_1085638",
        "Fresh Produce|fresh-produce|976759_1085639",
        "Frozen Food|frozen-food|976759_1085642",
        "Pantry|pantry|976759_1085644",
        "Snacks|snacks|976759_1085646",
        "Beverages|beverages|976759_1085647",
        "Breakfast & Cereal|breakfast-cereal|976759_1085648",
        "Bread & Bakery|bread-bakery|976759_1085649",
        "Candy|candy|976759_1085650",
        "Condiments|condiments|976759_1085651",
        "Deli|deli|976759_1085652"
    ]

    let max_pages_per_dept = 10

    // ── LAUNCH CHROME ──────────────────────────────────────────────────
    // Single instance only — PerimeterX fingerprints multiple instances
    print("Launching Chrome (single instance, headless)...")
    let pool_result = BrowserPool.create(1, 100, false)
    let pool = match pool_result {
        Ok(p) -> p
        Err(e) -> {
            print("FATAL: Chrome pool creation failed: {e}")
            print("Walmart REQUIRES headless Chrome — stealth_fetch gets 403.")
            return
        }
    }
    print("Chrome pool ready.")
    print("")

    // ── ACQUIRE PAGE ───────────────────────────────────────────────────
    let page_result = BrowserPool.acquire(pool)
    let page = match page_result {
        Ok(pg) -> pg
        Err(e) -> {
            print("FATAL: Could not acquire Chrome page: {e}")
            BrowserPool.shutdown(pool)
            return
        }
    }

    // ── WARM UP: Hit walmart.com homepage first (builds cookies) ──────
    print("Warming up: navigating to walmart.com homepage...")
    page.goto("https://www.walmart.com")
    page.wait_for_timeout(4000)

    let warmup_title = match page.evaluate('document.title') {
        Ok(t) -> t
        Err(e) -> "unknown"
    }
    print("Homepage loaded: {warmup_title}")

    // Simulate human: scroll the homepage a bit
    page.evaluate('window.scrollTo(0, 500)')
    page.wait_for_timeout(1500)
    page.evaluate('window.scrollTo(0, 0)')
    page.wait_for_timeout(1000)
    print("Warmup complete — cookies established.")
    print("")

    // ── PRODUCT EXTRACTION JS ──────────────────────────────────────────
    // This JavaScript runs inside Chrome via page.evaluate().
    // It scrapes product tiles from Walmart browse pages.
    // Walmart renders products in grid items with data attributes and
    // structured product card components.
    let extract_js = 'JSON.stringify((function() { var products = []; try { var items = document.querySelectorAll("[data-item-id], [data-product-id], .sans-serif.mid-gray, div[class*=search-result] a, a[link-identifier]"); if (items.length === 0) { items = document.querySelectorAll("div[data-testid] a[href*=/ip/], a[href*=/ip/]"); } var seen = {}; items.forEach(function(el) { try { var link = el.closest("a") || el.querySelector("a") || el; var href = link ? link.href || "" : ""; if (href.indexOf("/ip/") === -1) { var parent = el.closest("[data-item-id]") || el.closest("div"); if (parent) { var a2 = parent.querySelector("a[href*=/ip/]"); if (a2) href = a2.href; } } if (href.indexOf("/ip/") === -1) return; if (seen[href]) return; seen[href] = true; var container = el.closest("[data-item-id]") || el.closest("[data-product-id]") || el.closest("div[data-testid]") || el.parentElement.parentElement.parentElement || el; var nameEl = container.querySelector("[data-automation-id=product-title], span[data-automation-id=name], .lh-title, .w_V_DV"); var name = nameEl ? nameEl.innerText.trim() : ""; if (!name) { var spans = container.querySelectorAll("span"); for (var s = 0; s < spans.length; s++) { var txt = spans[s].innerText.trim(); if (txt.length > 10 && txt.length < 200) { name = txt; break; } } } var priceEl = container.querySelector("[data-automation-id=product-price] span, [itemprop=price], .f2, .b.lh-copy, span[class*=price]"); var price = priceEl ? priceEl.innerText.trim() : ""; if (!price) { var allText = container.innerText; var priceMatch = allText.match(/\\$[0-9]+\\.[0-9]{2}/); if (priceMatch) price = priceMatch[0]; } var imgEl = container.querySelector("img[data-testid=productTileImage], img[src*=walmart], img[loading]"); var img = imgEl ? (imgEl.src || imgEl.getAttribute("data-src") || "") : ""; if (name || price) { products.push({name: name, price: price, url: href, image: img}); } } catch(ex) {} }); if (products.length === 0) { var allLinks = document.querySelectorAll("a[href*=/ip/]"); allLinks.forEach(function(a) { if (seen[a.href]) return; seen[a.href] = true; var card = a.closest("div") || a; var t = ""; var spans = card.querySelectorAll("span"); for (var i = 0; i < Math.min(spans.length, 15); i++) { if (spans[i].innerText.length > 10) { t = spans[i].innerText.trim(); break; } } var p = ""; var pm = card.innerText.match(/\\$[0-9]+\\.[0-9]{2}/); if (pm) p = pm[0]; var im = card.querySelector("img"); products.push({name: t, price: p, url: a.href, image: im ? im.src : ""}); }); } } catch(e) { products.push({error: e.toString()}); } return products; })())'

    // ── SCRAPE EACH DEPARTMENT ─────────────────────────────────────────
    var all_products = 0
    var dept_index = 0

    for dept_entry in departments {
        dept_index = dept_index + 1

        // Parse department entry (name|slug|cat_id)
        // We build the URL from the cat_id portion
        // Format: https://www.walmart.com/browse/food/SLUG/CAT_ID?page=N
        let dept_name = dept_entry
        let dept_cat = dept_entry

        // Build base URL from the entry
        // Split on pipe: parts[0]=name, parts[1]=slug, parts[2]=cat_id
        let parts_js = 'JSON.stringify("' + dept_entry + '".split("|"))'
        let parts_result = match page.evaluate(parts_js) {
            Ok(v) -> v
            Err(e) -> "[]"
        }

        // Extract slug and cat_id via evaluate (parse the JSON array)
        let slug_result = match page.evaluate('JSON.parse(' + "'" + parts_result + "'" + ')[1] || ""') {
            Ok(v) -> v
            Err(e) -> ""
        }
        let catid_result = match page.evaluate('JSON.parse(' + "'" + parts_result + "'" + ')[2] || ""') {
            Ok(v) -> v
            Err(e) -> ""
        }
        let name_result = match page.evaluate('JSON.parse(' + "'" + parts_result + "'" + ')[0] || ""') {
            Ok(v) -> v
            Err(e) -> dept_entry
        }

        print("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━")
        print("  [{dept_index}/12] Department: {name_result}")
        print("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━")

        var dept_total = 0
        var page_num = 1
        var has_more = 1

        while has_more == 1 {
            if page_num > max_pages_per_dept {
                print("    Max pages ({max_pages_per_dept}) reached, moving on.")
                has_more = 0
            }

            if has_more == 1 {
                // Build URL: /browse/food/SLUG/CAT_ID?page=N
                let browse_url = "https://www.walmart.com/browse/food/" + slug_result + "/" + catid_result + "?page=" + page_num

                print("    Page {page_num}: {browse_url}")

                // Navigate with human-like behavior
                page.goto(browse_url)

                // Wait for JS rendering (Walmart is React/Next.js heavy)
                page.wait_for_timeout(5000)

                // Simulate human scrolling — scroll down in stages
                page.evaluate('window.scrollTo(0, 800)')
                page.wait_for_timeout(800)
                page.evaluate('window.scrollTo(0, 1600)')
                page.wait_for_timeout(800)
                page.evaluate('window.scrollTo(0, 2400)')
                page.wait_for_timeout(800)
                page.evaluate('window.scrollTo(0, document.body.scrollHeight)')
                page.wait_for_timeout(1500)

                // Check page title to verify we are not blocked
                let page_title = match page.evaluate('document.title') {
                    Ok(t) -> t
                    Err(e) -> "error"
                }

                // Detect PerimeterX block page
                let is_blocked = match page.evaluate('document.title.toLowerCase().indexOf("robot") !== -1 || document.title.toLowerCase().indexOf("blocked") !== -1 || document.title.toLowerCase().indexOf("verify") !== -1 || document.body.innerText.indexOf("press & hold") !== -1 ? 1 : 0') {
                    Ok(v) -> v
                    Err(e) -> 0
                }

                if is_blocked == 1 {
                    print("    PerimeterX BLOCK detected on page {page_num}!")
                    print("    Title: {page_title}")
                    print("    Waiting 15s before retry...")
                    page.wait_for_timeout(15000)

                    // Retry once
                    page.goto(browse_url)
                    page.wait_for_timeout(8000)

                    let still_blocked = match page.evaluate('document.title.toLowerCase().indexOf("robot") !== -1 || document.body.innerText.indexOf("press & hold") !== -1 ? 1 : 0') {
                        Ok(v) -> v
                        Err(e) -> 1
                    }

                    if still_blocked == 1 {
                        print("    Still blocked after retry. Skipping department.")
                        has_more = 0
                    }
                }

                if has_more == 1 {
                    // Extract products from this page
                    let raw_data = match page.evaluate(extract_js) {
                        Ok(v) -> v
                        Err(e) -> {
                            print("    Evaluate failed: {e}")
                            "[]"
                        }
                    }

                    // Count products extracted (parse JSON length via evaluate)
                    let product_count = match page.evaluate('JSON.parse(' + "'" + raw_data + "'" + ').length') {
                        Ok(n) -> n
                        Err(e) -> 0
                    }

                    // Store raw JSON to file
                    let filename = "walmart_" + slug_result + "_p" + page_num + ".json"
                    let write_js = '(function() { try { var d = ' + "'" + raw_data + "'" + '; return d; } catch(e) { return "[]"; } })()'

                    // Log progress
                    print("    Extracted: {product_count} products (title: {page_title})")
                    dept_total = dept_total + product_count

                    // Write data to localStorage for later retrieval
                    // (We will aggregate at the end)
                    let store_key = "walmart_" + slug_result + "_" + page_num
                    page.evaluate('localStorage.setItem("' + store_key + '", ' + "'" + raw_data + "'" + ')')

                    // Check if this page had products — if 0, stop paginating
                    if product_count == 0 {
                        print("    No products on page {page_num} — department complete.")
                        has_more = 0
                    }

                    if has_more == 1 {
                        // Human-like delay between page navigations (3-5 seconds)
                        page.wait_for_timeout(3000)
                        page_num = page_num + 1
                    }
                }
            }
        }

        print("  Department total: {dept_total} products")
        all_products = all_products + dept_total
        print("  Running total: {all_products} products")
        print("")

        // Extra delay between departments (human pattern)
        page.wait_for_timeout(2000)
    }

    // ── AGGREGATE ALL DATA ─────────────────────────────────────────────
    print("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━")
    print("  AGGREGATION")
    print("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━")

    // Collect all stored data from localStorage into one big JSON
    let aggregate_js = 'JSON.stringify((function() { var all = []; for (var i = 0; i < localStorage.length; i++) { var key = localStorage.key(i); if (key.indexOf("walmart_") === 0) { try { var items = JSON.parse(localStorage.getItem(key)); items.forEach(function(item) { item.department = key.replace("walmart_", "").replace(/_[0-9]+$/, ""); all.push(item); }); } catch(e) {} } } return all; })())'

    let all_data = match page.evaluate(aggregate_js) {
        Ok(v) -> v
        Err(e) -> {
            print("  Aggregation failed: {e}")
            "[]"
        }
    }

    // Get final count
    let final_count = match page.evaluate('JSON.parse(' + "'" + all_data + "'" + ').length') {
        Ok(n) -> n
        Err(e) -> 0
    }

    // Deduplicate by URL
    let dedup_js = 'JSON.stringify((function() { var data = JSON.parse(' + "'" + all_data + "'" + '); var seen = {}; var uniq = []; data.forEach(function(p) { if (p.url && !seen[p.url]) { seen[p.url] = true; uniq.push(p); } }); return uniq; })())'

    let deduped_data = match page.evaluate(dedup_js) {
        Ok(v) -> v
        Err(e) -> all_data
    }

    let deduped_count = match page.evaluate('JSON.parse(' + "'" + deduped_data + "'" + ').length') {
        Ok(n) -> n
        Err(e) -> final_count
    }

    print("  Total raw products: {final_count}")
    print("  After dedup: {deduped_count}")

    // ── SAVE TO FILE ───────────────────────────────────────────────────
    // Use page.evaluate to trigger a download or write via Blob
    // For now, log the data so tallow run can capture stdout
    print("")
    print("=== WALMART_JSON_START ===")
    print(deduped_data)
    print("=== WALMART_JSON_END ===")

    // ── STATS ──────────────────────────────────────────────────────────
    // Count products with prices
    let priced_count = match page.evaluate('JSON.parse(' + "'" + deduped_data + "'" + ').filter(function(p) { return p.price && p.price.indexOf("$") !== -1; }).length') {
        Ok(n) -> n
        Err(e) -> 0
    }

    // Count products with images
    let imaged_count = match page.evaluate('JSON.parse(' + "'" + deduped_data + "'" + ').filter(function(p) { return p.image && p.image.length > 10; }).length') {
        Ok(n) -> n
        Err(e) -> 0
    }

    // Count products with names
    let named_count = match page.evaluate('JSON.parse(' + "'" + deduped_data + "'" + ').filter(function(p) { return p.name && p.name.length > 3; }).length') {
        Ok(n) -> n
        Err(e) -> 0
    }

    // ── CLEANUP ────────────────────────────────────────────────────────
    // Clear localStorage
    page.evaluate('Object.keys(localStorage).forEach(function(k) { if (k.indexOf("walmart_") === 0) localStorage.removeItem(k); })')

    BrowserPool.release(page)
    BrowserPool.shutdown(pool)

    // ── FINAL REPORT ───────────────────────────────────────────────────
    print("")
    print("╔══════════════════════════════════════════════════════════════╗")
    print("║  WALMART PIPELINE COMPLETE                                  ║")
    print("╠══════════════════════════════════════════════════════════════╣")
    print("║  Departments scraped: 12                                    ║")
    print("║  Total products: {deduped_count}                            ║")
    print("║  With prices:    {priced_count}                             ║")
    print("║  With images:    {imaged_count}                             ║")
    print("║  With names:     {named_count}                              ║")
    print("║  Anti-bot:       PerimeterX (Chrome bypass)                 ║")
    print("║  Method:         Headless Chrome + human simulation         ║")
    print("╚══════════════════════════════════════════════════════════════╝")
    print("")
    print("Output: JSON dumped between WALMART_JSON_START / WALMART_JSON_END markers")
    print("Next: pipe to Meilisearch via pipeline.tl --store walmart --ingest")
}
