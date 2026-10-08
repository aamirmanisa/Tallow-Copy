#!/usr/bin/env python3
"""zabalist_raw.py — zabalist signup via raw Playwright + Camoufox patched Firefox over Tor.

Skips the broken Camoufox sync_api wrapper (hangs pre-launch); launches the patched
firefox binary directly. Validates Turnstile solve + magic-link submit mechanics.

Usage: python3 zabalist_raw.py [email]
"""
import os
import sys
import time
from playwright.sync_api import sync_playwright

CAMOUFOX_BIN = os.path.expanduser(
    "~/.cache/camoufox/browsers/official/152.0.4-beta.28-924f3109/camoufox"
)
EMAIL = sys.argv[1] if len(sys.argv) > 1 else "test@example.com"
BASE = "https://www.zabalist.com"

PREFS = {
    "network.proxy.socks_remote_dns": True,
    "privacy.resistFingerprinting": False,          # Camoufox patches handle this better than RFP
    "browser.startup.page": 0,
    "browser.shell.checkDefaultBrowser": False,
    "datareporting.policy.dataSubmissionEnabled": False,
}


def main() -> None:
    p = sync_playwright().start()
    browser = p.firefox.launch(
        executable_path=CAMOUFOX_BIN,
        headless=True,
        proxy={"server": "socks5://127.0.0.1:9050"},
        firefox_user_prefs=PREFS,
    )
    ctx = browser.new_context(
        locale="en-US",
        timezone_id="America/Chicago",
        viewport={"width": 1366, "height": 900},
    )
    page = ctx.new_page()

    page.goto(f"{BASE}/auth/login?signup=true", timeout=90000, wait_until="domcontentloaded")
    time.sleep(8)
    print("TITLE:", page.title(), flush=True)
    print("URL:", page.url, flush=True)

    email_sel = 'input[type="email"]'
    print("EMAIL_INPUTS:", page.locator(email_sel).count(), flush=True)
    if page.locator(email_sel).count():
        page.locator(email_sel).first.fill(EMAIL)
        time.sleep(1)
        print("EMAIL_VALUE:", page.locator(email_sel).first.input_value(), flush=True)

    cb = page.locator('input[type="checkbox"]').first
    if cb.count():
        try:
            cb.check(timeout=5000)
            print("CHECKBOX: checked", flush=True)
        except Exception as e:
            print("CHECKBOX: err", str(e)[:120], flush=True)
    time.sleep(1)

    ts = page.locator('[name="cf-turnstile-response"]')
    tok = ""
    for i in range(14):
        time.sleep(5)
        try:
            tok = ts.input_value() or ""
        except Exception:
            tok = ""
        print(f"POLL {i+1} token_len={len(tok)}", flush=True)
        if len(tok) > 40:
            break
    print("TOKEN_OK" if len(tok) > 40 else "TOKEN_MISSING", flush=True)

    btn = page.locator('form button[type="submit"]').first
    print("SUBMIT_DISABLED:", btn.is_disabled(), flush=True)
    try:
        btn.click(timeout=8000)
        print("SUBMIT: clicked", flush=True)
    except Exception as e:
        print("SUBMIT: err", str(e)[:150], flush=True)
    time.sleep(8)

    print("AFTER_SUBMIT:", page.inner_text("body")[:600].replace("\n", " | "), flush=True)
    print("COOKIES:", [(c["name"], c["value"][:20]) for c in ctx.cookies()], flush=True)

    browser.close()
    p.stop()
    print("DONE", flush=True)


if __name__ == "__main__":
    main()
