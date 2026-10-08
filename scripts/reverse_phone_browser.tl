@legal(basis: .public_data, purpose: "reverse phone lookup", personal_data: false,
       robots_txt: .respect, rate_limit: 1.per_second)
@stealth(profile: .chrome_windows, evasions: .all)
@cra_class(.default)
fn main() {
    let pool = match BrowserPool.create(1, 30, true) {
        Ok(p) -> p
        Err(e) -> { print("FATAL_POOL"); return }
    }
    let page = match BrowserPool.acquire(pool) {
        Ok(p) -> p
        Err(e) -> { print("FATAL_ACQ"); return }
    }

    var names = ["THATSTHEM", "TPS", "WP"]
    var urls = ["https://thatsthem.com/phone/3462040209", "https://www.truepeoplesearch.com/results?phoneno=3462040209", "https://www.whitepages.com/phone/1-346-204-0209"]

    for i in [0, 1, 2] {
        let nm = names[i]
        let u = urls[i]
        page.goto(u)
        page.wait_for_timeout(12000)
        let html = "" + page.content()
        let title = "" + page.evaluate("document.title")
        print("=== SRC_START:" + nm + " ===")
        print("TITLE:" + title)
        print(html)
        print("=== SRC_END:" + nm + " ===")
    }

    BrowserPool.release(page)
}
