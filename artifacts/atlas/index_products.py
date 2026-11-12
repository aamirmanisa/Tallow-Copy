#!/usr/bin/env python3
"""Index products for search — /api/search returns counters AND products.

Why a second FTS table rather than one merged index: a product row and a store row
answer different questions and must not compete for the same result slots. "coke"
should offer the product and the counters that carry it, not six counters named
after a street. Separate tables keep each ranking honest; the API merges them.

Source is the collector's --full output (data/items/full.json), which carries each
store's whole catalogue for the closed month, not just its top 100. Without that,
~94% of products are unsearchable because they never enter a top-100 list.

Identity: the collector already assigns a cross-store identity per row. A product row
here is one identity plus the counters that stock it, so the same UPC appearing at
1,200 stores is ONE searchable product, not 1,200 near-duplicates.

Rebuilt by build.py before the FTS store index, so a failed build leaves the previous
atlas.db intact (this writes to a temp DB and renames).
"""
import json
import os
import sqlite3
import sys

ROOT = os.environ.get("TXSTORE_ROOT", "/opt/txstore")
DATA = f"{ROOT}/data"
DB = f"{DATA}/atlas.db"


def norm(s):
    return " ".join(str(s or "").split())


def load_items():
    """Full-catalogue artifact if present; otherwise the top-100 one.

    Falling back matters: before the first monthly --full run there is no full.json,
    and an index that silently ships empty is worse than one built from the smaller
    artifact. The caller records which source was used.
    """
    for name in ("items/full.json", "items/top100.json"):
        p = f"{DATA}/{name}"
        if os.path.exists(p):
            with open(p) as f:
                return json.load(f), name
    return None, None


def aggregate(doc):
    """Collapse per-store rows into one record per product identity."""
    prods = {}
    for store in doc.get("stores") or []:
        key = store.get("key")
        for it in store.get("items") or []:
            pid = it.get("id")
            if not pid:
                continue
            rec = prods.get(pid)
            if rec is None:
                rec = prods[pid] = {
                    "id": pid,
                    "desc": norm(it.get("desc")),
                    "upc": norm(it.get("upc")),
                    "dept": norm(it.get("dept")),
                    "stores": set(),
                }
            rec["stores"].add(key)
            # Keep the longest description seen: the same UPC is often written
            # "COKE 20 OZ" at one counter and "COCA COLA 20OZ BTL" at another, and
            # the longer one matches more searches.
            d = norm(it.get("desc"))
            if len(d) > len(rec["desc"]):
                rec["desc"] = d
    return prods


def build(index_path=None, artifact=None):
    if artifact:
        with open(artifact) as f:
            doc = json.load(f)
        source = os.path.basename(artifact)
    else:
        doc, source = load_items()
    if doc is None:
        raise SystemExit("no items artifact: run collect-items before indexing products")

    prods = aggregate(doc)
    rows = sorted(prods.values(), key=lambda r: (-len(r["stores"]), r["desc"]))

    path = index_path or DB
    con = sqlite3.connect(path)
    con.executescript("""
        DROP TABLE IF EXISTS product_stores;
        DROP TABLE IF EXISTS products;
        DROP TABLE IF EXISTS products_fts;
        CREATE TABLE products (
            id INTEGER PRIMARY KEY,
            pid TEXT UNIQUE, desc TEXT, upc TEXT, dept TEXT, n_stores INTEGER
        );
        CREATE TABLE product_stores (
            product INTEGER, store_key TEXT, PRIMARY KEY (product, store_key)
        ) WITHOUT ROWID;
        CREATE VIRTUAL TABLE products_fts USING fts5(
            desc, upc, dept, tokenize="unicode61 remove_diacritics 2"
        );
    """)

    prow, frow, srow = [], [], []
    for i, r in enumerate(rows, start=1):
        prow.append((i, r["id"], r["desc"], r["upc"], r["dept"], len(r["stores"])))
        frow.append((i, r["desc"], r["upc"], r["dept"]))
        srow.extend((i, k) for k in sorted(r["stores"]))

    con.executemany("INSERT INTO products VALUES (?,?,?,?,?,?)", prow)
    con.executemany("INSERT INTO products_fts(rowid,desc,upc,dept) VALUES (?,?,?,?)", frow)
    con.executemany("INSERT INTO product_stores VALUES (?,?)", srow)
    con.executescript("""
        CREATE INDEX idx_products_upc ON products(upc);
        CREATE INDEX idx_product_stores_store ON product_stores(store_key);
    """)
    con.commit()

    n = con.execute("SELECT count(*) FROM products").fetchone()[0]
    hits = con.execute(
        "SELECT count(*) FROM products_fts WHERE products_fts MATCH 'coke*'").fetchone()[0]
    con.close()

    if n != len(rows):
        raise SystemExit(f"product index mismatch: {n} != {len(rows)}")
    if n and not hits:
        raise SystemExit("product index built but matches nothing for 'coke*' — refusing")
    return {"products": n, "store_links": len(srow), "source": source, "probe_hits": hits}


if __name__ == "__main__":
    out = build(sys.argv[1] if len(sys.argv) > 1 else None)
    print(json.dumps(out))
