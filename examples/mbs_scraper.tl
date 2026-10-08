// mbs_scraper.tl — Mind Body Spirit wholesale storefront scraper
//
// Phases:
//   1. Product catalog  — all 6 category pages, strain + potency + availability
//   2. COA library      — all lab-report URLs + batch-download bash script
//   3. Business intel   — about, faq, contact, terms as plain text
//   4. Pricing (auth)   — set MBS_EMAIL + MBS_PASSWORD to unlock per-box pricing
//
// Usage:
//   tallow run examples/mbs_scraper.tl
//   MBS_EMAIL=you@store.com MBS_PASSWORD=secret tallow run examples/mbs_scraper.tl
//
// Outputs (written to current directory):
//   mbs_products.jsonl      all products: tier, strain, potency, availability
//   mbs_coa_urls.txt        all COA document URLs (PDFs + PNGs)
//   mbs_coa_download.sh     curl script to batch-download all COA files
//   mbs_business_info.txt   scraped text from about/faq/contact/terms
//   mbs_pricing.jsonl       per-product pricing (auth mode only)

const BASE = "https://mbs-storefront-blue.vercel.app"

// ── JSON helpers ───────────────────────────────────────────────────────────

fn json_esc(s: String) -> String {
    s.replace("\\", "\\\\")
     .replace("\"", "\\\"")
     .replace("\r", " ")
     .replace("\n", " ")
     .replace("\t", " ")
}

fn jf(k: String, v: String, comma: bool) -> String {
    let tail = if comma { "," } else { "" }
    "\"{k}\":\"{json_esc(v)}\"{tail}"
}

// ── String helpers ─────────────────────────────────────────────────────────

fn squash(s: String) -> String {
    var out = s.replace("\n", " ").replace("\r", " ").replace("\t", " ")
    var last = ""
    while out != last {
        last = out
        out = out.replace("  ", " ")
    }
    out.trim()
}

// Unwrap Ok(String) via string concat coercion
fn from_ok(res: String) -> String {
    "" + res
}

// ── JSONL builders ─────────────────────────────────────────────────────────

fn product_jsonl(name: String, tier: String, strain: String, thca: String, total: String, avail: String, url: String) -> String {
    var s = "\{"
    s = s + jf("name",         name,   true)
    s = s + jf("tier",         tier,   true)
    s = s + jf("strain_type",  strain, true)
    s = s + jf("thca_pct",     thca,   true)
    s = s + jf("total_cann",   total,  true)
    s = s + jf("availability", avail,  true)
    s = s + jf("page_url",     url,    false)
    s + "\}\n"
}

fn price_jsonl(name: String, tier: String, price: String) -> String {
    var s = "\{"
    s = s + jf("product_name", name,  true)
    s = s + jf("tier",         tier,  true)
    s = s + jf("price_label",  price, false)
    s + "\}\n"
}

// ── Parse product card text ────────────────────────────────────────────────
// Actual card format from site:
//   "ClassicIndicaNEWDo Si Do25.65% THCa · 26.33% CANNApply for Pricing7 available"
// Returns [name, strain, thca, total, avail]

fn num_at_end(s: String) -> String {
    var num = ""
    var i = s.len - 1
    while i >= 0 {
        let ch = s.substring(i, i + 1)
        let is_n = ch == "0" || ch == "1" || ch == "2" || ch == "3" || ch == "4" ||
                   ch == "5" || ch == "6" || ch == "7" || ch == "8" || ch == "9" || ch == "."
        if is_n {
            num = ch + num
        } else if num.len > 0 {
            i = -1
        }
        i = i - 1
    }
    num
}

