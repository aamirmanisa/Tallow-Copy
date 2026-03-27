// Tallow Chat App Design Research — Extract design data from 15 chat apps
// Run: tallow run scripts/chat-research.tl

@legal(basis: .research, purpose: "competitive UI/UX design analysis", personal_data: false, robots_txt: .respect, rate_limit: 2.per_second, retain_for: 7.days)
@stealth(profile: .chrome_windows, evasions: .all)
fn scan_site(browser: Browser, name: String, url: String) {
    let page = browser.new_page()
    page.set_viewport(1440, 900)
    page.goto(url)
    sleep(3000)

    let title = page.title()
    let bg = page.evaluate("getComputedStyle(document.body).backgroundColor")
    let color = page.evaluate("getComputedStyle(document.body).color")
    let font = page.evaluate("getComputedStyle(document.body).fontFamily.split(',')[0]")
    let fontSize = page.evaluate("getComputedStyle(document.body).fontSize")
    let lineH = page.evaluate("getComputedStyle(document.body).lineHeight")

    print("[{name}] {title}")
    print("  bg: {bg}")
    print("  text: {color}")
    print("  font: {font} {fontSize}/{lineH}")

    // Try to grab screenshot as base64
    let shot = page.screenshot()
    print("  screenshot: {shot.len()} bytes")

    // page auto-closes with browser
}

@legal(basis: .research, purpose: "competitive UI/UX design analysis", personal_data: false, robots_txt: .respect, rate_limit: 2.per_second, retain_for: 7.days)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("=== TALLOW CHAT DESIGN RESEARCH (NIXE MAX PERF) ===")
    print("")

    let browser = Browser.launch(true)
    print("[OK] Browser launched headless")
    print("")

    scan_site(browser, "telegram", "https://web.telegram.org/a/")
    scan_site(browser, "signal", "https://signal.org/")
    scan_site(browser, "whatsapp", "https://web.whatsapp.com/")
    scan_site(browser, "discord", "https://discord.com/")
    scan_site(browser, "linear", "https://linear.app/")
    scan_site(browser, "wire", "https://wire.com/en/")
    scan_site(browser, "beeper", "https://www.beeper.com/")
    scan_site(browser, "element", "https://element.io/")
    scan_site(browser, "threema", "https://threema.ch/en/")
    scan_site(browser, "session", "https://getsession.org/")
    scan_site(browser, "simplex", "https://simplex.chat/")
    scan_site(browser, "keybase", "https://keybase.io/")
    scan_site(browser, "arc", "https://arc.net/")
    scan_site(browser, "messenger", "https://www.messenger.com/")
    scan_site(browser, "slack", "https://slack.com/")

    browser.close()
    print("")
    print("=== RESEARCH COMPLETE — 15 sites scanned ===")
}
