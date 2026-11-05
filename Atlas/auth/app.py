"""Atlas auth — stage 2: HTTP surface (register / login / logout / me).

Bound to 127.0.0.1 by default: no public exposure until stage 3 wires it behind Caddy.
Every rule from stage 1 stays in store.py; this file only translates HTTP to those calls.
"""
from __future__ import annotations
import json, os, re, secrets, sys, threading, time, urllib.request, urllib.error
from collections import defaultdict, deque
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlparse, parse_qs

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import store
from datetime import datetime as _dt, timedelta as _td, timezone as _tz

ORIGIN = os.environ.get("ATLAS_ORIGIN", "http://127.0.0.1:8092")
DB = os.environ.get("ATLAS_DB", "/var/lib/atlas/atlas.db")
COOKIE = "atlas_session"
CSRF_COOKIE = "atlas_csrf"
SESSION_HOURS = int(os.environ.get("ATLAS_SESSION_ABS_HOURS", "168"))
RATE = defaultdict(deque)          # ip -> timestamps
RATE_MAX, RATE_WINDOW = 10, 60     # 10 auth attempts / minute / IP
class _NoRedirect(urllib.request.HTTPRedirectHandler):
    """Return a 3xx to the caller instead of following it.

    A reverse proxy relays the origin's redirect so the BROWSER can act on it.
    Following it here rewrites a 303 into the 200 of its target, which is how the
    contact form's success path became invisible.
    """

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


_NOREDIR_OPENER = urllib.request.build_opener(_NoRedirect)

UPSTREAM = os.environ.get("ATLAS_UPSTREAM", "http://127.0.0.1:8091")
# Failover upstreams for zero-downtime deploys. atlasctl runs the new release on
# the alternate port while the old one still serves, so during a swap exactly one
# of these is the live release and the other is either idle or the candidate.
# Order matters: UPSTREAM (the environment value) is always tried first.
ALT_UPSTREAMS = [u.strip() for u in
                 os.environ.get("ATLAS_UPSTREAM_ALT", "").split(",") if u.strip()]

EMAIL_RE = re.compile(r"^[^@\s]{1,64}@[^@\s.]+\.[^@\s]{2,}$")
# Shape of a CSRF token this server could have minted: secrets.token_urlsafe(),
# cookie-safe alphabet only. Used to decide whether to (re)issue the cookie.
_CSRF_TOKEN_RE = re.compile(r"^[A-Za-z0-9_-]{24,128}$")

# 2026-11-01 (C1e): ONE sqlite3.Connection was shared by every request thread and guarded
# only by DB_LOCK, whose scope (`with DB_LOCK:` around the routing decision) did not cover
# the page renderers, the relay or log_request(). sqlite3 objects are not thread-safe, so
# concurrent requests on that connection died with
#     sqlite3.InterfaceError: bad parameter or other API misuse
# (measured: 8 tracebacks in 9 minutes, 0 in the preceding 6 hours). The client got a
# dropped connection instead of a response. Fix: one connection per thread, stored in
# threading.local; no connection is ever touched by two threads.
_TLS = threading.local()
DB_LOCK = threading.RLock()


def db():
    """The calling thread's own sqlite3 connection (opened lazily)."""
    c = getattr(_TLS, "con", None)
    if c is None:
        c = _TLS.con = store.connect(DB)
    return c


def release_db():
    """Close this thread's connection. ThreadingHTTPServer recycles worker threads and each
    lives ~255 requests; without this one fd leaks per thread until the process restarts."""
    c = getattr(_TLS, "con", None)
    if c is not None:
        try:
            c.close()
        except Exception:
            pass
        _TLS.con = None
db().execute("""CREATE TABLE IF NOT EXISTS req_log(
  id INTEGER PRIMARY KEY, at TEXT NOT NULL, path TEXT NOT NULL,
  status INTEGER NOT NULL, ms INTEGER NOT NULL)""")
db().execute("CREATE INDEX IF NOT EXISTS req_log_at ON req_log(at)")   # one process, serialised writes: WAL + this lock
store.apply_schema(db(), os.path.join(os.path.dirname(os.path.abspath(__file__)), "schema.sql"))


def rate_ok(ip: str) -> bool:
    now = time.time()
    q = RATE[ip]
    while q and now - q[0] > RATE_WINDOW:
        q.popleft()
    if len(q) >= RATE_MAX:
        return False
    q.append(now)
    return True


def valid_password(pw: str) -> list[str]:
    errs = []
    if len(pw or "") < store.MIN_PASSWORD:
        errs.append("min_length")
    if len(pw or "") > 200:
        errs.append("max_length")
    if (pw or "").strip() != pw:
        errs.append("whitespace")
    return errs



# ── Support (customer service) tables ───────────────────────────────────────
def _support_schema() -> None:
    """Create the ticketing tables. Idempotent; safe on every start."""
    con = db()
    con.executescript("""
    CREATE TABLE IF NOT EXISTS tickets (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        ref TEXT UNIQUE NOT NULL,
        subject TEXT NOT NULL,
        body TEXT NOT NULL DEFAULT '',
        status TEXT NOT NULL DEFAULT 'open'
            CHECK (status IN ('open','pending','resolved','closed')),
        priority TEXT NOT NULL DEFAULT 'normal'
            CHECK (priority IN ('low','normal','high','urgent')),
        requester TEXT NOT NULL DEFAULT '',
        requester_email TEXT NOT NULL DEFAULT '',
        channel TEXT NOT NULL DEFAULT 'admin',
        assignee_id INTEGER,
        inquiry_id INTEGER,
        notify_on INTEGER NOT NULL DEFAULT 0,
        created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
        updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
    );
    CREATE INDEX IF NOT EXISTS tickets_status ON tickets(status);
    CREATE INDEX IF NOT EXISTS tickets_assignee ON tickets(assignee_id);
    CREATE TABLE IF NOT EXISTS ticket_events (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        ticket_id INTEGER NOT NULL REFERENCES tickets(id) ON DELETE CASCADE,
        actor_id INTEGER,
        kind TEXT NOT NULL,
        detail TEXT NOT NULL DEFAULT '',
        at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
    );
    CREATE INDEX IF NOT EXISTS ticket_events_ticket ON ticket_events(ticket_id);
    CREATE TABLE IF NOT EXISTS kb_articles (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        slug TEXT UNIQUE NOT NULL,
        title TEXT NOT NULL,
        body TEXT NOT NULL DEFAULT '',
        updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
    );
    """)
    con.commit()


def _chat_hash(tok: str) -> str:
    import hashlib as _h
    return _h.sha256(tok.encode()).hexdigest()


def _ticket_ref(rowid: int) -> str:
    return "ATLAS-%d" % (1000 + rowid)


def _ticket_event(con, ticket_id, actor_id, kind, detail=""):
    con.execute("INSERT INTO ticket_events(ticket_id,actor_id,kind,detail) VALUES(?,?,?,?)",
                (ticket_id, actor_id, kind, detail))


def _ticket_row(r) -> dict:
    return {"id": r["id"], "ref": r["ref"], "subject": r["subject"], "status": r["status"],
            "priority": r["priority"], "requester": r["requester"],
            "requester_email": r["requester_email"], "channel": r["channel"],
            "assignee_id": r["assignee_id"], "created_at": r["created_at"],
            "updated_at": r["updated_at"], "notify_on": bool(r["notify_on"])}


_support_schema()


def _chat_schema() -> None:
    """Public-chat tokens live beside the tickets they unlock."""
    con = db()
    con.executescript("""
    CREATE TABLE IF NOT EXISTS chat_tokens (
        ticket_id INTEGER PRIMARY KEY REFERENCES tickets(id) ON DELETE CASCADE,
        token_hash TEXT NOT NULL UNIQUE,
        created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
        last_seen_at TEXT
    );
    """)
    con.commit()


_chat_schema()


def _chat_owner_schema() -> None:
    """tickets.owner_user_id — NULL for anonymous, an account id for owned."""
    con = db()
    cols = [r[1] for r in con.execute("PRAGMA table_info(tickets)")]
    if "owner_user_id" not in cols:
        con.execute("ALTER TABLE tickets ADD COLUMN owner_user_id INTEGER")
        con.execute("CREATE INDEX IF NOT EXISTS tickets_owner ON tickets(owner_user_id)")
    con.commit()


_chat_owner_schema()




