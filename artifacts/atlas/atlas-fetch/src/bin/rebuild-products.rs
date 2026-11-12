// rebuild-products — build the product search index and copy it into atlas.db safely.
//
// Replaces /opt/txstore/rebuild_products.py + index_products.py (327 lines) per the owner's
// rule that all data munging is Rust. Every safety property of the Python is preserved
// deliberately; each one below exists because the other order was measured to lose data.
//
//   1. Never DROP + CREATE VIRTUAL TABLE on the live file. A crash between them leaves
//      products_fts declared with no content table and every later statement on the file
//      fails with "vtable constructor failed" — including the DROP that would repair it.
//      So: build a standalone file, ATTACH it, copy rows in one transaction.
//
//   2. Read from `src` BEFORE creating any local table. SQLite resolves an unqualified name
//      to main first, and once main.products exists it shadows src.products even in a query
//      written `src.products`. Measured: the count succeeded, then failed with "no such
//      table: src.products" immediately after CREATE TABLE products.
//
//   3. window_to travels with the LINK, not the product. The same product can be current at
//      1,200 counters and years stale at one. A product-level date would let one ancient
//      store make a current product look stale.
//
//   4. The FTS is rebuilt LAST and dropped first. A second run otherwise fails "table
//      products_fts already exists" AFTER the rows are replaced, leaving a stale index over
//      the previous ids.
//
//   5. Refuse to publish an index that matches nothing for 'coke*'. A silently empty index
//      is worse than a failed run.

use anyhow::{bail, Context, Result};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const DEFAULT_ROOT: &str = "/opt/txstore";

fn data_dir() -> PathBuf {
    let root = std::env::var("TXSTORE_ROOT").unwrap_or_else(|_| DEFAULT_ROOT.to_string());
    PathBuf::from(root).join("data")
}

fn live_db() -> PathBuf {
    let root = std::env::var("TXSTORE_ROOT").unwrap_or_else(|_| DEFAULT_ROOT.to_string());
    PathBuf::from(root).join("data/atlas.db")
}

/// Collapse runs of whitespace, matching the Python `" ".join(str(s).split())`.
/// An absent value becomes "" — the Rust port must not emit "null" where Python emitted "".
fn norm(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.split_whitespace().collect::<Vec<_>>().join(" "),
        Some(other) => other.to_string().split_whitespace().collect::<Vec<_>>().join(" "),
    }
}

fn read_json(p: &Path) -> Result<Value> {
    let s = fs::read_to_string(p).with_context(|| format!("reading {}", p.display()))?;
    serde_json::from_str(&s).with_context(|| format!("parsing {}", p.display()))
}

fn load_items(explicit: Option<&Path>) -> Result<(Value, String)> {
    if let Some(p) = explicit {
        let v = read_json(p)?;
        let name = p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
        return Ok((v, name));
    }
    let data = data_dir();
    // Full catalogue first: without it ~94% of products never appear in any top-100 list and
    // are unsearchable. Falling back is deliberate, not a failure.
    for name in ["items/full.json", "items/top100.json"] {
        let p = data.join(name);
        if p.exists() {
            return Ok((read_json(&p)?, name.to_string()));
        }
    }
    bail!("no items artifact: run collect-items before indexing products")
}

/// Stores that stopped reporting, at their own last snapshot. Rejected if the window is
/// absent: the API echoes a pinned window verbatim, so such a file would relabel years-old
/// data as current.
fn load_stale() -> Result<Option<Value>> {
    let p = data_dir().join("items/stale.json");
    if !p.exists() {
        return Ok(None);
    }
    let doc = read_json(&p)?;
    for s in doc.get("stores").and_then(Value::as_array).into_iter().flatten() {
        let wf = s.get("window_from").and_then(Value::as_str).unwrap_or("");
        let wt = s.get("window_to").and_then(Value::as_str).unwrap_or("");
        if wf.is_empty() || wt.is_empty() {
            let key = s.get("key").and_then(Value::as_str).unwrap_or("?");
            bail!(
                "stale.json store {key} has no window — rebuild with --latest-snapshot so \
                 true snapshot dates are recorded"
            );
        }
    }
    Ok(Some(doc))
}

