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

    let data = page.evaluate("Array.from(document.querySelectorAll('a[href*=\"/dp/\"]')).map(a => a.href.match(/\\/dp\\/([A-Z0-9]+)/)).filter(m => m).map(m => 'https://www.amazon.com/dp/' + m[1]).filter((v,i,a) => a.indexOf(v) === i).slice(0,15).join('\\n')")
    print(data)

    browser.close()
}
