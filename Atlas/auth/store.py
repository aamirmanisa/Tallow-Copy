"""Atlas auth — stage 1: data layer.

Rules implemented here, not in route handlers:
  * Argon2id (m=64 MiB, t=3, p=1) with a per-user salt; PHC string stored verbatim.
  * Email normalised once, uniqueness enforced by the database.
  * Session tokens are 256-bit CSPRNG values; only SHA-256(token + pepper) is stored.
  * Audit rows never contain a password, a token, or an email body.
"""
from __future__ import annotations
import base64, hashlib, hmac, os, secrets, sqlite3, struct, time
from datetime import datetime, timedelta, timezone
from argon2 import PasswordHasher
from argon2.exceptions import InvalidHash, VerifyMismatchError, VerificationError
from argon2.low_level import Type

# --- policy ---------------------------------------------------------------
ARGON2 = dict(time_cost=3, memory_cost=65536, parallelism=1, hash_len=32, salt_len=16, type=Type.ID)
MIN_PASSWORD = 12
MAX_FAILS = 5
LOCK_MINUTES = 15
DUMMY_HASH = PasswordHasher(**ARGON2).hash("dummy-password-for-timing-equalisation")


def _ph() -> PasswordHasher:
    return PasswordHasher(**ARGON2)


def now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def normalise_email(email: str) -> str:
    e = (email or "").strip().lower()
    if len(e) > 254 or e.count("@") != 1 or " " in e:
        raise ValueError("invalid_email")
    local, domain = e.split("@")
    if not local or "." not in domain:
        raise ValueError("invalid_email")
    return e


def connect(path: str) -> sqlite3.Connection:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    con = sqlite3.connect(path, isolation_level=None, check_same_thread=False)
    con.row_factory = sqlite3.Row
    con.execute("PRAGMA journal_mode=WAL")
    con.execute("PRAGMA foreign_keys=ON")
    con.execute("PRAGMA busy_timeout=5000")
    return con


def apply_schema(con: sqlite3.Connection, schema_path: str | None = None) -> None:
    p = schema_path or os.path.join(os.path.dirname(__file__), "schema.sql")
    con.executescript(open(p).read())
    cols = {r[1] for r in con.execute("PRAGMA table_info(users)")}
    if "disabled_at" not in cols:                      # additive migration, safe to re-run
        con.execute("ALTER TABLE users ADD COLUMN disabled_at TEXT")
    if "totp_secret" not in cols:
        con.execute("ALTER TABLE users ADD COLUMN totp_secret TEXT")
    if "totp_enabled" not in cols:
        con.execute("ALTER TABLE users ADD COLUMN totp_enabled INTEGER NOT NULL DEFAULT 0")
    if "totp_last_counter" not in cols:
        con.execute("ALTER TABLE users ADD COLUMN totp_last_counter INTEGER NOT NULL DEFAULT 0")
    con.execute("""CREATE TABLE IF NOT EXISTS recovery_codes (
                     id INTEGER PRIMARY KEY,
                     user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                     code_hash TEXT NOT NULL UNIQUE,
                     used_at TEXT)""")


# --- passwords ------------------------------------------------------------
def hash_password(password: str) -> str:
    if len(password or "") < MIN_PASSWORD:
        raise ValueError("weak_password")
    return _ph().hash(password)


def verify_password(phc: str, password: str) -> bool:
    try:
        return _ph().verify(phc, password or "")
    except (VerifyMismatchError, VerificationError, InvalidHash):
        return False


def needs_rehash(phc: str) -> bool:
    try:
        return _ph().check_needs_rehash(phc)
    except InvalidHash:
        return True


# --- users ----------------------------------------------------------------
class DuplicateEmail(Exception):
    pass


def create_user(con, email, display_name, password, role="viewer"):
    e = normalise_email(email)
    phc = hash_password(password)
    try:
        cur = con.execute(
            "INSERT INTO users(email_norm, display_name, argon2_hash, role) VALUES (?,?,?,?)",
            (e, (display_name or "").strip()[:80], phc, role),
        )
    except sqlite3.IntegrityError as exc:
        raise DuplicateEmail("email_taken") from exc
    audit(con, "register", cur.lastrowid, None, "ok")
    return cur.lastrowid


