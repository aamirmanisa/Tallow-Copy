// mbs_browser_recon.tl — MBS storefront deep browser recon
//
// Uses a headless Tallow browser to extract:
//   - __NEXT_DATA__ embedded JSON (server-side props, product data, config)
//   - All API endpoints called by the page (via performance resource entries)
//   - Medusa publishable API key (embedded in JS bundles)
//   - Cookies, localStorage, sessionStorage
//   - All script/chunk URLs loaded
//   - JS bundle source scan for tokens, keys, endpoints
//   - Raw fetch of each discovered API endpoint
//
// Outputs:
//   mbs_recon_next_data.json       embedded Next.js server-side props
//   mbs_recon_api_calls.txt        every API endpoint the page calls
//   mbs_recon_cookies.txt          all cookies set
//   mbs_recon_storage.txt          localStorage / sessionStorage keys+values
//   mbs_recon_scripts.txt          all JS bundle URLs loaded
//   mbs_recon_api_responses.jsonl  responses from discovered public endpoints
//   mbs_recon_tokens.txt           any keys/tokens found in JS source

const BASE = "https://mbs-storefront-blue.vercel.app"

fn squash(s: String) -> String {
    var out = s.replace("\n", " ").replace("\r", " ").replace("\t", " ")
    var last = ""
    while out != last {
        last = out
        out = out.replace("  ", " ")
    }
    out.trim()
}

fn json_esc(s: String) -> String {
    s.replace("\\", "\\\\")
     .replace("\"", "\\\"")
     .replace("\r", " ")
     .replace("\n", " ")
     .replace("\t", " ")
}

fn ev(page: String, js: String) -> String {
    let res = page.evaluate(js)
    "" + res
}

