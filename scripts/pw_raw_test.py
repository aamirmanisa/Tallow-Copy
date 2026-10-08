#!/usr/bin/env python3
"""pw_raw_test.py — raw Playwright sync start test (no Camoufox)."""
from playwright.sync_api import sync_playwright

print("starting pw...", flush=True)
p = sync_playwright().start()
print("PW_START_OK", flush=True)
p.stop()
print("PW_STOP_OK", flush=True)