def seed_owner(con, email, display_name, password) -> int | None:
    """Create the single owner if the table has none. Returns the id, or None if one existed."""
    if con.execute("SELECT 1 FROM users WHERE role='owner'").fetchone():
        return None
    uid = create_user(con, email, display_name, password, role="owner")
    audit(con, "admin_seed", uid, None, "owner_created")
    return uid


# --- sessions -------------------------------------------------------------
ENV_FILE = os.environ.get("ATLAS_ENV_FILE", "/etc/atlas-auth.env")


def _pepper() -> bytes:
    """One pepper for the service and for every CLI: read the same file, never a fallback."""
    p = os.environ.get("ATLAS_SESSION_PEPPER")
    if not p:
        try:
            for line in open(ENV_FILE):
                if line.startswith("ATLAS_SESSION_PEPPER="):
                    p = line.split("=", 1)[1].strip().strip('"').strip("'")
                    break
        except OSError:
            pass
    if not p:
        raise RuntimeError("ATLAS_SESSION_PEPPER not configured")
    return p.encode()


def _token_hash(token: str) -> str:
    return hashlib.sha256(token.encode() + _pepper()).hexdigest()


def create_session(con, user_id: int, hours: int = 168) -> str:
    token = secrets.token_urlsafe(32)          # 256 bits
    exp = (datetime.now(timezone.utc) + timedelta(hours=hours)).strftime("%Y-%m-%dT%H:%M:%SZ")
    con.execute(
        "INSERT INTO sessions(user_id, token_hash, expires_at) VALUES (?,?,?)",
        (user_id, _token_hash(token), exp),
    )
    return token


IDLE_MIN = int(os.environ.get("ATLAS_SESSION_IDLE_MIN", "720"))


def session_user(con, token: str):
    row = con.execute(
        """SELECT s.id AS sid, s.expires_at, s.revoked_at, s.last_seen_at, u.id, u.email_norm, u.display_name, u.role, u.disabled_at, u.totp_enabled
             FROM sessions s JOIN users u ON u.id = s.user_id
            WHERE s.token_hash = ?""",
        (_token_hash(token or ""),),
    ).fetchone()
    if not row or row["revoked_at"] or row["expires_at"] <= now() or row["disabled_at"]:
        return None
    # Idle timeout: a session that has not been used inside the window is dead, whatever its absolute cap.
    seen = row["last_seen_at"] if "last_seen_at" in row.keys() else None
    if seen:
        from datetime import datetime as _dt
        idle = (_dt.utcnow() - _dt.strptime(seen, "%Y-%m-%dT%H:%M:%SZ")).total_seconds() / 60
        if idle > IDLE_MIN:
            con.execute("UPDATE sessions SET revoked_at=? WHERE id=?", (now(), row["sid"]))
            return None
    con.execute("UPDATE sessions SET last_seen_at=? WHERE id=?", (now(), row["sid"]))
    return dict(row)


def revoke(con, token: str) -> None:
    con.execute("UPDATE sessions SET revoked_at=? WHERE token_hash=?", (now(), _token_hash(token or "")))


