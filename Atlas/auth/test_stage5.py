#!/usr/bin/env python3
"""Stage-5 gates: admin panel permissions and edge cases, driven over HTTP."""
import http.client, json, os, sys, time, secrets
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ.setdefault("ATLAS_SESSION_PEPPER", "s5")
import store

HOST = os.environ.get("ATLAS_BIND", "127.0.0.1")
PORT = int(os.environ.get("ATLAS_PORT", "8094"))
# Follow the instance under test: a hardcoded origin makes every POST 403 bad_origin.
ORIGIN = os.environ.get("ATLAS_ORIGIN") or f"http://{HOST}:{PORT}"
DB = os.environ.get("ATLAS_DB") or "/tmp/s5.db"
results = []


def call(method, path, body=None, cookies=None, csrf=None, origin=ORIGIN):
    c = http.client.HTTPConnection(HOST, PORT, timeout=10)
    h = {"Content-Type": "application/json", "Origin": origin}
    if cookies: h["Cookie"] = "; ".join(f"{k}={v}" for k, v in cookies.items())
    if csrf: h["X-CSRF-Token"] = csrf
    c.request(method, path, json.dumps(body).encode() if body is not None else None, h)
    r = c.getresponse(); raw = r.read().decode()
    out = {"code": r.status, "body": json.loads(raw) if raw.startswith("{") else raw, "setc": r.headers.get_all("Set-Cookie") or []}
    c.close(); return out


def gate(name, fn):
    try:
        fn(); results.append((True, name, ""))
    except AssertionError as e:
        results.append((False, name, str(e) or "failed"))
    except Exception as e:
        results.append((False, name, f"{type(e).__name__}: {e}"))


def jar(r):
    out = {}
    for c in r["setc"]:
        k, v = c.split(";")[0].split("=", 1); out[k] = v
    return out


def login(email, pw):
    r = call("POST", "/auth/login", {"email": email, "password": pw})
    return r, jar(r)


OWNER = ("owner@example.com", "owner password 12345")
stamp = str(int(time.time()))
jc = {}

con = store.connect(DB)
store.apply_schema(con)
# When a real owner session is supplied, do NOT create a fixture owner: the live
# schema enforces exactly one owner (partial unique index one_owner), so seeding
# one against a real database raises IntegrityError before any gate can run.
_USE_REAL_OWNER = bool(os.environ.get("ATLAS_OWNER_COOKIE_FILE"))
if not con.execute("SELECT 1 FROM users WHERE email_norm='viewer@example.com'").fetchone():
    store.create_user(con, "viewer@example.com", "Viewer", "viewer password 12345")
if not _USE_REAL_OWNER and not con.execute("SELECT 1 FROM users WHERE email_norm='owner@example.com'").fetchone():
    store.create_user(con, "owner@example.com", "Owner", "owner password 12345", role="owner")
def perms():
    r = call("GET", "/admin/users/list")
    assert r["code"] == 401, f"anon got {r['code']}"
    _, vj = login("viewer@example.com", "viewer password 12345")
    r = call("GET", "/admin/users/list", cookies=vj)
    assert r["code"] == 403, f"viewer got {r['code']}"
    r = call("POST", "/admin/users/create", {"email": f"x{stamp}@e.com", "name": "X", "password": "x password 12345"}, cookies=vj)
    assert r["code"] == 403, f"viewer POST got {r['code']}"
gate("anonymous 401, viewer 403", perms)


def owner_login():
    """Verify as the real owner when a live session is supplied.

    Aamir's standing rule: verification always runs as the owner account, not a
    fixture user. The credential is a session token in a 0600 file — never a
    password in argv, env or a log:
        ATLAS_OWNER_COOKIE_FILE=/root/.atlas-owner-token
    Falls back to the fixture account only when no token file is present.
    """
    global jc
    tf = os.environ.get("ATLAS_OWNER_COOKIE_FILE")
    if tf and os.path.exists(tf):
        raw = open(tf).read()
        tok = raw.strip()
        # Accept either a bare token or a Netscape cookie jar written by `curl -c`,
        # so minting the file never requires the password to touch a log or argv.
        for line in raw.splitlines():
            if "atlas_session" not in line:
                continue
            parts = line.rstrip("\n").split("\t")
            tok = parts[-1].strip() if len(parts) >= 7 else \
                line.split("atlas_session=", 1)[-1].split(";")[0].strip()
            break
        # CSRF is pure double-submit (cookie must equal the X-CSRF-Token header),
        # so a supplied session needs a matching pair minted here — no login
        # response exists to deliver one.
        jc = {"atlas_session": tok, "atlas_csrf": secrets.token_urlsafe(24)}
        r = call("GET", "/auth/me", cookies=jc)
        assert r["code"] == 200 and r["body"]["user"]["role"] == "owner", \
            f"supplied session is not an owner session: {r['code']} {r.get('body')}"
        return
    r, j = login(*OWNER)
    assert r["code"] == 200, r
    jc = j
gate("owner logs in", owner_login)


def stats():
    r = call("GET", "/admin/stats", cookies=jc)
    assert r["code"] == 200 and r["body"]["users"] >= 2, r
gate("stats readable by owner", stats)


def csrf_gate():
    r = call("POST", "/admin/users/create", {"email": "nocsrf@e.com", "name": "N", "password": "n password 12345"}, cookies=jc)
    assert r["code"] == 403 and r["body"]["error"] == "csrf_failed", r
