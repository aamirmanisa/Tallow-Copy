"""A stand-in for txstore, shaped exactly like the live payloads."""
import json, urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

STORES = [
    {"key":"848120:159","cc":"848120","sid":"159","name":"Alba Pit Stop","city":"ALBA","biz":"Retailer - Convenience Store",
     "zip":"75410","lat":32.79,"lon":-95.63,"closed":False,"anchor":"2026-10-22",
     "v":[3842.46,3799.57,3647.50,3520.71,30294.34,29850.95,129018.97,126981.72,1284824.84,1268774.54],"depts":[0,1,2]},
    {"key":"161736:86","cc":"161736","sid":"86","name":"Santa Fe Grocery","city":"ALVIN","biz":"Retailer  - Grocery Store",
     "zip":"77511","lat":29.4,"lon":-95.2,"closed":False,"anchor":"2026-10-25",
     "v":[4100.00,900.00,4000.00,880.00,31000.00,7000.00,140000.00,30000.00,573355.68,98000.00],"depts":[0,1]},
    {"key":"900001:1","cc":"900001","sid":"1","name":"Closed Mart","city":"ALVIN","biz":"Convenience Store",
     "zip":"77511","lat":29.4,"lon":-95.2,"closed":True,"anchor":"2026-08-01",
     "v":[0,0,0,0,0,0,0,0,0,0],"depts":[]},
]
META = {"generated_at":"2026-10-29T16:30:00+00:00","anchor_max":"2026-10-25","mapped":3,"with_metrics":2,
        "open":2,"stale":1,"periods":["live","yesterday","last_week","last_month","ytd"],
        "totals":{"live":{"sales":7942.46,"gp":4699.57,"n":2},"yesterday":{"sales":7647.50,"gp":4400.71,"n":2},
                  "last_week":{"sales":61294.34,"gp":36850.95,"n":2},"last_month":{"sales":269018.97,"gp":156981.72,"n":2},
                  "ytd":{"sales":1858180.52,"gp":1364774.54,"n":2}}}
STORE = {"key":"848120:159","cc":"848120","sid":"159","name":"Alba Pit Stop","city":"ALBA","zip":"75410",
         "biz":"Retailer - Convenience Store","lat":32.79,"lon":-95.63,"anchor_date":"2026-10-22",
         "periods":{"ytd":{"sales":1284824.84,"gp":1268774.54,"gp_pct":98.8,"units":40211,
             "period_start":"2026-01-01","period_end":"2026-10-22",
             "departments":[{"department":"CIG PACK","sales":402000.0,"share":31.3},
                            {"department":"LOTTERY","sales":210500.0,"share":16.4},
                            {"department":"BEER/WINE","sales":180000.0,"share":14.0}]},
             "last_month":{"sales":129018.97,"gp":126981.72,"gp_pct":98.4,"units":4021,
             "period_start":"2026-09-01","period_end":"2026-09-30"}}}

# /api/items.json — three top movers, shaped exactly like the live payload
# (meta/items/per_store). Small enough that tests never need the 1.7 MB file.
#   Sample item is reported by two counters with opposite moves, so the recomputed
#   Change is 250 / (100/1.25 + 150/0.9) - 1 = +1.4%, while the register's own
#   items[].delta_pct says +41.5 — the summary/detail gap the page explains.
#   Fixture item is a single row with pct_change null, so its Change is blank.
#   Off ranking is per_store-only: it must not appear in the table at all.
ITEMS = {
    "meta": {"stores_with_items": 2, "stores_total": 3, "items": 3,
             "months": ["2023-08", "2026-10"],
             "note": "Item movement rows are the per-store top movers, not a complete SKU catalogue."},
    "items": [
        {"name": "Sample Item", "revenue": 250.0, "units": 40.0, "stores": 2,
         "delta_pct": 41.5, "up": 1, "down": 1},
        {"name": "BAR ONLY ITEM", "revenue": 300.0, "units": 30.0, "stores": 1,
         "delta_pct": 12.0, "up": 1, "down": 0},
        {"name": "Fixture Item", "revenue": 90.0, "units": 9.0, "stores": 1,
         "delta_pct": None, "up": 0, "down": 0},
    ],
    "per_store": {
        "848120:159": [
            {"name": "Sample Item", "revenue": 100.0, "units": 16.0, "pct_change": 25.0, "direction": "up"},
            {"name": "BAR ONLY ITEM", "revenue": 300.0, "units": 30.0, "pct_change": 12.0, "direction": "up"},
            {"name": "Fixture Item", "revenue": 90.0, "units": 9.0, "pct_change": None, "direction": "up"},
        ],
        "161736:86": [
            {"name": "Sample Item", "revenue": 150.0, "units": 24.0, "pct_change": -10.0, "direction": "down"},
            {"name": "Off Ranking", "revenue": 500.0, "units": 5.0, "pct_change": 3.0, "direction": "up"},
        ],
    },
}

class H(BaseHTTPRequestHandler):
    def log_message(self,*a): pass
    def do_GET(self):
        p=urllib.parse.urlparse(self.path); path=p.path
        if path=="/api/dashboard.json": body=json.dumps({"meta":META,"stores":STORES})
        elif path=="/api/items.json": body=json.dumps(ITEMS)
        elif path=="/api/search":
            q=(urllib.parse.parse_qs(p.query).get("q",[""])[0] or "").lower()
            hits=[{"key":s["key"],"name":s["name"],"city":s["city"]} for s in STORES if q in s["name"].lower() or q in s["city"].lower()]
            body=json.dumps({"query":q,"results":hits})
        elif path.startswith("/api/store/"):
            name = path[len("/api/store/"):].removesuffix(".json")
            if name in {s["key"].replace(":", "_") for s in STORES}:
                body = json.dumps(STORE)
            else:
                self.send_response(404); self.end_headers(); return
        else:
            self.send_response(404); self.end_headers(); return
        raw=body.encode(); self.send_response(200)
        self.send_header("Content-Type","application/json"); self.send_header("Content-Length",str(len(raw)))
        self.end_headers(); self.wfile.write(raw)

if __name__=="__main__":
    ThreadingHTTPServer(("127.0.0.1",8191),H).serve_forever()