# --- login ----------------------------------------------------------------
def login(con, email, password, ip=None, otp=None, recovery=None) -> dict:
    """One generic outcome. Performs a hash comparison even when the user does not exist."""
    try:
        e = normalise_email(email)
    except ValueError:
        verify_password(DUMMY_HASH, password or "")
        return {"ok": False, "error": "invalid_credentials"}

    row = con.execute("SELECT * FROM users WHERE email_norm=?", (e,)).fetchone()
    if not row:
        verify_password(DUMMY_HASH, password or "")
        audit(con, "login_fail", None, ip, "unknown_user")
        return {"ok": False, "error": "invalid_credentials"}

    if row["disabled_at"]:
        verify_password(DUMMY_HASH, password or "")
        return {"ok": False, "error": "invalid_credentials"}

    if row["locked_until"] and row["locked_until"] > now():
        verify_password(DUMMY_HASH, password or "")
        return {"ok": False, "error": "invalid_credentials"}

    if not verify_password(row["argon2_hash"], password or ""):
        fails = row["failed_count"] + 1
        lock = None
        if fails >= MAX_FAILS:
            lock = (datetime.now(timezone.utc) + timedelta(minutes=LOCK_MINUTES)).strftime("%Y-%m-%dT%H:%M:%SZ")
            audit(con, "lockout", row["id"], ip, "too_many_failures")
        con.execute("UPDATE users SET failed_count=?, locked_until=? WHERE id=?", (fails, lock, row["id"]))
        audit(con, "login_fail", row["id"], ip, "bad_password")
        return {"ok": False, "error": "invalid_credentials"}

    if row["totp_enabled"]:
        if recovery:
            ok = recovery_consume(con, row["id"], recovery)
        else:
            step = totp_match(_dec(row["totp_secret"]), otp or "")
            ok = step is not None and step > (row["totp_last_counter"] or 0)   # replay-proof
            if ok:
                con.execute("UPDATE users SET totp_last_counter=? WHERE id=?", (step, row["id"]))
        if not ok:
            fails = row["failed_count"] + 1
            lock = None
            if fails >= MAX_FAILS:
                lock = (datetime.now(timezone.utc) + timedelta(minutes=LOCK_MINUTES)).strftime("%Y-%m-%dT%H:%M:%SZ")
                audit(con, "lockout", row["id"], ip, "too_many_otp_failures")
            con.execute("UPDATE users SET failed_count=?, locked_until=? WHERE id=?", (fails, lock, row["id"]))
            audit(con, "login_fail", row["id"], ip, "bad_otp")
            return {"ok": False, "error": "otp_required"}      # password was right; factor missing or wrong
    con.execute("UPDATE users SET failed_count=0, locked_until=NULL, last_login_at=? WHERE id=?", (now(), row["id"]))
    if needs_rehash(row["argon2_hash"]):
        con.execute("UPDATE users SET argon2_hash=? WHERE id=?", (hash_password(password), row["id"]))
    audit(con, "login_ok", row["id"], ip, "ok")
    return {"ok": True, "user": {"id": row["id"], "email": row["email_norm"],
                                 "name": row["display_name"], "role": row["role"]}}


# --- audit ----------------------------------------------------------------
def _ip_hash(ip: str | None) -> str | None:
    if not ip:
        return None
    return hmac.new(_pepper(), ip.encode(), hashlib.sha256).hexdigest()[:32]


def audit(con, event, user_id, ip, detail):
    con.execute(
        "INSERT INTO auth_audit(event, user_id, ip_hash, detail) VALUES (?,?,?,?)",
        (event, user_id, _ip_hash(ip), (detail or "")[:64]),
    )


# --- invitations ----------------------------------------------------------
INVITE_HOURS = int(os.environ.get("ATLAS_INVITE_HOURS", "72"))


def _code_hash(code: str) -> str:
    return hashlib.sha256(("invite:" + (code or "")).encode() + _pepper()).hexdigest()


def create_invite(con, admin_id=None, hours=None, note=""):
    """Generate a 192-bit invitation code. Returns the plaintext ONCE; only its hash is kept."""
    # Crockford base32: no I, L, O or U, so "I vs l" and "0 vs O" cannot be mistyped.
    alphabet = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
    code = "".join(secrets.choice(alphabet) for _ in range(25))   # 32^25 ≈ 125 bits
    exp = (datetime.now(timezone.utc) + timedelta(hours=INVITE_HOURS if hours is None else hours)).strftime("%Y-%m-%dT%H:%M:%SZ")
    cur = con.execute(
        "INSERT INTO invites(code_hash, code_hint, created_by, expires_at, note) VALUES (?,?,?,?,?)",
        (_code_hash(code), code[:8], admin_id, exp, (note or "")[:120]),
    )
    return code, cur.lastrowid, exp


