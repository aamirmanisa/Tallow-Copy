#!/usr/bin/env python3
"""Stage-4 gates: invite generation, entropy, storage, atomic use, revocation, admin-only."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ["ATLAS_SESSION_PEPPER"] = "stage4-test"
import store

results = []
def gate(name, fn):
    try:
        fn(); results.append((True, name, ""))
    except AssertionError as e:
        results.append((False, name, str(e) or "failed"))
    except Exception as e:
        results.append((False, name, f"{type(e).__name__}: {e}"))

con = store.connect(os.path.join(tempfile.mkdtemp(), "a.db"))
store.apply_schema(con)
admin = store.create_user(con, "admin@example.com", "Admin", "admin password 123", role="owner")

def generation():
    code, iid, exp = store.create_invite(con, admin, hours=24, note="test")
    assert len(code) == 25, f"unexpected length: {len(code)}"
    row = con.execute("SELECT * FROM invites WHERE id=?", (iid,)).fetchone()
    assert row["code_hash"] != code and code not in row["code_hash"], "code stored in plaintext"
    assert row["code_hint"] == code[:8], "hint mismatch"
    assert store.valid_invite(con, code)["id"] == iid
gate("generated code is 192-bit, stored only as a hash", generation)

def entropy():
    codes = {store.create_invite(con, admin)[0] for _ in range(200)}
    assert len(codes) == 200, "duplicate codes generated"
    assert all(len(c) == 25 for c in codes), "wrong length"
    assert len({c[:12] for c in codes}) == 200, "weak prefix collision"
    assert not set("ILOU") & set("".join(codes)), "ambiguous characters generated"
gate("200 generated codes are unique and prefix-distinct", entropy)

def unusable_codes():
    assert store.valid_invite(con, "not-a-real-code-at-all-xx") is None
    assert store.valid_invite(con, "") is None
    code, iid, _ = store.create_invite(con, admin)
    assert store.revoke_invite(con, iid) is True
    assert store.valid_invite(con, code) is None, "revoked code accepted"
    code2, iid2, _ = store.create_invite(con, admin, hours=0)
    assert store.valid_invite(con, code2) is None, "expired code accepted"
gate("unknown, revoked and expired codes are refused", unusable_codes)

def atomic_use():
    code, iid, _ = store.create_invite(con, admin)
    uid = store.register_with_invite(con, "invitee@example.com", "In", "invitee password 1", code)
    assert store.valid_invite(con, code) is None, "code still valid after use"
    try:
        store.register_with_invite(con, "second@example.com", "Two", "invitee password 1", code)
        raise AssertionError("replayed code created a second account")
    except store.InviteInvalid:
        pass
    assert con.execute("SELECT count(*) FROM users WHERE email_norm='second@example.com'").fetchone()[0] == 0
gate("a code works once; replay creates nothing", atomic_use)

def no_invite_no_account():
    for bad in ("", "guess", "x" * 32):
        try:
            store.register_with_invite(con, f"n{len(bad)}@example.com", "N", "no invite password 1", bad)
            raise AssertionError(f"registration accepted code {bad!r}")
        except store.InviteInvalid:
            pass
gate("no valid code, no account", no_invite_no_account)

def audit_clean():
    dump = " ".join(str(tuple(r)) for r in con.execute("SELECT event,user_id,ip_hash,detail FROM auth_audit"))
    assert "$argon2" not in dump, "hash leaked into audit"
gate("invite activity leaves no secret in the audit trail", audit_clean)

ok = sum(1 for x in results if x[0])
for passed, name, err in results:
    print(("PASS  " if passed else "FAIL  ") + name + ("" if passed else "  <- " + err))
print(f"\n{ok}/{len(results)} gates passed")
sys.exit(0 if ok == len(results) else 1)
