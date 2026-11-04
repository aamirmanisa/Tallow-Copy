#!/usr/bin/env python3
"""Grant owner rights to an existing account. Run as root, after the person has registered
themselves through /register — so the password is never handled by an operator or a script.

Refuses if an owner already exists. Never prints or touches credentials.
"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import store

def main(argv):
    if len(argv) != 2:
        print("usage: promote_owner.py <email>"); return 2
    con = store.connect(os.environ.get("ATLAS_DB", "/var/lib/atlas/atlas.db"))
    try:
        email = store.normalise_email(argv[1])
    except ValueError:
        print("promote: invalid email"); return 2
    if con.execute("SELECT 1 FROM users WHERE role='owner'").fetchone():
        print("promote: an owner already exists — refusing to create a second"); return 1
    row = con.execute("SELECT id, role FROM users WHERE email_norm=?", (email,)).fetchone()
    if not row:
        print(f"promote: no account for {email} — register first"); return 1
    con.execute("UPDATE users SET role='owner' WHERE id=?", (row["id"],))
    store.audit(con, "admin_seed", row["id"], None, "promoted_to_owner")
    print(f"promote: user {row['id']} ({email}) is now owner; previous role was {row['role']}")
    return 0

if __name__ == "__main__":
    sys.exit(main(sys.argv))