@legal(
    basis: .public_data,
    purpose: "storefront reconnaissance and API discovery",
    personal_data: false,
    robots_txt: .respect,
    rate_limit: 1.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("=== MBS BROWSER RECON ===")
    print("Target: {BASE}")
    print("")

    let browser = Browser.launch(true)
    let page    = browser.new_page()

    page.set_viewport(1440, 900) match { Ok(_) -> {} Err(_) -> {} }
    page.set_user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36") match { Ok(_) -> {} Err(_) -> {} }

    // Enable network interception before loading anything
    page.intercept_requests(true, "*") match {
        Ok(_)  -> print("[init] Request interception enabled")
        Err(e) -> print("[init] Interception warn: {e}")
    }

    // ── Phase 1: Load homepage, capture __NEXT_DATA__ ────────────────────────

    print("")
    print("[1/6] Loading homepage — capturing __NEXT_DATA__ and API calls...")

    page.goto(BASE) match {
        Ok(_)  -> {}
        Err(e) -> { print("  goto error: {e}") }
    }

    page.wait_for_selector("main, #__NEXT_DATA__, body") match { Ok(_) -> {} Err(_) -> {} }

    // ── __NEXT_DATA__ (embedded Next.js server-side props) ──────────────────
    let next_data = ev(page, "document.getElementById('__NEXT_DATA__') ? document.getElementById('__NEXT_DATA__').textContent : 'NOT_FOUND'")
    print("  __NEXT_DATA__ length: {next_data.len}")
    write_file("mbs_recon_next_data.json", next_data) match {
        Ok(_)  -> print("  mbs_recon_next_data.json saved")
        Err(e) -> print("  write error: {e}")
    }

    // ── API endpoints called (performance resource entries) ──────────────────
    let perf_js = "JSON.stringify(performance.getEntriesByType('resource').map(function(e)\{return \{url:e.name,type:e.initiatorType,duration:Math.round(e.duration)\}\}))"
    let perf_raw = ev(page, perf_js)
    print("  Performance entries length: {perf_raw.len}")

    // Parse URLs from the JSON array by splitting
    var api_calls: []String = []
    let perf_parts = perf_raw.split("\"url\":\"")
    var pi = 1
    while pi < perf_parts.len {
        let piece = perf_parts[pi]
        var end = piece.len
        var ci = 0
        while ci < piece.len {
            let ch = piece.substring(ci, ci + 1)
            if ch == "\"" {
                end = ci
                ci = piece.len
            }
            ci = ci + 1
        }
        let url = piece.substring(0, end)
        if url.len > 5 && !api_calls.contains(url) {
            api_calls = api_calls.push(url)
        }
        pi = pi + 1
    }
    print("  Found {api_calls.len} unique resource URLs")

    // ── Script URLs ──────────────────────────────────────────────────────────
    let scripts_js = "JSON.stringify(Array.from(document.querySelectorAll('script[src]')).map(function(s)\{return s.src\}))"
    let scripts_raw = ev(page, scripts_js)
    var script_urls: []String = []
    let script_parts = scripts_raw.split("\"")
    var si = 0
    while si < script_parts.len {
        let part = script_parts[si]
        if part.contains("http") && part.contains("/_next/") {
            if !script_urls.contains(part) {
                script_urls = script_urls.push(part)
            }
        }
        si = si + 1
    }
    print("  Found {script_urls.len} JS bundle URLs")

    // ── Cookies ──────────────────────────────────────────────────────────────
    let cookie_str = ev(page, "document.cookie")
    print("  Cookies: {cookie_str.len} chars")

    let cookies_res = page.get_cookies()
    let cookies_json = "" + cookies_res
    print("  get_cookies() returned {cookies_json.len} chars")

    // ── localStorage / sessionStorage ────────────────────────────────────────
    let ls_js = "JSON.stringify(Object.keys(localStorage))"
    let ss_js = "JSON.stringify(Object.keys(sessionStorage))"
    let ls_keys = ev(page, ls_js)
    let ss_keys = ev(page, ss_js)
    print("  localStorage keys: {ls_keys}")
    print("  sessionStorage keys: {ss_keys}")

    // Get values for each localStorage key
    var storage_out = "=== localStorage ===\n"
    let ls_parts = ls_keys.replace("[", "").replace("]", "").split(",")
    for kpart in ls_parts {
        let k = kpart.replace("\"", "").trim()
        if k.len > 0 {
            let val_js = "localStorage.getItem('" + k + "')"
            let val = ev(page, val_js)
            storage_out = storage_out + k + ": " + val + "\n"
        }
    }
    storage_out = storage_out + "\n=== sessionStorage ===\n"
    let ss_parts = ss_keys.replace("[", "").replace("]", "").split(",")
    for kpart in ss_parts {
        let k = kpart.replace("\"", "").trim()
        if k.len > 0 {
            let val_js = "sessionStorage.getItem('" + k + "')"
            let val = ev(page, val_js)
            storage_out = storage_out + k + ": " + val + "\n"
        }
    }

    write_file("mbs_recon_storage.txt", storage_out) match {
        Ok(_)  -> print("  mbs_recon_storage.txt saved")
        Err(e) -> print("  write error: {e}")
    }
    write_file("mbs_recon_cookies.txt", "document.cookie:\n" + cookie_str + "\n\nget_cookies():\n" + cookies_json) match {
        Ok(_)  -> print("  mbs_recon_cookies.txt saved")
        Err(_) -> {}
    }

    // ── Phase 2: Scan JS bundles for tokens, API keys, endpoints ────────────

    print("")
    print("[2/6] Scanning JS bundles for tokens, keys, and endpoints...")

    var tokens_out = "=== MBS JS Bundle Token/Key Scan ===\n\n"
    var api_endpoints_found: []String = []

    // Scan the main page source first
    let page_html = page.content() match {
        Ok(h)  -> h
        Err(_) -> ""
    }
    let page_src = "" + page_html

    // Look for Medusa publishable key pattern (pk_...)
    if page_src.contains("pk_") {
        let pk_parts = page_src.split("pk_")
        var pki = 1
        while pki < pk_parts.len {
            let piece = pk_parts[pki]
            var end = piece.len
            var ci = 0
            while ci < piece.len {
                let ch = piece.substring(ci, ci + 1)
                if ch == "\"" || ch == "'" || ch == "`" || ch == " " || ch == "," {
                    end = ci
                    ci = piece.len
                }
                ci = ci + 1
            }
            let token = "pk_" + piece.substring(0, end)
            if token.len > 5 && !tokens_out.contains(token) {
                tokens_out = tokens_out + "Medusa publishable key: " + token + "\n"
                print("  *** FOUND publishable key: {token}")
            }
            pki = pki + 1
        }
    }

    // Look for NEXT_PUBLIC_ env vars exposed in page
    let env_markers = ["NEXT_PUBLIC_MEDUSA_BACKEND_URL", "NEXT_PUBLIC_BASE_URL", "NEXT_PUBLIC_API_URL", "NEXT_PUBLIC_STRIPE", "NEXT_PUBLIC_PAYPAL", "NEXT_PUBLIC_ALGOLIA", "NEXT_PUBLIC_SEARCH"]
    for marker in env_markers {
        if page_src.contains(marker) {
            let parts = page_src.split(marker)
            if parts.len > 1 {
                let after = parts[1]
                var end = 200
                if after.len < 200 { end = after.len }
                let context = squash(after.substring(0, end))
                tokens_out = tokens_out + "\n" + marker + ":\n  " + context + "\n"
                print("  Found: {marker}")
            }
        }
    }

    // Look for backend URL patterns
    let url_markers = ["railway.app", "medusa", "backend", "api."]
    for marker in url_markers {
        if page_src.contains(marker) {
            let parts = page_src.split(marker)
            var mi = 0
            while mi < parts.len && mi < 5 {
                if mi > 0 {
                    let before = parts[mi - 1]
                    var start = 0
                    if before.len > 80 { start = before.len - 80 }
                    let ctx = squash(before.substring(start, before.len))
                    tokens_out = tokens_out + "\n[" + marker + " context]: ..." + ctx + marker + "...\n"
                }
                mi = mi + 1
            }
        }
    }

    // Fetch and scan the main Next.js app chunk for config
    print("  Scanning JS bundles ({script_urls.len} files)...")
    var scanned = 0
    for bundle_url in script_urls {
        if scanned >= 5 { continue }  // limit to first 5 bundles
        if !bundle_url.contains("main") && !bundle_url.contains("app") && !bundle_url.contains("framework") && !bundle_url.contains("chunks/pages") {
            continue
        }

        let bundle_res = fetch(bundle_url)
        let bundle_src = bundle_res match {
            Ok(r)  -> r.text()
            Err(_) -> ""
        }

        if bundle_src.len < 100 { continue }
        scanned = scanned + 1
        print("  Scanning: {bundle_url.substring(bundle_url.len - 60, bundle_url.len)}")

        // Search for publishable key
        if bundle_src.contains("pk_") {
            let pk_parts = bundle_src.split("pk_")
            var pki = 1
            while pki < pk_parts.len {
                let piece = pk_parts[pki]
                var end = piece.len
                var ci = 0
                while ci < piece.len {
                    let ch = piece.substring(ci, ci + 1)
                    if ch == "\"" || ch == "'" || ch == "`" || ch == " " || ch == "," || ch == ";" {
                        end = ci
                        ci = piece.len
                    }
                    ci = ci + 1
                }
                let token = "pk_" + piece.substring(0, end)
                if token.len > 8 && !tokens_out.contains(token) {
                    tokens_out = tokens_out + "\nBundle publishable key: " + token + "\n  Source: " + bundle_url + "\n"
                    print("  *** FOUND publishable key in bundle: {token}")
                }
                pki = pki + 1
            }
        }

        // Search for backend URL
        for marker in env_markers {
            if bundle_src.contains(marker) {
                let parts = bundle_src.split(marker)
                if parts.len > 1 {
                    let after = squash(parts[1].substring(0, 150))
                    tokens_out = tokens_out + "\n[Bundle] " + marker + ": " + after + "\n"
                    print("  Found in bundle: {marker}")
                }
            }
        }

        // Collect any https://bucket-production URLs in bundles
        if bundle_src.contains("bucket-production") {
            let bp_parts = bundle_src.split("bucket-production")
            var bpi = 1
            while bpi < bp_parts.len {
                let piece = bp_parts[bpi]
                var end = piece.len
                var ci = 0
                while ci < piece.len {
                    let ch = piece.substring(ci, ci + 1)
                    if ch == "\"" || ch == "'" || ch == "`" || ch == " " {
                        end = ci
                        ci = piece.len
                    }
                    ci = ci + 1
                }
                let ep = "https://bucket-production" + piece.substring(0, end)
                if !api_endpoints_found.contains(ep) {
                    api_endpoints_found = api_endpoints_found.push(ep)
                }
                bpi = bpi + 1
            }
        }
    }

    write_file("mbs_recon_tokens.txt", tokens_out) match {
        Ok(_)  -> print("  mbs_recon_tokens.txt saved")
        Err(e) -> print("  write error: {e}")
    }

    // ── Phase 3: Hit each category page, gather all API calls ───────────────

    print("")
    print("[3/6] Visiting each product page — capturing all API requests...")

    let pages_to_visit = [
        "{BASE}/",
        "{BASE}/products",
        "{BASE}/products/flower/classic",
        "{BASE}/products/flower/exotic",
        "{BASE}/products/pre-rolls/thc-a",
        "{BASE}/about",
        "{BASE}/apply",
        "{BASE}/coas",
    ]

    for visit_url in pages_to_visit {
        print("  → {visit_url}")
        page.goto(visit_url) match { Ok(_) -> {} Err(_) -> {} }
        page.wait_for_selector("main, body") match { Ok(_) -> {} Err(_) -> {} }

        let perf2 = ev(page, "JSON.stringify(performance.getEntriesByType('resource').map(function(e)\{return e.name\}))")
        let pp = perf2.split("\"")
        var ppi = 0
        while ppi < pp.len {
            let u = pp[ppi]
            if u.len > 10 && u.contains("http") {
                if u.contains("railway") || u.contains("medusa") || u.contains("/store/") || u.contains("/api/") {
                    if !api_calls.contains(u) {
                        api_calls = api_calls.push(u)
                        print("    + API: {u}")
                    }
                }
            }
            ppi = ppi + 1
        }
    }

    // ── Phase 4: Write API call log ──────────────────────────────────────────

    print("")
    print("[4/6] Writing API call log...")

    var api_log = "=== MBS API ENDPOINTS DISCOVERED ===\n\n"
    api_log = api_log + "Total unique URLs: {api_calls.len}\n\n"

    var api_interesting: []String = []
    for u in api_calls {
        api_log = api_log + u + "\n"
        if u.contains("/store/") || u.contains("/api/") || u.contains("railway") || u.contains("medusa") {
            if !api_interesting.contains(u) {
                api_interesting = api_interesting.push(u)
            }
        }
    }

    api_log = api_log + "\n\n=== INTERESTING (medusa/railway/store/api) ===\n"
    for u in api_interesting {
        api_log = api_log + u + "\n"
    }

    write_file("mbs_recon_api_calls.txt", api_log) match {
        Ok(_)  -> print("  mbs_recon_api_calls.txt saved ({api_calls.len} URLs, {api_interesting.len} interesting)")
        Err(e) -> print("  write error: {e}")
    }
    write_file("mbs_recon_scripts.txt", scripts_raw) match {
        Ok(_)  -> print("  mbs_recon_scripts.txt saved")
        Err(_) -> {}
    }

    // ── Phase 5: Hit each interesting API endpoint directly ─────────────────

    print("")
    print("[5/6] Probing discovered public API endpoints...")

    var api_responses = ""
    var probed = 0

    for endpoint in api_interesting {
        // Only probe GET-able endpoints (not assets)
        if endpoint.contains(".js") || endpoint.contains(".css") || endpoint.contains(".png") || endpoint.contains(".jpg") || endpoint.contains(".woff") {
            continue
        }
        if probed >= 20 { continue }

        print("  → {endpoint}")
        let resp = fetch(endpoint)
        resp match {
            Ok(r) -> {
                let status = r.status
                let body = r.text()
                let preview = if body.len > 500 { body.substring(0, 500) } else { body }
                api_responses = api_responses + "\{\"url\":\"{json_esc(endpoint)}\",\"status\":{status},\"body\":\"{json_esc(preview)}\"\}\n"
                print("    status={status} body_len={body.len}")
                probed = probed + 1
            }
            Err(e) -> {
                api_responses = api_responses + "\{\"url\":\"{json_esc(endpoint)}\",\"status\":0,\"error\":\"{json_esc(e)}\"\}\n"
            }
        }
    }

    // Also probe common Medusa store endpoints with any publishable key found
    let medusa_base = "https://bucket-production-c5c0.up.railway.app"
    let store_endpoints = [
        "/store/products",
        "/store/products?limit=100",
        "/store/collections",
        "/store/regions",
        "/store/shipping-options",
        "/store/product-categories",
        "/health",
        "/store/products?expand=variants,prices",
    ]

    print("  Probing Medusa store API directly...")
    for ep in store_endpoints {
        let full_url = medusa_base + ep
        print("  → {full_url}")
        let resp = fetch(full_url)
        resp match {
            Ok(r) -> {
                let status = r.status
                let body = r.text()
                let preview = if body.len > 800 { body.substring(0, 800) } else { body }
                api_responses = api_responses + "\{\"url\":\"{json_esc(full_url)}\",\"status\":{status},\"body\":\"{json_esc(preview)}\"\}\n"
                print("    status={status} len={body.len}")
            }
            Err(e) -> {
                print("    error: {e}")
                api_responses = api_responses + "\{\"url\":\"{json_esc(full_url)}\",\"status\":0,\"error\":\"{json_esc(e)}\"\}\n"
            }
        }
    }

    write_file("mbs_recon_api_responses.jsonl", api_responses) match {
        Ok(_)  -> print("  mbs_recon_api_responses.jsonl saved")
        Err(e) -> print("  write error: {e}")
    }

    // ── Phase 6: Apply page — capture full form + network calls ─────────────

    print("")
    print("[6/6] Loading /apply page — capturing form structure and API...")

    page.goto("{BASE}/apply") match { Ok(_) -> {} Err(_) -> {} }
    page.wait_for_selector("form, main") match { Ok(_) -> {} Err(_) -> {} }

    let apply_next = ev(page, "document.getElementById('__NEXT_DATA__') ? document.getElementById('__NEXT_DATA__').textContent : ''")
    let apply_html = page.content() match { Ok(h) -> h Err(_) -> "" }
    let apply_src = "" + apply_html

    // Get all input names/types
    let inputs_js = "JSON.stringify(Array.from(document.querySelectorAll('input,select,textarea')).map(function(el)\{return \{name:el.name,type:el.type,placeholder:el.placeholder,required:el.required\}\}))"
    let inputs = ev(page, inputs_js)

    // Get form action
    let form_js = "Array.from(document.querySelectorAll('form')).map(function(f)\{return \{action:f.action,method:f.method\}\}).join('|')"
    let forms = ev(page, form_js)

    // Check what API the form submits to
    let apply_api_calls = ev(page, "JSON.stringify(performance.getEntriesByType('resource').map(function(e)\{return e.name\}).filter(function(u)\{return u.includes('railway') || u.includes('/api/')\}))")

    var apply_out = "=== /apply PAGE ANALYSIS ===\n\n"
    apply_out = apply_out + "Form action/method:\n" + forms + "\n\n"
    apply_out = apply_out + "Input fields:\n" + inputs + "\n\n"
    apply_out = apply_out + "API calls on page load:\n" + apply_api_calls + "\n\n"
    apply_out = apply_out + "__NEXT_DATA__ length: " + apply_next.len + "\n\n"
    if apply_next.len > 10 {
        apply_out = apply_out + "__NEXT_DATA__:\n" + apply_next + "\n"
    }

    write_file("mbs_recon_apply_page.txt", apply_out) match {
        Ok(_)  -> print("  mbs_recon_apply_page.txt saved")
        Err(e) -> print("  write error: {e}")
    }

    // ── Done ─────────────────────────────────────────────────────────────────

    browser.close()
    print("")
    print("=== RECON COMPLETE ===")
    print("  mbs_recon_next_data.json      embedded Next.js server props")
    print("  mbs_recon_api_calls.txt       all resource URLs captured")
    print("  mbs_recon_tokens.txt          API keys / tokens found")
    print("  mbs_recon_cookies.txt         cookies")
    print("  mbs_recon_storage.txt         localStorage / sessionStorage")
    print("  mbs_recon_scripts.txt         JS bundle URLs")
    print("  mbs_recon_api_responses.jsonl API endpoint responses")
    print("  mbs_recon_apply_page.txt      /apply form analysis")
}
