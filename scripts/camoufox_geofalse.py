#!/usr/bin/env python3
"""camoufox_geofalse.py — Camoufox sync_api boot test with geoip=False (skips IP lookup)."""
import time
from camoufox.sync_api import Camoufox

print("booting (geoip=False)...", flush=True)
t0 = time.time()
with Camoufox(
    headless=True,
    proxy={"server": "socks5://127.0.0.1:9050"},
    geoip=False,
    humanize=False,
    timezone_id="America/Chicago",
    locale="en-US",
) as browser:
    print(f"launched in {time.time()-t0:.1f}s", flush=True)
    page = browser.new_page()
    page.goto("https://api.ipify.org", timeout=90000, wait_until="domcontentloaded")
    print("IP:", page.inner_text("body").strip()[:80], flush=True)
print("DONE", flush=True)
