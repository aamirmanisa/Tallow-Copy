// ============================================================================
// Free Coin Mint Browser Probe — BrowserPool + Tor for Cloudflare-blocked
// mint/dealer sites. Extracts homepage text, scans for free-coin offer signals.
// Run: TALLOW_TOR=1 ./target/debug/tallow run scripts/free_coin_browser_probe.tl
// ============================================================================

fn from_ok(res: String) -> String { "" + res }

@legal(basis: .public_data, purpose: "deal discovery: free coin mint promotions", personal_data: false,
       jurisdiction: [.us], robots_txt: .respect, rate_limit: 1.per_second)
@stealth(profile: .chrome_windows, evasions: .all)
@cra_class(.default)
fn main() {
    print("=== Free Coin Mint Browser Probe (Tor) ===")

    let pool = match BrowserPool.create(4, 60, true) {
        Ok(p) -> p
        Err(e) -> { print("FATAL pool create: " + e); return }
    }

    var names = [
        "USGoldBureau", "GovMint", "GoldenStateMint", "MoneyMetals",
        "APMEX", "ModernCoinMart", "USMint", "FreeGoldBack",
        "NCM-FreePage", "SilverTowneSpecial"
    ]
    var urls = [
        "https://www.usgoldbureau.com/",
        "https://www.govmint.com/",
        "https://www.goldenstatemint.com/",
        "https://www.moneymetals.com/",
        "https://www.apmex.com/",
        "https://www.moderncoinmart.com/",
        "https://www.usmint.gov/",
        "https://freegoldback.com/",
        "https://ncmint.com/free-gold-bill/",
        "https://www.silvertowne.com/specials/"
    ]

    var idx = 0
    while idx < names.len() {
        let nm = names[idx]
        let u = urls[idx]

        let page_result = BrowserPool.acquire(pool)
        let page = match page_result {
            Ok(p) -> p
            Err(e) -> { print("ACQUIRE FAIL " + nm); idx = idx + 1; continue }
        }

        page.goto(u)
        page.wait_for_timeout(10000)

        let title = from_ok(page.evaluate("document.title"))
        let text = from_ok(page.evaluate("document.body?document.body.innerText.substring(0,5000):'no body'"))
        let low = text.to_lowercase()

        var kw = ""
        if low.contains("free") { kw = kw + "free " }
        if low.contains("coupon") { kw = kw + "coupon " }
        if low.contains("promo") { kw = kw + "promo " }
        if low.contains("code") { kw = kw + "code " }
        if low.contains("shipping") { kw = kw + "shipping " }
        if low.contains("gold") { kw = kw + "gold " }
        if low.contains("silver") { kw = kw + "silver " }
        if low.contains("copper") { kw = kw + "copper " }

        print("PAGE " + nm + " | " + u)
        print("  TITLE: " + title)
        print("  KW: " + kw)
        if kw.contains("free") {
            let before = low.split("free")[0]
            let idx2 = before.len()
            var end = idx2 + 250
            if end > text.len() { end = text.len() }
            let excerpt = text.substring(idx2, end).split("\n")[0]
            print("  CTX: " + excerpt)
        }

        BrowserPool.release(page)
        idx = idx + 1
    }

    print("=== done ===")
}