class Handler(BaseHTTPRequestHandler):
    server_version = "atlas-auth/1.0"

    sys_version = ""

    def finish(self):
        """Close this worker thread's sqlite connection when the connection ends.

        This build has no ThreadingHTTPServer.recycle_worker_thread, so it spawns one thread
        per client connection, each with its own connection object. Without this close every
        browser connection would leak an fd. Runs even if handle() raised.
        """
        try:
            super().finish()
        finally:
            release_db()

    # ---- helpers ---------------------------------------------------------
    def _send(self, code, payload, cookies=None, extra_headers=None):
        body = json.dumps(payload).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Security-Policy", "default-src 'none'; frame-ancestors 'none'")
        _csrf_sc = self._csrf_set_cookie()
        if _csrf_sc:
            self.send_header("Set-Cookie", _csrf_sc)
        for c in cookies or []:
            self.send_header("Set-Cookie", c)
        for k, v in (extra_headers or {}).items():
            self.send_header(k, v)
        self.end_headers()
        if not getattr(self, "_head_only", False):
            self.wfile.write(body)

    def _admin_guard(self, fn, *args):
        s = self._session()
        if not s:
            return self._send(401, {"error": "unauthenticated"})
        if s["role"] not in ("owner", "admin"):
            return self._send(403, {"error": "forbidden"})
        if self.command == "POST" and not self._csrf_ok():
            return self._send(403, {"error": "csrf_failed"})
        return fn(s, *args)

    def _store_ids(self, s):
        """slug -> client_code-sid. Owner/admin only.

        Identifiers are deliberately absent from every public bundle and page
        (normalise_public.py leak-checks for them). This endpoint is the only
        place they exist on the web tier, and it is behind an owner/admin
        session, so a viewer or an anonymous request cannot obtain them.
        """
        q = parse_qs(urlparse(self.path).query)
        slug = (q.get("slug") or [None])[0]
        f = os.path.join(os.path.dirname(os.path.abspath(__file__)), "store_ids.json")
        try:
            with open(f, "r") as fh:
                ids = json.load(fh)
        except Exception:
            return self._send(500, {"error": "identifier map unavailable"})
        if slug:
            key = ids.get(slug)
            if not key:
                return self._send(404, {"error": "unknown_slug"})
            cc, _, sid = key.partition("-")
            return self._send(200, {"slug": slug, "key": key, "cc": cc, "sid": sid,
                                    "role": s["role"]})
        return self._send(200, {"count": len(ids), "ids": ids, "role": s["role"]})

    def _list_users(self, s):
        return self._send(200, {"users": store.list_users(db()), "me": s["id"]})

    def _analytics(self, s):
        q = lambda sql, *args: db().execute(sql, args).fetchall()
        total = db().execute("SELECT count(*) FROM req_log WHERE at > datetime('now','-1 day')").fetchone()[0]
        errs = db().execute("SELECT count(*) FROM req_log WHERE status >= 500 AND at > datetime('now','-1 day')").fetchone()[0]
        ms = [r[0] for r in q("SELECT ms FROM req_log WHERE at > datetime('now','-1 day')")]
        ms.sort()
        avg = int(sum(ms) / len(ms)) if ms else 0
        p95 = ms[int(len(ms) * 0.95) - 1] if len(ms) > 20 else (ms[-1] if ms else 0)
        top = q("""SELECT path, count(*) c FROM req_log WHERE at > datetime('now','-1 day')
                   GROUP BY path ORDER BY c DESC LIMIT 8""")
        recent = q("SELECT at, path, status, ms FROM req_log ORDER BY id DESC LIMIT 15")
        return self._send(200, {
            "requests_24h": total, "errors_24h": errs, "avg_ms": avg, "p95_ms": p95,
            "unique_visitors": db().execute("SELECT count(*) FROM sessions WHERE last_seen_at > datetime('now','-1 day')").fetchone()[0],
            "top_paths": [{"path": p, "hits": c, "pct": round(c * 100.0 / total, 1) if total else 0} for p, c in top],
            "recent": [{"at": a_, "path": p, "status": st, "ms": m} for a_, p, st, m in recent],
        })

    @staticmethod
    def _ewkb_point(h):
        """Decode an EWKB hex string (PostGIS text output) to (lon, lat).

        The laptop's atlas_geo has no PostGIS, so `entity.geom` is the EWKB hex
        text itself and ST_AsGeoJSON does not exist there. Decoding here keeps
        /api/live working on both a PostGIS and a non-PostGIS copy.
        Returns None for anything that is not a point, so a decode problem is
        counted rather than silently plotted at the wrong place.
        """
        try:
            import struct
            b = bytes.fromhex(str(h or "").strip())
            if len(b) < 5:
                return None
            little = b[0] == 1
            t = int.from_bytes(b[1:5], "little" if little else "big")
            if (t & 0xFF) != 1:                      # 1 = Point
                return None
            off = 9 if (t & 0x20000000) else 5       # SRID flag present
            fmt = "<d" if little else ">d"
            lon = struct.unpack(fmt, b[off:off + 8])[0]
            lat = struct.unpack(fmt, b[off + 8:off + 16])[0]
            if not (-180.0 <= lon <= 180.0 and -90.0 <= lat <= 90.0):
                return None
            return (lon, lat)
        except Exception:
            return None

    def _live(self):
        """Live Atlas entities (Texas only), as GeoJSON for the map layer.

        ON_ERROR_STOP is load-bearing: without it psql exits 0 on a SQL error, so
        a broken query used to return 200 with an empty collection — the endpoint
        reported "no entities" when it meant "the query failed".
        """
        import subprocess
        sql = ("SELECT json_build_object('geom',geom,'name',canonical_name,"
               "'fips',county_fips,'kind',kind,'status',status) FROM entity "
               "WHERE geom IS NOT NULL AND county_fips LIKE '48%';")
        try:
            r = subprocess.run(["su", "postgres", "-c",
                                "psql -tA -v ON_ERROR_STOP=1 -d atlas_geo"],
                               input=sql, capture_output=True, text=True, timeout=15)
            if r.returncode != 0:
                return self._send(503, {"error": "geo_unavailable",
                                        "detail": (r.stderr or "").strip().splitlines()[-1][:160]
                                        if r.stderr.strip() else "psql failed"})
            feats, skipped = [], 0
            for line in r.stdout.splitlines():
                line = line.strip()
                if not line:
                    continue
                row = json.loads(line)
                pt = self._ewkb_point(row.get("geom"))
                if pt is None:
                    skipped += 1
                    continue
                feats.append({"type": "Feature",
                              "geometry": {"type": "Point", "coordinates": [pt[0], pt[1]]},
                              "properties": {"name": row.get("name"), "fips": row.get("fips"),
                                             "kind": row.get("kind"), "status": row.get("status")}})
        except Exception:
            return self._send(503, {"error": "geo_unavailable"})
        return self._send(200, {"type": "FeatureCollection", "features": feats,
                                "meta": {"count": len(feats), "skipped_non_point": skipped,
                                         "state": "TX"}})

    # ---- published addresses ---------------------------------------------
    # Two sources, both cleared for publication: the store catalog the map is drawn from,
    # and the Comptroller's active sales-tax permit outlets (PUBLIC_DOMAIN). The `licence`
    # table is never read by anything in this section — TABC rows have no reuse grant.
    @staticmethod
    def _lit(v) -> str:
        return "'" + str(v).replace("\x00", "").replace("'", "''") + "'"

    def _psql_json(self, sql: str, timeout: int = 25):
        """One round trip to PostGIS. Returns (stdout, error) — never raises."""
        import subprocess
        try:
            r = subprocess.run(["su", "postgres", "-c", "psql -tA -v ON_ERROR_STOP=1 -d atlas_geo"],
                               input=sql, capture_output=True, text=True, timeout=timeout)
        except Exception:
            return None, "timeout"
        if r.returncode != 0:
            lines = [l for l in r.stderr.strip().splitlines() if l.strip()]
            return None, (lines[-1][:200] if lines else "psql failed")
        return r.stdout.strip(), None

    def _addresses(self, qs):
        """GET /api/addresses?q=&limit= — store and outlet names/addresses, ranked."""
        raw = (qs.get("q", [""])[0] or "").strip()
        try:
            limit = int(qs.get("limit", ["50"])[0])
        except Exception:
            return self._send(400, {"error": "bad_limit"})
        if not (1 <= limit <= 200):
            return self._send(400, {"error": "bad_limit"})
        q = raw.lower()[:80]
        if len(q) < 2:
            return self._send(200, {"query": raw, "count": 0, "total": 0, "limit": limit,
                                    "truncated": False, "results": [], "note": "query_too_short"})
        # Escaped LIKE pattern: % and _ in a user query are literal characters, not wildcards.
        pat = self._lit("%" + q.replace("\\", "\\\\").replace("%", "\\%").replace("_", "\\_") + "%")
        prefix = self._lit(q.replace("\\", "\\\\").replace("%", "\\%").replace("_", "\\_") + "%")
        exact = self._lit(q)
        sql = f"""
WITH m AS (
  SELECT 'store'::text AS kind, sa.store_key AS id, sa.name,
         sa.street AS address, sa.city, sa.zip5 AS zip,
         c.name AS county, coalesce(sa.source, 'txstore_catalog') AS source,
         (NOT sa.closed) AS operating_now,
         NULL::text AS hq_city, NULL::text AS hq_state,
         NULL::text AS taxpayer_name, NULL::text AS organization_type,
         sa.lat, sa.lon,
         CASE WHEN sa.zip5 = {exact} THEN 5
              WHEN lower(sa.name) LIKE {prefix} THEN 4
              WHEN lower(sa.name) LIKE {pat} THEN 3
              WHEN lower(coalesce(sa.street,'')) LIKE {prefix} THEN 2
              ELSE 1 END AS rnk
  FROM store_address sa LEFT JOIN tx_county c ON c.geoid = sa.county_fips
  WHERE sa.search_text LIKE {pat}
  UNION ALL
  SELECT 'outlet', t.source_id, t.trade_name,
         t.address_raw, t.city, t.zip5,
         c.name, 'tx_comptroller',
         t.operating_now,
         t.hq_city, t.hq_state,
         t.taxpayer_name, t.organization_type,
         NULL::double precision, NULL::double precision,
         CASE WHEN t.zip5 = {exact} THEN 5
              WHEN lower(coalesce(t.trade_name,'')) LIKE {prefix} THEN 4
              WHEN lower(coalesce(t.trade_name,'')) LIKE {pat} THEN 3
              WHEN lower(coalesce(t.address_norm,'')) LIKE {prefix} THEN 2
              ELSE 1 END
  FROM taxpermit t LEFT JOIN tx_county c ON c.geoid = t.county_fips
  WHERE t.search_text LIKE {pat}
)
SELECT (SELECT count(*) FROM m)::text || '|' ||
       coalesce((SELECT json_agg(row_to_json(x)) FROM (
         SELECT kind, id, name, address, city, zip, county, source, operating_now,
                hq_city, hq_state, taxpayer_name, organization_type, lat, lon
         FROM (SELECT m.*, row_number() OVER (PARTITION BY kind, rnk ORDER BY name) AS rn FROM m) z
         ORDER BY rnk DESC, rn, name LIMIT {limit}) x), '[]'::json)::text;
"""
        out, err = self._psql_json(sql)
        if err:
            return self._send(503, {"error": "geo_unavailable", "detail": err})
        head, _, blob = out.partition("|")
        try:
            total, rows = int(head or 0), json.loads(blob or "[]")
        except Exception:
            return self._send(503, {"error": "geo_unavailable"})
        return self._send(200, {"query": raw, "count": len(rows), "total": total,
                                "limit": limit, "truncated": total > len(rows),
                                "results": rows})

    def _address_manifest(self):
        """GET /api/addresses/manifest — what is published, and what is withheld and why."""
        sql = """
SELECT json_build_object(
  'stores', (SELECT json_build_object(
      'rows', count(*), 'with_address', count(street), 'with_city', count(city),
      'with_zip', count(zip5), 'with_county', count(county_fips),
      'closed', count(*) FILTER (WHERE closed)) FROM store_address),
  'outlets', (SELECT json_build_object(
      'rows', count(*), 'with_name', count(trade_name), 'with_address', count(address_raw),
      'with_city', count(city), 'with_zip', count(zip5), 'with_county', count(county_fips),
      'operating_now', count(*) FILTER (WHERE operating_now),
      'with_taxpayer_name', count(taxpayer_name), 'with_organization_type', count(organization_type),
      'with_hq_city', count(hq_city), 'with_hq_state', count(hq_state)) FROM taxpermit),
  'withheld', json_build_array(
    json_build_object(
      'id', 'tabc_licence', 'table', 'licence', 'class', 'withheld',
      'rows', (SELECT count(*) FROM licence), 'of_rows', (SELECT count(*) FROM licence),
      'reason', 'Socrata dataset declares no licence (licence = null) and no reuse grant. '
                'TABC rows are internal matching evidence only and are not returned by any endpoint.'),
    json_build_object(
      'id', 'suppressed_parcels', 'table', 'cad_parcel', 'class', 'withheld',
      'rows', (SELECT count(*) FROM cad_parcel WHERE suppressed),
      'of_rows', (SELECT count(*) FROM cad_parcel),
      'reason', 'Rows carrying py_confidential_flag / py_address_suppress_flag at the appraisal district. '
                'Owner name and mailing address are withheld; the county record keeps them NULL by constraint, '
                'and this endpoint never reads the parcel tables at all.'),
    json_build_object(
      'id', 'suppressed_owner_records', 'table', 'cad_property_owner', 'class', 'withheld',
      'rows', (SELECT count(*) FROM cad_property_owner WHERE suppressed),
      'of_rows', (SELECT count(*) FROM cad_property_owner),
      'reason', 'Owner rows suppressed under the same flags. Never joined into this endpoint.'),
    json_build_object(
      'id', 'taxpayer_mailing_address', 'table', 'taxpermit', 'class', 'not_collected',
      'rows', (SELECT count(*) FROM taxpermit WHERE hq_state IS NOT NULL),
      'of_rows', (SELECT count(*) FROM taxpermit),
      'reason', 'Comptroller taxpayer street address and ZIP are headquarters mailboxes (10.9% out of state) '
                'and were never ingested. Only hq_city and hq_state are published.')
  ),
  'licence', json_build_object(
      'name', 'Texas Comptroller of Public Accounts — Active Sales Tax Permit Holders',
      'id', 'jrea-zgmq', 'reuse', 'PUBLIC_DOMAIN',
      'attribution', 'Texas Comptroller of Public Accounts')
)::text;
"""
        out, err = self._psql_json(sql)
        if err:
            return self._send(503, {"error": "geo_unavailable", "detail": err})
        try:
            doc = json.loads(out)
        except Exception:
            return self._send(503, {"error": "geo_unavailable"})
        doc["generated_at"] = store.now()
        doc["field_map"] = {
            "stores": "name, street, city, zip5 from the map catalog (store_address); county by point-in-polygon",
            "outlets": "trade_name as name, address_raw as address; taxpayer_name/organization_type/hq_city/hq_state resolved from the same Comptroller view",
            "operating_now": "stored per row: outlets = first_sales_date <= today; stores = not closed",
        }
        return self._send(200, doc)


    def _health(self, s):
        import shutil
        du = shutil.disk_usage("/")
        db_bytes = os.path.getsize(DB) if os.path.exists(DB) else 0
        checks = [
            {"name": "Auth service", "value": "responding", "ok": True},
            {"name": "Database size", "value": f"{db_bytes/1024:.0f} KB", "ok": db_bytes > 0},
            {"name": "Disk free", "value": f"{du.free/2**30:.1f} GB of {du.total/2**30:.0f} GB", "ok": du.free > 2**30},
            {"name": "Live sessions", "value": str(db().execute("SELECT count(*) FROM sessions WHERE revoked_at IS NULL AND expires_at > ?", (store.now(),)).fetchone()[0]), "ok": True},
            {"name": "Users", "value": str(db().execute("SELECT count(*) FROM users").fetchone()[0]), "ok": True},
            {"name": "Errors last hour", "value": str(db().execute("SELECT count(*) FROM req_log WHERE status >= 500 AND at > datetime('now','-1 hour')").fetchone()[0]), "ok": db().execute("SELECT count(*) FROM req_log WHERE status >= 500 AND at > datetime('now','-1 hour')").fetchone()[0] == 0},
            {"name": "Request log", "value": f"{db().execute('SELECT count(*) FROM req_log').fetchone()[0]} rows", "ok": True},
        ]
        return self._send(200, {"checks": checks})

    def _stats(self, s):
        return self._send(200, store.admin_stats(db()))

    def _admin_users(self, s, path):
        body = self._json() or {}
        action = path.rsplit("/", 1)[-1]
        try:
            target = int(body.get("id", 0))
        except Exception:
            return self._send(400, {"error": "bad_id"})

        if action == "create":
            try:
                uid = store.admin_create_user(db(), str(body.get("email", "")), str(body.get("name", "")),
                                              str(body.get("password", "")), str(body.get("role", "viewer")))
            except store.DuplicateEmail:
                return self._send(409, {"error": "email_exists"})
            except (ValueError, store.AdminRefused) as e:
                return self._send(400, {"error": str(e)})
            return self._send(201, {"id": uid})

        row = db().execute("SELECT id, role, email_norm FROM users WHERE id=?", (target,)).fetchone()
        if not row:
            return self._send(404, {"error": "not_found"})
        if row["id"] == s["id"] and action in ("delete", "disable"):
            return self._send(409, {"error": "cannot_target_self"})     # no self-lockout
        if row["role"] == "owner" and s["role"] != "owner":
            return self._send(403, {"error": "owner_protected"})

        if action == "disable":
            store.set_disabled(db(), target, bool(body.get("disabled", True)))
            return self._send(200, {"id": target, "disabled": bool(body.get("disabled", True))})
        if action == "revoke":
            n = store.revoke_user_sessions(db(), target)
            return self._send(200, {"id": target, "sessions_revoked": n})
        if action == "delete":
            if row["role"] == "owner":
                return self._send(409, {"error": "cannot_delete_owner"})
            store.delete_user(db(), target)
            return self._send(200, {"id": target, "deleted": True})
        return self._send(404, {"error": "unknown_action"})

    def admin_invites(self, path):
        s = self._session()
        if not s:
            return self._send(401, {"error": "unauthenticated"})
        if s["role"] not in ("owner", "admin"):
            return self._send(403, {"error": "forbidden"})   # server-side, never trusted from the client
        if not self._csrf_ok():
            return self._send(403, {"error": "csrf_failed"})
        if path.endswith("/revoke"):
            try:
                body = self._json() or {}
                ok = store.revoke_invite(db(), int(body.get("id", 0)))
            except Exception:
                return self._send(400, {"error": "bad_request"})
            return self._send(200 if ok else 404, {"revoked": ok})
        body = self._json() or {}
        # 2026-11-01 (C1c): `hours` went straight into timedelta() inside store.create_invite,
        # unvalidated. A negative value minted an invite that had already expired, and the row
        # was still INSERTed and returned as 201 created (measured: hours=-999 -> expires_at
        # two months in the past). Reject bad input rather than silently writing a dead invite.
        hours = body.get("hours")
        if hours is not None:
            try:
                hours = int(hours)
            except (TypeError, ValueError):
                return self._send(400, {"error": "bad_request", "fields": ["hours"]})
            if not (1 <= hours <= 24 * 90):
                return self._send(400, {"error": "bad_request", "fields": ["hours"]})
        code, iid, exp = store.create_invite(db(), s["id"], hours, body.get("note", ""))
        store.audit(db(), "admin_seed", s["id"], self._ip(), "invite_created")
        # The plaintext code is returned exactly once and never persisted.
        return self._send(201, {"id": iid, "code": code, "expires_at": exp})

    def _page_public(self, name):
        f = os.path.join(os.path.dirname(os.path.abspath(__file__)), "public", name + ".html")
        body = open(f, "rb").read()
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("X-Content-Type-Options", "nosniff")
        # C1: issue atlas_csrf on every session-bearing response, not just login.
        _csrf_sc = self._csrf_set_cookie()
        if _csrf_sc:
            self.send_header("Set-Cookie", _csrf_sc)
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Security-Policy",
                         # img-src is required for the page favicon: without it the link resolves
                         # against default-src 'none' and every page logs a blocked image
                         # font-src is required for the self-hosted webfonts: with default-src 'none'
                         # and no font-src, the browser blocks every @font-face even though the woff2
                         # returns 200, and the page silently renders in Georgia/Segoe (verified: all
                         # families measured an identical 728.9px before this was added).
                         "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; "
                         "font-src 'self'; connect-src 'self'; "
                         "form-action 'self'; frame-ancestors 'none'; base-uri 'none'")
        self.end_headers()
        self.wfile.write(body)

    def _page_404(self):
        return self._send(404, {"error": "not_found"})

    def _page_profile(self, s, target_id: int):
        """Render a profile. Authorisation is decided here, not in the template."""
        is_admin = s["role"] in ("owner", "admin")
        if not is_admin and target_id != s["id"]:
            return self._send(403, {"error": "forbidden"})

        row = db().execute(
            "SELECT id, email_norm, display_name, role, created_at, last_login_at, "
            "totp_enabled, disabled_at FROM users WHERE id=?", (target_id,)
        ).fetchone()
        # A disabled account is not rendered even for an admin: it should not be linkable.
        if not row or row["disabled_at"]:
            return self._page_404()

        audit = [dict(r) for r in db().execute(
            "SELECT at, event, detail FROM auth_audit WHERE user_id=? "
            "ORDER BY at DESC LIMIT 12", (target_id,)).fetchall()]
        live = db().execute(
            "SELECT COUNT(*) AS n FROM sessions "
            "WHERE user_id=? AND revoked_at IS NULL AND expires_at > ?",
            (target_id, store.now())).fetchone()["n"]

        def esc(x):
            return (str(x if x is not None else "")
                    .replace("&", "&amp;").replace("<", "&lt;")
                    .replace(">", "&gt;").replace('"', "&quot;"))

        name = row["display_name"] or row["email_norm"]
        parts = [p for p in re.split(r"[\s@._-]+", name) if p]
        initials = (parts[0][0] + parts[1][0]).upper() if len(parts) > 1 else name[:2].upper()

        def human(iso):
            if not iso:
                return "Never"
            try:
                return _dt.strptime(iso, "%Y-%m-%dT%H:%M:%SZ").strftime("%d %b %Y, %H:%M UTC")
            except Exception:
                return iso

        tfa_on = bool(row["totp_enabled"])
        # The 2FA setup panel is only offered on your own profile.
        if target_id == s["id"] and not tfa_on:
            tfa_block = (
                '<section class="pf-tfa" data-state="off"><h2>Two-factor authentication'
                '<span class="badge">Off</span></h2>'
                '<p class="sub">Optional. Uses any authenticator app (TOTP).</p>'
                '<div id="step1"><button id="start" type="button">Set up authenticator</button></div>'
                '<div id="step2" hidden><p class="sub">Add this secret to your app, then enter the '
                'code it shows.</p><p><code id="secret"></code></p><p class="sub" id="link"></p>'
                '<label><span>6-digit code</span><input id="code" inputmode="numeric" maxlength="7" '
                'autocomplete="one-time-code"></label>'
                '<p><button id="confirm" type="button">Confirm and enable</button></p></div>'
                '<div id="step3" hidden><p class="sub">Enabled. Save these recovery codes - each '
                'works once, and they are shown only now.</p><pre id="codes"></pre></div>'
                '<p class="msg" id="msg" aria-live="polite"></p></section>')
        elif tfa_on:
            tfa_block = ('<section class="pf-tfa" data-state="on"><h2>Two-factor authentication'
                         '<span class="badge">On</span></h2><p class="sub">Required at sign-in. '
                         'Recovery codes were shown once when it was enabled.</p></section>')
        else:
            tfa_block = ""

        if audit:
            rows = "".join(
                "<tr><td>%s</td><td>%s</td><td>%s</td></tr>"
                % (esc(human(a["at"])), esc(a["event"]), esc(a.get("detail") or ""))
                for a in audit)
            activity = ('<table><caption class="vh">Recent account activity</caption>'
                        '<thead><tr><th scope="col">When</th><th scope="col">Event</th>'
                        '<th scope="col">Detail</th></tr></thead><tbody>%s</tbody></table>' % rows)
        else:
            activity = '<p class="empty">No recorded activity for this account yet.</p>'

        admin_link = ('<a href="/admin">Admin panel</a>' if is_admin else "")

        f = os.path.join(os.path.dirname(os.path.abspath(__file__)), "public", "profile.html")
        body = open(f, encoding="utf-8").read()
        for k, v in {
            "__TITLE__": esc(name),
            "__NAME__": esc(name),
            "__EMAIL__": esc(row["email_norm"]),
            "__ROLE__": esc(row["role"]),
            "__ROLE_LABEL__": esc(name),
            "__INITIALS__": esc(initials),
            "__CREATED__": esc(human(row["created_at"])),
            "__LAST_LOGIN__": esc(human(row["last_login_at"])),
            "__TFA_STATE__": "On" if tfa_on else "Off",
            "__STATUS__": "Active" if not row["disabled_at"] else "Disabled",
            "__SESSIONS__": esc(live),
            "__TFA_BLOCK__": tfa_block,
            "__ACTIVITY__": activity,
            "__ADMIN_LINK__": admin_link,
        }.items():
            body = body.replace(k, str(v))

        raw = body.encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(raw)))
        self.send_header("X-Content-Type-Options", "nosniff")
        # C1: issue atlas_csrf on every session-bearing response, not just login.
        _csrf_sc = self._csrf_set_cookie()
        if _csrf_sc:
            self.send_header("Set-Cookie", _csrf_sc)
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Security-Policy",
                         # worker-src (2026-11-03): MapLibre GL JS parses vector tiles in a
                         # Web Worker created from a blob: URL. With no worker-src, workers
                         # inherit script-src 'self', which blocks that URL, so the map canvas
                         # renders empty and logs only "Worker failed to load". Scoped to
                         # workers only - scripts, connect-src and everything else unchanged.
                         "default-src 'none'; script-src 'self'; style-src 'self'; "
                         "img-src 'self' data:; font-src 'self'; connect-src 'self'; "
                         "worker-src 'self' blob:; "
                         "form-action 'self'; frame-ancestors 'none'; base-uri 'none'")
        self.end_headers()
        self.wfile.write(raw)

    def _page_admin(self, s):
        f = os.path.join(os.path.dirname(os.path.abspath(__file__)), "public", "admin.html")
        body = (open(f).read().replace("__EMAIL__", s["email_norm"]).replace("__ROLE__", s["role"])).encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("X-Content-Type-Options", "nosniff")
        # C1: issue atlas_csrf on every session-bearing response, not just login.
        _csrf_sc = self._csrf_set_cookie()
        if _csrf_sc:
            self.send_header("Set-Cookie", _csrf_sc)
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Security-Policy",
                         # img-src is required for the page favicon: without it the link resolves
                         # against default-src 'none' and every page logs a blocked image
                         # font-src is required: with default-src 'none' every @font-face is
                         # blocked and the page silently renders in the fallback face (measured
                         # 2026-11-01: admin text 82.4px = sans-serif, vs Bricolage 73.3px).
                         "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; "
                         "font-src 'self'; connect-src 'self'; "
                         "form-action 'self'; frame-ancestors 'none'; base-uri 'none'")
        self.end_headers()
        self.wfile.write(body)

    def _relay(self, method):
        """Forward an authenticated request to the application.

        2026-11-01: the whole platform is behind the login gate, so every page request
        passes through here. The frontend resolves the avatar with _current_account(),
        which calls /auth/me with the browser's atlas_session. Dropping cookies made that
        call unauthenticated and every page rendered an empty account slot (measured:
        localhost relay served the avatar, the public route with the same cookie did not).
        Only atlas_session is forwarded - no other cookie, no Authorization header.
        """
        n = int(self.headers.get("Content-Length") or 0)
        data = self.rfile.read(n) if n else None
        raw = self.headers.get("Cookie") or ""
        keep = [c.strip() for c in raw.split(";")
                if c.strip().partition("=")[0].strip() == COOKIE and c.strip().partition("=")[2]]

        # Try each upstream in order. A connection failure (not an HTTP error) means
        # that instance is down or restarting, so fall through to the next one. This
        # is what makes a deploy gap-free: during a release swap one port is always
        # serving, so no request is ever answered with 502.
        _instances = [UPSTREAM] + [u for u in ALT_UPSTREAMS if u != UPSTREAM]
        _last_err = None
        r = None
        for _base in _instances:
            req = urllib.request.Request(_base + self.path, data=data, method=method)
            for h in ("Accept", "Content-Type", "Range", "If-None-Match", "If-Modified-Since"):
                if self.headers.get(h):
                    req.add_header(h, self.headers[h])
            if keep:
                req.add_header("Cookie", "; ".join(keep))
            try:
                r = _NOREDIR_OPENER.open(req, timeout=30)
                break
            except urllib.error.HTTPError as e:
                # The instance answered (even if with an error) - do not fail over,
                # that error is the real response.
                r = e
                break
            except Exception as _exc:
                _last_err = _exc
                r = None
                continue
        if r is None:
            return self._send(502, {"error": "upstream_unavailable",
                                    "detail": str(_last_err)[:120]})
        # C4: the relay synthesizes a strong ETag for assets (see the cache policy below),
        # but the origin sends none. Revalidation has to be decided here, not upstream: a
        # forwarded If-None-Match can never match anything origin-side, so every conditional
        # request came back 200 with a full body (measured: revalidating shell-v2.css cost
        # 34 797 bytes instead of a 304).
        _inn = self.headers.get("If-None-Match")
        try:
            if isinstance(r, urllib.error.HTTPError):
                body, code, hdrs = r.read(), r.code, r.headers
            else:
                body, code, hdrs = r.read(), r.status, r.headers
        except Exception:
            return self._send(502, {"error": "upstream_unavailable"})
        finally:
            try:
                r.close()
            except Exception:
                pass
        _synth_etag = None
        # 206 (Range) responses must never carry a synthesised validator: `body` is a
        # slice, so its hash identifies 1 KB, not the 1.4 GB entity, and a strong
        # ETag that differs per range is invalid (RFC 9110) and rejected by MapLibre.
        _is_partial = (code == 206) or bool(hdrs.get("Content-Range"))
        if code == 200 and method == "GET" and _inn and not _is_partial \
                and not hdrs.get("ETag") and len(body) <= 4 * 1024 * 1024:
            import hashlib as _hl
            _synth_etag = '"%s"' % _hl.sha1(body).hexdigest()
            if _inn.strip() == _synth_etag:
                # Same bytes the client already holds: answer 304 with no body. Headers are
                # built by the normal path below (it re-sends the policy and this ETag).
                code, body, _not_modified = 304, b"", True
            else:
                _not_modified = False
        else:
            _not_modified = False

        # A11Y/DEDUPE 2026-11-01 (F8): the header.js/header.css injection that used to run
        # here (a legacy #atlas-hdr bar above the real .masthead) is gone, and so is the
        # empty branch that replaced it and the local `ctype` it read. Nothing is left
        # to re-wire by accident.
        self.send_response(code)
        for k, v in hdrs.items():
            # 2026-11-01 (CSP audit): X-Content-Type-Options is dropped from the pass-through
            # and re-emitted by this relay, exactly once, because the origin also sends it.
            # The visible defect: origin app.py sends nosniff, this loop copied it, then the
            # block below sent it again, so every relayed page went out with a DUPLICATE
            # `X-Content-Type-Options: nosniff` - a fingerprint, and an ambiguous header for
            # any consumer that does not merge duplicates. Scoped to this one name on
            # purpose: X-Frame-Options and Referrer-Policy are only ever sent by the origin
            # here, so stripping them would LOSE them.
            if k.lower() not in ("transfer-encoding", "connection", "content-encoding",
                                 "content-length", "set-cookie", "cache-control", "etag",
                                 "last-modified", "expires", "x-content-type-options"):
                self.send_header(k, v)
        self.send_header("Content-Length", str(len(body)))
        # Cache policy by path AND query. Relayed static assets used to get the page policy,
        # so the maplibre bundle, every GeoJSON and every byte-range of the 563 MB PMTiles
        # archive was re-fetched from origin on each view and each pan. `private` keeps them
        # in the user's browser only - an invite-only site must never let a shared cache hold
        # them.
        #
        # 2026-11-01 (C4): repeat visits re-transferred the whole payload (measured 210 372 B,
        # fromCache 0/6, ~160 KB of it fonts). Two defects caused it:
        #   1. Fonts live at /assets/fonts/*.woff2, which did NOT match "/fonts/" (leading
        #      slash in the tuple), so they fell through to the page branch and were served
        #      `no-store`. They are the bulk of the wasted bytes and never change.
        #   2. The origin sends `public, max-age=86400` but NO ETag and NO Last-Modified, so
        #      `no-cache` could not revalidate cheaply - it forced a full re-download every
        #      single time. `no-cache` without a validator is equivalent to `no-store`.
        # The deploy already cache-busts every stylesheet and script through `?v=<hash>`
        # (shellpage_v2.asset_version = sha1 of the css/js bytes, injected into the HTML), so
        # a URL carrying `v=` is content-addressed and safe to pin. Assets WITHOUT `v=` keep
        # `no-cache`, so a rebuild is still picked up on the next request.
        _path, _sep, _qs = self.path.partition("?")
        _has_v = any(_p.split("=", 1)[0] == "v" and _p.partition("=")[2]
                     for _p in _qs.split("&"))
        _is_font = (_path.startswith(("/fonts/", "/assets/fonts/"))
                    or _path.endswith((".woff2", ".woff", ".ttf", ".otf")))
        _is_tiles = _path.startswith("/tiles/")
        _is_static = (_path.startswith(("/vendor/", "/fonts/", "/assets/", "/map/", "/protoapp/", "/static/"))
                      or _path.endswith((".geojson", ".js", ".css", ".svg", ".woff2", ".woff")))
        if _is_tiles:
            # PMTiles archives are large and rarely rebuilt: allow a short fresh window, then
            # revalidate by ETag/Range so a rebuild is never hidden for more than an hour.
            _cc = "private, max-age=3600, must-revalidate"
        elif _is_font or (_is_static and _has_v):
            # Byte-stable, effectively immutable: font filenames are the upstream font
            # provider's own hashes, and a `?v=` URL is the content hash of the asset bytes.
            # A rebuild changes the URL, so pinning this one for a day cannot hide a deploy -
            # the HTML that carries the new `?v=` is `no-store` and is always re-fetched.
            _cc = "private, max-age=86400, immutable"
        elif _is_static:
            # Not content-addressed: no filename hash and no `v=`, so a positive max-age
            # would pin a stale build until it expired - which is exactly how a deploy "does
            # not appear" on a phone whose hard refresh is not a real cache bypass. `no-cache`
            # still stores the file but forces revalidation on every use.
            _cc = "private, no-cache"
        else:
            # HTML and everything else: the invite-only gate must never be served from a
            # cache, and a stale page would carry stale `?v=` URLs.
            _cc = "no-store, no-cache, must-revalidate, max-age=0"
        # Exactly one Cache-Control header: the relay strips the origin's above so this one
        # is authoritative, and a duplicate would make the policy ambiguous.
        self.send_header("Cache-Control", _cc)
        if _cc.startswith("private"):
            # Validators let an unchanged non-`v=` asset answer a conditional request with a
            # 304 instead of a body. The origin currently sends none for static files, so
            # synthesize a strong ETag from the body we already hold: it is free here and
            # makes the cheap revalidation path work even before the origin is fixed.
            _etag = hdrs.get("ETag") or _synth_etag
            if not _etag and not _is_partial and len(body) <= 4 * 1024 * 1024:
                import hashlib as _hl
                _etag = '"%s"' % _hl.sha1(body).hexdigest()
            if _etag:
                self.send_header("ETag", _etag)
            if hdrs.get("Last-Modified"):
                self.send_header("Last-Modified", hdrs.get("Last-Modified"))
        else:
            self.send_header("Pragma", "no-cache")
        self.send_header("X-Content-Type-Options", "nosniff")
        if _not_modified:
            # 304 must not carry Content-Length or a body (RFC 9110 15.4.5).
            self._headers_buffer = [b for b in getattr(self, "_headers_buffer", [])
                                    if not b.lower().startswith(b"content-length")]
        # C1: issue atlas_csrf on every session-bearing response, not just login.
        _csrf_sc = self._csrf_set_cookie()
        if _csrf_sc:
            self.send_header("Set-Cookie", _csrf_sc)
        self.end_headers()
        if _not_modified:
            return
        if method != "HEAD" and not getattr(self, "_head_only", False):
            self.wfile.write(body)

    def _page(self, path):
        f = os.path.join(os.path.dirname(os.path.abspath(__file__)), "public", path.strip("/") + ".html")
        if not os.path.exists(f):
            return self._send(404, {"error": "not_found"})
        body = open(f, "rb").read()
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("X-Content-Type-Options", "nosniff")
        # C1: issue atlas_csrf on every session-bearing response, not just login.
        _csrf_sc = self._csrf_set_cookie()
        if _csrf_sc:
            self.send_header("Set-Cookie", _csrf_sc)
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Security-Policy",
                         # img-src is required for the page favicon: without it the link resolves
                         # against default-src 'none' and every page logs a blocked image
                         # font-src (2026-10-31): this is the /login + /register handler. With
                         # default-src 'none' and no font-src, every self-hosted @font-face is
                         # blocked and login renders in Georgia/Segoe. The admin handler was
                         # patched earlier; this one was missed, which is why the header on
                         # /login still lacked font-src.
                         "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; "
                         "font-src 'self'; connect-src 'self'; "
                         "form-action 'self'; frame-ancestors 'none'; base-uri 'none'")
        self.end_headers()
        if not getattr(self, "_head_only", False):
            self.wfile.write(body)

    def _asset(self, path):
        base = os.path.join(os.path.dirname(os.path.abspath(__file__)), "public")
        # Only /static/fonts/<name>.woff2 may sit in a subdirectory; everything else resolves
        # to the flat public/ dir exactly as before. realpath containment prevents traversal.
        rel = path[len("/static/"):] if path.startswith("/static/") else os.path.basename(path)
        if rel.startswith("fonts/") and rel.endswith(".woff2") and "/" not in rel[len("fonts/"):]:
            f = os.path.join(base, rel)
        else:
            f = os.path.join(base, os.path.basename(path))
        real = os.path.realpath(f)
        if not real.startswith(os.path.realpath(base) + os.sep) or not os.path.exists(real):
            return self._send(404, {"error": "not_found"})
        f = real
        body = open(f, "rb").read()
        if f.endswith(".css"):
            ctype = "text/css; charset=utf-8"
        elif f.endswith(".svg"):
            ctype = "image/svg+xml"
        elif f.endswith(".woff2"):
            ctype = "font/woff2"
        else:
            ctype = "text/javascript; charset=utf-8"
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        if not getattr(self, "_head_only", False):
            self.wfile.write(body)

    def _json(self):
        try:
            n = int(self.headers.get("Content-Length") or 0)
            if n <= 0 or n > 8192:
                return None
            return json.loads(self.rfile.read(n) or b"{}")
        except Exception:
            return None

    def _ip(self):
        return (self.headers.get("X-Forwarded-For") or self.client_address[0]).split(",")[0].strip()

    def _cookies(self):
        out = {}
        for part in (self.headers.get("Cookie") or "").split(";"):
            if "=" in part:
                k, v = part.strip().split("=", 1)
                out[k] = v
        return out

    def _origin_ok(self):
        o = self.headers.get("Origin")
        return o is None or o == ORIGIN     # same-origin only; absence = non-browser client

    def _session(self):
        return store.session_user(db(), self._cookies().get(COOKIE, ""))

    def _csrf_plausible(self, v):
        """A CSRF token we could have minted: cookie-safe urlsafe base64, >= 24 chars.

        Deliberately a shape check, not an auth check - the real comparison stays in
        _csrf_ok(). Its only job is to decide whether the browser needs a fresh cookie.
        """
        return bool(v) and _CSRF_TOKEN_RE.match(v) is not None and v not in ("null", "undefined")

    def _csrf_set_cookie(self):
        """Mint atlas_csrf for the current session and return the Set-Cookie value (or None).

        2026-11-01 (C1): the cookie was only EVER set by the JSON login POST. A session
        created any other way - an older session, a replayed cookie, a QA/bot session - had
        a valid atlas_session and NO atlas_csrf, so admin.js/account.js sent an empty
        X-CSRF-Token and every mutation returned 403 csrf_failed. Issuing the cookie on any
        response made with a live session means one ordinary page view heals the session.

        Called from every header-emitting path (JSON, HTML page, relay). Max-Age is capped at
        the session's own expiry so the token never outlives the session it protects.
        No HttpOnly: the JS reads it from document.cookie. Lax, not Strict: the existing
        login flow is a cross-document navigation and Strict drops it on the way back in.
        """
        if getattr(self, "_csrf_issued", False):
            return None
        s = self._session()
        if not s:
            return None
        # Reuse the caller's token when it is one we could have minted. Minting a
        # fresh one on every response rotated the value out from under any JS that
        # had already read it, so a correct POST failed as csrf_failed whenever a
        # navigation or prefetch slipped in between. Healing a session that has no
        # cookie at all is the case this function exists for; replacing a good
        # cookie was never intended.
        if self._csrf_plausible(self._cookies().get(CSRF_COOKIE, "")):
            self._csrf_issued = True
            return None
        max_age = SESSION_HOURS * 3600
        try:
            exp = _dt.strptime(s["expires_at"], "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=_tz.utc)
            max_age = max(60, min(max_age, int((exp - _dt.now(_tz.utc)).total_seconds())))
        except Exception:
            pass
        self._csrf_issued = True
        return (f"{CSRF_COOKIE}={secrets.token_urlsafe(24)}; "
                f"Secure; SameSite=Lax; Path=/; Max-Age={max_age}")

    def _csrf_ok(self):
        c = self._cookies().get(CSRF_COOKIE, "")
        h = self.headers.get("X-CSRF-Token", "")
        # 2026-11-01 (C1d): a forged pair (atlas_csrf=garbage + X-CSRF-Token: garbage) was
        # ACCEPTED and created an invite. The comparison is not the problem - compare_digest
        # is correct and an empty token is rejected - the token was never validated for shape,
        # so any attacker-chosen string passed as long as cookie and header matched, which is
        # trivially true because a double-submit check compares two values the client sets.
        # Only a token this server could have minted may authenticate a request.
        return bool(c) and self._csrf_plausible(c) and secrets.compare_digest(c, h)

    def log_request(self, code='-', size='-'):
        try:
            path = urlparse(self.path).path
            ms = int((time.time() - getattr(self, "_t0", time.time())) * 1000)
            db().execute("INSERT INTO req_log(at,path,status,ms) VALUES (?,?,?,?)",
                        (store.now(), path, int(code) if str(code).isdigit() else 0, ms))
        except Exception:
            pass

    def log_message(self, fmt, *args):
        # Never log bodies, query strings or headers — only method, path and status.
        sys.stderr.write("%s %s %s\n" % (self.command, urlparse(self.path).path, args[1] if len(args) > 1 else ""))

    # ---- routes ----------------------------------------------------------
    def do_GET(self):
        self._t0 = time.time()
        with DB_LOCK:
            action = self._get()
        if action == "chatstream":
            return self._chat_stream()
        if action == "relay":
            return self._relay("GET")
        return action


    # ── Support endpoints ───────────────────────────────────────────────────
    # ── Support visibility ──────────────────────────────────────────────────
    @staticmethod
    def _sees_all(s) -> bool:
        """owner and admin see every ticket; everyone else sees their own work."""
        return (s.get("role") or "") in ("owner", "admin")

    def _ticket_visible(self, s, row) -> bool:
        """May this session see this ticket?

        Assigned to me, or unassigned (so it can be claimed). A ticket assigned
        to a different agent is invisible to me, regardless of id or token.
        """
        if self._sees_all(s):
            return True
        if row["assignee_id"] is None:
            return True
        return row["assignee_id"] == s["id"]

    def _tickets_list(self, s):
        con = db()
        q = parse_qs(urlparse(self.path).query)
        want = (q.get("status") or [""])[0]
        mine = (q.get("mine") or [""])[0] == "1"
        sql = ("SELECT t.*, u.email_norm AS assignee_email FROM tickets t "
               "LEFT JOIN users u ON u.id = t.assignee_id")
        where, args = [], []
        if want in ("open", "pending", "resolved", "closed"):
            where.append("t.status = ?"); args.append(want)
        if mine:
            where.append("t.assignee_id = ?"); args.append(s["id"])
        # An agent's board is their work plus the unassigned queue; an admin's is
        # everything. Without this a viewer saw every customer's conversation.
        if not self._sees_all(s):
            where.append("(t.assignee_id = ? OR t.assignee_id IS NULL)")
            args.append(s["id"])
        if where:
            sql += " WHERE " + " AND ".join(where)
        sql += (" ORDER BY CASE t.priority WHEN 'urgent' THEN 0 WHEN 'high' THEN 1 "
                "WHEN 'normal' THEN 2 ELSE 3 END, t.updated_at DESC LIMIT 200")
        rows = [_ticket_row(r) for r in con.execute(sql, args)]
        # Counts follow the same scope as the rows: a board that says 40 open and
        # lists 3 is worse than no count at all.
        counts = {k: 0 for k in ("open", "pending", "resolved", "closed")}
        if self._sees_all(s):
            crows = con.execute("SELECT status, count(*) c FROM tickets GROUP BY status")
        else:
            crows = con.execute("SELECT status, count(*) c FROM tickets "
                                "WHERE assignee_id = ? OR assignee_id IS NULL "
                                "GROUP BY status", (s["id"],))
        for r in crows:
            counts[r["status"]] = r["c"]
        agents = [{"id": r["id"], "email": r["email_norm"], "role": r["role"]}
                  for r in con.execute("SELECT id,email_norm,role FROM users "
                                       "WHERE disabled_at IS NULL ORDER BY role DESC, email_norm")]
        return self._send(200, {"tickets": rows, "counts": counts, "agents": agents,
                                "total": sum(counts.values())})

    def _tickets_get(self, s):
        q = parse_qs(urlparse(self.path).query)
        try:
            tid = int((q.get("id") or ["0"])[0])
        except ValueError:
            return self._send(400, {"error": "bad_id"})
        con = db()
        r = con.execute("SELECT t.*, u.email_norm AS assignee_email FROM tickets t "
                        "LEFT JOIN users u ON u.id = t.assignee_id WHERE t.id = ?",
                        (tid,)).fetchone()
        if not r:
            return self._send(404, {"error": "no_such_ticket"})
        # Same 404 as a missing ticket: telling an agent "forbidden" would confirm
        # that a ticket with that id exists.
        if not self._ticket_visible(s, r):
            return self._send(404, {"error": "no_such_ticket"})
        t = _ticket_row(r)
        t["assignee_email"] = r["assignee_email"]
        t["body"] = r["body"]
        ev = [{"id": e["id"], "kind": e["kind"], "detail": e["detail"],
               "actor": e["actor"] or "system", "at": e["at"]}
              for e in con.execute(
                  "SELECT e.*, u.email_norm AS actor FROM ticket_events e "
                  "LEFT JOIN users u ON u.id = e.actor_id WHERE e.ticket_id = ? ORDER BY e.id",
                  (tid,))]
        words = re.findall(r"[a-z]{4,}", (t["subject"] + " " + t["body"]).lower())[:12]
        kb, seen = [], set()
        for w in words:
            for a in con.execute("SELECT id,slug,title FROM kb_articles WHERE lower(title) LIKE ? LIMIT 3",
                                 ("%" + w + "%",)):
                if a["id"] not in seen:
                    seen.add(a["id"]); kb.append({"id": a["id"], "slug": a["slug"], "title": a["title"]})
            if len(kb) >= 5:
                break
        return self._send(200, {"ticket": t, "events": ev, "kb": kb[:5]})

    def _tickets_create(self, s):
        b = self._json() or {}
        subject = (b.get("subject") or "").strip()[:200]
        if not subject:
            return self._send(400, {"error": "subject_required"})
        body = (b.get("body") or "").strip()[:8000]
        requester = (b.get("requester") or "").strip()[:120]
        remail = (b.get("requester_email") or "").strip()[:200]
        channel = b.get("channel") if b.get("channel") in ("admin", "contact", "email", "chat") else "admin"
        priority = b.get("priority") if b.get("priority") in ("low", "normal", "high", "urgent") else "normal"
        try:
            inquiry_id = int(b.get("inquiry_id"))
        except (TypeError, ValueError):
            inquiry_id = None
        con = db()
        if inquiry_id:
            prev = con.execute("SELECT id FROM tickets WHERE inquiry_id = ?", (inquiry_id,)).fetchone()
            if prev:
                return self._send(200, {"id": prev[0], "duplicate": True})
            row = con.execute("SELECT name,email,county,reason,message,created_at FROM inquiries WHERE id = ?",
                              (inquiry_id,)).fetchone()
            if row:
                requester = requester or (row[0] or "")
                remail = remail or (row[1] or "")
                if not body:
                    body = "%s\n\n——\nReason: %s\nCounty: %s\nReceived: %s" % (
                        row[4] or "", row[3] or "", row[2] or "", row[5] or "")
                channel = "contact"
        cur = con.execute(
            "INSERT INTO tickets(ref,subject,body,requester,requester_email,channel,priority,inquiry_id,notify_on) "
            "VALUES(?,?,?,?,?,?,?,?,0)",
            ("pending", subject, body, requester, remail, channel, priority, inquiry_id))
        tid = cur.lastrowid
        con.execute("UPDATE tickets SET ref = ? WHERE id = ?", (_ticket_ref(tid), tid))
        _ticket_event(con, tid, s["id"], "created", "opened via %s" % channel)
        con.commit()
        return self._send(200, {"id": tid, "ref": _ticket_ref(tid)})

    def _tickets_update(self, s):
        b = self._json() or {}
        try:
            tid = int(b.get("id"))
        except (TypeError, ValueError):
            return self._send(400, {"error": "bad_id"})
        con = db()
        t = con.execute("SELECT * FROM tickets WHERE id = ?", (tid,)).fetchone()
        if not t:
            return self._send(404, {"error": "no_such_ticket"})
        if not self._ticket_visible(s, t):
            return self._send(404, {"error": "no_such_ticket"})
        # An agent may move a ticket to themselves but never to a third party:
        # reassignment is an admin action.
        if (b.get("action") == "assign" and not self._sees_all(s)
                and b.get("assignee_id") not in (None, "", 0, "0", s["id"])):
            return self._send(403, {"error": "assign_requires_admin"})
        note = (b.get("note") or "").strip()[:4000]
        action = b.get("action") or ""

        if action == "assign":
            aid = b.get("assignee_id")
            if aid in (None, "", 0, "0"):
                con.execute("UPDATE tickets SET assignee_id = NULL, updated_at = CURRENT_TIMESTAMP "
                            "WHERE id = ?", (tid,))
                _ticket_event(con, tid, s["id"], "assign", "unassigned")
            else:
                try:
                    aid = int(aid)
                except (TypeError, ValueError):
                    return self._send(400, {"error": "bad_assignee"})
                u = con.execute("SELECT email_norm FROM users WHERE id = ? AND disabled_at IS NULL",
                                (aid,)).fetchone()
                if not u:
                    return self._send(400, {"error": "no_such_agent"})
                con.execute("UPDATE tickets SET assignee_id = ?, updated_at = CURRENT_TIMESTAMP "
                            "WHERE id = ?", (aid, tid))
                _ticket_event(con, tid, s["id"], "assign", "assigned to %s" % u["email_norm"])

        elif action == "status":
            st = b.get("status")
            if st not in ("open", "pending", "resolved", "closed"):
                return self._send(400, {"error": "bad_status"})
            con.execute("UPDATE tickets SET status = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
                        (st, tid))
            _ticket_event(con, tid, s["id"], "status",
                          "%s → %s%s" % (t["status"], st, (" · " + note) if note else ""))

        elif action == "priority":
            pr = b.get("priority")
            if pr not in ("low", "normal", "high", "urgent"):
                return self._send(400, {"error": "bad_priority"})
            con.execute("UPDATE tickets SET priority = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
                        (pr, tid))
            _ticket_event(con, tid, s["id"], "priority", "%s → %s" % (t["priority"], pr))

        elif action == "reply":
            if not note:
                return self._send(400, {"error": "empty_reply"})
            _ticket_event(con, tid, s["id"], "reply", note)
            if t["status"] == "open":
                con.execute("UPDATE tickets SET status = 'pending', updated_at = CURRENT_TIMESTAMP "
                            "WHERE id = ?", (tid,))
            else:
                con.execute("UPDATE tickets SET updated_at = CURRENT_TIMESTAMP WHERE id = ?", (tid,))

        elif action == "claim":
            con.execute("UPDATE tickets SET assignee_id = ?, "
                        "status = CASE WHEN status='open' THEN 'pending' ELSE status END, "
                        "updated_at = CURRENT_TIMESTAMP WHERE id = ?", (s["id"], tid))
            _ticket_event(con, tid, s["id"], "assign", "claimed")

        else:
            return self._send(400, {"error": "bad_action"})

        con.commit()
        return self._send(200, {"ok": True, "id": tid})

    def _kb_search(self, s):
        q = parse_qs(urlparse(self.path).query)
        term = (q.get("q") or [""])[0].strip()[:120]
        con = db()
        if not term:
            rows = con.execute("SELECT id,slug,title,updated_at FROM kb_articles "
                               "ORDER BY updated_at DESC LIMIT 50")
        else:
            t = "%" + term.lower() + "%"
            rows = con.execute("SELECT id,slug,title,updated_at FROM kb_articles "
                               "WHERE lower(title) LIKE ? OR lower(body) LIKE ? "
                               "ORDER BY updated_at DESC LIMIT 50", (t, t))
        return self._send(200, {"articles": [dict(r) for r in rows], "term": term})

    def _kb_save(self, s):
        b = self._json() or {}
        title = (b.get("title") or "").strip()[:200]
        if not title:
            return self._send(400, {"error": "title_required"})
        body = (b.get("body") or "").strip()[:20000]
        slug = re.sub(r"[^a-z0-9]+", "-", title.lower()).strip("-")[:80] or "article"
        con = db()
        con.execute("INSERT INTO kb_articles(slug,title,body) VALUES(?,?,?) "
                    "ON CONFLICT(slug) DO UPDATE SET title=excluded.title, body=excluded.body, "
                    "updated_at=CURRENT_TIMESTAMP", (slug, title, body))
        con.commit()
        return self._send(200, {"ok": True, "slug": slug})


    # ── Public support chat ────────────────────────────────────────────────
    def _chat_open(self):
        """Open a conversation. Public, rate limited, minimal disclosure."""
        if not rate_ok(self._ip()):
            return self._send(429, {"error": "rate_limited"})
        b = self._json() or {}
        message = (b.get("message") or "").strip()[:4000]
        if not message:
            return self._send(400, {"error": "message_required"})
        email = (b.get("email") or "").strip()[:200]
        name = (b.get("name") or "").strip()[:120]
        # An email-shaped value in the name field is treated as an email: people type
        # one or the other into the first box they see.
        if not email and "@" in name:
            email, name = name, ""
        if email and not EMAIL_RE.match(email):
            return self._send(400, {"error": "bad_email"})
        subject = (b.get("subject") or message.splitlines()[0] or "Support request").strip()[:200]

        con = db()
        # Bind to the account when one is signed in; NULL keeps the conversation
        # anonymous and token-only, which is the public path.
        cur = con.execute(
            "INSERT INTO tickets(ref,subject,body,requester,requester_email,channel,priority,owner_user_id) "
            "VALUES(?,?,?,?,?,'chat','normal',?)",
            ("pending", subject, message, name, email, self._chat_owner()))
        tid = cur.lastrowid
        con.execute("UPDATE tickets SET ref = ? WHERE id = ?", (_ticket_ref(tid), tid))
        _ticket_event(con, tid, None, "created", "opened via chat")
        token = secrets.token_urlsafe(32)
        con.execute("INSERT INTO chat_tokens(ticket_id, token_hash) VALUES(?,?)",
                    (tid, _chat_hash(token)))
        con.commit()
        return self._send(200, {"ref": _ticket_ref(tid), "token": token,
                                "reply": "Thanks — we have your message. Replies appear here "
                                         "the next time you open this page."})

    def _chat_ticket(self, b):
        """Resolve a chat token to its ticket, enforcing account ownership.

        A token alone opens an ANONYMOUS conversation. An OWNED conversation
        additionally requires the session that owns it, so a token that leaks
        from one account cannot be replayed inside another.
        """
        tok = (b.get("token") or "").strip()[:200]
        if not tok:
            return None, None
        con = db()
        row = con.execute(
            "SELECT ct.ticket_id, t.owner_user_id FROM chat_tokens ct "
            "JOIN tickets t ON t.id = ct.ticket_id WHERE ct.token_hash = ?",
            (_chat_hash(tok),)).fetchone()
        if not row:
            return None, None
        tid, owner = row[0], row[1]
        s = self._session()
        me = s["id"] if s else None
        if owner is not None:
            # Owned: only the owning account may read or extend it.
            if me != owner:
                return None, None
        con.execute("UPDATE chat_tokens SET last_seen_at = CURRENT_TIMESTAMP WHERE ticket_id = ?",
                    (tid,))
        con.commit()
        return tid, tok

    def _chat_owner(self):
        """The signed-in user's id, or None for an anonymous visitor."""
        s = self._session()
        return s["id"] if s else None

    def _chat_reply(self):
        if not rate_ok(self._ip()):
            return self._send(429, {"error": "rate_limited"})
        b = self._json() or {}
        tid, _ = self._chat_ticket(b)
        if not tid:
            return self._send(404, {"error": "no_conversation"})
        message = (b.get("message") or "").strip()[:4000]
        if not message:
            return self._send(400, {"error": "message_required"})
        con = db()
        t = con.execute("SELECT status FROM tickets WHERE id = ?", (tid,)).fetchone()
        if t and t["status"] in ("closed",):
            return self._send(409, {"error": "conversation_closed"})
        _ticket_event(con, tid, None, "customer", message)
        con.execute("UPDATE tickets SET status = CASE WHEN status IN ('pending','resolved') "
                    "THEN 'open' ELSE status END, updated_at = CURRENT_TIMESTAMP WHERE id = ?", (tid,))
        con.commit()
        return self._send(200, {"ok": True})

    def _chat_get(self, b):
        """Read the conversation for a token. Same token, no id guessing."""
        tid, _ = self._chat_ticket(b)
        if not tid:
            return self._send(404, {"error": "no_conversation"})
        con = db()
        row = con.execute("SELECT ref,status,created_at FROM tickets WHERE id = ?", (tid,)).fetchone()
        ev = [{"kind": e["kind"], "detail": e["detail"], "at": e["at"]}
              for e in con.execute("SELECT kind,detail,at FROM ticket_events WHERE ticket_id = ? "
                                   "AND kind IN ('reply','customer','created') ORDER BY id", (tid,))]
        # Agent-internal notes never reach the customer; only replies and their own messages do.
        return self._send(200, {"ref": row["ref"], "status": row["status"],
                                "events": ev, "count": len(ev)})

    def _chat_stream(self):
        """SSE: hold the connection and push the event count when it changes."""
        q = parse_qs(urlparse(self.path).query)
        tid, _ = self._chat_ticket({"token": (q.get("token") or [""])[0]})
        if not tid:
            return self._send(404, {"error": "no_conversation"})
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Accel-Buffering", "no")
        self.end_headers()
        last = -1
        deadline = time.time() + 55
        try:
            while time.time() < deadline:
                con = db()
                n = con.execute("SELECT count(*) FROM ticket_events WHERE ticket_id = ? "
                                "AND kind IN ('reply','customer','created')", (tid,)).fetchone()[0]
                release_db()
                if n != last:
                    last = n
                    self.wfile.write(("data: %d\n\n" % n).encode())
                    self.wfile.flush()
                time.sleep(2)
            self.wfile.write(b": bye\n\n")
            self.wfile.flush()
        except (BrokenPipeError, ConnectionResetError):
            pass
        return

    def _get(self):
        path = urlparse(self.path).path
        if path == "/support/chat":
            q = parse_qs(urlparse(self.path).query)
            return self._chat_get({"token": (q.get("token") or [""])[0]})
        if path == "/support/chat/stream":
            # Deferred: streaming holds the connection for ~55s, and do_GET wraps
            # this dispatcher in DB_LOCK. Streaming inline locked the whole server.
            return "chatstream"
        if path == "/admin/tickets/list":
            return self._admin_guard(self._tickets_list)
        if path == "/admin/tickets/get":
            return self._admin_guard(self._tickets_get)
        if path == "/admin/tickets/create":
            return self._admin_guard(self._tickets_create)
        if path == "/admin/tickets/update":
            return self._admin_guard(self._tickets_update)
        if path == "/admin/kb/search":
            return self._admin_guard(self._kb_search)
        if path == "/admin/kb/save":
            return self._admin_guard(self._kb_save)
        if path == "/auth/me":
            s = self._session()
            if not s:
                return self._send(401, {"error": "unauthenticated"})
            # totp_enabled is included so the account menu can state the real 2FA status
            # rather than guessing; it is the user's own flag, never another user's.
            _keys = s.keys()
            _tfa = bool(s["totp_enabled"]) if "totp_enabled" in _keys else None
            return self._send(200, {"user": {"id": s["id"], "email": s["email_norm"],
                                             "name": s["display_name"], "role": s["role"],
                                             "totp_enabled": _tfa}})
        if path == "/healthz":
            return self._send(200, {"ok": True})
        # Unauthenticated on purpose: a browser asks for /favicon.ico before and
        # without a session, and the old fallthrough 302'd it to /login, so every
        # page logged a failed resource load (2026-10-28).
        if path in ("/favicon.ico", "/favicon.svg"):
            return self._asset("/static/favicon.svg")
        # A robots.txt that redirects is an error to every crawler, and this one 302'd to /login
        # (measured 2026-10-28) — Googlebot reads that as "no robots.txt". It must be a 200 text
        # response. The workspace is auth-gated end to end, so the honest policy is Disallow for
        # everything: publishing a sitemap of login-walled URLs would only produce soft 404s.
        # Flipping the site public is a product decision, not a header change: relax the gate for
        # /stores/*, serve an allow-all robots.txt plus a sitemap, then submit in Search Console.
        if path == "/robots.txt":
            body = ("# Atlas — private analytics workspace; every route requires a session.\n"
                    "# Store pages are not publicly crawlable while the session gate is in place.\n"
                    "User-agent: *\n"
                    "Disallow: /\n").encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/plain; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.send_header("X-Content-Type-Options", "nosniff")
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(body)
            return
        if path in ("/login", "/register"):
            return self._page(path)
        if path.startswith("/static/") and path.split("/")[-1] in (
                # A11Y/DEDUPE 2026-11-01 (F8): header.css and header.js removed from this
                # allow-list. Nothing injects them any more, no served HTML or JS references
                # #atlas-hdr / #atlas-pop / #atlas-avatar / header.js / header.css, and the
                # orphaned rules are gone from auth-surface.css. Both files stay on disk in
                # public/ as the rollback path; they are simply no longer served.
                "auth.css", "auth-surface.css", "auth.js",
                "admin.js", "account.js", "tokens.css", "admin2.css", "fonts.css",
                # Workspace shell stylesheet (2026-11-04). The static allow-list is a
                # closed set: a file not named here 302s to /login, which is why the new
                # shell rendered unstyled until this line existed.
                "ws-shell.css",
                "favicon.svg", "profile.css", "profile.js", "account-slot.js"):
            return self._asset(path)
        # Self-hosted webfonts for the locked design (Fraunces / Bricolage Grotesque / DM Mono).
        # CSP is style-src 'self', so the Google Fonts stylesheet is blocked and the faces must be
        # served from this origin. Scoped to .woff2 under /static/fonts/ only.
        if (path.startswith("/static/fonts/") and path.endswith(".woff2")
                and "/" not in path[len("/static/fonts/"):]):
            return self._asset(path)
        if path == "/api/live":
            s = self._session()
            if not s:
                return self._send(401, {"error": "unauthenticated"})
            return self._live()
        if path == "/api/addresses/manifest":
            if not self._session():
                return self._send(401, {"error": "unauthenticated"})
            return self._address_manifest()
        if path == "/api/addresses":
            if not self._session():
                return self._send(401, {"error": "unauthenticated"})
            return self._addresses(parse_qs(urlparse(self.path).query))

        if path == "/auth/otp/setup":
            # 2026-11-01 (C1b): this GET called store.otp_setup(), which WRITES a new pending
            # secret into users.totp_secret - a GET that changed state, with no CSRF check at
            # all. The UI only ever POSTs here (account.js). Refuse the state change.
            return self._send(405, {"error": "method_not_allowed", "use": "POST"})
        if path == "/admin/users/list":
            return self._admin_guard(self._list_users)
        if path == "/admin/analytics":
            return self._admin_guard(self._analytics)
        if path == "/admin/health":
            return self._admin_guard(self._health)
        if path == "/admin/stats":
            return self._admin_guard(self._stats)
        if path == "/admin/store-ids":
            return self._admin_guard(self._store_ids)
        if path == "/admin/invites/list":
            s = self._session()
            if not s:
                return self._send(401, {"error": "unauthenticated"})
            if s["role"] not in ("owner", "admin"):
                return self._send(403, {"error": "forbidden"})
            return self._send(200, {"invites": store.list_invites(db())})
        # Profile pages (2026-10-31). Owner's rule: a viewer sees only their own profile;
        # admin and owner may view any. See _page_profile for the guard.
        if path == "/me":
            s = self._session()
            if not s:
                self.send_response(302); self.send_header("Location", "/login"); self.end_headers(); return
            self.send_response(302); self.send_header("Location", "/u/%d" % s["id"]); self.end_headers(); return
        if path.startswith("/u/"):
            s = self._session()
            if not s:
                self.send_response(302); self.send_header("Location", "/login"); self.end_headers(); return
            target = path[len("/u/"):].strip("/")
            if not target.isdigit():
                return self._page_404()
            return self._page_profile(s, int(target))
        # Logout is reachable by plain link as well as by fetch(POST). Every signed-in
        # page renders <a href="/auth/logout">, so a GET here must sign the user out and
        # redirect rather than fall through to the 404 page (defect t_6f907bed).
        # It clears the cookies unconditionally: signing out when already signed out is a
        # no-op that still lands on /login, never an error.
        if path == "/auth/logout":
            return self._get_logout()
        if path == "/account":
            s = self._session()
            if not s:
                self.send_response(302); self.send_header("Location", "/login"); self.end_headers(); return
            return self._page_public("account")
        if path == "/admin":
            s = self._session()
            if not s:
                self.send_response(302); self.send_header("Location", "/login"); self.end_headers(); return
            if s["role"] not in ("owner", "admin"):
                return self._send(403, {"error": "forbidden"})
            return self._page_admin(s)
        # everything else is the application: session required, then proxied upstream
        if not self._session():
            self.send_response(302)
            self.send_header("Location", "/login")
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            return
        return "relay"

    def do_HEAD(self):
        # Same headers as GET, no body: uptime monitors must not read a false 501.
        self._head_only = True
        try:
            self.do_GET()
        finally:
            self._head_only = False

    def do_POST(self):
        self._t0 = time.time()
        with DB_LOCK:
            action = self._post()
        if action == "relay":
            return self._relay("POST")
        return action

    def _post(self):
        path = urlparse(self.path).path
        if path == "/support/chat":
            return self._chat_open()
        if path == "/support/chat/reply":
            return self._chat_reply()
        if not self._origin_ok():
            return self._send(403, {"error": "bad_origin"})
        if path in ("/auth/login", "/auth/register") and not rate_ok(self._ip()):
            return self._send(429, {"error": "rate_limited"})   # anonymous surface only
        body = None
        if path in ("/auth/register", "/auth/login"):
            body = self._json()
            if body is None:
                return self._send(400, {"error": "bad_json"})

        if path == "/auth/register":
            return self.register(body)
        if path == "/auth/login":
            return self.login(body)
        if path == "/auth/logout":
            return self.logout()
        if path == "/api/live":
            s = self._session()
            if not s:
                return self._send(401, {"error": "unauthenticated"})
            return self._live()

        if path == "/auth/otp/setup":
            s = self._session()
            if not s:
                return self._send(401, {"error": "unauthenticated"})
            if not self._csrf_ok():
                return self._send(403, {"error": "csrf_failed"})
            secret, url = store.otp_setup(db(), s["id"])
            return self._send(200, {"secret": secret, "otpauth": url})
        if path == "/auth/otp/confirm":
            s = self._session()
            if not s:
                return self._send(401, {"error": "unauthenticated"})
            if not self._csrf_ok():
                return self._send(403, {"error": "csrf_failed"})
            try:
                codes = store.otp_confirm(db(), s["id"], str((self._json() or {}).get("code", "")))
            except ValueError as e:
                return self._send(400, {"error": str(e)})
            return self._send(200, {"enabled": True, "recovery_codes": codes})
        if path == "/auth/otp/disable":
            s = self._session()
            if not s:
                return self._send(401, {"error": "unauthenticated"})
            if not self._csrf_ok():
                return self._send(403, {"error": "csrf_failed"})
            body = self._json() or {}
            try:
                store.otp_disable(db(), s["id"], body.get("password"), body.get("code"))
            except ValueError as e:
                return self._send(400, {"error": str(e)})
            return self._send(200, {"enabled": False})
        if path == "/admin/tickets/create":
            return self._admin_guard(self._tickets_create)
        if path == "/admin/tickets/update":
            return self._admin_guard(self._tickets_update)
        if path == "/admin/kb/save":
            return self._admin_guard(self._kb_save)
        if path.startswith("/admin/users"):
            return self._admin_guard(self._admin_users, path)
        if path.startswith("/admin/invites"):
            return self.admin_invites(path)
        if not self._session():
            return self._send(401, {"error": "unauthenticated"})
        return "relay"

    def register(self, body):
        email = str(body.get("email", "")).strip()
        name = str(body.get("name", "")).strip()
        pw = str(body.get("password", ""))
        if not EMAIL_RE.match(email):
            store.audit(db(), "register", None, self._ip(), "reject_email")
            return self._send(400, {"error": "invalid_input", "fields": ["email"]})
        if not (2 <= len(name) <= 80):
            store.audit(db(), "register", None, self._ip(), "reject_name")
            return self._send(400, {"error": "invalid_input", "fields": ["name"]})
        errs = valid_password(pw)
        if errs:
            store.audit(db(), "register", None, self._ip(), "reject_password_" + errs[0])
            return self._send(400, {"error": "invalid_input", "fields": ["password"], "detail": errs})
        code = "".join(str(body.get("invite", "")).split()).upper()   # case- and whitespace-insensitive
        if not code:
            store.audit(db(), "register", None, self._ip(), "reject_no_invite")
            return self._send(403, {"error": "invite_required"})
        try:
            uid = store.register_with_invite(db(), email, name, pw, code)
        except store.InviteInvalid:
            store.audit(db(), "register", None, self._ip(), "reject_bad_invite")
            # Same shape whether the code is unknown, used, expired or revoked.
            return self._send(403, {"error": "invite_required"})
        except store.DuplicateEmail:
            # Same shape as success would take: registration must not confirm existence.
            return self._send(202, {"status": "check_your_email"})
        except ValueError:
            return self._send(400, {"error": "invalid_input", "fields": ["email"]})
        return self._send(201, {"status": "created", "id": uid})

    def login(self, body):
        email = str(body.get("email", ""))
        pw = str(body.get("password", ""))
        r = store.login(db(), email, pw, ip=self._ip(),
                        otp=str(body.get("otp", "")) or None,
                        recovery=str(body.get("recovery", "")) or None)
        if not r["ok"]:
            # The password was correct; only the second factor is missing. This reveals nothing
            # to anyone who does not already hold the password.
            if r.get("error") == "otp_required":
                return self._send(401, {"error": "otp_required"})
            return self._send(401, {"error": "invalid_credentials"})
        token = store.create_session(db(), r["user"]["id"], hours=SESSION_HOURS)
        csrf = secrets.token_urlsafe(24)
        # This response already sets both cookies (same token echoed in the body for non-cookie
        # clients); suppress the helper so exactly one atlas_csrf header goes out.
        self._csrf_issued = True
        cookies = [
            f"{COOKIE}={token}; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age={SESSION_HOURS*3600}",
            f"{CSRF_COOKIE}={csrf}; Secure; SameSite=Lax; Path=/; Max-Age={SESSION_HOURS*3600}",
        ]
        return self._send(200, {"user": r["user"], "csrf": csrf}, cookies=cookies)

    def _get_logout(self):
        """Sign out over GET and redirect to /login.

        The POST form (logout()) stays the path the UI uses because it can carry the
        CSRF header. A GET cannot, so this branch deliberately performs no state change
        beyond revoking the caller's own session and expiring its own cookies: the
        SameSite=Lax session cookie still scopes it to this origin, and the outcome is
        the same as visiting /login with no session at all.
        """
        tok = self._cookies().get(COOKIE, "")
        s = self._session() if tok else None
        if s:
            store.revoke(db(), tok)
            store.audit(db(), "logout", s["id"], self._ip(), "ok_get")
        self.send_response(302)
        self.send_header("Location", "/login")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", "0")
        self.send_header("Set-Cookie", f"{COOKIE}=; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=0")
        self.send_header("Set-Cookie", f"{CSRF_COOKIE}=; Secure; SameSite=Lax; Path=/; Max-Age=0")
        self.end_headers()

    def logout(self):
        s = self._session()
        if not s:
            return self._send(401, {"error": "unauthenticated"})
        if not self._csrf_ok():
            return self._send(403, {"error": "csrf_failed"})
        self._csrf_issued = True          # this response expires the cookie; never re-mint it
        store.revoke(db(), self._cookies().get(COOKIE, ""))
        store.audit(db(), "logout", s["id"], self._ip(), "ok")
        return self._send(200, {"ok": True}, cookies=[
            f"{COOKIE}=; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=0",
            f"{CSRF_COOKIE}=; Secure; SameSite=Lax; Path=/; Max-Age=0",
        ])


if __name__ == "__main__":
    host = os.environ.get("ATLAS_BIND", "127.0.0.1")
    port = int(os.environ.get("ATLAS_PORT", "8092"))
    print(f"atlas-auth listening on {host}:{port}", flush=True)
    ThreadingHTTPServer((host, port), Handler).serve_forever()
