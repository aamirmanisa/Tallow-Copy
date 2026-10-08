#!/usr/bin/env python3
"""Recon Modisoft surface anonymously via Camoufox over Tor.

Probes: modisoft.com, modisoftinc.com (c-store/gas), crm.modisoft.com, modisoft.axomo.com/login,
shop.modisoft.com. Logs: egress IP (Tor), titles, visible text, script/API endpoints, and any
form endpoints. NOTHING touches a real IP. Read-only recon.
"""
from camoufox.sync_api import Camoufox
import json, time, sys

TOR_SOCKS = "socks5://127.0.0.1:9050"
TARGETS = [
    "https://modisoft.com/",
    "https://modisoftinc.com/",
    "https://crm.modisoft.com/",
    "https://modisoft.axomo.com/login",
    "https://shop.modisoft.com/",
]

with Camoufox(headless=True, proxy={"server": TOR_SOCKS}, geoip=True, humanize=False) as b:
    page = b.new_page()

    # OPSEC gate
    page.goto("https://check.torproject.org/api/ip", wait_until="domcontentloaded", timeout=60000)
    ip_info = json.loads(page.inner_text("body"))
    tz = page.evaluate("Intl.DateTimeFormat().resolvedOptions().timeZone")
    print(f"[opsec] IsTor={ip_info.get('IsTor')} exit={ip_info.get('IP')} tz={tz}")
    if not ip_info.get("IsTor"):
        print("!! NOT TOR — aborting"); sys.exit(2)

    for u in TARGETS:
        print(f"\n=== {u} ===")
        try:
            page.goto(u, wait_until="domcontentloaded", timeout=60000)
            time.sleep(3)
            title = page.title()
            print("title:", title)
            body = page.inner_text("body")[:1500].replace("\n", " | ")
            print("body:", body[:1200])
            # script/API endpoints
            srcs = page.eval_on_selector_all("script[src]", "els => els.map(e=>e.src)")
            print("scripts:", [s for s in srcs if 'modisoft' in s or 'api' in s.lower()][:6])
            # form actions
            forms = page.eval_on_selector_all("form", "els => els.map(e=>e.action||e.getAttribute('action'))")
            print("forms:", [f for f in forms if f][:6])
            # visible links matching finance/merchant/store
            links = page.eval_on_selector_all("a", "els => els.map(e=>e.href)") if True else []
            fin = [l for l in links if any(k in l.lower() for k in ('finance','merchant','store','api','integrat'))]
            print("notable links:", fin[:8])
        except Exception as e:
            print("ERR:", str(e)[:200])
