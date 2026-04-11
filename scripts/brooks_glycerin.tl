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
    let browser = Browser.launch(true)
    let p = browser.new_page()
    p.apply_stealth("chrome_windows")
    p.enable_plugins("balanced")

    print("============================================")
    print("  Brooks Glycerin Max Men Size 11 Wide")
    print("  ZIP: 77406 | Lowest Price Search")
    print("============================================")
    print("")

    // ─── 1. AMAZON ───
    print("[1/10] Amazon...")
    p.goto("https://www.amazon.com/s?k=brooks+glycerin+max+mens+size+11+wide&rh=p_n_condition-type%3A6461716011&s=price-asc-rank")
    p.wait_for_timeout(8000)
    let amz_t = p.evaluate("Array.from(document.querySelectorAll('[data-component-type=\"s-search-result\"] h2 span')).slice(0,5).map(s => s.innerText).join('|||')")
    let amz_p = p.evaluate("Array.from(document.querySelectorAll('[data-component-type=\"s-search-result\"] .a-price .a-offscreen')).slice(0,5).map(s => s.innerText).join('|||')")
    let amz_l = p.evaluate("Array.from(document.querySelectorAll('[data-component-type=\"s-search-result\"]')).slice(0,5).map(el => 'https://www.amazon.com/dp/' + el.getAttribute('data-asin')).join('|||')")
    print("TITLES: ")
    print(amz_t)
    print("PRICES: ")
    print(amz_p)
    print("LINKS: ")
    print(amz_l)
    print("")

    // ─── 2. BROOKS OFFICIAL ───
    print("[2/10] Brooks Running...")
    p.goto("https://www.brooksrunning.com/en_us/search?q=glycerin+max+wide+mens")
    p.wait_for_timeout(8000)
    let br = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(br)
    print("")

    // ─── 3. ZAPPOS ───
    print("[3/10] Zappos...")
    p.goto("https://www.zappos.com/brooks-glycerin-max-wide-width")
    p.wait_for_timeout(8000)
    let zap = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(zap)
    print("")

    // ─── 4. DICKS SPORTING GOODS ───
    print("[4/10] Dicks Sporting Goods...")
    p.goto("https://www.dickssportinggoods.com/search/SearchDisplay?searchTerm=brooks+glycerin+max+wide+mens")
    p.wait_for_timeout(10000)
    let dsg = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(dsg)
    print("")

    // ─── 5. FOOT LOCKER ───
    print("[5/10] Foot Locker...")
    p.goto("https://www.footlocker.com/search?query=brooks+glycerin+max+wide")
    p.wait_for_timeout(8000)
    let fl = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(fl)
    print("")

    // ─── 6. RUNNING WAREHOUSE ───
    print("[6/10] Running Warehouse...")
    p.goto("https://www.runningwarehouse.com/searchresults.html?search=brooks+glycerin+max+2e")
    p.wait_for_timeout(8000)
    let rw = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(rw)
    print("")

    // ─── 7. DSW ───
    print("[7/10] DSW...")
    p.goto("https://www.dsw.com/en/us/search/brooks+glycerin+max+wide/")
    p.wait_for_timeout(8000)
    let dsw = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(dsw)
    print("")

    // ─── 8. NORDSTROM ───
    print("[8/10] Nordstrom...")
    p.goto("https://www.nordstrom.com/sr?keyword=brooks+glycerin+max+wide+mens")
    p.wait_for_timeout(8000)
    let nord = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(nord)
    print("")

    // ─── 9. ACADEMY SPORTS ───
    print("[9/10] Academy Sports...")
    p.goto("https://www.academy.com/search?query=brooks+glycerin+max+wide+mens")
    p.wait_for_timeout(8000)
    let acad = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(acad)
    print("")

    // ─── 10. GOOGLE SHOPPING ───
    print("[10/10] Google Shopping...")
    p.goto("https://www.google.com/search?q=brooks+glycerin+max+mens+wide+size+11&tbm=shop&tbs=p_ord:p")
    p.wait_for_timeout(8000)
    let goog = p.evaluate("document.body.innerText.slice(0, 4000)")
    print(goog)

    browser.close()
    print("")
    print("============================================")
    print("  DONE — 10 SOURCES CHECKED")
    print("============================================")
}
