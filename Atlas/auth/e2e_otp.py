import http.client, json, os, sys
sys.path.insert(0, "/opt/atlas/auth")
import store
P = int(os.environ.get("ATLAS_PORT", "8095")); O = f"http://127.0.0.1:{P}"
con = store.connect(os.environ["ATLAS_DB"]); store.apply_schema(con)
if not con.execute("select 1 from users where email_norm='e2e@example.com'").fetchone():
    store.create_user(con, "e2e@example.com", "E2E", "e2e password 12345")

def call(m, path, body=None, jar=None, csrf=None):
    c = http.client.HTTPConnection("127.0.0.1", P, timeout=10)
    h = {"Content-Type": "application/json", "Origin": O}
    if jar: h["Cookie"] = "; ".join(f"{k}={v}" for k, v in jar.items())
    if csrf: h["X-CSRF-Token"] = csrf
    c.request(m, path, json.dumps(body).encode() if body is not None else None, h)
    r = c.getresponse(); raw = r.read().decode(); c.close()
    j = {}
    for sc in (r.headers.get_all("Set-Cookie") or []):
        k, v = sc.split(";")[0].split("=", 1); j[k] = v
    try: d = json.loads(raw)
    except Exception: d = {"raw": raw[:60]}
    return r.status, d, j

st, _, jar = call("POST", "/auth/login", {"email": "e2e@example.com", "password": "e2e password 12345"})
print("1. login                      ", st)
st, d, _ = call("POST", "/auth/otp/setup", {}, jar, jar["atlas_csrf"])
secret = d.get("secret", "")
print("2. secret issued              ", st, "len", len(secret))
st, d, _ = call("POST", "/auth/otp/confirm", {"code": store.totp_now(secret)}, jar, jar["atlas_csrf"])
codes = d.get("recovery_codes", [])
print("3. confirm with app code      ", st, "codes", len(codes))
st, d, _ = call("POST", "/auth/login", {"email": "e2e@example.com", "password": "e2e password 12345"})
print("4. login without code         ", st, d.get("error"))
st, d, jar2 = call("POST", "/auth/login", {"email": "e2e@example.com", "password": "e2e password 12345", "otp": store.totp_now(secret)})
print("5. login with app code        ", st, "session" if jar2.get("atlas_session") else d)
st, d, _ = call("POST", "/auth/login", {"email": "e2e@example.com", "password": "e2e password 12345", "otp": "999999"})
print("6. wrong code                 ", st, d.get("error"))
st, d, jar3 = call("POST", "/auth/login", {"email": "e2e@example.com", "password": "e2e password 12345", "recovery": codes[0]})
print("7. recovery code              ", st, "session" if jar3.get("atlas_session") else d)
st, d, _ = call("POST", "/auth/login", {"email": "e2e@example.com", "password": "e2e password 12345", "recovery": codes[0]})
print("8. recovery replay            ", st, d.get("error"))
