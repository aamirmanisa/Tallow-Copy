#!/usr/bin/env python3
"""Seed the single owner account from the environment. Idempotent: does nothing if an owner exists.

Reads ATLAS_OWNER_EMAIL / ATLAS_OWNER_NAME / ATLAS_OWNER_BOOTSTRAP_PASSWORD.
Never prints the password. Fails loudly on a weak or missing bootstrap password.
"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import store

def main() -> int:
    db = os.environ.get("ATLAS_DB", "/var/lib/atlas/atlas.db")
    email = (os.environ.get("ATLAS_OWNER_EMAIL") or "").strip()
    name = (os.environ.get("ATLAS_OWNER_NAME") or "Owner").strip()
    pw = os.environ.get("ATLAS_OWNER_BOOTSTRAP_PASSWORD") or ""

    if not email and not pw:
        print("owner seed skipped: no ATLAS_OWNER_* in environment")
        return 0
    if not email or not pw:
        print("owner seed FAILED: email and bootstrap password must both be set")
        return 2
    if len(pw) < 16:
        print("owner seed FAILED: bootstrap password must be at least 16 characters")
        return 2

    con = store.connect(db)
    store.apply_schema(con, os.path.join(os.path.dirname(os.path.abspath(__file__)), "schema.sql"))
    uid = store.seed_owner(con, email, name, pw)
    if uid is None:
        print("owner seed: an owner already exists — nothing changed")
        return 0
    print(f"owner seed: created owner id={uid} ({store.normalise_email(email)}); bootstrap password must be rotated")
    return 0

if __name__ == "__main__":
    sys.exit(main())
