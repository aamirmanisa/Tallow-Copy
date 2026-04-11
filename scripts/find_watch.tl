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

    page.goto("https://www.amazon.com/s?k=Samsung+Galaxy+Watch+4+40mm+Renewed&s=price-asc-rank")
    page.wait_for_timeout(7000)
    let links = page.evaluate("Array.from(document.querySelectorAll('a[href*=\"/dp/\"]')).slice(0,10).map(a => a.href.split('?')[0] + ' --- ' + (a.innerText || '').slice(0,80).trim()).filter(x => x.length > 10).join('\\n')")
    print(links)

    browser.close()
}