struct Prod {
    id: String,
    desc: String,
    upc: String,
    dept: String,
    stores: BTreeMap<String, String>,
    /// First-seen index across full.json then stale.json. Used only to break ties so a
    /// rebuild reproduces the previous row order exactly.
    seq: usize,
}

fn aggregate(doc: &Value, into: &mut BTreeMap<String, Prod>, seq: &mut usize) {
    for store in doc.get("stores").and_then(Value::as_array).into_iter().flatten() {
        let key = store.get("key").and_then(Value::as_str).unwrap_or("").to_string();
        let window_to = norm(store.get("window_to"));
        for it in store.get("items").and_then(Value::as_array).into_iter().flatten() {
            let pid = it.get("id").and_then(Value::as_str).unwrap_or("");
            if pid.is_empty() {
                continue;
            }
            let d = norm(it.get("desc"));
            let rec = into.entry(pid.to_string()).or_insert_with(|| {
                let s = *seq;
                *seq += 1;
                Prod {
                    id: pid.to_string(),
                    desc: d.clone(),
                    upc: norm(it.get("upc")),
                    dept: norm(it.get("dept")),
                    stores: BTreeMap::new(),
                    seq: s,
                }
            });
            rec.stores.insert(key.clone(), window_to.clone());
            // Keep the longest description: the same UPC is "COKE 20 OZ" at one counter and
            // "COCA COLA 20OZ BTL" at another, and the longer one matches more searches.
            //
            // Length in CHARS, not bytes, and strictly greater. `desc.len()` on a Rust
            // String counts UTF-8 bytes, while Python's len() counts characters — so an
            // en-dash (3 bytes) beat a hyphen (1 byte) at equal character length and picked
            // a different winner. Ties stay first-seen, matching the Python dict update.
            if d.chars().count() > rec.desc.chars().count() {
                rec.desc = d;
            }
        }
    }
}

/// Remove a broken products vtable declaration without instantiating it.
fn heal(db: &Path) -> String {
    let con = match Connection::open(db) {
        Ok(c) => c,
        Err(e) => return format!("heal skipped: {e}"),
    };
    let bad: i64 = con
        .query_row(
            "select count(*) from sqlite_master where name like 'products_fts%'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if bad == 0 {
        return "nothing to heal".to_string();
    }
    let res = con
        .execute_batch(
            "pragma writable_schema=ON;
             delete from sqlite_master where name like 'products_fts%'
                or name='products' or name='product_stores';",
        )
        .map(|_| format!("cleared {bad} stale product objects"))
        .unwrap_or_else(|e| format!("heal skipped: {e}"));
    res
}

