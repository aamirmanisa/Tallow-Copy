#!/usr/bin/env python3
"""Stage-2 gates: drive the real HTTP surface, assert on status, body and cookie flags."""
import http.client, json, os, sys, time

HOST = os.environ.get("ATLAS_BIND", "127.0.0.1")
PORT = int(os.environ.get("ATLAS_PORT", "8092"))
# Origin and DB must follow the instance under test: a bare run against a service
# started with a different ATLAS_ORIGIN yields 403 bad_origin on every POST, which
# looks like a product failure but is only a harness mismatch.
ORIGIN = os.environ.get("ATLAS_ORIGIN") or f"http://{HOST}:{PORT}"
DB = os.environ.get("ATLAS_DB") or "/tmp/stage2.db"
results = []


def call(method, path, body=None, headers=None, cookies=None):
    con = http.client.HTTPConnection(HOST, PORT, timeout=10)
    h = {"Content-Type": "application/json", "Origin": ORIGIN}
    h.update(headers or {})
    if cookies:
        h["Cookie"] = "; ".join(f"{k}={v}" for k, v in cookies.items())
    con.request(method, path, body=json.dumps(body).encode() if body is not None else None, headers=h)
    r = con.getresponse()
    raw = r.read().decode()
    setc = r.headers.get_all("Set-Cookie") or []
    out = {"code": r.status, "body": json.loads(raw) if raw.startswith("{") else raw,
           "setc": setc, "headers": dict(r.getheaders())}
    con.close()
    return out


def gate(name, fn):
    try:
        fn(); results.append((True, name, ""))
    except AssertionError as e:
        results.append((False, name, str(e) or "failed"))
    except Exception as e:
        results.append((False, name, f"{type(e).__name__}: {e}"))


stamp = str(int(time.time()))
EMAIL = f"stage2-{stamp}@example.com"
PW = "a very long password 42"
jc = {}
import store as _store
_con = _store.connect(DB)
_store.apply_schema(_con)


def fresh_invite(note="stage2"):
    """A registration case must consume its own invite.

    Reusing one code makes the second call fail as InviteInvalid before the handler
    ever reaches the branch under test, so the gate would report a fixture artefact.
    """
    return _store.create_invite(_con, None, note=note)[0]


def preflight():
    """Fail loudly if this harness is pointed at a service with a different Origin.

    Otherwise every POST answers 403 bad_origin and the run looks like a pile of
    product failures rather than a mis-paired fixture.
    """
    probe = call("POST", "/__preflight", {"probe": True})
    if probe["code"] == 403 and isinstance(probe["body"], dict) and probe["body"].get("error") == "bad_origin":
        sys.exit(f"HARNESS: {HOST}:{PORT} rejects Origin {ORIGIN!r} with 403 bad_origin.\n"
                 f"         Start the instance with ATLAS_ORIGIN={ORIGIN} or re-run with the origin it uses.\n"
                 f"         DB under test: {DB}")
preflight()


def register():
    r = call("POST", "/auth/register", {"email": EMAIL, "name": "Stage Two", "password": PW, "invite": fresh_invite("register")})
    assert r["code"] == 201, r
gate("register creates a viewer", register)


def duplicate_is_indistinguishable():
    # A valid, unused code: the duplicate check is what must answer, not the invite check.
    r = call("POST", "/auth/register", {"email": EMAIL.upper(), "name": "Again", "password": PW, "invite": fresh_invite("dup")})
    assert r["code"] == 202, r
    assert "created" not in json.dumps(r["body"]), "duplicate response leaks creation"
gate("duplicate email does not confirm existence", duplicate_is_indistinguishable)


def validation():
    bad = call("POST", "/auth/register", {"email": "nope", "name": "x", "password": "short", "invite": fresh_invite("bad")})
    assert bad["code"] == 400 and "fields" in bad["body"], bad
gate("input validation rejects bad fields", validation)


def login_bad():
    r = call("POST", "/auth/login", {"email": EMAIL, "password": "wrong password here"})
    assert r["code"] == 401 and r["body"]["error"] == "invalid_credentials", r
    unknown = call("POST", "/auth/login", {"email": "ghost@example.com", "password": "wrong password here"})
    assert unknown["body"] == r["body"], "unknown-user body differs"
gate("failed login generic, unknown user identical", login_bad)


def login_ok_cookie_flags():
    r = call("POST", "/auth/login", {"email": EMAIL, "password": PW})
    assert r["code"] == 200, r
    sc = " ".join(r["setc"])
    for flag in ("HttpOnly", "Secure", "SameSite=Lax", "Path=/"):
        assert flag.lower() in sc.lower(), f"missing {flag}: {sc}"
    assert "csrf" in r["body"]
    sess = [c for c in r["setc"] if c.startswith("atlas_session=")][0].split(";")[0].split("=", 1)[1]
    csrf = [c for c in r["setc"] if c.startswith("atlas_csrf=")][0].split(";")[0].split("=", 1)[1]
    jc.update({"atlas_session": sess, "atlas_csrf": csrf})
gate("login sets HttpOnly/Secure/SameSite cookie", login_ok_cookie_flags)


def me_requires_session():
    assert call("GET", "/auth/me")["code"] == 401
    r = call("GET", "/auth/me", cookies=jc)
    assert r["code"] == 200 and r["body"]["user"]["email"] == EMAIL, r
    assert r["body"]["user"]["role"] == "viewer", "registration granted a role above viewer"
gate("me works only with a valid session", me_requires_session)


def csrf_enforced():
    r = call("POST", "/auth/logout", cookies=jc)          # no CSRF header
    assert r["code"] == 403 and r["body"]["error"] == "csrf_failed", r
    assert call("GET", "/auth/me", cookies=jc)["code"] == 200, "logout ran without CSRF"
gate("logout rejects missing CSRF token", csrf_enforced)


def logout_revokes():
    r = call("POST", "/auth/logout", cookies=jc, headers={"X-CSRF-Token": jc["atlas_csrf"]})
    assert r["code"] == 200, r
    assert call("GET", "/auth/me", cookies=jc)["code"] == 401, "session still valid after logout"
gate("logout revokes the session server-side", logout_revokes)


def headers_and_secrecy():
    r = call("GET", "/auth/me")
    h = r["headers"]
    assert h.get("X-Content-Type-Options") == "nosniff"
    assert "no-referrer" in h.get("Referrer-Policy", "")
    assert h.get("Cache-Control") == "no-store"
    blob = json.dumps(r["body"])
    assert "$argon2" not in blob and PW not in blob, "secret in response body"
gate("security headers present, no secrets in responses", headers_and_secrecy)


ok = sum(1 for x in results if x[0])
print(f"# target origin={ORIGIN} host={HOST}:{PORT} db={DB}")
for passed, name, err in results:
    print(("PASS  " if passed else "FAIL  ") + name + ("" if passed else "  <- " + err))
print(f"\n{ok}/{len(results)} gates passed")
sys.exit(0 if ok == len(results) else 1)
