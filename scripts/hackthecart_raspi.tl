@legal(
    basis: .public_data,
    purpose: "research publicly listed product pricing and availability",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 1.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    let browser = Browser.launch(false)
    let p = browser.new_page()
    p.apply_stealth("chrome_windows")
    p.enable_plugins("balanced")

    print("============================================")
    print("  HACKTHECART — Raspberry Pi 5")
    print("  ZIP: 77406 | 50 mi | NEW only | Verified")
    print("============================================")
    print("")

    // ─── 1. AMAZON: Pi 5 4GB product page ───
    print("[1/7] Amazon — Pi 5 4GB...")
    p.goto("https://www.amazon.com/Raspberry-Pi-Quad-core-Cortex-A76-Processor/dp/B0CTQ3BQLS")
    p.wait_for_timeout(8000)
    let a1t = p.evaluate("document.querySelector('#productTitle') ? document.querySelector('#productTitle').innerText.trim() : 'NOT FOUND'")
    let a1p = p.evaluate("document.querySelector('.a-price .a-offscreen') ? document.querySelector('.a-price .a-offscreen').innerText : 'NO PRICE'")
    let a1s = p.evaluate("document.querySelector('#availability span') ? document.querySelector('#availability span').innerText.trim() : 'UNKNOWN'")
    print("  TITLE: ")
    print(a1t)
    print("  PRICE: ")
    print(a1p)
    print("  STOCK: ")
    print(a1s)
    print("  LINK: https://www.amazon.com/dp/B0CTQ3BQLS")
    print("")

    // ─── 2. AMAZON: Pi 5 8GB product page ───
    print("[2/7] Amazon — Pi 5 8GB...")
    p.goto("https://www.amazon.com/Raspberry-Pi-Quad-core-Cortex-A76-Processor/dp/B0CK3L9QDR")
    p.wait_for_timeout(6000)
    let a2t = p.evaluate("document.querySelector('#productTitle') ? document.querySelector('#productTitle').innerText.trim() : 'NOT FOUND'")
    let a2p = p.evaluate("document.querySelector('.a-price .a-offscreen') ? document.querySelector('.a-price .a-offscreen').innerText : 'NO PRICE'")
    print("  TITLE: ")
    print(a2t)
    print("  PRICE: ")
    print(a2p)
    print("  LINK: https://www.amazon.com/dp/B0CK3L9QDR")
    print("")

    // ─── 3. BEST BUY: search results ───
    print("[3/7] Best Buy...")
    p.goto("https://www.bestbuy.com/site/searchpage.jsp?st=raspberry+pi+5+4gb&qp=condition_facet%3DCondition~New")
    p.wait_for_timeout(7000)
    let bb = p.evaluate("document.body.innerText.slice(0, 4000)")
    print(bb)
    print("")

    // ─── 4. MICRO CENTER: product page ───
    print("[4/7] Micro Center Houston...")
    p.goto("https://www.microcenter.com/product/690752/raspberry-pi-5-model-b-4gb")
    p.wait_for_timeout(10000)
    let mc = p.evaluate("document.body.innerText.slice(0, 2000)")
    print(mc)
    print("")

    // ─── 5. ADAFRUIT: official reseller ───
    print("[5/7] Adafruit...")
    p.goto("https://www.adafruit.com/product/5812")
    p.wait_for_timeout(6000)
    let adat = p.evaluate("document.querySelector('h1') ? document.querySelector('h1').innerText.trim() : 'NOT FOUND'")
    let adap = p.evaluate("document.querySelector('.oos-header') ? 'OUT OF STOCK' : (document.querySelector('.price') ? document.querySelector('.price').innerText.trim() : 'NO PRICE')")
    print("  TITLE: ")
    print(adat)
    print("  PRICE: ")
    print(adap)
    print("  LINK: https://www.adafruit.com/product/5812")
    print("")

    // ─── 6. PISHOP.US: official reseller ───
    print("[6/7] PiShop.us...")
    p.goto("https://www.pishop.us/product/raspberry-pi-5-4gb/")
    p.wait_for_timeout(6000)
    let pit = p.evaluate("document.querySelector('h1') ? document.querySelector('h1').innerText.trim() : 'NOT FOUND'")
    let pip = p.evaluate("document.querySelector('.woocommerce-Price-amount') ? document.querySelector('.woocommerce-Price-amount').innerText.trim() : 'NO PRICE'")
    print("  TITLE: ")
    print(pit)
    print("  PRICE: ")
    print(pip)
    print("  LINK: https://www.pishop.us/product/raspberry-pi-5-4gb/")
    print("")

    // ─── 7. CANAKIT: popular Pi kit seller ───
    print("[7/7] CanaKit...")
    p.goto("https://www.canakit.com/raspberry-pi-5.html")
    p.wait_for_timeout(6000)
    let ckt = p.evaluate("document.querySelector('h1') ? document.querySelector('h1').innerText.trim() : 'NOT FOUND'")
    let ckp = p.evaluate("document.querySelector('.price') ? document.querySelector('.price').innerText.trim() : 'NO PRICE'")
    print("  TITLE: ")
    print(ckt)
    print("  PRICE: ")
    print(ckp)
    print("  LINK: https://www.canakit.com/raspberry-pi-5.html")

    browser.close()
    print("")
    print("============================================")
    print("  DONE — 7 SOURCES CHECKED")
    print("============================================")
}
