#!/usr/bin/env python3
"""Stage-7 gates: secrets encrypted at rest, replay refusal, OTP lockout, fail-closed decrypt."""
import os, sys, tempfile, base64
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ["ATLAS_SESSION_PEPPER"] = "s7"
os.environ["ATLAS_TOTP_KEY"] = base64.b64encode(b"k" * 32).decode()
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

def enrolled():
    uid = store.create_user(con, "enc@example.com", "Enc", "enc password 12345")
    secret, _ = store.otp_setup(con, uid)
    row = con.execute("SELECT totp_secret FROM users WHERE id=?", (uid,)).fetchone()
    blob = row["totp_secret"]
    assert blob.startswith("gcm1:"), "secret not encrypted at rest"
    assert secret not in blob, "plaintext secret present in the database"
    assert store._dec(blob) == secret, "round-trip failed"
    codes = store.otp_confirm(con, uid, store.totp_now(secret))
    return uid, secret, codes
state = {}
def run():
    state["uid"], state["secret"], state["codes"] = enrolled()
gate("secret encrypted with AES-GCM at rest, decrypts correctly", run)

def tamper_fails_closed():
    blob = con.execute("SELECT totp_secret FROM users WHERE id=?", (state["uid"],)).fetchone()["totp_secret"]
    flipped = blob[:-6] + ("AAAAAA" if not blob.endswith("AAAAAA") else "BBBBBB")
    try:
        store._dec(flipped)
        raise AssertionError("tampered ciphertext decrypted without error")
    except AssertionError:
        raise
    except Exception:
        pass
gate("tampered ciphertext fails closed", tamper_fails_closed)

def replay_refused():
    s = state["secret"]
    code = store.totp_now(s)
    r1 = store.login(con, "enc@example.com", "enc password 12345", otp=code)
    assert r1["ok"] is True, r1
    r2 = store.login(con, "enc@example.com", "enc password 12345", otp=code)
    assert r2["ok"] is False, "same code accepted twice"
gate("a code cannot be replayed", replay_refused)

def lockout_on_bad_otp():
    store.otp_disable(con, state["uid"])
    secret, _ = store.otp_setup(con, state["uid"])
    store.otp_confirm(con, state["uid"], store.totp_now(secret))
    for i in range(store.MAX_FAILS):
        r = store.login(con, "enc@example.com", "enc password 12345", otp="000000")
        assert r["ok"] is False
    row = con.execute("SELECT failed_count, locked_until FROM users WHERE id=?", (state["uid"],)).fetchone()
    assert row["locked_until"], "no lockout after repeated bad OTPs"
    r = store.login(con, "enc@example.com", "enc password 12345", otp=store.totp_now(secret))
    assert r["ok"] is False, "locked account logged in with a valid code"
gate("repeated bad OTPs trigger lockout", lockout_on_bad_otp)

ok = sum(1 for x in results if x[0])
for passed, name, err in results:
    print(("PASS  " if passed else "FAIL  ") + name + ("" if passed else "  <- " + err))
print(f"\n{ok}/{len(results)} gates passed")
sys.exit(0 if ok == len(results) else 1)
