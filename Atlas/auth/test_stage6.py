#!/usr/bin/env python3
"""Stage-6 gates: TOTP correctness (RFC 6238 vector), enrolment, login enforcement, recovery codes."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ["ATLAS_SESSION_PEPPER"] = "s6"
os.environ.setdefault("ATLAS_TOTP_KEY", "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=")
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
RFC_SECRET = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"   # ASCII "12345678901234567890"

def rfc_vector():
    assert store.totp_now(RFC_SECRET, at=59) == "287082", store.totp_now(RFC_SECRET, at=59)
    assert store.totp_now(RFC_SECRET, at=1111111109) == "081804", store.totp_now(RFC_SECRET, at=1111111109)
gate("matches RFC 6238 test vectors", rfc_vector)

def window_and_rejects():
    c = store.totp_now(RFC_SECRET, at=1000)
    assert store.totp_verify(RFC_SECRET, c, at=1000)
    assert store.totp_verify(RFC_SECRET, c, at=1030), "clock skew outside window"
    assert not store.totp_verify(RFC_SECRET, c, at=1200), "stale code accepted"
    assert not store.totp_verify(RFC_SECRET, "000000", at=1000) or c == "000000"
    assert not store.totp_verify(RFC_SECRET, "", at=1000)
gate("±30s window accepted, stale and empty codes refused", window_and_rejects)

def enrolment():
    uid = store.create_user(con, "otp@example.com", "OTP", "otp password 1234")
    secret, url = store.otp_setup(con, uid)
    assert url.startswith("otpauth://totp/") and secret in url
    try:
        store.otp_confirm(con, uid, "000000")
        raise AssertionError("confirmed with a wrong code")
    except ValueError as e:
        assert str(e) == "bad_code"
    codes = store.otp_confirm(con, uid, store.totp_now(secret))
    assert len(codes) == 10, len(codes)
    assert len(set(codes)) == 10, "duplicate recovery codes"
    row = con.execute("SELECT totp_enabled FROM users WHERE id=?", (uid,)).fetchone()
    assert row["totp_enabled"] == 1
    dump = " ".join(str(tuple(r)) for r in con.execute("SELECT code_hash, used_at FROM recovery_codes"))
    assert not any(c in dump for c in codes), "recovery code stored in plaintext"
    return uid
uid = None
def _run_enrolment():
    global uid
    uid = enrolment()
gate("enrolment needs a valid code; 10 recovery codes stored hashed", _run_enrolment)

def login_enforcement():
    global uid
    r = store.login(con, "otp@example.com", "otp password 1234")
    assert r["ok"] is False and r["error"] == "otp_required", r
    secret = store._dec(con.execute("SELECT totp_secret FROM users WHERE id=?", (uid,)).fetchone()["totp_secret"])
    assert store.login(con, "otp@example.com", "otp password 1234", otp="000000")["ok"] is False, "wrong OTP logged in"
    ok = store.login(con, "otp@example.com", "otp password 1234", otp=store.totp_now(secret))
    assert ok["ok"] is True, ok
gate("login requires the second factor and rejects a wrong one", login_enforcement)

def recovery():
    codes = []
    uid = con.execute("SELECT id FROM users WHERE email_norm='otp@example.com'").fetchone()["id"]
    secret = store._dec(con.execute("SELECT totp_secret FROM users WHERE id=?", (uid,)).fetchone()["totp_secret"])
    store.otp_disable(con, uid)
    store.otp_setup(con, uid)
    secret = store._dec(con.execute("SELECT totp_secret FROM users WHERE id=?", (uid,)).fetchone()["totp_secret"])
    codes = store.otp_confirm(con, uid, store.totp_now(secret))
    r = store.login(con, "otp@example.com", "otp password 1234", recovery=codes[0])
    assert r["ok"] is True, "recovery code rejected"
    r2 = store.login(con, "otp@example.com", "otp password 1234", recovery=codes[0])
    assert r2["ok"] is False, "recovery code replay accepted"
    r3 = store.login(con, "otp@example.com", "otp password 1234", recovery="AAAA-BBBB")
    assert r3["ok"] is False, "unknown recovery code accepted"
gate("recovery code works once, replay refused", recovery)

def disable_removes_factor():
    uid = con.execute("SELECT id FROM users WHERE email_norm='otp@example.com'").fetchone()["id"]
    store.otp_disable(con, uid)
    r = store.login(con, "otp@example.com", "otp password 1234")
    assert r["ok"] is True, "disabling left the factor enforced"
    assert con.execute("SELECT count(*) FROM recovery_codes WHERE user_id=?", (uid,)).fetchone()[0] == 0
gate("disabling clears secret and recovery codes", disable_removes_factor)

ok = sum(1 for x in results if x[0])
for passed, name, err in results:
    print(("PASS  " if passed else "FAIL  ") + name + ("" if passed else "  <- " + err))
print(f"\n{ok}/{len(results)} gates passed")
sys.exit(0 if ok == len(results) else 1)