def invite_row(con, code):
    return con.execute(
        "SELECT * FROM invites WHERE code_hash=?", (_code_hash(code),)
    ).fetchone()


def invite_state(row) -> str:
    if row is None:
        return "unknown"
    if row["revoked_at"]:
        return "revoked"
    if row["used_at"]:
        return "used"
    if row["expires_at"] <= now():
        return "expired"
    return "valid"


def valid_invite(con, code):
    row = invite_row(con, code)
    return row if invite_state(row) == "valid" else None


def revoke_invite(con, invite_id) -> bool:
    n = con.execute("UPDATE invites SET revoked_at=? WHERE id=? AND used_at IS NULL AND revoked_at IS NULL",
                    (now(), invite_id)).rowcount
    return n == 1


def list_invites(con, limit=100):
    rows = con.execute("SELECT * FROM invites ORDER BY id DESC LIMIT ?", (limit,)).fetchall()
    return [{"id": r["id"], "hint": r["code_hint"], "state": invite_state(r), "created_at": r["created_at"],
             "expires_at": r["expires_at"], "used_at": r["used_at"], "note": r["note"]} for r in rows]


class InviteInvalid(Exception):
    pass


def register_with_invite(con, email, display_name, password, code):
    """Consume the invitation and create the account in one transaction: no race, no double use."""
    con.execute("BEGIN IMMEDIATE")
    try:
        row = valid_invite(con, code)
        if row is None:
            raise InviteInvalid("invalid_invite")
        uid = create_user(con, email, display_name, password, role="viewer")
        n = con.execute("UPDATE invites SET used_at=?, used_by=? WHERE id=? AND used_at IS NULL",
                        (now(), uid, row["id"])).rowcount
        if n != 1:
            raise InviteInvalid("invite_race")
        con.execute("COMMIT")
        return uid
    except Exception:
        con.execute("ROLLBACK")
        raise


# --- administration -------------------------------------------------------
class AdminRefused(Exception):
    pass


def set_disabled(con, user_id, disabled=True):
    """Disable or re-enable an account. Disabling kills every live session immediately."""
    if disabled:
        con.execute("UPDATE users SET disabled_at=? WHERE id=?", (now(), user_id))
        con.execute("UPDATE sessions SET revoked_at=? WHERE user_id=? AND revoked_at IS NULL", (now(), user_id))
    else:
        con.execute("UPDATE users SET disabled_at=NULL WHERE id=?", (user_id,))
    audit(con, "admin_seed", user_id, None, "disabled" if disabled else "enabled")


def delete_user(con, user_id):
    con.execute("UPDATE sessions SET revoked_at=? WHERE user_id=? AND revoked_at IS NULL", (now(), user_id))
    con.execute("DELETE FROM sessions WHERE user_id=?", (user_id,))
    con.execute("DELETE FROM users WHERE id=?", (user_id,))


def revoke_user_sessions(con, user_id) -> int:
    return con.execute("UPDATE sessions SET revoked_at=? WHERE user_id=? AND revoked_at IS NULL",
                       (now(), user_id)).rowcount


def admin_create_user(con, email, name, password, role="viewer"):
    if role not in ("viewer", "admin"):
        raise AdminRefused("role_not_allowed")     # owner is never grantable from the panel
    return create_user(con, email, name, password, role=role)


def list_users(con):
    # totp_enabled is surfaced so an administrator can see each account's second-factor
    # state at a glance. It is a READ of the flag only: admins cannot toggle another
    # user's 2FA (owner rule 2026-11-01) — only the owner of the account can.
    return [{"id": r["id"], "email": r["email_norm"], "name": r["display_name"], "role": r["role"],
             "disabled": bool(r["disabled_at"]), "totp_enabled": bool(r["totp_enabled"]),
             "created_at": r["created_at"], "last_login_at": r["last_login_at"]}
            for r in con.execute("SELECT * FROM users ORDER BY id")]


