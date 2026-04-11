@legal(
    basis: .public_data,
    purpose: "render design mockup to PNG",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 1.per_second,
    retain_for: 365.days
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    let browser = Browser.launch(false)
    let page = browser.new_page()

    page.set_viewport(1440, 900)
    page.goto("file:///E:/Nixe/scripts/hackthecart_mockup.html")
    page.wait_for_timeout(3000)
    page.screenshot("E:/Nixe/docs/hackthecart-homepage.png")
    print("Screenshot saved to E:/Nixe/docs/hackthecart-homepage.png")

    // Full page screenshot
    page.screenshot_full_page("E:/Nixe/docs/hackthecart-homepage-full.png")
    print("Full page screenshot saved to E:/Nixe/docs/hackthecart-homepage-full.png")

    browser.close()
}
