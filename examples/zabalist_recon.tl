// zabalist_recon.tl — Tor-routed Tallow recon of zabalist.com /auth/login
// Purpose: map the Supabase magic-link + Google OAuth login form DOM.
// Run: TALLOW_TOR=1 ./target/debug/tallow run examples/zabalist_recon.tl

fn from_ok(res: String) -> String { "" + res }

@legal(basis: .public_data, purpose: "recon of public login form", personal_data: false,
       robots_txt: .respect, rate_limit: 1.per_second)
@cra_class(.default)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    let browser = match Browser.launch(true) {
        Ok(b) -> b
        Err(e) -> { print("FATAL launch: " + e.to_string()); return }
    }
    let page = match browser.new_page() {
        Ok(p) -> p
        Err(e) -> { print("FATAL new_page: " + e.to_string()); return }
    }
    page.set_viewport(1366, 900)
    page.apply_stealth_evasions() match { Ok(_) -> {} Err(e) -> {} }

    page.goto("https://www.zabalist.com/auth/login?signup=true")
    page.wait_for_timeout(12000)

    let title = from_ok(page.evaluate("document.title"))
    print("TITLE: " + title)
    let url = from_ok(page.evaluate("window.location.href"))
    print("URL: " + url)

    let body = from_ok(page.evaluate("document.body?document.body.innerText.substring(0,1200):'NO BODY'"))
    print("BODYTEXT: " + body)

    let inputs = from_ok(page.evaluate("JSON.stringify(Array.from(document.querySelectorAll('input')).map(function(el2) el2.name+':'+el2.type+':'+el2.id+':'+el2.placeholder))"))
    print("INPUTS: " + inputs)

    let iframes = from_ok(page.evaluate("JSON.stringify(Array.from(document.querySelectorAll('iframe')).map(function(f2) f2.src))"))
    print("IFRAMES: " + iframes)

    let forms = from_ok(page.evaluate("JSON.stringify(Array.from(document.querySelectorAll('form')).map(function(fm) fm.action+':'+fm.id+':'+fm.method))"))
    print("FORMS: " + forms)

    let buttons = from_ok(page.evaluate("JSON.stringify(Array.from(document.querySelectorAll('button')).map(function(b2) b2.textContent.substring(0,40)))"))
    print("BUTTONS: " + buttons)

    // Turnstile check
    let cf = from_ok(page.evaluate("document.querySelector('[name=\"cf-turnstile-response\"]')?'turnstile-present':'no-turnstile'"))
    print("TURNSTILE: " + cf)

    print("DONE")
    browser.close()
}
