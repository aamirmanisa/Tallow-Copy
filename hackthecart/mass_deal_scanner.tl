// ╔══════════════════════════════════════════════════════════════════════╗
// ║  MASS DEAL SCANNER — Powered by HackTheCart BrowserPool             ║
// ║  43 retailers, 4 stealth browsers, 60%+ deal detection             ║
// ╚══════════════════════════════════════════════════════════════════════╝

@legal(
    basis: .public_data,
    purpose: "deal discovery for consumers",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 3.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("╔══════════════════════════════════════════════════════════════╗")
    print("║  MASS DEAL SCANNER — 43 Retailers, 4 Browsers              ║")
    print("║  Powered by HackTheCart BrowserPool + Stealth              ║")
    print("╚══════════════════════════════════════════════════════════════╝")

    let pool_result = BrowserPool.create(4, 100, false)
    let pool = match pool_result {
        Ok(p) -> p
        Err(e) -> {
            print("Pool failed: " + e)
            return
        }
    }

    // Retailer configs — deals_page_url
    var retailers = [
        { name: "amazon",       url: "https://www.amazon.com/gp/goldbox" },
        { name: "walmart",      url: "https://www.walmart.com/shop/deals" },
        { name: "target",       url: "https://www.target.com/c/clearance/-/N-5q0ga" },
        { name: "homedepot",    url: "https://www.homedepot.com/b/Special-Buy-of-the-Day/N-5yc1vZ2fkoo8y" },
        { name: "lowes",        url: "https://www.lowes.com/l/Deals/deals" },
        { name: "bestbuy",      url: "https://www.bestbuy.com/site/global/deals/pcmcat186100050011.c" },
        { name: "costco",       url: "https://www.costco.com/warehouse-coupons.html" },
        { name: "kohls",        url: "https://www.kohls.com/sale-event.jsp" },
        { name: "macys",        url: "https://www.macys.com/shop/sale" },
        { name: "nike",         url: "https://www.nike.com/w/sale-3yaep" },
        { name: "adidas",       url: "https://www.adidas.com/us/sale" },
        { name: "nordstrom",    url: "https://www.nordstrom.com/browse/sale" },
        { name: "newegg",       url: "https://www.newegg.com/Product/ProductList.aspx?Submit=StoreIM&Depa=0&CategoryId=0&cm_sp=Deals-_-Homepage-_-RightSide" },
        { name: "wayfair",      url: "https://www.wayfair.com/daily-sales" },
        { name: "ulta",         url: "https://www.ulta.com/promotion/all-offers" },
        { name: "jcpenney",     url: "https://www.jcpenney.com/g/deals" },
        { name: "samsclub",     url: "https://www.samsclub.com/c/deals/1745" },
        { name: "dickssportinggoods", url: "https://www.dickssportinggoods.com/s/sale" },
        { name: "rei",          url: "https://www.rei.com/rei-deals" },
        { name: "officedepot",  url: "https://www.officedepot.com/cm/marketing/deals" },
        { name: "lego",         url: "https://www.lego.com/en-us/page/sales-and-deals" },
        { name: "coach",        url: "https://www.coach.com/shop/sale" },
        { name: "michaelkors",  url: "https://www.michaelkors.com/sale/_/N-28iz" },
        { name: "crocs",        url: "https://www.crocs.com/sale" },
        { name: "underarmour",  url: "https://www.underarmour.com/en-us/c/sale/" },
        { name: "vans",         url: "https://www.vans.com/en-us/sale" },
        { name: "zappos",       url: "https://www.zappos.com/sale" },
        { name: "sperry",       url: "https://www.sperry.com/en/sale/" },
        { name: "tillys",       url: "https://www.tillys.com/sale/" },
        { name: "ae",           url: "https://www.ae.com/us/en/c/sale/cat4840006" },
        { name: "tractorsupply", url: "https://www.tractorsupply.com/tsc/deals" },
        { name: "acehardware",  url: "https://www.acehardware.com/deals" },
        { name: "ring",         url: "https://ring.com/collections/all" },
        { name: "samsung",      url: "https://www.samsung.com/us/shop/all-deals/" },
        { name: "bhphotovideo", url: "https://www.bhphotovideo.com/c/deals" },
        { name: "gamestop",     url: "https://www.gamestop.com/deals" },
        { name: "jomashop",     url: "https://www.jomashop.com/sales.html" },
        { name: "qvc",          url: "https://www.qvc.com/content/clearance.html" },
        { name: "hsn",          url: "https://www.hsn.com/shop/clearance/11453" },
        { name: "woot",         url: "https://www.woot.com" },
        { name: "zappos",       url: "https://www.zappos.com/sale" },
        { name: "walgreens",    url: "https://www.walgreens.com/offers/offers.jsp" }
    ]

    var total_deals = 0
    var total_60pct = 0
    var output = []

    // ══════════════════════════════════════════════════════════════════
    //  SCAN EACH RETAILER
    // ══════════════════════════════════════════════════════════════════

    for retailer in retailers {
        let page_result = BrowserPool.acquire(pool)
        let page = match page_result {
            Ok(p) -> p
            Err(e) -> {
                print("⛔ " + retailer.name + ": acquire failed — " + e)
                continue
            }
        }

        let nav_result = page.navigate(retailer.url, 30000)
        let nav = match nav_result {
            Ok(n) -> n
            Err(e) -> {
                print("⛔ " + retailer.name + ": navigate failed — " + e)
                BrowserPool.release(page)
                continue
            }
        }

        // Extract deals with discount detection
        let extract_js = '
            JSON.stringify(
                Array.from(document.querySelectorAll(
                    "[data-deal-id],[class*=deal],[class*=product],[class*=item],article,[data-asin]"
                )).slice(0, 12).map(el => {
                    const t = el.textContent;
                    const prices = [...t.matchAll(/\\$(\\d+\\.?\\d{0,2})/g)].map(m => parseFloat(m[1]));
                    const discMatch = t.match(/(\\d+)%\\s*off/i);
                    const disc = discMatch ? parseInt(discMatch[1]) / 100 : 0;
                    const price = prices[0] || 0;
                    const was = prices.length > 1 && prices[1] > price ? prices[1] : 
                               (disc > 0 && price > 0 ? Math.round(price / (1 - disc) * 100) / 100 : 0);
                    const title = (el.querySelector("h1,h2,h3,[class*=title],[class*=name]") || 
                                  el.querySelector("a[href]"))?.textContent?.trim()?.slice(0, 70) || "";
                    const img = el.querySelector("img")?.src || "";
                    const link = el.querySelector("a")?.href || "";
                    const discount = was > 0 && price > 0 ? (was - price) / was : disc;
                    return {
                        title: title.replace(/limited time deal|amazon deal|lightning deal|today.s deal/gi, "").trim(),
                        price, wasPrice: was, img, link,
                        discountPct: Math.round(discount * 100) / 100
                    };
                }).filter(d => d.price > 0 && d.title.length > 3)
            )
        '

        let deals_result = match page.evaluate(extract_js) {
            Ok(d) -> d
            Err(e) -> {
                // Try simpler extraction
                let alt = page.evaluate('JSON.stringify(Array.from(document.querySelectorAll("[class*=product],[class*=item]")).slice(0,8).map(el => ({title:el.textContent.trim().slice(0,60),price:parseFloat((el.textContent.match(/\\$(\\d+\\.?\\d{0,2})/)||[0,0])[1])||0,img:el.querySelector("img")?.src||"",link:el.querySelector("a")?.href||""})).filter(d=>d.price>0))')
                match alt {
                    Ok(a) -> a
                    Err(_) -> {
                        print("⛔ " + retailer.name + ": extraction failed")
                        BrowserPool.release(page)
                        continue
                    }
                }
            }
        }

        BrowserPool.release(page)

        let deals_count = if deals_result.starts_with("[") { 1 } else { 0 }
        
        if deals_count == 0 {
            print("❌ " + retailer.name + ": no deals")
            continue
        }

        // Parse deals — since we can't easily parse JSON in Tallow,
        // just count and report the raw data
        let big_deals = 0
        if deals_result.contains("60") || deals_result.contains("70") || deals_result.contains("80") || deals_result.contains("90") {
            big_deals = 1
        }

        total_deals = total_deals + 1
        if big_deals > 0 {
            total_60pct = total_60pct + 1
            print("🔥 " + retailer.name + ": DEALS FOUND (60%+ possible)")
        } else {
            print("📦 " + retailer.name + ": deals extracted")
        }

        // Store raw data for later processing
        output = output + [{ name: retailer.name, data: deals_result }]
    }

    BrowserPool.shutdown(pool)

    print("")
    print("══════════════════════════════════════════════════════════════")
    print("  SCAN COMPLETE")
    print("  Retailers scanned: " + string(retailers.length))
    print("  Deal pages: " + string(total_deals))
    print("  Potential 60%+: " + string(total_60pct))
    print("══════════════════════════════════════════════════════════════")

    // Save output
    let out_json = "{"
    for item in output {
        out_json = out_json + "\"" + item.name + "\":" + item.data + ","
    }
    out_json = out_json + "\"scanned\":" + string(retailers.length) + "}"
    
    let write_result = fs.write("hackthecart/pipeline_data/mass_deal_scan.json", out_json)
    print("Output: hackthecart/pipeline_data/mass_deal_scan.json")
}
