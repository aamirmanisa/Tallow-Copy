#!/usr/bin/env python3
"""pw_firefox_test.py — raw Playwright Firefox launch using Camoufox's patched build."""
import os
from playwright.sync_api import sync_playwright

CAMOUFOX_BIN = os.path.expanduser(
    "~/.cache/camoufox/browsers/official/152.0.4-beta.28-924f3109/camoufox"
)

print("exists:", os.path.exists(CAMOUFOX_BIN), flush=True)
print("starting pw...", flush=True)
p = sync_playwright().start()
print("launching firefox...", flush=True)
browser = p.firefox.launch(
    executable_path=CAMOUFOX_BIN,
    headless=True,
    proxy={"server": "socks5://127.0.0.1:9050"},
    firefox_user_prefs={"network.proxy.socks_remote_dns": True},
)
print("FIREFOX_LAUNCHED", flush=True)
page = browser.new_page()
page.goto("https://api.ipify.org", timeout=90000, wait_until="domcontentloaded")
print("IP:", page.inner_text("body").strip()[:80], flush=True)
browser.close()
p.stop()
print("DONE", flush=True)
