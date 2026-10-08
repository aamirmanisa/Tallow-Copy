#!/usr/bin/env python3
"""Secure & private search: SearXNG (Tor-routed) + Camoufox stealth browser verification.

Layer 1: SearXNG self-hosted meta-search (localhost:8080) -> Tor HTTP bridge (8118) -> Tor (9050)
         Engines forced to bing+marginalia (DDG suspends Tor exits).
Layer 2 (optional --visit): Camoufox stealth browser, fresh fingerprint per launch,
         geoip=True so tz/locale match the exit node. Verifies IsTor before fetching.
"""
import json
import sys
import time
import urllib.parse
import urllib.request

SEARXNG = "http://localhost:8080"
TOR_SOCKS = "socks5://127.0.0.1:9050"
ENGINES = "bing,marginalia"  # DDG suspends Tor exits; bing works through the bridge


def searxng_search(query: str, limit: int = 10) -> list[dict]:
    url = f"{SEARXNG}/search?q={urllib.parse.quote(query)}&format=json&engines={ENGINES}&language=en"
    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"})
    with urllib.request.urlopen(req, timeout=90) as r:
        data = json.loads(r.read().decode())
    unrespo = data.get("unresponsive_engines", [])
    if unrespo:
        print(f"[warn] unresponsive engines: {unrespo}", file=sys.stderr)
    return [
        {"title": x.get("title", ""), "url": x.get("url", ""), "snippet": (x.get("content") or "")[:250]}
        for x in data.get("results", [])[:limit]
    ]


def camoufox_visit(urls: list[str]) -> list[dict]:
    from camoufox.sync_api import Camoufox

    results = []
    with Camoufox(headless=True, proxy={"server": TOR_SOCKS}, geoip=True, humanize=False) as b:
        page = b.new_page()
        page.goto("https://check.torproject.org/api/ip", wait_until="domcontentloaded", timeout=60000)
        ip_info = json.loads(page.inner_text("body"))
        if not ip_info.get("IsTor"):
            print(f"!! OPSEC FAIL — browser egress is NOT Tor: {ip_info}", file=sys.stderr)
            raise SystemExit(2)
        tz = page.evaluate("Intl.DateTimeFormat().resolvedOptions().timeZone")
        print(f"[opsec] exit={ip_info['IP']} IsTor=True tz={tz}", file=sys.stderr)

        for u in urls:
            try:
                page.goto(u, wait_until="domcontentloaded", timeout=90000)
                time.sleep(2)
                results.append({"url": u, "title": page.title(), "body_excerpt": page.inner_text("body")[:3000]})
            except Exception as e:
                results.append({"url": u, "error": str(e)[:200]})
    return results


if __name__ == "__main__":
    query = sys.argv[1] if len(sys.argv) > 1 else "test"
    limit = int(sys.argv[2]) if len(sys.argv) > 2 else 10
    visit = "--visit" in sys.argv

    hits = searxng_search(query, limit)
    out = {"via": "searxng+tor", "query": query, "count": len(hits), "results": hits}

    if visit and hits:
        urls = [h["url"] for h in hits[:5]]
        out["visited"] = camoufox_visit(urls)

    print(json.dumps(out, indent=1))