gate("admin POST without CSRF is refused", csrf_gate)


def create_user():
    r = call("POST", "/admin/users/create", {"email": f"made{stamp}@e.com", "name": "Made", "password": "made password 12345"}, cookies=jc, csrf=jc["atlas_csrf"])
    assert r["code"] == 201, r
    r2 = call("POST", "/admin/users/create", {"email": f"made{stamp}@e.com", "name": "Dup", "password": "made password 12345"}, cookies=jc, csrf=jc["atlas_csrf"])
    assert r2["code"] == 409, r2
    r3 = call("POST", "/admin/users/create", {"email": f"own{stamp}@e.com", "name": "O", "password": "own password 12345", "role": "owner"}, cookies=jc, csrf=jc["atlas_csrf"])
    assert r3["code"] == 400, f"owner role grantable: {r3}"
gate("create user works; duplicate 409; owner role refused", create_user)


def disable_kills_session():
    _, target = login(f"made{stamp}@e.com", "made password 12345")
    assert call("GET", "/auth/me", cookies=target)["code"] == 200
    uid = call("GET", "/admin/users/list", cookies=jc)["body"]["users"][-1]["id"]
    r = call("POST", "/admin/users/disable", {"id": uid, "disabled": True}, cookies=jc, csrf=jc["atlas_csrf"])
    assert r["code"] == 200, r
    assert call("GET", "/auth/me", cookies=target)["code"] == 401, "disabled user's live session survived"
    r2 = call("POST", "/auth/login", {"email": f"made{stamp}@e.com", "password": "made password 12345"})
    assert r2["code"] == 401, "disabled account could log in"
    assert r2["body"] == {"error": "invalid_credentials"}, "disabled account leaks its state"
    call("POST", "/admin/users/disable", {"id": uid, "disabled": False}, cookies=jc, csrf=jc["atlas_csrf"])
    assert call("POST", "/auth/login", {"email": f"made{stamp}@e.com", "password": "made password 12345"})["code"] == 200, "re-enable failed"
    return uid
gate("disable kills the live session and blocks login", disable_kills_session)


def revoke_and_delete():
    target_id = call("GET", "/admin/users/list", cookies=jc)["body"]["users"][-1]["id"]
    _, t = login(f"made{stamp}@e.com", "made password 12345")
    r = call("POST", "/admin/users/revoke", {"id": target_id}, cookies=jc, csrf=jc["atlas_csrf"])
    assert r["code"] == 200 and r["body"]["sessions_revoked"] >= 1, r
    assert call("GET", "/auth/me", cookies=t)["code"] == 401, "revoked session still valid"
    r = call("POST", "/admin/users/delete", {"id": target_id}, cookies=jc, csrf=jc["atlas_csrf"])
    assert r["code"] == 200, r
    assert call("POST", "/auth/login", {"email": f"made{stamp}@e.com", "password": "made password 12345"})["code"] == 401
gate("revoke sessions and delete account", revoke_and_delete)


def self_protection():
    me = call("GET", "/admin/users/list", cookies=jc)["body"]["me"]
    assert call("POST", "/admin/users/delete", {"id": me}, cookies=jc, csrf=jc["atlas_csrf"])["code"] == 409
    assert call("POST", "/admin/users/disable", {"id": me, "disabled": True}, cookies=jc, csrf=jc["atlas_csrf"])["code"] == 409
    assert call("GET", "/auth/me", cookies=jc)["code"] == 200, "owner locked itself out"
gate("admin cannot delete or disable itself", self_protection)


def wrong_origin():
    r = call("POST", "/admin/users/create", {"email": "z@e.com", "name": "Z", "password": "z password 12345"},
             cookies=jc, csrf=jc["atlas_csrf"], origin="https://evil.example")
    assert r["code"] == 403 and r["body"]["error"] == "bad_origin", r
gate("cross-origin admin POST refused", wrong_origin)

def addresses_gate():
    """The published-address endpoint: session required, and no TABC licence id in any row."""
    r = call("GET", "/api/addresses?q=alba&limit=5")
    assert r["code"] == 401, f"anonymous got {r['code']}"
    r = call("GET", "/api/addresses?q=alba&limit=5", cookies=jc)
    assert r["code"] == 200, f"session got {r['code']}: {str(r['body'])[:160]}"
    body = r["body"]
    assert isinstance(body.get("results"), list), f"no results list: {str(body)[:160]}"
    # The response is the two cleared sources only. A licence column would mean the TABC rows
    # (no reuse grant) reached the wire, so check the shape rather than trusting the query.
    allowed = {"kind", "id", "name", "address", "city", "zip", "county", "source",
               "operating_now", "hq_city", "hq_state", "taxpayer_name", "organization_type",
               "lat", "lon"}
    for row in body["results"]:
        extra = set(row) - allowed
        assert not extra, f"unexpected field(s) in result: {sorted(extra)}"
    raw = json.dumps(body).lower()
    assert "licence" not in raw and "license" not in raw, "licence id leaked into the response"
gate("addresses: 401 anon, 200 with session, no licence id", addresses_gate)

ok = sum(1 for x in results if x[0])
print(f"# target origin={ORIGIN} host={HOST}:{PORT} db={DB}")
for passed, name, err in results:
    print(("PASS  " if passed else "FAIL  ") + name + ("" if passed else "  <- " + err))
print(f"\n{ok}/{len(results)} gates passed")
sys.exit(0 if ok == len(results) else 1)