fn parse_card(raw: String) -> []String {
    let t = squash(raw)

    // Strain
    var strain = ""
    if t.contains("Indica") { strain = "Indica" }
    if t.contains("Sativa") { strain = "Sativa" }
    if t.contains("Hybrid") { strain = "Hybrid" }

    // Name: after "NEW", walk chars until first digit
    var name = ""
    if t.contains("NEW") {
        let after_new = t.split("NEW")[1]
        var n = ""
        var i = 0
        while i < after_new.len {
            let ch = after_new.substring(i, i + 1)
            let is_d = ch == "0" || ch == "1" || ch == "2" || ch == "3" || ch == "4" ||
                       ch == "5" || ch == "6" || ch == "7" || ch == "8" || ch == "9"
            if is_d {
                i = after_new.len
            } else {
                n = n + ch
            }
            i = i + 1
        }
        name = n.trim()
    }

    // THCa: number immediately before "% THCa"
    var thca = ""
    if t.contains("% THCa") {
        thca = num_at_end(t.split("% THCa")[0])
    }

    // Total cannabinoids: number before "% CANN"
    var total = ""
    if t.contains("% CANN") {
        total = num_at_end(t.split("% CANN")[0])
    }

    // Availability
    var avail = ""
    if t.contains(" available") {
        let left  = squash(t.split(" available")[0])
        let words = left.split(" ")
        var wi    = 0
        var last  = ""
        while wi < words.len {
            let w = words[wi]
            if w.len > 0 {
                let fc = w.substring(0, 1)
                if fc == "0" || fc == "1" || fc == "2" || fc == "3" || fc == "4" ||
                   fc == "5" || fc == "6" || fc == "7" || fc == "8" || fc == "9" {
                    last = w
                }
            }
            wi = wi + 1
        }
        if last.len > 0 { avail = last + " available" }
    } else if t.contains("In stock") {
        avail = "In stock"
    }

    return [name, strain, thca, total, avail]
}

// ── main ───────────────────────────────────────────────────────────────────

