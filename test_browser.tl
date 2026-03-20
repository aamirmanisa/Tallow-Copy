@legal(basis: .public_data, purpose: "testing all browser fixes", personal_data: false)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("=== Tallow Browser — Full Test ===")

    let browser = Browser.launch(true)
    print("1. Browser launched: {browser}")

    let page = browser.new_page()
    print("2. Page created: {page}")

    let nav = page.goto("https://example.com")
    print("3. Navigation: {nav}")

    let title = page.title()
    print("4. Title: {title}")

    let url = page.url()
    print("5. URL: {url}")

    let content = page.content()
    let content_len = len(content)
    print("6. Content length: {content_len} chars")

    let h1 = page.query_selector("h1")
    print("7. H1 element: {h1}")

    let text = h1.text()
    print("8. H1 text: {text}")

    let js_result = page.evaluate("document.querySelectorAll('p').length")
    print("9. Paragraph count: {js_result}")

    let js_result2 = page.evaluate("console.log('Hello from Tallow!'); console.warn('Test warning'); 42")
    print("10. JS eval: {js_result2}")

    let console = page.console_messages()
    print("11. Console messages: {console}")

    browser.close()
    print("=== All Tests Complete ===")
}
