#!/usr/bin/env python3
"""Prove the full secure-stack: Camoufox over Tor visiting a page, with OPSEC verification."""
from camoufox.sync_api import Camoufox
import json

TOR_SOCKS = "socks5://127.0.0.1:9050"

with Camoufox(headless=True, proxy={"server": TOR_SOCKS}, geoip=True, humanize=False) as b:
    page = b.new_page()
    # 1. OPSEC: browser egress must be a Tor exit
    page.goto("https://check.torproject.org/api/ip", wait_until="domcontentloaded", timeout=60000)
    ip_info = json.loads(page.inner_text("body"))
    tz = page.evaluate("Intl.DateTimeFormat().resolvedOptions().timeZone")
    lang = page.evaluate("navigator.language")
    print(f"[opsec] IsTor={ip_info.get('IsTor')} exit={ip_info.get('IP')} tz={tz} lang={lang}")
    # 2. Real visit
    page.goto("https://www.hoodline.com/2026/06/1-200-new-homes-on-the-horizon-as-canvas-community-targets-seguin-s-commuter-crowd/",
              wait_until="domcontentloaded", timeout=90000)
    import time; time.sleep(3)
    body = page.inner_text("body")[:2500]
    print("[page]", page.title())
    print(body)