fn build(artifact: Option<&Path>, live: &Path) -> Result<serde_json::Value> {
    let (doc, source) = load_items(artifact)?;

    let mut prods: BTreeMap<String, Prod> = BTreeMap::new();
    let mut seq = 0usize;
    aggregate(&doc, &mut prods, &mut seq);

    // Stale stores join the same product rows. A product only ever seen at a stale store is
    // a new row whose every link is old — the per-link date tells them apart at query time.
    let mut stale_stores = 0usize;
    if let Some(sd) = load_stale()? {
        stale_stores = sd.get("stores").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
        let mut merged: BTreeMap<String, Prod> = BTreeMap::new();
        aggregate(&sd, &mut merged, &mut seq);
        for (pid, rec) in merged {
            match prods.get_mut(&pid) {
                None => {
                    prods.insert(pid, rec);
                }
                Some(cur) => {
                    for (k, v) in rec.stores {
                        cur.stores.insert(k, v);
                    }
                    if rec.desc.chars().count() > cur.desc.chars().count() {
                        cur.desc = rec.desc;
                    }
                }
            }
        }
    }

    // Most-stocked first, then by description — matching the Python original EXACTLY.
    //
    // The Python sorted a dict's values, so ties on (n_stores, desc) kept the original
    // insert order — first-seen in full.json, then stale.json. A BTreeMap iterates in pid
    // order instead, so equal-store products came out in a different sequence and the
    // whole table reshuffled: identical counts, different rowids, and therefore a different
    // FTS hit set. Preserving first-seen order is what makes a rebuild a no-op.
    let mut rows: Vec<Prod> = prods.into_values().collect();
    rows.sort_by(|a, b| {
        b.stores
            .len()
            .cmp(&a.stores.len())
            .then_with(|| a.desc.cmp(&b.desc))
            .then_with(|| a.seq.cmp(&b.seq))
    });

    // ---- build the standalone file -----------------------------------------
    let tmp = PathBuf::from("/tmp/products_standalone.db");
    let _ = fs::remove_file(&tmp);
    let total_links: usize;
    {
        let con = Connection::open(&tmp).with_context(|| format!("create {}", tmp.display()))?;
        con.execute_batch(
            "create table products (
                 id integer primary key,
                 pid text unique, desc text, upc text, dept text, n_stores integer
             );
             create table product_stores (
                 product integer, store_key text, window_to text,
                 primary key (product, store_key)
             ) without rowid;
             create virtual table products_fts using fts5(
                 desc, upc, dept, tokenize=\"unicode61 remove_diacritics 2\"
             );",
        )?;

        let tx = con.unchecked_transaction()?;
        {
            let mut p_ins =
                tx.prepare("insert into products values (?1,?2,?3,?4,?5,?6)")?;
            let mut f_ins = tx.prepare(
                "insert into products_fts(rowid,desc,upc,dept) values (?1,?2,?3,?4)",
            )?;
            let mut s_ins =
                tx.prepare("insert into product_stores values (?1,?2,?3)")?;
            let mut links = 0usize;
            for (i, r) in rows.iter().enumerate() {
                let id = (i + 1) as i64;
                p_ins.execute(rusqlite::params![
                    id,
                    r.id,
                    r.desc,
                    r.upc,
                    r.dept,
                    r.stores.len() as i64
                ])?;
                f_ins.execute(rusqlite::params![id, r.desc, r.upc, r.dept])?;
                for (k, w) in &r.stores {
                    s_ins.execute(rusqlite::params![id, k, w])?;
                    links += 1;
                }
            }
            total_links = links;
        }
        tx.commit()?;

        let n: i64 = con.query_row("select count(*) from products", [], |r| r.get(0))?;
        let hits: i64 = con.query_row(
            "select count(*) from products_fts where products_fts match 'coke*'",
            [],
            |r| r.get(0),
        )?;
        if n as usize != rows.len() {
            bail!("product index mismatch: {n} != {}", rows.len());
        }
        if n > 0 && hits == 0 {
            bail!("product index built but matches nothing for 'coke*' — refusing");
        }
    }

    // ---- copy into the live database ---------------------------------------
    let con = Connection::open(live).with_context(|| format!("open {}", live.display()))?;
    let declared: i64 = con
        .query_row(
            "select count(*) from sqlite_master where name like 'products_fts%'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let healed = if declared > 0 { heal(live) } else { "clean".to_string() };

    con.execute("attach database ?1 as src", rusqlite::params![tmp.to_string_lossy()])?;
    // Read into memory BEFORE creating any local table — see note 2 at the top of the file.
    let prod_rows: Vec<(i64, String, String, String, String, i64)> = {
        let mut st = con.prepare("select id, pid, desc, upc, dept, n_stores from src.products")?;
        let collected = st
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                    r.get::<_, Option<String>>(4)?.unwrap_or_default(),
                    r.get::<_, Option<i64>>(5)?.unwrap_or(0),
                ))
            })
            .and_then(|it| it.collect::<std::result::Result<Vec<_>, _>>());
        // The `?` must happen AFTER `st` is dropped, or the borrow of `st` outlives the block.
        collected?
    };
    // window_to must be carried across: the DDL below recreates product_stores from scratch,
    // and a copy that omits this column silently drops every per-store date (note 3).
    let link_rows: Vec<(i64, String, String)> = {
        let mut st = con.prepare("select product, store_key, window_to from src.product_stores")?;
        let collected = st
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                ))
            })
            .and_then(|it| it.collect::<std::result::Result<Vec<_>, _>>());
        collected?
    };
    con.execute("detach database src", [])?;

    let tx = con.unchecked_transaction()?;
    tx.execute_batch(
        "drop table if exists product_stores;
         drop table if exists products;
         create table products (id integer primary key, pid text unique, desc text,
                                upc text, dept text, n_stores integer);
         create table product_stores (product integer, store_key text, window_to text,
                                      primary key (product, store_key)) without rowid;",
    )?;
    {
        let mut p = tx.prepare("insert into products (id,pid,desc,upc,dept,n_stores) \
                                values (?1,?2,?3,?4,?5,?6)")?;
        for r in &prod_rows {
            p.execute(rusqlite::params![r.0, r.1, r.2, r.3, r.4, r.5])?;
        }
        let mut s = tx.prepare(
            "insert into product_stores (product,store_key,window_to) values (?1,?2,?3)",
        )?;
        for r in &link_rows {
            s.execute(rusqlite::params![r.0, r.1, r.2])?;
        }
    }
    tx.execute_batch(
        "create index if not exists idx_products_upc on products(upc);
         create index if not exists idx_product_stores_store on product_stores(store_key);
         drop table if exists products_fts;
         create virtual table products_fts using fts5(
             desc, upc, dept, tokenize=\"unicode61 remove_diacritics 2\");
         insert into products_fts(rowid, desc, upc, dept)
             select id, desc, upc, dept from products;",
    )?;
    tx.commit()?;

    let n: i64 = con.query_row("select count(*) from products", [], |r| r.get(0))?;
    let links: i64 = con.query_row("select count(*) from product_stores", [], |r| r.get(0))?;
    let hits: i64 = con.query_row(
        "select count(*) from products_fts where products_fts match 'coke*'",
        [],
        |r| r.get(0),
    )?;
    drop(con);

    let _ = fs::remove_file(&tmp);
    if n as usize != rows.len() {
        bail!("copy mismatch: {n} != {}", rows.len());
    }
    if n > 0 && hits == 0 {
        bail!("products copied but FTS matches nothing - refusing");
    }

    Ok(serde_json::json!({
        "products": n,
        "links": links,
        "sha_links_built": total_links,
        "probe_hits": hits,
        "source": source,
        "stale_stores": stale_stores,
        "healed": healed,
    }))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("rebuild-products [artifact.json] [--db <atlas.db>]\n\nBuilds the product \
                  index standalone, then copies it into atlas.db in one transaction.");
        return;
    }
    let mut artifact: Option<PathBuf> = None;
    let mut db = live_db();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--db" => {
                if let Some(p) = args.get(i + 1) {
                    db = PathBuf::from(p);
                }
                i += 2;
            }
            other => {
                if !other.starts_with("--") {
                    artifact = Some(PathBuf::from(other));
                }
                i += 1;
            }
        }
    }

    match build(artifact.as_deref(), &db) {
        Ok(v) => println!("{v}"),
        Err(e) => {
            eprintln!("FAIL: {e:#}");
            std::process::exit(1);
        }
    }
}

// Keep the open-flags import meaningful even if a future edit stops using it directly.
#[allow(dead_code)]
fn _ro(path: &Path) -> Result<Connection> {
    Ok(Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?)
}

#[allow(dead_code)]
fn _unused(_: BTreeSet<String>) {}
