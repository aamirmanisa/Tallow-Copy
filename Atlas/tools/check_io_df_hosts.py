#!/usr/bin/env python3
"""Check every host in the io-df rotation, in order, and say which one answers."""
import json
import sys
import urllib.error
import urllib.request

HOSTS = sys.argv[1] if len(sys.argv) > 1 else "/etc/atlas/io-df-hosts.txt"
PROBE = "/sales-by-week?client_code=848120&store_id=159&num_weeks=1"

hosts = [l.strip() for l in open(HOSTS) if l.strip() and not l.strip().startswith("#")]
winner = None
for h in hosts:
    try:
        with urllib.request.urlopen(h + PROBE, timeout=20) as r:
            d = json.loads(r.read())
            print(f"{h:42} 200 anchor={d.get('anchor_date')}")
            winner = winner or h
    except urllib.error.HTTPError as e:
        print(f"{h:42} {e.code} {e.read()[:70].decode('utf-8','replace')}")
    except Exception as e:
        print(f"{h:42} FAIL {type(e).__name__}")
print("winner:", winner or "none")
sys.exit(0 if winner else 1)