@legal(
    basis: .public_data,
    purpose: "wholesale market intelligence and product catalog research",
    personal_data: false,
    robots_txt: .respect,
    rate_limit: 1.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("=== MBS STOREFRONT SCRAPER ===")
    print("Target: {BASE}")
    print("")

    let email     = env.get("MBS_EMAIL")
    let pass      = env.get("MBS_PASSWORD")
    let has_creds = !email.is_nil() && !pass.is_nil()

    if has_creds {
        print("[auth] Credentials found — pricing scrape enabled")
    } else {
        print("[info] No MBS_EMAIL/MBS_PASSWORD — public data only")
    }
    print("")

    let browser = Browser.launch(true)
    let page    = browser.new_page()

    page.set_viewport(1440, 900) match {
        Ok(_)  -> {}
        Err(e) -> { print("[warn] viewport: {e}") }
    }
    page.set_user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36") match {
        Ok(_)  -> {}
        Err(e) -> { print("[warn] ua: {e}") }
    }

    // ── Phase 1: Product catalog ─────────────────────────────────────────────

    print("[1/4] Scraping product catalog...")

    let categories = [
        ["flower/classic",      "Classic Flower"],
        ["flower/exotic",       "Exotic Flower"],
        ["flower/rapper",       "Rapper Tier Flower"],
        ["flower/super",        "Super Tier Flower"],
        ["pre-rolls/hashholes", "Hashholes Pre-Rolls"],
        ["pre-rolls/thc-a",     "THC-A Pre-Rolls"],
    ]

    var products_out = ""
    var total_products = 0

    for cat in categories {
        let path = cat[0]
        let tier = cat[1]
        let url  = "{BASE}/products/{path}"
        print("  → {tier}")

        page.goto(url) match {
            Ok(_)  -> {}
            Err(e) -> {
                print("  [skip] goto: {e}")
                continue
            }
        }

        // Wait for product content
        page.wait_for_selector("article, h2, h3, main") match {
            Ok(_)  -> {}
            Err(_) -> { print("  [warn] wait timeout") }
        }

        // Try multiple selectors for product cards
        let selectors = [
            "article",
            "[data-testid*='product']",
            "[class*='ProductCard']",
            "[class*='product-card']",
            "[class*='product_card']",
        ]

        var cat_count = 0
        var tried_any = false

        for sel in selectors {
            if cat_count > 0 {
                continue
            }

            let cards_res = page.query_selector_all(sel)
            let cards = cards_res match {
                Ok(els) -> els
                Err(_)  -> []
            }

            if cards.len == 0 {
                continue
            }

            tried_any = true
            print("  ({cards.len} cards via '{sel}')")

            for card in cards {
                let raw_res = card.text()
                let raw = "" + raw_res

                if raw.len < 5 { continue }
                if !raw.contains("THCa") && !raw.contains("Indica") && !raw.contains("Sativa") && !raw.contains("Hybrid") {
                    continue
                }

                let fields = parse_card(raw)
                let name   = fields[0]
                let strain = fields[1]
                let thca   = fields[2]
                let tot    = fields[3]
                let avail  = fields[4]

                if name.len > 1 && thca.len > 0 {
                    products_out = products_out + product_jsonl(name, tier, strain, thca, tot, avail, url)
                    cat_count = cat_count + 1
                    total_products = total_products + 1
                }
            }
        }

        // Fallback: grab all h2/h3 text and look for adjacent potency data
        if cat_count == 0 {
            print("  [fallback] using heading + sibling text")
            let heads_res = page.query_selector_all("h2, h3")
            let heads = heads_res match {
                Ok(els) -> els
                Err(_)  -> []
            }

            for h in heads {
                let name_raw = "" + h.text()
                let name     = squash(name_raw)
                if name.len < 2 { continue }

                // Try to get parent text for potency context
                let parent_html_res = h.inner_html()
                let ctx = "" + parent_html_res
                if ctx.contains("THCa") {
                    let fields = parse_card(name + " " + ctx)
                    let thca   = fields[2]
                    let strain = fields[1]
                    let tot    = fields[3]
                    let avail  = fields[4]
                    if thca.len > 0 {
                        products_out = products_out + product_jsonl(name, tier, strain, thca, tot, avail, url)
                        cat_count = cat_count + 1
                        total_products = total_products + 1
                    }
                }
            }
        }

        print("  {cat_count} products found")
    }

    write_file("mbs_products.jsonl", products_out) match {
        Ok(_)  -> print("[1/4] mbs_products.jsonl — {total_products} total products")
        Err(e) -> print("[1/4] write error: {e}")
    }

    // ── Phase 2: COA library ─────────────────────────────────────────────────

    print("")
    print("[2/4] Scraping COA library...")

    page.goto("{BASE}/coas") match {
        Ok(_)  -> {}
        Err(e) -> { print("  [warn] goto: {e}") }
    }

    page.wait_for_selector("a") match {
        Ok(_)  -> {}
        Err(_) -> {}
    }

    // Collect all anchor hrefs
    let cdn_base = "bucket-production"
    var coa_urls: []String = []

    let links_res = page.query_selector_all("a[href]")
    let links = links_res match {
        Ok(els) -> els
        Err(_)  -> []
    }

    for link in links {
        let href_res = link.attribute("href")
        let href = "" + href_res
        if href.len > 10 && (href.contains(cdn_base) || href.contains(".pdf") || href.contains(".png")) {
            if !coa_urls.contains(href) {
                coa_urls = coa_urls.push(href)
            }
        }
    }

    // Fallback: scan raw HTML for CDN URLs
    if coa_urls.len == 0 {
        let page_html = page.content() match {
            Ok(h)  -> h
            Err(_) -> ""
        }
        let html = "" + page_html
        let cdn_full = "https://bucket-production-c5c0.up.railway.app/medusa-media/"
        let html_parts = html.split(cdn_full)
        var pi = 1
        while pi < html_parts.len {
            let piece = html_parts[pi]
            var end_idx = piece.len
            var ci = 0
            while ci < piece.len {
                let ch = piece.substring(ci, ci + 1)
                if ch == "\"" || ch == "'" || ch == " " || ch == "<" {
                    end_idx = ci
                    ci = piece.len
                }
                ci = ci + 1
            }
            let full_url = cdn_full + piece.substring(0, end_idx)
            if !coa_urls.contains(full_url) {
                coa_urls = coa_urls.push(full_url)
            }
            pi = pi + 1
        }
    }

    let coa_count = coa_urls.len
    print("  {coa_count} COA URLs found")

    var url_list = ""
    for u in coa_urls {
        url_list = url_list + u + "\n"
    }
    write_file("mbs_coa_urls.txt", url_list) match {
        Ok(_)  -> print("[2/4] mbs_coa_urls.txt saved")
        Err(e) -> print("[2/4] url error: {e}")
    }

    var dl = "#!/usr/bin/env bash\n"
    dl = dl + "# Auto-generated by mbs_scraper.tl\n"
    dl = dl + "# Downloads all Mind Body Spirit COA lab reports\n"
    dl = dl + "mkdir -p mbs_coas\n"
    dl = dl + "echo 'Downloading {coa_count} COA files...'\n"
    var dl_idx = 1
    for u in coa_urls {
        let parts = u.split("/")
        let fname = parts[parts.len - 1]
        dl = dl + "curl -sSL '{u}' -o 'mbs_coas/{fname}'\n"
        dl_idx = dl_idx + 1
    }
    dl = dl + "echo 'Done. Saved to ./mbs_coas/'\n"
    write_file("mbs_coa_download.sh", dl) match {
        Ok(_)  -> print("[2/4] mbs_coa_download.sh — run: bash mbs_coa_download.sh")
        Err(e) -> print("[2/4] dl script error: {e}")
    }

    // ── Phase 3: Business intel ──────────────────────────────────────────────

    print("")
    print("[3/4] Scraping business info pages...")

    var biz = "=== MIND BODY SPIRIT WHOLESALE — BUSINESS INTELLIGENCE ===\n\n"
    biz = biz + "Site:      {BASE}\n"
    biz = biz + "Email:     wholesale@hempmbs.com\n"
    biz = biz + "Phone:     +1-888-618-0533\n"
    biz = biz + "WhatsApp:  +1-832-539-6351\n"
    biz = biz + "Telegram:  @hempmbs\n"
    biz = biz + "Location:  Houston, TX (family-run)\n"
    biz = biz + "Sourcing:  Direct-from-farm via compliant hemp farm network\n"
    biz = biz + "Lab:       ISO/IEC 17025-accredited third-party testing\n"
    biz = biz + "Compliance: 2018 Farm Bill, <0.3% delta-9-THC, 21+ age verify\n"
    biz = biz + "Backend:   Medusa.js on Railway (bucket-production-c5c0.up.railway.app)\n"
    biz = biz + "Min order: $250 first order; no minimum on reorders\n"
    biz = biz + "Approval:  1 business day after EIN + resale cert\n"
    biz = biz + "Shipping:  48-hour nationwide\n\n"

    let info_pages = [
        ["{BASE}/about",   "ABOUT"],
        ["{BASE}/faq",     "FAQ"],
        ["{BASE}/contact", "CONTACT"],
        ["{BASE}/terms",   "TERMS AND CONDITIONS"],
    ]

    for info in info_pages {
        let iurl  = info[0]
        let label = info[1]
        print("  → {label}")

        page.goto(iurl) match {
            Ok(_)  -> {}
            Err(e) -> {
                biz = biz + "── {label} ──\nERROR: {e}\n\n"
                continue
            }
        }

        page.wait_for_selector("main, article, h1") match {
            Ok(_)  -> {}
            Err(_) -> {}
        }

        let main_el = page.query_selector("main, article, body") match {
            Ok(el) -> el
            Err(_) -> nil
        }

        var page_text = ""
        if !main_el.is_nil() {
            page_text = squash("" + main_el.text())
        }

        biz = biz + "──────────────────────────────────────────────\n"
        biz = biz + "{label}\n"
        biz = biz + "──────────────────────────────────────────────\n"
        biz = biz + page_text + "\n\n"
    }

    write_file("mbs_business_info.txt", biz) match {
        Ok(_)  -> print("[3/4] mbs_business_info.txt saved")
        Err(e) -> print("[3/4] error: {e}")
    }

    // ── Phase 4: Authenticated pricing ──────────────────────────────────────

    if has_creds {
        print("")
        print("[4/4] Authenticating for pricing data...")

        page.goto("{BASE}/auth/signin") match {
            Ok(_)  -> {}
            Err(e) -> {
                print("[4/4] goto failed: {e}. Skipping.")
                browser.close()
                return
            }
        }

        page.wait_for_selector("input") match {
            Ok(_)  -> {}
            Err(e) -> {
                print("[4/4] form not found: {e}. Skipping.")
                browser.close()
                return
            }
        }

        let email_el = page.query_selector("input[type='email'], input[name='email']") match {
            Ok(el) -> el
            Err(e) -> {
                print("[4/4] email input: {e}")
                browser.close()
                return
            }
        }
        let pass_el = page.query_selector("input[type='password'], input[name='password']") match {
            Ok(el) -> el
            Err(e) -> {
                print("[4/4] pass input: {e}")
                browser.close()
                return
            }
        }

        if email_el.is_nil() || pass_el.is_nil() {
            print("[4/4] Fields not found. Skipping.")
            browser.close()
            return
        }

        email_el.type_text(email) match {
            Ok(_)  -> {}
            Err(e) -> { print("[4/4] email fill: {e}") }
        }
        pass_el.type_text(pass) match {
            Ok(_)  -> {}
            Err(e) -> { print("[4/4] pass fill: {e}") }
        }

        let submit = page.query_selector("button[type='submit'], form button") match {
            Ok(el) -> el
            Err(_) -> nil
        }
        if submit.is_nil() {
            print("[4/4] Submit not found. Skipping.")
            browser.close()
            return
        }
        submit.click() match {
            Ok(_)  -> {}
            Err(e) -> { print("[4/4] click: {e}") }
        }

        page.wait_for_selector("nav, main") match { Ok(_) -> {} Err(_) -> {} }

        let loc_el = page.query_selector("body") match {
            Ok(el) -> el
            Err(_) -> nil
        }

        // Check if still on signin (simple heuristic: page has "Sign In" heading)
        var still_on_signin = false
        if !loc_el.is_nil() {
            let body_text = "" + loc_el.text()
            if body_text.contains("Sign In") && body_text.contains("Email") && body_text.contains("Password") {
                still_on_signin = true
            }
        }

        if still_on_signin {
            print("[4/4] Login appears to have failed. Check MBS_EMAIL + MBS_PASSWORD.")
        } else {
            print("[4/4] Auth OK. Scraping pricing...")

            var pricing_out = ""
            var pricing_count = 0

            for cat in categories {
                let path = cat[0]
                let tier = cat[1]
                let purl = "{BASE}/products/{path}"
                print("  → pricing: {tier}")

                page.goto(purl) match {
                    Ok(_)  -> {}
                    Err(e) -> {
                        print("  [skip] {e}")
                        continue
                    }
                }
                page.wait_for_selector("main, article") match { Ok(_) -> {} Err(_) -> {} }

                // Look for price elements
                let price_els_res = page.query_selector_all("[class*='price'], [data-testid*='price'], .price")
                let price_els = price_els_res match {
                    Ok(els) -> els
                    Err(_)  -> []
                }

                for pel in price_els {
                    let ptext_raw = pel.text()
                    let ptext = squash("" + ptext_raw)
                    if !ptext.contains("$") { continue }

                    // Get parent for product name context
                    let ptext_parts = ptext.split("$")
                    let pname = squash(ptext_parts[0])
                    let pprice_raw = if ptext_parts.len > 1 { ptext_parts[1] } else { "" }
                    let pprice_words = squash(pprice_raw).split(" ")
                    let pprice = if pprice_words.len > 0 { "$" + pprice_words[0] } else { "" }

                    if pname.len > 1 && pprice.len > 1 {
                        pricing_out = pricing_out + price_jsonl(pname, tier, pprice)
                        pricing_count = pricing_count + 1
                    }
                }

                // Also dump full page text for each tier as raw fallback
                let main_el = page.query_selector("main") match {
                    Ok(el) -> el
                    Err(_) -> nil
                }
                if !main_el.is_nil() {
                    let full_text = squash("" + main_el.text())
                    if full_text.contains("$") {
                        pricing_out = pricing_out + "\{\"_raw_tier\":\"{tier}\",\"_text\":\"{json_esc(full_text)}\"\}\n"
                    }
                }
            }

            write_file("mbs_pricing.jsonl", pricing_out) match {
                Ok(_)  -> print("[4/4] mbs_pricing.jsonl saved ({pricing_count} rows)")
                Err(e) -> print("[4/4] error: {e}")
            }
        }
    } else {
        print("[4/4] Skipped (set MBS_EMAIL + MBS_PASSWORD to enable)")
    }

    // ── Done ─────────────────────────────────────────────────────────────────

    browser.close()
    print("")
    print("=== COMPLETE ===")
    print("  mbs_products.jsonl     {total_products} products across all tiers")
    print("  mbs_coa_urls.txt       {coa_count} COA document URLs")
    print("  mbs_coa_download.sh    run: bash mbs_coa_download.sh")
    print("  mbs_business_info.txt  company + compliance intel")
    if has_creds {
        print("  mbs_pricing.jsonl      per-product pricing")
    } else {
        print("  (pricing: re-run with MBS_EMAIL + MBS_PASSWORD)")
    }
}