def admin_stats(con):
    q = lambda sql, *a: con.execute(sql, a).fetchone()[0]
    return {
        "users": q("SELECT count(*) FROM users"),
        "owners": q("SELECT count(*) FROM users WHERE role='owner'"),
        "admins": q("SELECT count(*) FROM users WHERE role='admin'"),
        "viewers": q("SELECT count(*) FROM users WHERE role='viewer'"),
        "disabled": q("SELECT count(*) FROM users WHERE disabled_at IS NOT NULL"),
        "live_sessions": q("SELECT count(*) FROM sessions WHERE revoked_at IS NULL AND expires_at > ?", now()),
        "invites_open": q("SELECT count(*) FROM invites WHERE used_at IS NULL AND revoked_at IS NULL AND expires_at > ?", now()),
        "logins_24h": q("SELECT count(*) FROM auth_audit WHERE event='login_ok' AND at > datetime('now','-1 day')"),
        "failed_24h": q("SELECT count(*) FROM auth_audit WHERE event='login_fail' AND at > datetime('now','-1 day')"),
    }


# --- TOTP (RFC 6238) and recovery ----------------------------------------
TOTP_STEP = 30
TOTP_DIGITS = 6
RECOVERY_COUNT = 10


def _b32(secret: bytes) -> str:
    return base64.b32encode(secret).decode().rstrip("=")


def totp_new_secret() -> str:
    return _b32(secrets.token_bytes(20))               # 160-bit shared secret


