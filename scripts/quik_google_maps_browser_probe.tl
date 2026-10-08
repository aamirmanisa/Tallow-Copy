@legal(basis: .public_data, purpose: "browser scrape probe of public Google Maps listing for Quik Food Store", personal_data: false, robots_txt: .respect, rate_limit: 1.per_second)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    let url = "https://www.google.com/maps/search/Quik+Food+Store+1103+Lathrop+St+Ste+A+Houston+TX+77020"
    print("=== TALLOW_BROWSER_GOOGLE_MAPS_QUIK_PROBE ===")
    let browser = Browser.launch(true)
    let page = browser.new_page()
    page.set_viewport(1440, 1200)
    page.set_user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36")
    let nav_res = page.goto(url)
    match nav_res {
        Ok(nav) -> { print("nav=" + nav.status_code.to_string()) }
        Err(e) -> { print("nav_err=" + e) }
    }
    let title_res = page.title()
    match title_res {
        Ok(title) -> { print("title=" + title) }
        Err(e) -> { print("title_err=" + e) }
    }
    let body_res = page.evaluate("document.body ? document.body.innerText.slice(0, 5000) : 'NO_BODY'")
    match body_res {
        Ok(body_text) -> {
            print("body_text_len=" + body_text.len.to_string())
            print(body_text)
        }
        Err(e) -> { print("body_err=" + e) }
    }
    let extract_res = page.evaluate("JSON.stringify({title:document.title, url:location.href, h1:Array.from(document.querySelectorAll('h1')).map(x=>x.innerText), buttons:Array.from(document.querySelectorAll('button')).slice(0,80).map(x=>x.innerText).filter(Boolean), text:document.body.innerText.slice(0,3000)})")
    match extract_res {
        Ok(extract) -> {
            print("extract_len=" + extract.len.to_string())
            print(extract)
        }
        Err(e) -> { print("extract_err=" + e) }
    }
    browser.close()
}
