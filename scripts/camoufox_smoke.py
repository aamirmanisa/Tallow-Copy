#!/usr/bin/env python3
"""camoufox_smoke.py — boot + egress smoke test for Camoufox over Tor."""
from camoufox.sync_api import Camoufox

print("booting...", flush=True)
with Camoufox(headless=True, proxy={"server": "socks5://127.0.0.1:9050"}, geoip=True, humanize=False) as browser:
    print("launched", flush=True)
    page = browser.new_page()
    page.goto("about:blank", timeout=30000)
    print("blank ok", flush=True)
    page.goto("https://api.ipify.org", timeout=90000, wait_until="domcontentloaded")
    print("IP:", page.inner_text("body").strip()[:80], flush=True)
print("SMOKE DONE", flush=True)