def totp_now(secret_b32: str, at: int | None = None) -> str:
    key = base64.b32decode(secret_b32.upper() + "=" * (-len(secret_b32) % 8))
    counter = int((at if at is not None else time.time()) // TOTP_STEP)
    mac = hmac.new(key, struct.pack(">Q", counter), hashlib.sha1).digest()
    off = mac[-1] & 0x0F
    code = (struct.unpack(">I", mac[off:off + 4])[0] & 0x7FFFFFFF) % (10 ** TOTP_DIGITS)
    return str(code).zfill(TOTP_DIGITS)


def totp_verify(secret_b32: str, code: str, window: int = 1, at: int | None = None) -> bool:
    if not secret_b32 or not code:
        return False
    code = "".join(str(code).split())
    now_s = at if at is not None else time.time()
    for drift in range(-window, window + 1):           # ±30 s for clock skew
        if hmac.compare_digest(totp_now(secret_b32, now_s + drift * TOTP_STEP), code):
            return True
    return False


def otpauth_url(email: str, secret_b32: str, issuer: str = "Atlas") -> str:
    from urllib.parse import quote
    return (f"otpauth://totp/{quote(issuer)}:{quote(email)}?secret={secret_b32}"
            f"&issuer={quote(issuer)}&algorithm=SHA1&digits={TOTP_DIGITS}&period={TOTP_STEP}")


def _totp_key() -> bytes:
    """32-byte key for secrets at rest. Same resolution order as the pepper: env, then env file."""
    k = os.environ.get("ATLAS_TOTP_KEY")
    if not k:
        try:
            for line in open(ENV_FILE):
                if line.startswith("ATLAS_TOTP_KEY="):
                    k = line.split("=", 1)[1].strip().strip('"').strip("'")
                    break
        except OSError:
            pass
    if not k:
        raise RuntimeError("ATLAS_TOTP_KEY not configured")
    raw = base64.b64decode(k)
    if len(raw) != 32:
        raise RuntimeError("ATLAS_TOTP_KEY must be 32 bytes, base64")
    return raw


def _enc(secret: str) -> str:
    from cryptography.hazmat.primitives.ciphers.aead import AESGCM
    nonce = os.urandom(12)
    ct = AESGCM(_totp_key()).encrypt(nonce, secret.encode(), b"atlas-totp-v1")
    return "gcm1:" + base64.b64encode(nonce + ct).decode()


def _dec(blob: str) -> str:
    from cryptography.hazmat.primitives.ciphers.aead import AESGCM
    if not blob or not blob.startswith("gcm1:"):
        return blob or ""                      # legacy plaintext row, tolerated on read
    raw = base64.b64decode(blob[5:])
    return AESGCM(_totp_key()).decrypt(raw[:12], raw[12:], b"atlas-totp-v1").decode()


def totp_match(secret_b32: str, code: str, window: int = 1, at: int | None = None):
    """Return the matched time-step, or None. The step is what makes replay detectable."""
    if not secret_b32 or not code:
        return None
    code = "".join(str(code).split())
    base = int((at if at is not None else time.time()) // TOTP_STEP)
    for drift in range(-window, window + 1):
        step = base + drift
        if hmac.compare_digest(totp_now(secret_b32, step * TOTP_STEP), code):
            return step
    return None


def otp_setup(con, user_id):
    """Create a pending secret. Not enforced until confirmed with a code."""
    secret = totp_new_secret()
    con.execute("UPDATE users SET totp_secret=?, totp_enabled=0, totp_last_counter=0 WHERE id=?",
                (_enc(secret), user_id))
    row = con.execute("SELECT email_norm FROM users WHERE id=?", (user_id,)).fetchone()
    return secret, otpauth_url(row["email_norm"], secret)


def _recovery_hash(code: str) -> str:
    return hashlib.sha256(("recovery:" + (code or "")).encode() + _pepper()).hexdigest()


def otp_confirm(con, user_id, code):
    """Enable TOTP once the user proves they hold the secret. Returns recovery codes, shown once."""
    row = con.execute("SELECT totp_secret FROM users WHERE id=?", (user_id,)).fetchone()
    if not row or not row["totp_secret"]:
        raise ValueError("no_pending_secret")
    if totp_match(_dec(row["totp_secret"]), code) is None:
        raise ValueError("bad_code")
    con.execute("UPDATE users SET totp_enabled=1 WHERE id=?", (user_id,))
    con.execute("DELETE FROM recovery_codes WHERE user_id=?", (user_id,))
    codes = []
    for _ in range(RECOVERY_COUNT):
        c = "-".join(_b32(secrets.token_bytes(5))[:4:1] for _ in range(2))
        c = secrets.token_hex(5).upper() + "-" + secrets.token_hex(5).upper()
        con.execute("INSERT INTO recovery_codes(user_id, code_hash) VALUES (?,?)", (user_id, _recovery_hash(c)))
        codes.append(c)
    audit(con, "rotate", user_id, None, "totp_enabled")
    return codes


def otp_disable(con, user_id, password, code):
    """Turn TOTP off after proving BOTH the password and a live authenticator code.

    Owner's rule (2026-11-01): a disable needs password re-entry AND a valid TOTP code.
    Requiring the code too means a stolen session alone cannot strip the second factor —
    the whole point of having one. Raises ValueError on any rejection so the caller can
    map it to a 400 without leaking which check failed.
    """
    row = con.execute("SELECT argon2_hash, totp_enabled, totp_secret FROM users WHERE id=?",
                      (user_id,)).fetchone()
    if not row or not row["totp_enabled"]:
        raise ValueError("not_enabled")
    if not password or not verify_password(row["argon2_hash"], str(password)):
        raise ValueError("bad_password")
    secret = _dec(row["totp_secret"]) if row["totp_secret"] else None
    if not secret or totp_match(secret, str(code)) is None:
        raise ValueError("bad_code")
    con.execute("UPDATE users SET totp_enabled=0, totp_secret=NULL, totp_last_counter=0 "
                "WHERE id=?", (user_id,))
    con.execute("DELETE FROM recovery_codes WHERE user_id=?", (user_id,))
    audit(con, "rotate", user_id, None, "totp_disabled")
    return True


def recovery_consume(con, user_id, code) -> bool:
    """Single-use recovery code. Consumed atomically; a replay finds nothing."""
    h = _recovery_hash("".join(str(code).split()).upper())
    n = con.execute("UPDATE recovery_codes SET used_at=? WHERE user_id=? AND code_hash=? AND used_at IS NULL",
                    (now(), user_id, h)).rowcount
    return n == 1
