@legal(basis: .public_data, purpose: "testing console logs", personal_data: false)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("=== Console Log Test ===")
    
    let browser = Browser.launch(true) match {
        Ok(b) -> b
        Err(e) -> { print("FAIL: {e}"); return }
    }

    let page = browser.new_page() match {
        Ok(p) -> p
        Err(e) -> { print("FAIL: {e}"); return }
    }

    // Navigate to a page that has console output
    page.goto("https://example.com")

    // Execute JavaScript that logs to console
    let result = page.evaluate("console.log('Hello from Tallow!'); document.title")
    print("Evaluate result: {result}")

    // Check if we can capture console messages
    let result2 = page.evaluate("console.warn('Warning from Tallow'); console.error('Error from Tallow'); 'done'")
    print("Console test: {result2}")

    // Get page content to verify it loaded
    let content = page.content()
    print("Has content: {len(content) > 0}")

    browser.close()
    print("=== Done ===")
}
