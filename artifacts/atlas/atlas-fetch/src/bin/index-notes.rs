// index-notes — build the FTS5 index over Atlas vault notes.
//
// Kept in its own SQLite file so a products-index rebuild cannot drop it, and so a missing
// index degrades to "no note results" rather than a page error.
//
// Build is standalone: drop and recreate in a fresh file, then copy into place with an
// atomic rename. Never DDL a virtual table in place on a file that is being served — that
// is the fault that made atlas.db unopenable on 2026-11-12.
//
// Replaces Atlas/tools/index_notes.py per the owner's rule that all data munging is Rust.

use anyhow::{Context, Result};
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};

const SKIP_DIRS: [&str; 2] = [".obsidian", ".git"];

struct Args {
    vault: PathBuf,
    db: PathBuf,
}

fn parse_args() -> Args {
    let a: Vec<String> = std::env::args().collect();
    let get = |flag: &str| -> Option<String> {
        a.iter()
            .position(|x| x == flag)
            .and_then(|i| a.get(i + 1))
            .cloned()
            .or_else(|| {
                a.iter()
                    .find_map(|x| x.strip_prefix(&format!("{flag}=")).map(|s| s.to_string()))
            })
    };
    Args {
        vault: PathBuf::from(
            get("--vault").unwrap_or_else(|| "/mnt/Personal/Nixe/Atlas/vault".to_string()),
        ),
        db: PathBuf::from(
            get("--db").unwrap_or_else(|| "/opt/atlas/state/atlas_search.db".to_string()),
        ),
    }
}

fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, String, String)>) -> Result<()> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(()),
    };
    for e in entries.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            if SKIP_DIRS.contains(&name.as_str()) {
                continue;
            }
            walk(&p, root, out)?;
        } else if p.extension().map(|x| x == "md").unwrap_or(false) {
            let rel = p.strip_prefix(root).unwrap_or(&p).with_extension("");
            let path = rel.to_string_lossy().to_string();
            let title = rel
                .file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_else(|| path.clone());
            let body = fs::read_to_string(&p).unwrap_or_default();
            out.push((path, title, body));
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let args = parse_args();

    let mut rows: Vec<(String, String, String)> = Vec::new();
    walk(&args.vault, &args.vault, &mut rows)?;
    println!("notes found: {}", rows.len());

    // Build into a temp file beside the target, then rename over it: a half-written index
    // must never be what the site reads.
    let tmp = args.db.with_extension("db.building");
    let _ = fs::remove_file(&tmp);

    {
        let con = Connection::open(&tmp).with_context(|| format!("create {}", tmp.display()))?;
        con.execute_batch(
            "create table notes (
                 path  text primary key,
                 title text not null,
                 body  text not null
             );
             create virtual table notes_fts using fts5(
                 path unindexed, title, body, tokenize='porter unicode61'
             );",
        )?;
        let tx = con.unchecked_transaction()?;
        {
            let mut ins = tx.prepare("insert into notes(path,title,body) values (?1,?2,?3)")?;
            for (p, t, b) in &rows {
                ins.execute(rusqlite::params![p, t, b])?;
            }
            let mut fts =
                tx.prepare("insert into notes_fts(path,title,body) values (?1,?2,?3)")?;
            for (p, t, b) in &rows {
                fts.execute(rusqlite::params![p, t, b])?;
            }
        }
        tx.commit()?;
        let n: i64 = con.query_row("select count(*) from notes_fts", [], |r| r.get(0))?;
        println!("indexed notes: {n}");
    }

    // Rename is atomic on the same filesystem; the page app opens read-only and picks up
    // the new inode on its next query.
    fs::rename(&tmp, &args.db)
        .with_context(|| format!("publish {} -> {}", tmp.display(), args.db.display()))?;
    println!("published: {}", args.db.display());
    Ok(())
}
