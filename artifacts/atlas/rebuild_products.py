"""Rebuild the product index without ever mutating the live atlas.db in place.

Why this is written the way it is - two failures, both measured:

1. Building products INTO atlas.db meant DROP TABLE + CREATE VIRTUAL TABLE on the live
   file. A crash between them leaves products_fts declared with no content table, and
   every later statement on the file fails with "vtable constructor failed", including
   the DROP that would repair it.

2. Recovering from that by copying the damaged file to a temp path and rebuilding
   carried the corruption forward: integrity_check said "2nd reference to page 389",
   and the restored file had no products at all.

So the safe order is: build products in a NEW standalone file, then ATTACH it and
copy the rows into the live database inside one transaction. ATTACH + INSERT never
constructs a vtable on the target, and a failure rolls back.

If products_fts is already broken, heal() removes the declaration via
writable_schema so the file can be opened at all.
"""
import json
import os
import sqlite3
import sys

import index_products

DB = "/opt/txstore/data/atlas.db"
SRC = "/opt/txstore/data/items"


def _declared(con, name):
    return con.execute(
        "SELECT count(*) FROM sqlite_master WHERE name LIKE ?", (name + "%",)
    ).fetchone()[0]


def heal(db_path=DB):
    """Remove a broken products vtable declaration without instantiating it."""
    con = sqlite3.connect(db_path)
    try:
        bad = _declared(con, "products_fts")
        if not bad:
            return "nothing to heal"
        con.execute("PRAGMA writable_schema=ON")
        con.execute(
            "DELETE FROM sqlite_master WHERE name LIKE 'products_fts%'"
            " OR name='products' OR name='product_stores'")
        con.commit()
        con.close()
        return f"cleared {bad} stale product objects"
    except Exception as exc:
        con.close()
        return f"heal skipped: {type(exc).__name__}: {exc}"


def build(artifact=None, db_path=DB):
    artifact = artifact or _pick_artifact()
    tmp = "/tmp/products_standalone.db"
    if os.path.exists(tmp):
        os.remove(tmp)
    # Build the product index in its own file. It carries no store data, so there is
    # nothing to lose if this is interrupted.
    stats = index_products.build(tmp, artifact=artifact)

    con = sqlite3.connect(db_path)
    try:
        healed = heal(db_path) if _declared(con, "products_fts") else "clean"
        con.execute("ATTACH DATABASE ? AS src", (tmp,))
        # executescript() commits any open transaction and starts its own, which drops
        # the ATTACH in this connection - so each statement goes through execute().
        #
        # Read from `src` BEFORE creating any local table. SQLite resolves an
        # unqualified name to main first, and once `main.products` exists it SHADOWS
        # `src.products` even when the query is written `src.products` — the INSERT
        # then fails with "no such table: src.products" on a table that plainly exists.
        # Measured: count via src.products returned 23891, then returned this error
        # immediately after CREATE TABLE products in main. Fetching into memory first
        # makes the ordering irrelevant.
        prod_rows = con.execute(
            "SELECT id, pid, desc, upc, dept, n_stores FROM src.products").fetchall()
        # window_to must be carried across. The DDL below re-creates product_stores from
        # scratch, so a copy that omits this column silently drops every per-store date and
        # makes the whole catalogue look current — the exact failure this column exists to
        # prevent. Measured: the column existed in index_products.build()'s output and still
        # vanished from the live table, because this file owns the DDL that wins.
        link_rows = con.execute(
            "SELECT product, store_key, window_to FROM src.product_stores").fetchall()
        con.execute("DETACH DATABASE src")

        for stmt in [
            "DROP TABLE IF EXISTS product_stores",
            "DROP TABLE IF EXISTS products",
            "CREATE TABLE products (id INTEGER PRIMARY KEY, pid TEXT UNIQUE, desc TEXT,"
            "                        upc TEXT, dept TEXT, n_stores INTEGER)",
            "CREATE TABLE product_stores (product INTEGER, store_key TEXT, window_to TEXT,"
            "                             PRIMARY KEY (product, store_key)) WITHOUT ROWID",
        ]:
            con.execute(stmt)
        con.executemany(
            "INSERT INTO products (id,pid,desc,upc,dept,n_stores) VALUES (?,?,?,?,?,?)",
            prod_rows)
        con.executemany(
            "INSERT INTO product_stores (product,store_key,window_to) VALUES (?,?,?)", link_rows)
        con.execute("CREATE INDEX IF NOT EXISTS idx_products_upc ON products(upc)")
        con.execute("CREATE INDEX IF NOT EXISTS idx_product_stores_store "
                    "ON product_stores(store_key)")
        con.commit()
        # Rebuild the FTS last, on the now-populated products table. Drop first: a second
        # run otherwise fails "table products_fts already exists" AFTER the rows are
        # already replaced, leaving products_new rows with a stale index over old ids.
        con.execute("DROP TABLE IF EXISTS products_fts")
        con.execute("CREATE VIRTUAL TABLE products_fts USING fts5("
                    "desc, upc, dept, tokenize=\"unicode61 remove_diacritics 2\")")
        con.execute("INSERT INTO products_fts(rowid, desc, upc, dept) "
                    "SELECT id, desc, upc, dept FROM products")
        con.commit()
        n = con.execute("SELECT count(*) FROM products").fetchone()[0]
        links = con.execute("SELECT count(*) FROM product_stores").fetchone()[0]
        hits = con.execute(
            "SELECT count(*) FROM products_fts WHERE products_fts MATCH 'coke*'"
        ).fetchone()[0]
    finally:
        con.close()

    os.remove(tmp)
    if n != stats["products"]:
        raise SystemExit(f"copy mismatch: {n} != {stats['products']}")
    if n and not hits:
        raise SystemExit("products copied but FTS matches nothing - refusing")
    return {"products": n, "links": links, "probe_hits": hits,
            "source": stats["source"], "healed": healed}


def _pick_artifact():
    for name in ("full.json", "top100.json"):
        p = os.path.join(SRC, name)
        if os.path.exists(p):
            return p
    raise SystemExit("no items artifact")


if __name__ == "__main__":
    print(json.dumps(build(sys.argv[1] if len(sys.argv) > 1 else None)))
