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
    let browser = Browser.launch(false)
    let p = browser.new_page()
    p.apply_stealth("chrome_windows")
    p.enable_plugins("balanced")

    print("=== WAREHOUSE LOCAL PRICES — NO LOGIN ===")
    print("ZIP: 77406")
    print("")

    // ─── SAMS CLUB: Set store via URL param ───
    print("[1/6] Sams Club — set Sugar Land store...")
    p.goto("https://www.samsclub.com")
    p.wait_for_timeout(8000)

    // Try setting zip via club selection
    print("[2/6] Sams Club — search with club ID...")
    p.goto("https://www.samsclub.com/s/eggs?clubId=6342")
    p.wait_for_timeout(10000)
    let sams_eggs = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(sams_eggs)
    print("")

    print("[3/6] Sams Club — chicken breast...")
    p.goto("https://www.samsclub.com/s/chicken+breast?clubId=6342")
    p.wait_for_timeout(10000)
    let sams_chicken = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(sams_chicken)
    print("")

    // ─── COSTCO: Try with zip param ───
    print("[4/6] Costco — search with zip...")
    p.goto("https://www.costco.com/CatalogSearch?dept=All&keyword=eggs")
    p.wait_for_timeout(12000)
    let costco_eggs = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(costco_eggs)
    print("")

    // ─── INSTACART: Costco + Sams with zip ───
    print("[5/6] Instacart Costco — eggs near 77406...")
    p.goto("https://www.instacart.com/store/costco/search/eggs?zipcode=77406")
    p.wait_for_timeout(10000)
    let insta_costco = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(insta_costco)
    print("")

    print("[6/6] Instacart Sams Club — eggs near 77406...")
    p.goto("https://www.instacart.com/store/sams-club/search/eggs?zipcode=77406")
    p.wait_for_timeout(10000)
    let insta_sams = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(insta_sams)

    browser.close()
    print("")
    print("=== DONE ===")
}
