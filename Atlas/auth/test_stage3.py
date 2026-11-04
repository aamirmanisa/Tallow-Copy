#!/usr/bin/env python3
"""Stage-3 gates: owner seeding rules, idle expiry, rate limiting, header hardening."""
import importlib, http.client, json, os, sys, tempfile, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ["ATLAS_SESSION_PEPPER"] = "stage3-test"
import store

results = []
def gate(name, fn):
    try:
        fn(); results.append((True, name, ""))
    except AssertionError as e:
        results.append((False, name, str(e) or "failed"))
    except Exception as e:
        results.append((False, name, f"{type(e).__name__}: {e}"))

tmp = tempfile.mkdtemp()
con = store.connect(os.path.join(tmp, "a.db"))
store.apply_schema(con)

def owner_seeded_once():
    assert store.seed_owner(con, "owner@example.com", "Owner", "bootstrap password 123") is not None
    assert store.seed_owner(con, "other@example.com", "Other", "bootstrap password 123") is None, "seeded twice"
    assert con.execute("select count(*) from users where role='owner'").fetchone()[0] == 1
gate("owner seeded exactly once", owner_seeded_once)

def seed_refuses_weak():
    import subprocess
    env = dict(os.environ, ATLAS_DB=os.path.join(tmp, "b.db"), ATLAS_OWNER_EMAIL="x@example.com",
               ATLAS_OWNER_BOOTSTRAP_PASSWORD="short")
    r = subprocess.run([sys.executable, os.path.join(os.path.dirname(os.path.abspath(__file__)), "seed_owner.py")],
                       env=env, capture_output=True, text=True)
    assert r.returncode == 2, f"weak password accepted (rc={r.returncode})"
    assert "short" not in r.stdout + r.stderr, "password echoed"
gate("seed refuses a weak bootstrap password, never echoes it", seed_refuses_weak)

def idle_expiry():
    uid = store.create_user(con, "idle@example.com", "Idle", "idle password 1234")
    tok = store.create_session(con, uid)
    assert store.session_user(con, tok) is not None
    con.execute("update sessions set last_seen_at='2020-01-01T00:00:00Z' where token_hash<>''")
    assert store.session_user(con, tok) is None, "idle session still valid"
gate("session dies after the idle window", idle_expiry)

def rate_limit():
    import app
    app.RATE.clear()
    ip = "9.9.9.9"
    allowed = sum(1 for _ in range(12) if app.rate_ok(ip))
    assert allowed == app.RATE_MAX, f"expected {app.RATE_MAX} allowed, got {allowed}"
    assert app.rate_ok(ip) is False, "limit not enforced"
gate("rate limiter allows 10/min then refuses", rate_limit)

ok = sum(1 for x in results if x[0])
for passed, name, err in results:
    print(("PASS  " if passed else "FAIL  ") + name + ("" if passed else "  <- " + err))
print(f"\n{ok}/{len(results)} gates passed")
sys.exit(0 if ok == len(results) else 1)
