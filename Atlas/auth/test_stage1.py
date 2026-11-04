#!/usr/bin/env python3
"""Stage-1 gates. Exits non-zero on any failure; prints one line per gate."""
import os, sqlite3, sys, tempfile, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ.setdefault("ATLAS_SESSION_PEPPER", "test-pepper")
import store

results = []
def gate(name, fn):
    try:
        fn()
        results.append((True, name, ""))
    except AssertionError as e:
        results.append((False, name, str(e) or "assertion failed"))
    except Exception as e:
        results.append((False, name, f"{type(e).__name__}: {e}"))

tmp = tempfile.mkdtemp()
DB = os.path.join(tmp, "atlas.db")
con = store.connect(DB)

gate("schema applies idempotently", lambda: (store.apply_schema(con), store.apply_schema(con)))

def dup_email():
    store.create_user(con, "a@example.com", "A", "correct horse battery")
    try:
        store.create_user(con, "A@Example.COM", "A2", "correct horse battery")
    except store.DuplicateEmail:
        return
    raise AssertionError("duplicate email was accepted")
gate("duplicate email rejected by unique index", dup_email)

def one_owner():
    store.seed_owner(con, "owner@example.com", "Owner", "owner password 123")
    try:
        store.create_user(con, "owner2@example.com", "Owner2", "owner password 123", role="owner")
    except Exception:
        return
    raise AssertionError("a second owner row was created")
gate("second owner impossible", one_owner)

def argon2_roundtrip():
    phc = store.hash_password("another long password")
    assert phc.startswith("$argon2id$"), phc[:12]
    assert "m=65536,t=3,p=1" in phc, "params not as specified"
    assert store.verify_password(phc, "another long password")
    assert not store.verify_password(phc, "wrong password here")
    assert not store.verify_password(phc[:-4] + "AAAA", "another long password"), "tampered hash verified"
gate("argon2id round-trip, wrong password and tampered hash fail closed", argon2_roundtrip)

def weak_params():
    phc = store.hash_password("another long password")
    assert store.needs_rehash(phc) is False
    weak = "$argon2id$v=19$m=4096,t=1,p=1$c29tZXNhbHQ$aGFzaGhhc2hoYXNoaGFzaGhhc2hoYXNo"
    assert store.needs_rehash(weak) is True
gate("weak parameters demand rehash", weak_params)

def session_rules():
    uid = store.create_user(con, "s@example.com", "S", "session password 42")
    token = store.create_session(con, uid)
    row = con.execute("SELECT token_hash FROM sessions WHERE user_id=?", (uid,)).fetchone()
    assert row["token_hash"] != token, "token stored in plaintext"
    assert len(row["token_hash"]) == 64, "not sha256"
    assert store.session_user(con, token)["id"] == uid
    assert store.session_user(con, token + "x") is None, "forged token accepted"
    store.revoke(con, token)
    assert store.session_user(con, token) is None, "revoked token still valid"
    expired = store.create_session(con, uid, hours=0)
    assert store.session_user(con, expired) is None, "expired token accepted"
gate("session tokens hashed, unforgeable, revocable, expiring", session_rules)

def login_generic():
    r1 = store.login(con, "nobody@example.com", "whatever password", ip="1.2.3.4")
    r2 = store.login(con, "a@example.com", "definitely wrong", ip="1.2.3.4")
    assert r1["error"] == r2["error"] == "invalid_credentials", (r1, r2)
    t0 = time.perf_counter(); store.login(con, "nobody2@example.com", "whatever password")
    t1 = time.perf_counter(); store.login(con, "a@example.com", "definitely wrong")
    t2 = time.perf_counter()
    delta = abs((t1 - t0) - (t2 - t1)) * 1000
    print(f"      timing: unknown={1000*(t1-t0):.1f}ms wrong-password={1000*(t2-t1):.1f}ms delta={delta:.1f}ms")
    assert delta < 60, f"timing gap too large: {delta:.1f}ms"
gate("unknown user and wrong password are indistinguishable", login_generic)

def lockout():
    store.create_user(con, "lock@example.com", "L", "lockout password 9")
    for _ in range(store.MAX_FAILS):
        store.login(con, "lock@example.com", "bad password attempt")
    row = con.execute("SELECT locked_until FROM users WHERE email_norm='lock@example.com'").fetchone()
    assert row["locked_until"], "no lockout recorded"
    r = store.login(con, "lock@example.com", "lockout password 9")
    assert r["ok"] is False, "locked account logged in"
gate("lockout after repeated failures", lockout)

def no_secrets_in_audit():
    dump = " ".join(str(tuple(r)) for r in con.execute("SELECT event, user_id, ip_hash, detail FROM auth_audit"))
    for needle in ("correct horse battery", "session password 42", "owner password 123", "$argon2"):
        assert needle not in dump, f"secret leaked into audit: {needle}"
    assert "@" not in dump, "email body leaked into audit"
gate("no password, token or email in audit rows", no_secrets_in_audit)

ok = sum(1 for r in results if r[0])
for passed, name, err in results:
    print(("PASS  " if passed else "FAIL  ") + name + ("" if passed else "  <- " + err))
print(f"\n{ok}/{len(results)} gates passed")
sys.exit(0 if ok == len(results) else 1)
