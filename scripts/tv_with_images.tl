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

    print("=== TITLES ===")
    let titles = page.evaluate("Array.from(document.querySelectorAll('h2 span')).slice(0,10).map(s => s.innerText).join('|||')")
    print(titles)

    print("=== PRICES ===")
    let prices = page.evaluate("Array.from(document.querySelectorAll('.a-price .a-offscreen')).slice(0,10).map(s => s.innerText).join('|||')")
    print(prices)

    print("=== IMAGES ===")
    let images = page.evaluate("Array.from(document.querySelectorAll('img.s-image')).slice(0,10).map(i => i.src).join('|||')")
    print(images)

    print("=== LINKS ===")
    let links = page.evaluate("Array.from(document.querySelectorAll('a[href*=\"/dp/\"]')).map(a => a.href.match(/\\/dp\\/([A-Z0-9]+)/)).filter(m => m).map(m => 'https://www.amazon.com/dp/' + m[1]).filter((v,i,a) => a.indexOf(v) === i).slice(0,10).join('|||')")
    print(links)

    browser.close()
}
