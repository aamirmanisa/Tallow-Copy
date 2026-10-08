@legal(basis: .public_data, purpose: "carrier lookup", personal_data: false,
       robots_txt: .respect, rate_limit: 1.per_second)
@stealth(profile: .chrome_windows, evasions: .all)
@cra_class(.default)
fn main() {
    let pool = match BrowserPool.create(1, 20, true) {
        Ok(p) -> p
        Err(e) -> { print("FATAL_POOL"); return }
    }
    let page = match BrowserPool.acquire(pool) {
        Ok(p) -> p
        Err(e) -> { print("FATAL_ACQ"); return }
    }

    page.goto("https://www.freecarrierlookup.com/")
    page.wait_for_timeout(6000)
    print("=== FCL_START ===")
    print("TITLE:" + "" + page.evaluate("document.title"))
    page.evaluate("document.getElementById('phonenum')?document.getElementById('phonenum').value='3462040209'||'ok':'nope'")
    page.evaluate("document.getElementById('lookup-form')?document.getElementById('lookup-form').submit():'nope'")
    page.wait_for_timeout(8000)
    let html = "" + page.content()
    print(html)
    print("=== FCL_END ===")
    BrowserPool.release(page)
}
