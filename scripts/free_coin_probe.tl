// ============================================================================
// Free Coin Mint Probe — sweep US mint/dealer sites for "free coin" promos
// (gold / silver / copper) with coupon codes + free shipping signals.
// ============================================================================
// Usage: /mnt/Personal/Nixe/target/debug/tallow run scripts/free_coin_probe.tl
// Pure HTTP path (stealth-http on by default). Escalate to BrowserPool+TALLOW_TOR
// for any site that 403s.

@legal(basis: .public_data, purpose: "deal discovery: free coin mint promotions", personal_data: false,
       jurisdiction: [.us], robots_txt: .respect, rate_limit: 4.per_second)
@cra_class(.default)
fn probe(url: String, label: String) {
    let resp = http.get(url, {
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36",
        "Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
        "Accept-Language": "en-US,en;q=0.9"
    })
    let r = resp
    let body = r.text()
    let low = body.to_lowercase()

    var kw = ""
    if low.contains("free") { kw = kw + "free " }
    if low.contains("coupon") { kw = kw + "coupon " }
    if low.contains("promo") { kw = kw + "promo " }
    if low.contains("code") { kw = kw + "code " }
    if low.contains("shipping") { kw = kw + "shipping " }
    if low.contains("gold") { kw = kw + "gold " }
    if low.contains("silver") { kw = kw + "silver " }
    if low.contains("copper") { kw = kw + "copper " }

    var excerpt = "-"
    if low.contains("free") {
        let before = low.split("free")[0]
        let idx = before.len()
        var end = idx + 200
        if end > body.len() { end = body.len() }
        excerpt = body.substring(idx, end)
        excerpt = excerpt.split("\n")[0]
        if excerpt.len() > 190 { excerpt = excerpt.substring(0, 190) }
    }

    print("PROBE " + label + " | " + r.status.to_string() + " | len=" + body.len().to_string() + " | kw: " + kw)
    if kw.contains("free") {
        print("  CTX: " + excerpt)
    }
}

@legal(basis: .public_data, purpose: "deal discovery: free coin mint promotions", personal_data: false,
       jurisdiction: [.us], robots_txt: .respect, rate_limit: 4.per_second)
@cra_class(.default)
fn main() {
    print("=== Free Coin Mint Probe ===")

    probe("https://www.ncmint.com/", "NationalCollectorsMint")
    probe("https://ncmint.com/", "NCM-nonwww")
    probe("https://www.usgoldbureau.com/", "USGoldBureau")
    probe("https://www.fdoi.org/", "FDOI")
    probe("https://fdoi.org/", "FDOI-nonwww")
    probe("https://www.govmint.com/", "GovMint")
    probe("https://www.littletoncoin.com/", "Littleton")
    probe("https://littletoncoin.com/", "Littleton-nonwww")
    probe("https://www.goldenstatemint.com/", "GoldenStateMint")
    probe("https://www.moneymetals.com/", "MoneyMetals")
    probe("https://www.sdbullion.com/", "SDBullion")
    probe("https://sdbullion.com/", "SDBullion-nonwww")
    probe("https://www.providentmetals.com/", "ProvidentMetals")
    probe("https://www.silvertowne.com/", "SilverTowne")
    probe("https://www.apmex.com/", "APMEX")
    probe("https://www.moderncoinmart.com/", "ModernCoinMart")
    probe("https://www.usmint.gov/", "USMint")

    print("=== done ===")
}
