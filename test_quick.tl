@legal(basis: .public_data, purpose: "quick test", personal_data: false)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    let browser = Browser.launch(true)
    let page = browser.new_page()
    
    // Skip goto — just evaluate JS on blank page
    let title = page.title()
    print("Title (blank): {title}")
    
    // Navigate without waiting
    page.evaluate("window.location.href = 'https://example.com'")
    
    // Wait a bit then check
    page.evaluate("new Promise(r => setTimeout(r, 2000)).then(() => document.title)")
    
    let title2 = page.title()
    print("Title (after nav): {title2}")
    
    let text = page.evaluate("document.querySelector('h1')?.innerText || 'no h1'")
    print("H1 via JS: {text}")
    
    let html = page.evaluate("document.documentElement.outerHTML.length")
    print("HTML length: {html}")
    
    let msgs = page.console_messages()
    print("Console: {msgs}")
    
    browser.close()
}
