#!/usr/bin/env python3
"""zabalist_tscheck.py — Turnstile widget state diagnostic + sitekey extraction."""
import os
import re
import time
from playwright.sync_api import sync_playwright

CAMOUFOX_BIN = os.path.expanduser(
    "~/.cache/camoufox/browsers/official/152.0.4-beta.28-924f3109/camoufox"
)
BASE = "https://www.zabalist.com"


def main() -> None:
    p = sync_playwright().start()
    browser = p.firefox.launch(
        executable_path=CAMOUFOX_BIN,
        headless=True,
        proxy={"server": "socks5://127.0.0.1:9050"},
        firefox_user_prefs={"network.proxy.socks_remote_dns": True},
    )
    ctx = browser.new_context(locale="en-US", timezone_id="America/Chicago",
                              viewport={"width": 1366, "height": 900})
    page = ctx.new_page()
    page.goto(f"{BASE}/auth/login?signup=true", timeout=90000, wait_until="domcontentloaded")
    time.sleep(10)

    # 1. dump turnstile-related script config from the page source
    html = page.content()
    for m in set(re.findall(r'0x[A-Za-z0-9]{20,}', html)):
        print("SITEKEY_IN_HTML:", m, flush=True)
    for m in set(re.findall(r'turnstile\.render[^;]{0,200}', html)):
        print("RENDER_CALL:", m[:220], flush=True)
    # inline scripts mentioning turnstile/sitekey
    for s in re.findall(r'<script[^>]*>(.*?)</script>', html, re.S):
        if 'turnstile' in s.lower() or 'sitekey' in s.lower():
            print("INLINE_SCRIPT:", s[:400], flush=True)

    # 2. iframes on the page
    for fr in page.frames:
        print("FRAME:", fr.url[:120], flush=True)

    # 3. screenshot the widget area
    page.screenshot(path="/mnt/Personal/Nixe/artifacts/zabalist/ts_widget.png")
    print("SHOT_SAVED", flush=True)

    # 4. widget state via its container class
    st = page.evaluate("() => { const el = document.querySelector('.cf-turnstile') || document.querySelector('[class*=cf-]'); return el ? el.className + ' | ' + (el.offsetHeight||0) : 'no-widget-el'; }")
    print("WIDGET_STATE:", st, flush=True)

    browser.close()
    p.stop()
    print("DONE", flush=True)


if __name__ == "__main__":
    main()
