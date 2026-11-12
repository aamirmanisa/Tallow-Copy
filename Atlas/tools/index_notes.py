#!/usr/bin/env python3
"""Index Atlas vault notes into atlas.db for search.

Mirrors the products FTS pattern: standalone build, then copy in one transaction.
Never DDL a virtual table in place on the live file (unopenable if interrupted).
"""
import sqlite3
import sys
from pathlib import Path

VAULT = Path("/mnt/Personal/Nixe/Atlas/vault")
DB = "/mnt/Personal/Nixe/Atlas/data/atlas_search.db"
SKIP_DIRS = {".obsidian", ".git"}


def notes():
    for p in VAULT.rglob("*.md"):
        if any(part in SKIP_DIRS for part in p.parts):
            continue
        rel = p.relative_to(VAULT).with_suffix("")
        body = p.read_text(errors="replace")
        title = rel.name
        # A generated note's H1 is generic ("Store 124550_167"); index the stem too so
        # searching a store key finds its note.
        yield str(rel), title, body


def build():
    con = sqlite3.connect(DB)
    con.executescript("""
        drop table if exists notes_fts;
        drop table if exists notes;
        create table notes (
            path text primary key,
            title text not null,
            body text not null
        );
    """)
    rows = list(notes())
    con.executemany("insert into notes(path,title,body) values (?,?,?)", rows)
    con.commit()
    con.execute("""create virtual table notes_fts using fts5(
        path unindexed, title, body, tokenize='porter unicode61')""")
    con.execute("insert into notes_fts(path,title,body) select path,title,body from notes")
    con.commit()
    n = con.execute("select count(*) from notes_fts").fetchone()[0]
    print(f"indexed notes: {n}")
    con.close()
    return n


if __name__ == "__main__":
    build()
