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
    let page = browser.new_page()
    page.apply_stealth("chrome_windows")
    page.enable_plugins("balanced")

    print("============================================")
    print("  HACKTHECART — Raspberry Pi Price Search")
    print("  ZIP: 77406 | Radius: 50 miles")
    print("  Condition: NEW only")
    print("============================================")
    print("")

    // ─── BEST BUY (check local + online) ───
    print(">>> BEST BUY — local stores + online")
    page.goto("https://www.bestbuy.com/site/searchpage.jsp?st=raspberry+pi&qp=condition_702955E3-A2DC-4A5F-A498-31B267E23727%3DNew")
    page.wait_for_timeout(7000)
    let bb = page.evaluate("document.body.innerText.slice(0, 8000)")
    print(bb)
    print("")

    // ─── MICRO CENTER — Houston store ───
    print(">>> MICRO CENTER — Houston")
    page.goto("https://www.microcenter.com/search/search_results.aspx?Ntt=raspberry+pi&storeid=155")
    page.wait_for_timeout(7000)
    let mc = page.evaluate("document.body.innerText.slice(0, 8000)")
    print(mc)
    print("")

    // ─── AMAZON — NEW only ───
    print(">>> AMAZON — NEW only")
    page.goto("https://www.amazon.com/s?k=raspberry+pi+5&rh=n%3A172282%2Cp_n_condition-type%3A6461716011&s=price-asc-rank")
    page.wait_for_timeout(7000)
    let amz_text = page.evaluate("document.body.innerText.slice(0, 8000)")
    print(amz_text)
    print("")

    // Get Amazon links
    print(">>> AMAZON LINKS")
    let amz_links = page.evaluate("Array.from(document.querySelectorAll('a[href*=\"/dp/\"]')).map(a => a.href.match(/\\/dp\\/([A-Z0-9]+)/)).filter(m => m).map(m => 'https://www.amazon.com/dp/' + m[1]).filter((v,i,a) => a.indexOf(v) === i).slice(0,10).join('\\n')")
    print(amz_links)
    print("")

    // ─── B&H PHOTO ───
    print(">>> B&H PHOTO VIDEO")
    page.goto("https://www.bhphotovideo.com/c/search?q=raspberry%20pi&filters=fct_condition_background_background%3ANew")
    page.wait_for_timeout(7000)
    let bh = page.evaluate("document.body.innerText.slice(0, 8000)")
    print(bh)
    print("")

    // ─── GOOGLE SHOPPING — local inventory near 77406 ───
    print(">>> GOOGLE SHOPPING — local near 77406")
    page.goto("https://www.google.com/search?q=raspberry+pi+near+77406&tbm=shop&tbs=mr:1,local_avail:1")
    page.wait_for_timeout(6000)
    let gshop = page.evaluate("document.body.innerText.slice(0, 6000)")
    print(gshop)

    browser.close()
    print("")
    print("============================================")
    print("  SCAN COMPLETE — 5 retailers checked")
    print("============================================")
}
