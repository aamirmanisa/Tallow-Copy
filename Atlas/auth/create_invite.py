#!/usr/bin/env python3
"""Mint one invitation code as root. Prints it once; only its hash is stored."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import store
con = store.connect(os.environ.get("ATLAS_DB", "/var/lib/atlas/atlas.db"))
store.apply_schema(con, os.path.join(os.path.dirname(os.path.abspath(__file__)), "schema.sql"))
hours = int(sys.argv[1]) if len(sys.argv) > 1 else 24
code, iid, exp = store.create_invite(con, None, hours, "bootstrap")
print(f"invite id={iid} expires={exp}\ncode: {code}")
