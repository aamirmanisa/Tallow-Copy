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
    let page = browser.new_page()
    page.apply_stealth("chrome_windows")
    page.enable_plugins("balanced")

    print("=== RASPBERRY PI — HEADED MODE (anti-bot bypass) ===")
    print("")

    // Micro Center Houston
    print(">>> MICRO CENTER")
    page.goto("https://www.microcenter.com/search/search_results.aspx?Ntt=raspberry+pi&storeid=155")
    page.wait_for_timeout(10000)
    let mc = page.evaluate("document.body.innerText.slice(0, 8000)")
    print(mc)
    print("")

    // Amazon headed
    print(">>> AMAZON")
    page.goto("https://www.amazon.com/s?k=raspberry+pi+5&rh=n%3A172282%2Cp_n_condition-type%3A6461716011&s=price-asc-rank")
    page.wait_for_timeout(8000)
    let amz = page.evaluate("document.body.innerText.slice(0, 8000)")
    print(amz)
    print("")

    print(">>> AMAZON LINKS")
    let links = page.evaluate("Array.from(document.querySelectorAll('a[href*=\"/dp/\"]')).map(a => a.href.match(/\\/dp\\/([A-Z0-9]+)/)).filter(m => m).map(m => 'https://www.amazon.com/dp/' + m[1]).filter((v,i,a) => a.indexOf(v) === i).slice(0,10).join('\\n')")
    print(links)
    print("")

    // B&H Photo
    print(">>> B&H PHOTO")
    page.goto("https://www.bhphotovideo.com/c/search?q=raspberry%20pi%205")
    page.wait_for_timeout(10000)
    let bh = page.evaluate("document.body.innerText.slice(0, 8000)")
    print(bh)

    browser.close()
    print("")
    print("=== DONE ===")
}
