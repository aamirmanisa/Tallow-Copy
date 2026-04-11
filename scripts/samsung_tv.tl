@legal(
    basis: .public_data,
    purpose: "research publicly listed product pricing",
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

    page.goto("https://www.amazon.com/s?k=samsung+4k+tv&rh=n%3A172282%2Cp_n_condition-type%3A6461716011&s=price-asc-rank")
    page.wait_for_timeout(7000)

    let links = page.evaluate("Array.from(document.querySelectorAll('a[href*=\"/dp/\"]')).map(a => a.href.split('?')[0] + ' ||| ' + (a.innerText || '').trim()).filter(x => x.includes('Samsung') || x.includes('SAMSUNG') || x.includes('samsung')).filter(x => x.length > 20).slice(0,30).join('\\n')")
    print(links)

    print("===PRICES===")
    let text = page.evaluate("document.body.innerText.slice(0, 15000)")
    print(text)

    browser.close()
}
