#!/usr/bin/env python3
"""zabalist_camoufox.py — max-stealth signup flow for zabalist.com/auth/login.

Camoufox (patched Firefox) over Tor: fingerprint stealth + IP anonymity.
Validates: Turnstile auto-solve, magic-link form submit mechanics, result state.

Usage: python3 zabalist_camoufox.py [email]
"""
import sys
import time
from camoufox.sync_api import Camoufox

EMAIL = sys.argv[1] if len(sys.argv) > 1 else "test@example.com"
BASE = "https://www.zabalist.com"


def main() -> None:
    with Camoufox(
        headless=True,
        proxy={"server": "socks5://127.0.0.1:9050"},
        geoip=True,
        humanize=False,
    ) as browser:
        page = browser.new_page()
        page.goto(f"{BASE}/auth/login?signup=true", timeout=90000, wait_until="domcontentloaded")
        time.sleep(8)

        print("TITLE:", page.title())
        print("URL:", page.url)

        # email input (magic-link form)
        email_sel = 'input[type="email"]'
        if not page.locator(email_sel).count():
            print("NO EMAIL INPUT"); print(page.inner_text("body")[:600]); return
        page.locator(email_sel).first.fill(EMAIL)
        time.sleep(1)
        print("EMAIL_VALUE:", page.locator(email_sel).first.input_value())

        # terms checkbox
        cb = page.locator('input[type="checkbox"]').first
        if cb.count():
            try:
                cb.check(timeout=5000)
                print("CHECKBOX: checked")
            except Exception as e:
                print("CHECKBOX: err", str(e)[:120])
        time.sleep(1)

        # Turnstile solve poll
        ts = page.locator('[name="cf-turnstile-response"]')
        tok = ""
        for i in range(14):  # up to ~70s
            time.sleep(5)
            try:
                tok = ts.input_value() or ""
            except Exception:
                tok = ""
            print(f"POLL {i+1} token_len={len(tok)}")
            if len(tok) > 40:
                break
        print("TOKEN_OK" if len(tok) > 40 else "TOKEN_MISSING")

        # submit
        btn = page.locator('form button[type="submit"]').first
        print("SUBMIT_DISABLED:", btn.is_disabled())
        try:
            btn.click(timeout=8000)
            print("SUBMIT: clicked")
        except Exception as e:
            print("SUBMIT: err", str(e)[:150])
        time.sleep(8)

        print("AFTER_SUBMIT:", page.inner_text("body")[:700].replace("\n", " | "))
        cookies = page.context.cookies()
        print("COOKIES:", [(c["name"], c["value"][:20]) for c in cookies])
        print("DONE")


if __name__ == "__main__":
    main()
