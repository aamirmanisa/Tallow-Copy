# reader_service.py — Universal paste-any-link reader
# Routes any URL through platform-specific extractors, then readability,
# with archive fallbacks. Dark-theme single-page UI.
#
# Run: .venv-reader/bin/uvicorn reader_service:app --host 127.0.0.1 --port 8787
import ipaddress, json, logging, os, re, socket, sqlite3, threading, time, urllib.parse
import hmac, hashlib, secrets
from pathlib import Path
from typing import Optional
import contextvars
import cryptography
from cryptography.fernet import Fernet

# Request-scoped Tor stream id: every anon sub-request within one /extract call
# shares a circuit (same stream_id), while different requests get isolated circuits.
_CURRENT_STREAM = contextvars.ContextVar("tor_stream_id", default=None)

import httpx
import trafilatura
import bleach
import markdown as _md
from bs4 import BeautifulSoup
from fastapi import FastAPI, Request, Header, HTTPException
from fastapi.responses import HTMLResponse, JSONResponse, Response

logging.basicConfig(level=logging.INFO)
log = logging.getLogger("reader")

# --- API auth (optional static bearer token) ---
# Set READER_TOKEN env to require `Authorization: Bearer <token>` on /extract,
# /search, /library, /settings, /ask, etc. Unset = no auth (single-user loopback).
# When set, the frontend logs in via POST /login (token → short-lived signed
# session), so the master token never lives in browser storage.
READER_TOKEN = os.environ.get("READER_TOKEN", "").strip()
SESSION_TTL = int(os.environ.get("NIXREADER_SESSION_TTL", str(24 * 3600)))
_SESSION_SECRET = os.environ.get("NIXREADER_SECRET", "").strip()

def _session_signer_key() -> bytes:
    """HMAC key for session tokens. Prefers NIXREADER_SECRET, else derives from
    READER_TOKEN, else generates a random per-install secret persisted next to
    the keyfile (never a hardcoded constant — that would be forgeable)."""
    if _SESSION_SECRET:
        return _SESSION_SECRET.encode()
    if READER_TOKEN:
        return hashlib.sha256(b"nixreader-session-v1" + READER_TOKEN.encode()).digest()
    # no token, no env secret: generate + persist a random secret (0600)
    try:
        _KEYFILE_DIR.mkdir(parents=True, exist_ok=True)
        sec_file = _KEYFILE_DIR / "session.secret"
        if sec_file.exists():
            data = sec_file.read_bytes().strip()
            if len(data) >= 32:
                return data
        data = secrets.token_bytes(32)
        tmp = sec_file.with_suffix(".tmp")
        tmp.write_bytes(data)
        try: os.chmod(tmp, 0o600); os.replace(tmp, sec_file); os.chmod(sec_file, 0o600)
        except Exception: os.replace(tmp, sec_file)
        return data
    except Exception as e:
        log.warning("session secret persistence failed: %s", e)
        return secrets.token_bytes(32)  # ephemeral fallback; sessions die on restart

def _issue_session(now: int = None) -> str:
    """HMAC-signed session token: payload = <expiry>:<nonce>. Server-only secret."""
    now = now or int(time.time())
    payload = f"{now + SESSION_TTL}:{secrets.token_hex(8)}"
    sig = hmac.new(_session_signer_key(), payload.encode(), hashlib.sha256).hexdigest()
    return f"{payload}.{sig}"

def _verify_session(token: str) -> bool:
    """Validate a signed session token (signature + not expired)."""
    if not token or "." not in token:
        return False
    try:
        payload, sig = token.rsplit(".", 1)
        expect = hmac.new(_session_signer_key(), payload.encode(), hashlib.sha256).hexdigest()
        if not hmac.compare_digest(sig, expect):
            return False
        expiry = int(payload.split(":", 1)[0])
        return expiry > int(time.time())
    except Exception:
        return False

# --- Secret encryption at rest (Fernet) ---
# A per-install keyfile encrypts the user's stored API key in the DB. Stored in
# the user config dir (NOT the project dir, which may be on a FUSE/NTFS mount
# that ignores POSIX chmod). Keyfile is 0600 perms; if absent it's generated.
# READER_TOKEN is NOT the encryption key — the DB stays undecryptable without
# the file.
_KEYFILE_DIR = Path(os.environ.get("XDG_CONFIG_HOME", str(Path.home() / ".config"))) / "nixreader"
_KEYFILE = _KEYFILE_DIR / "nixreader.key"
# migration: prior installs kept the key in the project dir (possibly FUSE/NTFS
# that ignores chmod). If the new location has no key but the old one exists,
# carry it over so existing encrypted values stay decryptable.
_LEGACY_KEYFILE = Path(__file__).parent / "nixreader.key"

def _load_or_create_key() -> bytes:
    try:
        _KEYFILE_DIR.mkdir(parents=True, exist_ok=True)
        # migrate legacy project-dir keyfile to the config dir
        if not _KEYFILE.exists() and _LEGACY_KEYFILE.exists():
            try:
                data = _LEGACY_KEYFILE.read_bytes()
                if len(data) == 44:
                    _KEYFILE.write_bytes(data)
                    log.info("migrated legacy nixreader.key to config dir")
            except Exception as e:
                log.warning("keyfile migration failed: %s", e)
        if _KEYFILE.exists():
            data = _KEYFILE.read_bytes()
            if len(data) == 44:
                try: os.chmod(_KEYFILE, 0o600)  # best-effort on FS that supports it
                except Exception: pass
                return data
        data = Fernet.generate_key()
        # write with 0600, atomic-ish (tmp + rename), then enforce perms on final
        tmp = _KEYFILE.with_suffix(".key.tmp")
        tmp.write_bytes(data)
        try:
            os.chmod(tmp, 0o600); os.replace(tmp, _KEYFILE); os.chmod(_KEYFILE, 0o600)
        except Exception:
            os.replace(tmp, _KEYFILE)  # FS that ignores chmod (e.g. some FUSE)
        return data
    except Exception as e:
        log.warning("keyfile error: %s", e)
        return b""

def _encrypt_secret(plain: str) -> str:
    if not plain:
        return ""
    key = _load_or_create_key()
    if not key:
        # refuse to persist the user's API key in cleartext — fail loudly instead
        raise RuntimeError("no nixreader.key available; refusing to store secret unencrypted")
    return "enc:" + Fernet(key).encrypt(plain.encode()).decode()

def _decrypt_secret(stored: str) -> str:
    if not stored:
        return ""
    if stored.startswith("enc:"):
        key = _load_or_create_key()
        if not key:
            return ""
        try:
            return Fernet(key).decrypt(stored[4:].encode()).decode()
        except Exception as e:
            log.warning("secret decrypt failed: %s", e)
            return ""
    if stored.startswith("plain:"):
        return stored[6:]
    return stored  # legacy plaintext (pre-hardening)



# --- Anonymous mode (Tor) ---
TOR_SOCKS = "socks5h://127.0.0.1:9050"
TOR_HTTP_BRIDGE = "http://127.0.0.1:8118"
SEARXNG_URL = "http://127.0.0.1:8080/search"

def _tor_socks_isolated(stream_id):
    """Return a Tor SOCKS proxy URL with per-stream credentials so that Tor's
    IsolateSOCKSAuth assigns each logical request its OWN circuit. The username
    carries the stream_id and the password is random; two requests with different
    stream_ids never share a circuit once torrc has `IsolateSOCKSAuth 1`.
    Without that torrc line Tor ignores the creds and degrades gracefully to the
    shared-circuit default."""
    import secrets
    return f"socks5h://{stream_id}:{secrets.token_hex(16)}@127.0.0.1:9050"

def _tor_up():
    import socket
    s = socket.socket()
    s.settimeout(3)
    try:
        s.connect(("127.0.0.1", 9050))
        return True
    except Exception:
        return False
    finally:
        s.close()

DB_PATH = Path(__file__).parent / "reader_cache.sqlite"
CACHE_TTL = 7 * 24 * 3600  # 7 days

GOOGLEBOT_UA = "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)"
BROWSER_UA = ("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
              "(KHTML, like Gecko) Chrome/124.0 Safari/537.36")
TIMEOUT = 25

# --- Paywall-strip patterns (Burlesco / BPC technique, applied server-side) ---
# Script src URL fragments whose paywall JS we strip BEFORE readability, so the
# meter overlay never has a chance to gate the (already-served) full article.
PAYWALL_SCRIPT_URLS = (
    "cdn.cxense.com", "cdn.ampproject.org", "tinypass.com", "zephr.com",
    "fivewall.com.br", "paywall.folha.uol.com.br", "estadao.com.br/paywall",
    "nsctotal.com.br/behaviors", "paywall.js", "fivewall.js", "pywll.js",
    "content-gate.js", "SLoader.js", "signwall", "metering", "piano.io",
    "ppas.xiti.com", "nativo.net", "permutive.com",
)
# DOM elements to remove (class/id fragments) that gate content.
PAYWALL_NODE_FRAGMENTS = (
    "paywall", "piano", "meter", "subscription", "cx-", "gate", "signwall",
    "news-blocked", "article-blocker", "snippet-promotion", "premium-paywall",
)
# Per-domain fetch rules (BPC sites.js style): override UA/referer + extra scripts to block.
# Keyed by netloc (with/without www). "ref" sets the Referer header.
# Cxense-metered sites: full article IS in served HTML; the meter is client-side.
# Bypass = block Cxense/AMP JS + send a whitelisted heavy-traffic referrer + send a
# fresh (meter-reset) cookie header so the view-count quota never increments.
# Googlebot-UA sites serve full body because they whitelist search engines for SEO.
CXENSE_REFERRERS = (
    "https://www.drudgereport.com/",   # WSJ-whitelisted heavy-traffic referrer
    "https://t.co/reader",             # Twitter shortener (Medium + many news sites)
    "https://www.google.com/",         # search-engine referrer
    "https://news.google.com/",        # Google News
    "https://www.facebook.com/",       # social referrer
    "https://news.ycombinator.com/",   # HN — whitelisted by several publishers
)
# Cxense meter cookies: profile/site/session counters that track the free-article
# quota. Strip them before fetching so the server sees a fresh visitor (reset meter).
# `cX_P`/`cX_C`/`_cX_PX_<sid>` are the well-documented Cxense tracking cookies.
CXENSE_METER_COOKIE_FRAGS = (
    "cX_P", "cX_C", "cX_G", "cX_S", "_cX_", "cX_",
)
# Domains known to be Cxense-metered (full article served client-side). Each maps to
# a referrer-rotation + meter-reset recipe. Fallback to WSJ recipe for the Dow Jones
# family, social-referrer recipe for the rest.
CXENSE_DOMAINS = {
    # Dow Jones family (Cxense + DataDome edge)
    "wsj.com": "drudge", "www.wsj.com": "drudge",
    "barrons.com": "drudge", "www.barrons.com": "drudge",
    "marketwatch.com": "drudge", "www.marketwatch.com": "drudge",
    "dowjones.com": "drudge",
    # Other Cxense-metered publishers (best-effort referrer rotation)
    "theatlantic.com": "google", "www.theatlantic.com": "google",
    "newyorker.com": "google", "www.newyorker.com": "google",
    "foreignpolicy.com": "google", "foreignaffairs.com": "google",
    "courant.com": "drudge", "chicagotribune.com": "drudge",
    "nypost.com": "social", "www.nypost.com": "social",
    "theglobeandmail.com": "social", "www.theglobeandmail.com": "social",
    "fortune.com": "social", "www.fortune.com": "social",
    "statnews.com": "google", "www.statnews.com": "google",
    "politico.com": "google", "www.politico.com": "google",
    "theinformation.com": "social", "www.theinformation.com": "social",
}
def _cxense_referrer(style: str) -> str:
    if style == "drudge":
        return "https://www.drudgereport.com/"
    if style == "social":
        return "https://t.co/reader"
    return "https://news.google.com/"

# Domains behind a bot-check edge (DataDome OR PerimeterX/HUMAN) — direct/proxy
# fetches 403, only the stealth browser can pass. Extraction jumps straight to the
# browser for these instead of burning the budget on proxies that always 403.
# DataDome (wsj/marketwatch/barrons): interactive slider on flagged ASNs — needs a
# solver key. PerimeterX (bloomberg): JS proof-of-work that the stealth browser
# auto-resolves.
BOT_WALL_DOMAINS = (
    # DataDome
    "wsj.com", "www.wsj.com",
    "barrons.com", "www.barrons.com",
    "marketwatch.com", "www.marketwatch.com",
    "lemonde.fr", "www.lemonde.fr",
    "lefigaro.fr", "www.lefigaro.fr",
    "realmadrid.com",
    # PerimeterX / HUMAN
    "bloomberg.com", "www.bloomberg.com",
)
def _is_datadome_domain(url: str) -> bool:
    host = urllib.parse.urlparse(url).netloc.lower()
    return host in BOT_WALL_DOMAINS

# Fragments that identify a bot-check interstitial's body text (DataDome or
# PerimeterX/HUMAN), so a failed browser resolution never reads as article content.
BOT_CHALLENGE_TEXT = (
    "not a robot", "unusual activity", "are you a robot", "enable js",
    "enable javascript", "please enable javascript", "ad blocker",
    "verify you are human", "just a moment", "checking your browser",
    "captcha", "solving", "click the box",
)
def _is_bot_challenge_text(text: str) -> bool:
    t = (text or "").strip().lower()
    if len(t) > 2000:
        # Long text is a real article (challenge pages are short).
        return False
    hits = sum(1 for frag in BOT_CHALLENGE_TEXT if frag in t)
    return hits >= 2 or ("robot" in t and len(t) < 1200)

PAYWALL_DOMAIN_RULES = {
    # WSJ: Cxense meter; BPC uses a plain desktop Chrome UA (NOT Googlebot for www),
    # a heavy-traffic referrer WSJ whitelists, and blocks Cxense/AMP-subscription JS.
    "www.wsj.com": {"ua": "desktop", "ref": "https://www.drudgereport.com/",
                    "block_extra": ("cdn.cxense.com", "cdn.ampproject.org"),
                    "cxense": "drudge"},
    "wsj.com": {"ua": "desktop", "ref": "https://www.drudgereport.com/",
                "block_extra": ("cdn.cxense.com", "cdn.ampproject.org"),
                "cxense": "drudge"},
    "www.barrons.com": {"ua": "desktop", "ref": "https://www.drudgereport.com/",
                        "block_extra": ("cdn.cxense.com", "cdn.ampproject.org"),
                        "cxense": "drudge"},
    "barrons.com": {"ua": "desktop", "ref": "https://www.drudgereport.com/",
                    "block_extra": ("cdn.cxense.com", "cdn.ampproject.org"),
                    "cxense": "drudge"},
    "www.marketwatch.com": {"ua": "desktop", "ref": "https://www.drudgereport.com/",
                            "block_extra": ("cdn.cxense.com", "cdn.ampproject.org"),
                            "cxense": "drudge"},
    "marketwatch.com": {"ua": "desktop", "ref": "https://www.drudgereport.com/",
                        "block_extra": ("cdn.cxense.com", "cdn.ampproject.org"),
                        "cxense": "drudge"},
    # Googlebot-UA sites (search-engine-whitelisted, so the full body is served).
    "nytimes.com": {"ua": "googlebot"},
    "www.nytimes.com": {"ua": "googlebot"},
    "washingtonpost.com": {"ua": "googlebot"},
    "www.washingtonpost.com": {"ua": "googlebot"},
    "ft.com": {"ua": "googlebot"},
    "www.ft.com": {"ua": "googlebot"},
    "economist.com": {"ua": "googlebot"},
    "www.economist.com": {"ua": "googlebot"},
    "bloomberg.com": {"ua": "googlebot"},
    "www.bloomberg.com": {"ua": "googlebot"},
    "businessinsider.com": {"ua": "googlebot"},
    "www.businessinsider.com": {"ua": "googlebot"},
    # Cxense-metered publishers (referrer rotation + meter reset; Googlebot for FT-style SEO).
    "theatlantic.com": {"ua": "googlebot", "cxense": "google"},
    "www.theatlantic.com": {"ua": "googlebot", "cxense": "google"},
    "newyorker.com": {"ua": "googlebot", "cxense": "google"},
    "www.newyorker.com": {"ua": "googlebot", "cxense": "google"},
    "foreignpolicy.com": {"ua": "googlebot", "cxense": "google"},
    "foreignaffairs.com": {"ua": "googlebot", "cxense": "google"},
    "courant.com": {"ua": "desktop", "ref": "https://www.drudgereport.com/", "cxense": "drudge"},
    "chicagotribune.com": {"ua": "desktop", "ref": "https://www.drudgereport.com/", "cxense": "drudge"},
    "nypost.com": {"ua": "desktop", "ref": "https://t.co/reader", "cxense": "social"},
    "www.nypost.com": {"ua": "desktop", "ref": "https://t.co/reader", "cxense": "social"},
    "theglobeandmail.com": {"ua": "desktop", "ref": "https://t.co/reader", "cxense": "social"},
    "www.theglobeandmail.com": {"ua": "desktop", "ref": "https://t.co/reader", "cxense": "social"},
    "fortune.com": {"ua": "desktop", "ref": "https://t.co/reader", "cxense": "social"},
    "www.fortune.com": {"ua": "desktop", "ref": "https://t.co/reader", "cxense": "social"},
    "statnews.com": {"ua": "googlebot", "cxense": "google"},
    "www.statnews.com": {"ua": "googlebot", "cxense": "google"},
    "politico.com": {"ua": "googlebot", "cxense": "google"},
    "www.politico.com": {"ua": "googlebot", "cxense": "google"},
    "theinformation.com": {"ua": "desktop", "ref": "https://t.co/reader", "cxense": "social"},
    "www.theinformation.com": {"ua": "desktop", "ref": "https://t.co/reader", "cxense": "social"},
}

def _reset_cxense_meter(cookie_header: str = "") -> str:
    """Strip Cxense meter-tracking cookies from a Cookie header so the server sees
    a fresh visitor (full free-article quota) instead of a counted-out profile.
    Returns the cleaned Cookie header (empty string if nothing survives)."""
    if not cookie_header:
        return ""
    parts = []
    for piece in cookie_header.split(";"):
        piece = piece.strip()
        if not piece:
            continue
        name = piece.split("=", 1)[0].strip()
        if any(f in name for f in CXENSE_METER_COOKIE_FRAGS):
            continue  # drop the meter counter
        parts.append(piece)
    return "; ".join(parts)

def _extract_jsonld_body(html: str):
    """Pull the full article body from JSON-LD (`NewsArticle.articleBody` or
    `@graph[]`). Many Cxense-metered sites (WSJ included) embed the FULL text in
    JSON-LD for SEO even when the rendered DOM is gated/blurred. Returns
    (title, content) or (None, None)."""
    if not html:
        return None, None
    try:
        soup = BeautifulSoup(html, "lxml")
    except Exception:
        return None, None
    best = None
    title = ""
    for ld in soup.find_all("script", {"type": "application/ld+json"}):
        try:
            data = json.loads(ld.string or "")
        except Exception:
            continue
        nodes = data if isinstance(data, list) else [data]
        # flatten @graph
        flat = []
        for n in nodes:
            if isinstance(n, dict) and isinstance(n.get("@graph"), list):
                flat.extend(n["@graph"])
            if isinstance(n, dict):
                flat.append(n)
        for n in flat:
            if not isinstance(n, dict):
                continue
            body = n.get("articleBody") or n.get("articleBodyPlainText") or ""
            # some use itemListElement/articleBody or <p> array
            if isinstance(body, list):
                body = "\n".join(str(x) for x in body if x)
            body = (body or "").strip()
            if len(body) < 300:
                continue
            if best is None or len(body) > len(best):
                best = body
                t = n.get("headline") or n.get("name") or ""
                title = t if isinstance(t, str) else ""
    return (title or None, best) if best else (None, None)


# --- Substack session cookie (for paywalled only_paid content) ---
# Drop a valid `substack.sid` (from a PAID subscriber account) into this file,
# one line: `substack.sid=<value>`. A FREE account does NOT unlock only_paid
# posts (verified Aug 2026) — only a paid subscription to the target publication.
SUBSTACK_COOKIE_FILE = Path(__file__).parent / "substack_cookie.txt"

def _substack_cookie():
    """Return the Substack cookie header string, or None if not configured."""
    try:
        line = SUBSTACK_COOKIE_FILE.read_text().strip()
        if line:
            return line
    except Exception:
        pass
    # env override
    env_cookie = os.environ.get("SUBSTACK_COOKIE", "")
    return env_cookie or None

app = FastAPI(title="Universal Reader", docs_url=None, redoc_url=None)

# Compress JSON/HTML responses (~70-80% payload cut on article bodies).
from fastapi.middleware.gzip import GZipMiddleware
app.add_middleware(GZipMiddleware, minimum_size=1024)

# Serve self-hosted fonts (and any other static assets) from ./static/
from fastapi.staticfiles import StaticFiles
_static_dir = Path(__file__).parent / "static"
if _static_dir.exists():
    app.mount("/static", StaticFiles(directory=str(_static_dir)), name="static")

def _db():
    conn = sqlite3.connect(DB_PATH, timeout=10)  # busy_timeout 10s (concurrent writers)
    conn.execute("PRAGMA journal_mode=WAL")
    conn.execute("PRAGMA synchronous=NORMAL")
    return conn

def _db_init():
    """One-time schema setup at import/startup — not on every DB touch."""
    conn = _db()
    conn.execute("""CREATE TABLE IF NOT EXISTS cache (
        url TEXT PRIMARY KEY, title TEXT, content TEXT, source TEXT,
        html TEXT, ts INTEGER)""")
    # migration: add html column if upgrading an older cache table
    cols = [r[1] for r in conn.execute("PRAGMA table_info(cache)").fetchall()]
    if "html" not in cols:
        conn.execute("ALTER TABLE cache ADD COLUMN html TEXT")
        conn.commit()
    # library (durable, user-saved) + history (append-only read log)
    conn.execute("""CREATE TABLE IF NOT EXISTS articles (
        url TEXT PRIMARY KEY, title TEXT, content TEXT, source TEXT,
        html TEXT, author TEXT, date TEXT, reading_time_min INTEGER,
        ts INTEGER)""")
    conn.execute("""CREATE TABLE IF NOT EXISTS history (
        url TEXT PRIMARY KEY, title TEXT, source TEXT, ts INTEGER)""")
    # per-user settings: profile key → JSON blob of preferences (incl. the
    # user's own AI API key, stored locally in the DB, never in code/env).
    conn.execute("""CREATE TABLE IF NOT EXISTS settings (
        profile TEXT PRIMARY KEY, data TEXT, updated INTEGER)""")
    # TTS audio cache: url → mp3 bytes (avoid re-synthesizing the same article).
    conn.execute("""CREATE TABLE IF NOT EXISTS tts_cache (
        url TEXT PRIMARY KEY, audio BLOB, voice TEXT, ts INTEGER)""")
    conn.execute("CREATE INDEX IF NOT EXISTS idx_history_ts ON history(ts DESC)")
    # Full-text search over saved articles (BM25 ≈ TF-IDF quality, sub-linear).
    # External-content table: text lives in `articles`, FTS holds the index.
    conn.execute("""CREATE VIRTUAL TABLE IF NOT EXISTS articles_fts USING fts5(
        title, content, content='articles', content_rowid='rowid')""")
    # triggers keep the index in sync on any articles write
    conn.execute("""CREATE TRIGGER IF NOT EXISTS articles_fts_ins AFTER INSERT ON articles BEGIN
        INSERT INTO articles_fts(rowid, title, content) VALUES (new.rowid, new.title, new.content);
        END""")
    conn.execute("""CREATE TRIGGER IF NOT EXISTS articles_fts_del AFTER DELETE ON articles BEGIN
        INSERT INTO articles_fts(articles_fts, rowid, title, content)
        VALUES ('delete', old.rowid, old.title, old.content);
        END""")
    conn.execute("""CREATE TRIGGER IF NOT EXISTS articles_fts_upd AFTER UPDATE ON articles BEGIN
        INSERT INTO articles_fts(articles_fts, rowid, title, content)
        VALUES ('delete', old.rowid, old.title, old.content);
        INSERT INTO articles_fts(rowid, title, content) VALUES (new.rowid, new.title, new.content);
        END""")
    # backfill if the index is behind (e.g. pre-FTS saves); idempotent rebuild
    n_idx = conn.execute("SELECT count(*) FROM articles_fts").fetchone()[0]
    n_art = conn.execute("SELECT count(*) FROM articles").fetchone()[0]
    _needs_rebuild = n_idx != n_art
    if not _needs_rebuild:
        try:
            conn.execute("INSERT INTO articles_fts(articles_fts) VALUES('integrity-check')")
        except Exception:
            log.warning("articles_fts index inconsistent — rebuilding")
            _needs_rebuild = True
    if _needs_rebuild:
        log.info("FTS backfill: %d indexed vs %d articles — rebuilding", n_idx, n_art)
        conn.execute("INSERT INTO articles_fts(articles_fts) VALUES('rebuild')")
    conn.commit()
    conn.close()

_db_init()

_CACHE_MAX_ROWS = int(os.environ.get("NIXREADER_CACHE_MAX_ROWS", "500"))
_TTS_TTL = 30 * 24 * 3600          # audio cache entries expire after 30 days
_TTS_BUDGET_BYTES = 512 * 1024 * 1024  # 512 MB total budget for cached audio

def _db_evict():
    """Best-effort periodic eviction: expired cache rows, LRU cap, tts TTL+budget."""
    now = int(time.time())
    try:
        conn = _db()
        conn.execute("DELETE FROM cache WHERE ts < ?", (now - CACHE_TTL,))
        conn.execute("""DELETE FROM cache WHERE url NOT IN
                        (SELECT url FROM cache ORDER BY ts DESC LIMIT ?)""",
                     (_CACHE_MAX_ROWS,))
        conn.execute("DELETE FROM tts_cache WHERE ts < ?", (now - _TTS_TTL,))
        total = conn.execute(
            "SELECT COALESCE(SUM(LENGTH(audio)),0) FROM tts_cache").fetchone()[0] or 0
        if total > _TTS_BUDGET_BYTES:
            # evict oldest until under budget
            for (url,) in conn.execute(
                    "SELECT url FROM tts_cache ORDER BY ts ASC"):
                conn.execute("DELETE FROM tts_cache WHERE url=?", (url,))
                total -= 1
                if total <= _TTS_BUDGET_BYTES:
                    break
            conn.execute("VACUUM")
        conn.commit()
        conn.close()
    except Exception as e:
        log.warning("cache eviction failed: %s", e)

_last_evict = [0.0]

def _evict_maybe():
    """Run eviction at most once an hour."""
    now = time.time()
    if now - _last_evict[0] > 3600:
        _last_evict[0] = now
        threading.Thread(target=_db_evict, daemon=True).start()

_DEFAULT_SETTINGS = {
    "llm": {"api_key": "", "base_url": "", "model": "", "temperature": 0.2},
    "reading": {"font_size": "2", "line_height": 1.7, "measure_chars": 72, "focus_on_open": False},
    "appearance": {"theme": "dark", "reduced_motion": False},
    "privacy": {"default_anon": False, "history_enabled": True},
}

def _settings_get(profile: str = "default") -> dict:
    """Return the merged settings for a profile (defaults + stored overrides)."""
    import copy as _c
    merged = _c.deepcopy(_DEFAULT_SETTINGS)
    conn = _db()
    row = conn.execute("SELECT data FROM settings WHERE profile=?",
                       (profile,)).fetchone()
    conn.close()
    if row:
        try:
            stored = json.loads(row[0])
            # deep-merge stored over defaults
            for k, v in stored.items():
                if isinstance(v, dict) and isinstance(merged.get(k), dict):
                    merged[k].update(v)
                else:
                    merged[k] = v
        except Exception:
            pass
    return merged

def _settings_set(data: dict, profile: str = "default") -> dict:
    """Persist settings for a profile (partial update, merged over defaults)."""
    merged = _settings_get(profile)
    for k, v in (data or {}).items():
        if isinstance(v, dict) and isinstance(merged.get(k), dict):
            merged[k].update(v)
        else:
            merged[k] = v
    conn = _db()
    conn.execute("INSERT OR REPLACE INTO settings VALUES (?,?,?)",
                 (profile, json.dumps(merged), int(time.time())))
    conn.commit(); conn.close()
    return merged

@app.get("/settings")
def settings_get(authorization: Optional[str] = Header(None)):
    _require_auth(authorization)
    s = _settings_get()
    # never echo a stored key back to the client unless explicitly requested —
    # return only a masked presence flag for security.
    s["llm"] = {**s.get("llm", {}), "api_key": "set" if s.get("llm", {}).get("api_key") else ""}
    return JSONResponse(s)

@app.post("/settings")
async def settings_save(request: Request, authorization: Optional[str] = Header(None)):
    _require_auth(authorization)
    try:
        body = await request.json()
    except Exception:
        return JSONResponse({"error": "invalid JSON"}, status_code=400)
    # allow clearing the key with "" but reject trivially invalid values
    llm = body.get("llm") or {}
    if "api_key" in llm and llm["api_key"] not in ("", "set"):
        k = llm["api_key"].strip()
        if k and not re.match(r"^[A-Za-z0-9._-]{10,}$", k):
            return JSONResponse({"error": "invalid API key format"}, status_code=400)
        # encrypt at rest before persisting
        body["llm"]["api_key"] = _encrypt_secret(k)
    saved = _settings_set(body)
    saved["llm"] = {**saved.get("llm", {}), "api_key": "set" if saved.get("llm", {}).get("api_key") else ""}
    return JSONResponse({"ok": True, "settings": saved})

def _cache_get(url):
    conn = _db()
    row = conn.execute("SELECT title, content, source, html, ts FROM cache WHERE url=?",
                       (url,)).fetchone()
    conn.close()
    if row and (time.time() - row[4] < CACHE_TTL):
        return {"title": row[0], "content": row[1], "source": row[2],
                "html": row[3], "cached": True}
    return None

def _cache_put(url, title, content, source, html=""):
    # never cache bot-challenge interstitials as article content
    if content and _is_bot_challenge_text(content):
        log.info("skip caching bot-challenge text for %s", url)
        return
    conn = _db()
    conn.execute("INSERT OR REPLACE INTO cache VALUES (?,?,?,?,?,?)",
                 (url, title, content, source, html, int(time.time())))
    conn.commit(); conn.close()
    _evict_maybe()

def _history_log(url, title, source):
    """Append a read to the history (upsert; latest read wins)."""
    try:
        conn = _db()
        conn.execute("INSERT OR REPLACE INTO history VALUES (?,?,?,?)",
                     (url, title or "", source or "", int(time.time())))
        conn.commit(); conn.close()
    except Exception as e:
        log.warning("history log failed: %s", e)

def _article_save(res):
    """Persist a full article into the durable library (never TTL-expired)."""
    conn = _db()
    conn.execute("""INSERT OR REPLACE INTO articles
        (url,title,content,source,html,author,date,reading_time_min,ts)
        VALUES (?,?,?,?,?,?,?,?,?)""",
        (res.get("url",""), res.get("title",""), res.get("content",""),
         res.get("source",""), res.get("html",""), res.get("author",""),
         res.get("date",""), res.get("reading_time_min"), int(time.time())))
    conn.commit(); conn.close()

def _article_list():
    conn = _db()
    rows = conn.execute("""SELECT url,title,source,author,date,reading_time_min,ts
        FROM articles ORDER BY ts DESC""").fetchall()
    conn.close()
    return [{"url": r[0], "title": r[1], "source": r[2], "author": r[3],
             "date": r[4], "reading_time_min": r[5], "ts": r[6]} for r in rows]

def _article_get(url):
    conn = _db()
    row = conn.execute("""SELECT title,content,source,html,author,date,reading_time_min
        FROM articles WHERE url=?""", (url,)).fetchone()
    conn.close()
    if row:
        return {"title": row[0], "content": row[1], "source": row[2], "html": row[3],
                "author": row[4], "date": row[5], "reading_time_min": row[6],
                "url": url, "saved": True}
    return None

def _article_delete(url):
    conn = _db()
    conn.execute("DELETE FROM articles WHERE url=?", (url,))
    conn.commit(); conn.close()

def _history_list():
    conn = _db()
    rows = conn.execute("SELECT url,title,source,ts FROM history ORDER BY ts DESC LIMIT 100").fetchall()
    conn.close()
    return [{"url": r[0], "title": r[1], "source": r[2], "ts": r[3]} for r in rows]

# --- SSRF protection: resolve-then-check the target host ---
def _validate_public_url(url):
    """Reject non-http(s) schemes and private/link-local/loopback/reserved
    destinations. Resolves the hostname first (DNS rebinding safe-ish) and checks
    every resolved IP against the private ranges. Returns None on ok, else an
    error string."""
    if url.startswith("file:") or not url.lower().startswith(("http://", "https://")):
        return "unsupported scheme"
    parsed = urllib.parse.urlparse(url)
    host = parsed.hostname
    if not host:
        return "missing hostname"
    try:
        infos = socket.getaddrinfo(host, None)
    except Exception as e:
        return f"cannot resolve host: {e}"
    for info in infos:
        ip = info[4][0]
        addr = ipaddress.ip_address(ip)
        if (addr.is_private or addr.is_loopback or addr.is_link_local or
                addr.is_reserved or addr.is_multicast or addr.is_unspecified):
            return f"blocked destination IP: {ip}"
    return None

# Max redirect hops we re-validate manually before giving up.
_MAX_REDIRECTS = 5

def _get(url, ua=GOOGLEBOT_UA, referer=None, headers=None, anon=False, timeout=None, stream_id=None):
    """Fetch with SSRF-safe redirect handling: every hop is re-validated before
    following, so a public URL can't 302 us into loopback/private space.
    One client/session is reused across all hops of a call (keep-alive + a
    single Tor circuit per anon call instead of one per hop)."""
    t = timeout or TIMEOUT
    h = {"User-Agent": ua, "Accept": "text/html,application/xhtml+xml,*/*;q=0.8",
         "Accept-Language": "en-US,en;q=0.9"}
    if referer: h["Referer"] = referer
    if headers: h.update(headers)

    def _check(u):
        err = _validate_public_url(u)
        if err:
            raise ValueError(f"SSRF blocked redirect: {err} ({u})")

    import uuid
    sid = stream_id or _CURRENT_STREAM.get() or ("req-" + uuid.uuid4().hex[:12])
    if anon:
        # browser-grade TLS (JA3) over Tor via curl_cffi.
        # stream_id isolates the circuit (unique SOCKS creds → IsolateSOCKSAuth).
        socks = _tor_socks_isolated(sid)
        from curl_cffi import requests as cffi
        _anon_s = cffi.Session(impersonate="chrome136")
    else:
        socks = None
        _anon_s = None
        # Non-anon: trust_env=False so this direct fetch is NOT hijacked by any
        # session proxy env vars (e.g. the Tor drop-in setting HTTPS_PROXY), which
        # would otherwise route it through SOCKS and fail with 'socksio not installed'.
        # verify=True (default) — no TLS bypass.
    _direct_c = httpx.Client(follow_redirects=False, timeout=t, headers=h,
                             trust_env=False) if not anon else None
    try:
        current = url
        for hop in range(_MAX_REDIRECTS + 1):
            _check(current)
            if anon:
                r = _anon_s.get(current, headers=h,
                                proxies={"http": TOR_HTTP_BRIDGE, "https": socks},
                                timeout=t, allow_redirects=False)
            else:
                r = _direct_c.get(current)
            if r.status_code in (301, 302, 303, 307, 308) and hop < _MAX_REDIRECTS:
                loc = r.headers.get("location")
                if loc:
                    current = urllib.parse.urljoin(current, loc)
                    continue
            if not anon:
                r.raise_for_status()
            return _Resp(r.status_code, r.text, dict(r.headers))
    finally:
        if _anon_s is not None:
            try:
                _anon_s.close()
            except Exception:
                pass
        if _direct_c is not None:
            _direct_c.close()
    raise ValueError(f"too many redirects fetching {url}")

class _Resp:
    __slots__ = ("status_code", "text", "headers")
    def __init__(self, status_code, text, headers=None):
        self.status_code = status_code
        self.text = text
        self.headers = headers or {}
    def json(self):
        import json as _j
        return _j.loads(self.text)
    def raise_for_status(self):
        if self.status_code >= 400:
            import httpx as _h
            raise _h.HTTPStatusError(f"{self.status_code}", request=None,
                                     response=None)

# ---------------- HTML capture + sanitization ----------------

# Tags/attrs we keep when rendering "just the way it is". Scripts, event
# handlers, forms, styles are stripped — everything else (images, links,
# headings, quotes, code, tables, embeds) is preserved structurally.
ALLOWED_TAGS = {
    "p","div","span","br","hr",
    "h1","h2","h3","h4","h5","h6",
    "a","img","figure","figcaption","picture","source",
    "ul","ol","li","dl","dt","dd",
    "blockquote","pre","code","em","strong","b","i","u","s","sub","sup","mark",
    "table","thead","tbody","tfoot","tr","th","td","caption",
    "iframe","video","audio","kbd","small","cite","q","abbr",
}
ALLOWED_ATTRS = {
    "*": ["id","class","title","dir","lang"],
    "a": ["href","name","target","rel"],
    "img": ["src","srcset","alt","width","height","loading","sizes"],
    "source": ["src","srcset","type","media"],
    "iframe": ["src","width","height","allowfullscreen","frameborder","loading","allow","title"],
    "video": ["src","poster","controls","width","height","preload"],
    "audio": ["src","controls","preload"],
    "td": ["colspan","rowspan","align"],
    "th": ["colspan","rowspan","align","scope"],
    "ol": ["start","type"],
}
# Embeds we allow through <iframe> (blocking everything else kills XSS via iframe).
EMBED_HOSTS = ("youtube.com","youtu.be","youtube-nocookie.com","vimeo.com",
               "player.vimeo.com","twitter.com","x.com","spotify.com","soundcloud.com",
               "w.soundcloud.com","giphy.com","open.spotify.com")

def _rewrite_urls(soup, base_url):
    """Rewrite relative src/href/srcset/poster to absolute against base_url."""
    parsed = urllib.parse.urlparse(base_url)
    origin = f"{parsed.scheme}://{parsed.netloc}"
    def abs_url(u):
        if not u:
            return u
        u = u.strip()
        if u.startswith(("data:", "mailto:", "tel:", "#", "javascript:")):
            return u
        return urllib.parse.urljoin(origin, u)
    for tag, attrs in (("img","src"),("img","data-src"),("source","src"),
                       ("source","srcset"),("video","poster"),("audio","src"),
                       ("a","href")):
        for el in soup.find_all(tag):
            if el.has_attr(attrs):
                el[attrs] = abs_url(el.get(attrs))
    for el in soup.find_all("img"):
        if el.has_attr("srcset"):
            el["srcset"] = ",".join(
                abs_url(p.strip().split(" ")[0]) + (" " + " ".join(p.strip().split(" ")[1:]) if " " in p.strip() else "")
                for p in el["srcset"].split(",")
            )
    return soup

def _strip_iframes(soup):
    """Drop <iframe> whose src host isn't in the embed allowlist (exact host or
    subdomain boundary — no substring matching, which is bypassable)."""
    for el in soup.find_all("iframe"):
        src = el.get("src", "")
        host = urllib.parse.urlparse(src).netloc.lower() if src else ""
        # strip port + leading www for comparison
        host = host.split(":")[0].removeprefix("www.")
        if not any(host == h or host.endswith("." + h) for h in EMBED_HOSTS):
            el.decompose()

def _recover_fullres(soup):
    """Rewrite Substack substackcdn.com /image/fetch/ URLs to the full-resolution
    original. The signature token ($s_!...!) and transform params (w_1456,c_limit,
    f_auto,etc.) are cosmetic and unenforced — dropping them returns the original
    resolution. Also rewrites to the direct S3 URL when present (public-read).
    Returns the soup (mutated in place)."""
    def rewrite_url(val):
        if not val or "substackcdn.com/image/fetch/" not in val:
            return val
        idx = val.find("https%3A")
        if idx > 0:
            return urllib.parse.unquote(val[idx:])
        parts = val.split("/", 6)
        if len(parts) >= 7:
            return urllib.parse.unquote(parts[6])
        return val

    # <img> src + srcset, <source> src/srcset, and <a> href (image links)
    for el in soup.find_all(["img", "source"]):
        for attr in ("src", "srcset"):
            val = el.get(attr)
            if val:
                # srcset is a comma list of "url descriptor" pairs
                if attr == "srcset":
                    new_parts = []
                    for part in val.split(","):
                        bits = part.strip().split(" ")
                        url = bits[0]
                        desc = " ".join(bits[1:])
                        new_parts.append(rewrite_url(url) + ((" " + desc) if desc else ""))
                    el[attr] = ",".join(new_parts)
                else:
                    el[attr] = rewrite_url(val)
    for el in soup.find_all("a"):
        val = el.get("href")
        if val and "substackcdn.com/image/fetch/" in val:
            el["href"] = rewrite_url(val)
    return soup

def _proxy_images(soup, anon):
    """Rewrite image src/srcset/poster to the local /img proxy so the reader's
    real IP never touches the publisher CDN (critical for anonymous mode)."""
    anon_flag = "&anon=true" if anon else ""
    def proxify(val):
        if not val or not val.startswith(("http://", "https://")):
            return val
        return "/img?url=" + urllib.parse.quote(val, safe="") + anon_flag
    for el in soup.find_all(["img", "source", "video"]):
        for attr in ("src", "poster"):
            val = el.get(attr)
            if val:
                el[attr] = proxify(val)
        val = el.get("srcset")
        if val:
            new_parts = []
            for part in val.split(","):
                bits = part.strip().split(" ")
                url = bits[0]
                desc = " ".join(bits[1:])
                new_parts.append(proxify(url) + ((" " + desc) if desc else ""))
            el["srcset"] = ",".join(new_parts)
    return soup

def _strip_bad_srcset(soup):
    """Drop non-http(s) tokens from srcset (bleach does not filter srcset)."""
    for el in soup.find_all(["img", "source"]):
        val = el.get("srcset")
        if not val:
            continue
        kept = []
        for part in val.split(","):
            bits = part.strip().split(" ")
            url = bits[0]
            desc = " ".join(bits[1:])
            if url.startswith(("http://", "https://", "/img?")):
                kept.append(url + ((" " + desc) if desc else ""))
        if kept:
            el["srcset"] = ",".join(kept)
        else:
            el.attrs.pop("srcset", None)
    return soup

def sanitize_html(html, base_url=None, anon=False):
    """Sanitize captured article HTML: strip scripts/events, rewrite relative
    URLs, drop non-embeddable iframes, recover full-resolution images, proxy
    images through /img (never leak reader IP). Returns clean HTML."""
    if not html:
        return ""
    # Pre-strip script/style elements AND their inner text (bleach strips the
    # tags but would otherwise leave the raw JS/CSS as visible text).
    soup_pre = BeautifulSoup(html, "lxml")
    for el in soup_pre(["script", "style", "noscript", "template"]):
        el.decompose()
    html = str(soup_pre)
    # bleach: remove on* handlers + anything not in the allowlist
    clean = bleach.clean(
        html,
        tags=ALLOWED_TAGS,
        attributes=ALLOWED_ATTRS,
        strip=True,
        protocols=["http","https","mailto"],
    )
    soup = BeautifulSoup(clean, "lxml")
    _strip_iframes(soup)
    _recover_fullres(soup)
    if base_url:
        _rewrite_urls(soup, base_url)
    _proxy_images(soup, anon)
    _strip_bad_srcset(soup)
    # return body inner HTML (no <html>/<body> wrapper) so it can be dropped
    # straight into a container via innerHTML
    body = soup.find("body")
    node = body if body else soup
    return "".join(str(c) for c in node.contents)

def markdown_to_html(md):
    """Convert reader markdown (Jina/Medium) to clean HTML."""
    if not md:
        return ""
    return _md.markdown(md, extensions=["fenced_code", "tables"])

def _extract_html(html_src):
    """trafilatura HTML output with images/links/tables/formatting preserved."""
    return trafilatura.extract(
        html_src,
        include_comments=False,
        include_tables=True,
        include_images=True,
        include_links=True,
        include_formatting=True,
        output_format="html",
    ) or ""

# ---------------- Platform extractors ----------------

# Per-host platform verdict cache (24h TTL) so the expensive sniff fetch for
# unknown domains happens once per host, not once per request.
_platform_cache = {}  # host -> (platform, ts)
_PLATFORM_CACHE_TTL = 24 * 3600

def _platform(url):
    """Classify a URL's platform. Well-known netlocs short-circuit without
    network I/O. Ambiguous (custom-domain) hosts get ONE probing fetch whose
    body is cached with the verdict for 24h and — when the verdict is
    'generic' — returned to the caller so extract_generic can reuse it
    instead of fetching the page a second time.
    Returns (platform, probe_html_or_None)."""
    host = urllib.parse.urlparse(url).netloc.lower()
    p = host.replace("www.", "")
    if "substack.com" in p or host.endswith(".substack.com"):
        return "substack", None
    if "medium.com" in p or p.endswith(".medium.com"):
        return "medium", None
    if "beehiiv.com" in p or host.endswith(".beehiiv.com"):
        return "beehiiv", None
    if "wordpress.com" in p:
        return "wordpress", None
    now = time.time()
    cached = _platform_cache.get(host)
    if cached and now - cached[1] < _PLATFORM_CACHE_TTL:
        return cached[0], None
    try:
        r = _get(url, ua=BROWSER_UA)
        h = (r.text or "")[:200000]
        low = h.lower()
        if "beehiiv" in low or "_nuxt" in low:
            plat = "beehiiv"
        # Ghost: meta generator OR /rss/ returns <generator>Ghost
        elif 'name="generator" content="ghost' in low or "ghost" in low and "/ghost/api/" in h:
            plat = "ghost"
        # WordPress: meta generator OR wp-content/wp-includes
        elif 'name="generator" content="wordpress' in low or "wp-content/" in h or "wp-includes/" in h:
            plat = "wordpress"
        else:
            plat = "generic"
        _platform_cache[host] = (plat, now)
        # Only reuse the probe body for plain generic pages; platform pages
        # have their own (cheaper/fresher) extractors, and huge bodies are not
        # worth keeping around twice.
        probe = (r.text if plat == "generic" and r.text and len(r.text) <= 1_000_000 else None)
        return plat, probe
    except Exception:
        return "generic", None

def extract_substack(url, anon=False):
    """Substack: /api/v1/posts/{slug}. Sends a paid-subscriber cookie when
    configured (substack_cookie.txt / SUBSTACK_COOKIE env) to unlock full
    only_paid content. Falls back to the free preview when no cookie present."""
    m = re.search(r"/p/([^/?]+)", url)
    pub = urllib.parse.urlparse(url).netloc
    if not m:
        return {"error": "not a /p/ Substack post URL"}
    slug = m.group(1)
    api = f"https://{pub}/api/v1/posts/{slug}"
    cookie = _substack_cookie()
    headers = {}
    if cookie and not anon:  # don't send the cookie over the anon/Tor path
        headers["Cookie"] = cookie
    try:
        r = _get(api, anon=anon, headers=headers)
        d = r.json()
    except Exception as e:
        return {"error": f"substack api: {e}"}
    body_html = d.get("body_html") or ""
    body = d.get("body_text") or trafilatura.extract(body_html) or ""
    html = sanitize_html(body_html, base_url=url, anon=anon)
    # signal whether the response was truncated (paywall) vs full
    wordcount = d.get("wordcount") or 0
    served_words = len(body.split()) if body else 0
    gated = bool(d.get("audience") != "everyone" and wordcount and served_words < wordcount * 0.9)
    return {"title": d.get("title", ""), "content": body, "source": "substack-api",
            "html": html, "gated": gated, "wordcount": wordcount,
            "served_words": served_words}

# --- Tallow reader daemon (warm BrowserPool + stealth extraction) ---
READER_DATA_DIR = Path(os.environ.get("XDG_DATA_HOME",
                                      Path.home() / ".local" / "share")) / "tallow" / "reader"
READER_TIMEOUT = 150  # matches daemon extraction budget; a warm pool is ~8-10s

_daemon_health = {"ok": None, "ts": 0.0}
_DAEMON_HEALTH_TTL = 5.0

def _tallow_reader_healthy() -> bool:
    """Quick cached health probe of the tallow-reader daemon (GET /health,
    unauthenticated per the daemon contract). Cached 5s so the hot path pays
    ~1ms localhost probe at most once per few attempts; a down daemon is
    detected fast instead of hanging on the full extraction timeout."""
    now = time.time()
    if now - _daemon_health["ts"] < _DAEMON_HEALTH_TTL:
        return _daemon_health["ok"] is True
    port_f = READER_DATA_DIR / "port"
    tok_f = READER_DATA_DIR / "token"
    ok = False
    if port_f.exists() and tok_f.exists():
        port = port_f.read_text().strip()
        if port:
            try:
                r = httpx.get(f"http://127.0.0.1:{port}/health",
                              timeout=2, trust_env=False)
                ok = r.status_code == 200
            except Exception:
                ok = False
    _daemon_health["ok"] = ok
    _daemon_health["ts"] = now
    return ok

def _tallow_reader(url, anon=False, budget=None):
    """POST /extract to the protected tallow-reader daemon (bearer token).

    Discovers port+token from ~/.local/share/tallow/reader/{port,token} (the
    same discovery pattern tallow-daemon uses). Returns a dict on success or
    None if the daemon isn't running / the token is missing. `budget` (seconds)
    caps the request timeout so a caller's overall extraction deadline is held.
    """
    port_f = READER_DATA_DIR / "port"
    tok_f = READER_DATA_DIR / "token"
    if not port_f.exists() or not tok_f.exists():
        log.warning("tallow-reader daemon not configured (missing port/token at %s)",
                    READER_DATA_DIR)
        return {"error": "stealth backend unavailable (tallow-reader not configured)",
                "error_kind": "daemon_down"}
    if not _tallow_reader_healthy():
        log.warning("tallow-reader daemon health check failed — treating as down")
        return {"error": "stealth backend unavailable (tallow-reader daemon down)",
                "error_kind": "daemon_down"}
    port = port_f.read_text().strip()
    token = tok_f.read_text().strip()
    if not port or not token:
        return {"error": "stealth backend unavailable (empty port/token)",
                "error_kind": "daemon_down"}
    try:
        # trust_env=False: the daemon is on loopback and must be reached
        # directly, never routed through the session's Tor/proxy env vars.
        r = httpx.post(
            f"http://127.0.0.1:{port}/extract",
            json={"url": url, "anon": anon},
            headers={"Authorization": f"Bearer {token}"},
            timeout=min(budget, READER_TIMEOUT) if budget else READER_TIMEOUT,
            trust_env=False,
        )
        if r.status_code == 401:
            log.warning("tallow-reader rejected token (401) — re-run daemon to rotate")
            return {"error": "stealth backend auth rejected (token rotated?)",
                    "error_kind": "daemon_auth"}
        # The daemon returns 422 whenever extraction errored (e.g. DataDome
        # unsolved), but the body STILL carries the harvested `cookies` dict —
        # don't raise and discard them. Parse the body regardless of status.
        try:
            d = r.json()
        except Exception as e:
            log.warning("tallow-reader non-JSON response (%s): %s", r.status_code, e)
            return {"error": "stealth backend returned non-JSON response",
                    "error_kind": "daemon_error"}
        # Harvest cookies the browser obtained (e.g. DataDome `ct`) even if the
        # page didn't yield readable content — the caller may replay them.
        cookies = d.get("cookies") or {}
        dd_cookie = cookies.get("datadome") if isinstance(cookies, dict) else None
        if d.get("error"):
            log.warning("tallow-reader extract error: %s", d["error"])
            out = {"_cookies": cookies} if cookies else None
            if out is not None and dd_cookie:
                out["_datadome_cookie"] = dd_cookie
            return out
        if not d.get("content") or d.get("length", 0) < 80:
            log.warning("tallow-reader returned too-short content for %s", url)
            out = {"_cookies": cookies} if cookies else None
            if out is not None and dd_cookie:
                out["_datadome_cookie"] = dd_cookie
            return out
        # A browser that fails a bot-check (DataDome/PX) may return the CHALLENGE
        # text as "content" (it can be >80 chars). Filter it out so a failed
        # resolution never masquerades as a successful extraction.
        if _is_bot_challenge_text(d.get("content", "")):
            log.warning("tallow-reader returned bot-challenge text, not article, for %s", url)
            out = {"_cookies": cookies} if cookies else None
            if out is not None and dd_cookie:
                out["_datadome_cookie"] = dd_cookie
            return out
        out = {
            "title": d.get("title", ""),
            "content": d["content"],
            "source": "tallow-reader",
            "member": bool(d.get("member")),
            "exit_ip": d.get("exit_ip"),
        }
        if cookies:
            out["_cookies"] = cookies
        if dd_cookie:
            out["_datadome_cookie"] = dd_cookie
        return out
    except httpx.TimeoutException as e:
        log.warning("tallow-reader call timed out: %s", e)
        return {"error": "stealth backend timed out", "error_kind": "daemon_timeout"}
    except httpx.ConnectError as e:
        log.warning("tallow-reader daemon unreachable: %s", e)
        return {"error": "stealth backend unreachable (tallow-reader daemon down)",
                "error_kind": "daemon_down"}
    except Exception as e:
        log.warning("tallow-reader call failed: %s", e)
        return {"error": "stealth backend error", "error_kind": "daemon_error"}

def extract_via_stealth(url, anon=False, budget=None):
    """Browser extraction via the Tallow reader daemon (warm BrowserPool).

    Replaces the previous one-shot `stealth_reader` subprocess + separate
    Camoufox/Tor helper: both collapse into a single authenticated /extract
    call against tallow-reader, which handles stealth, pooling, and Tor egress
    internally. `budget` (seconds) caps the daemon call timeout. Returns a dict
    or None.
    """
    return _tallow_reader(url, anon=anon, budget=budget)

def _get_jina(url, anon=False):
    """Fetch r.jina.ai with browser-grade TLS (curl_cffi impersonation) over optional Tor.
    Jina rejects plain httpx/requests TLS fingerprints (403), but accepts impersonated ones."""
    from curl_cffi import requests as cffi
    proxied = "https://r.jina.ai/" + url
    kwargs = {"impersonate": "chrome136", "timeout": TIMEOUT, "allow_redirects": True,
              "headers": {"User-Agent": BROWSER_UA}}
    if anon:
        kwargs["proxies"] = {"http": TOR_HTTP_BRIDGE, "https": TOR_SOCKS}
    with cffi.Session() as s:
        r = s.get(proxied, **kwargs)
        return _Resp(r.status_code, r.text)

def _is_challenge(text):
    """Detect a Cloudflare/'Just a moment'/bot challenge body."""
    t = (text or "")[:2000].lower()
    return ("just a moment" in t or "enable javascript" in t or
            "cf-browser-verification" in t or "challenge-platform" in t or
            "checking your browser" in t)

def _split_jina_markdown(txt):
    """Return the raw markdown body from a Jina reader response (before any
    text cleanup), so it can be converted to HTML faithfully."""
    if "Markdown Content:" in txt:
        return txt.split("Markdown Content:", 1)[1].strip()
    if "URL Source:" in txt:
        return txt.split("URL Source:", 1)[1].strip()
    return txt

def _clean_markdown(txt):
    """Extract and clean the article text from a Jina reader response (markdown or HTML)."""
    md = txt
    if "Markdown Content:" in txt:
        md = txt.split("Markdown Content:", 1)[1]
    elif "URL Source:" in txt:
        md = txt.split("URL Source:", 1)[1]
    # strip HTML if present (Jina occasionally returns the raw page HTML)
    if "<" in md and re.search(r"<\s*(p|div|article|h[1-6])\b", md):
        import html as _html
        md = re.sub(r"<script[\s\S]*?</script>", "", md, flags=re.I)
        md = re.sub(r"<style[\s\S]*?</style>", "", md, flags=re.I)
        md = re.sub(r"<[^>]+>", " ", md)
        md = _html.unescape(md)
    # strip markdown image/link syntax to get clean text
    md = re.sub(r"!\[[^\]]*\]\([^)]*\)", "", md)          # images
    md = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", md)       # links -> text
    md = re.sub(r"[*_`#>]", "", md)                         # markup chars
    md = re.sub(r"[ \t]+", " ", md)
    md = re.sub(r"\n{3,}", "\n\n", md).strip()
    return md

def extract_medium(url, anon=False):
    """Medium: Jina reader proxy (full content, clean markdown), then fallbacks."""
    # Primary: Jina reader proxy — renders full member-only content as clean markdown.
    for attempt in range(2):
        try:
            r = _get_jina(url, anon=anon)
            txt = r.text
            if _is_challenge(txt):
                log.warning("jina challenge page (attempt %s), retrying", attempt + 1)
                time.sleep(2)
                continue
            raw_md = _split_jina_markdown(txt)
            md = _clean_markdown(txt)
            if len(md) > 200:
                title = ""
                tm = re.search(r"^Title:\s*(.+)$", txt, re.M)
                if tm: title = tm.group(1).strip()
                # P0 fix: sanitize the markdown->HTML output (raw Jina markdown can
                # contain unsanitized HTML that bleeds straight into innerHTML).
                html = sanitize_html(markdown_to_html(raw_md), base_url=url, anon=anon)
                return {"title": title, "content": md, "source": "medium-jina",
                        "html": html}
            log.warning("jina content too short (%d), falling through", len(md))
        except Exception as e:
            log.warning("jina failed: %s", e)
            break
    if not anon:
        # twitter referrer fallback (only meaningful from a non-Tor origin)
        try:
            r = _get(url, ua=BROWSER_UA, referer="https://t.co/x")
            content = trafilatura.extract(r.text) or ""
            if content:
                title = trafilatura.extract_metadata(r.text).title if trafilatura.extract_metadata(r.text) else ""
                html = _extract_html(r.text)
                return {"title": title, "content": content, "source": "medium-tw-ref",
                        "html": sanitize_html(html, base_url=url, anon=anon)}
        except Exception as e:
            log.warning("medium direct failed: %s", e)
    # browser — Tallow chromium (anon=False) or Camoufox/Tor (anon=True)
    sb = extract_via_stealth(url, anon=anon)
    if sb:
        return sb
    return {"error": "medium extraction failed"}

def extract_wordpress(url, anon=False):
    """WordPress (self-hosted + wp.com): the REST API (/wp-json/wp/v2/posts?slug=...)
    often leaks gated content because membership plugins forget to filter it.
    Falls back to RSS, then generic readability."""
    parsed = urllib.parse.urlparse(url)
    base = f"{parsed.scheme}://{parsed.netloc}"
    slug_match = re.search(r"/(?:p|post)/([^/?#]+)/?$", url)
    # also handle ?p=123 and /2026/08/17/slug/ permalinks
    if not slug_match:
        slug_match = re.search(r"/([^/?#]+)/?$", url)
    slug = slug_match.group(1) if slug_match else ""

    # 1) REST API by slug (leaks content.rendered even for gated posts)
    if slug:
        try:
            api = f"{base}/wp-json/wp/v2/posts"
            r = _get(f"{api}?slug={urllib.parse.quote(slug)}&_embed", anon=anon)
            posts = r.json()
            if posts:
                p = posts[0]
                body_html = p.get("content", {}).get("rendered", "")
                title = p.get("title", {}).get("rendered", "")
                # author from _embedded
                author = ""
                emb = p.get("_embedded", {})
                if emb.get("author"):
                    author = emb["author"][0].get("name", "")
                date = p.get("date", "")
                body = trafilatura.extract(body_html) or ""
                if not body:
                    body = BeautifulSoup(body_html, "lxml").get_text("\n")
                return {"title": title, "content": body, "source": "wordpress-api",
                        "html": sanitize_html(body_html, base_url=url, anon=anon),
                        "author": author, "date": date}
        except Exception as e:
            log.warning("wordpress REST failed: %s", e)

    # 2) RSS (often full <content:encoded> even for gated posts)
    try:
        r = _get(f"{base}/feed/", anon=anon)
        txt = r.text
        if "<rss" in txt.lower() or "<feed" in txt.lower():
            content = trafilatura.extract(txt) or ""
            title = ""
            tm = re.search(r"<title>([^<]+)</title>", txt)
            if tm: title = tm.group(1)
            # try to isolate the matching item
            if slug:
                items = re.findall(r"<item>(.*?)</item>", txt, re.S)
                for it in items:
                    link = re.search(r"<link>([^<]+)</link>", it)
                    if link and slug in link.group(1):
                        cenc = re.search(r"<content:encoded[^>]*>(.*?)</content:encoded>", it, re.S)
                        if cenc:
                            body_html = cenc.group(1)
                            body = trafilatura.extract(body_html) or BeautifulSoup(body_html, "lxml").get_text("\n")
                            return {"title": title, "content": body, "source": "wordpress-rss",
                                    "html": sanitize_html(body_html, base_url=url, anon=anon)}
            if content and len(content) > 60:
                return {"title": title, "content": content, "source": "wordpress-rss",
                        "html": sanitize_html(_extract_html(txt), base_url=url, anon=anon)}
    except Exception as e:
        log.warning("wordpress RSS failed: %s", e)

    # 3) generic readability
    return extract_generic(url, anon=anon)

def extract_ghost(url, anon=False):
    """Ghost: RSS is always accessible (full public content). Paid tiers are
    session-gated (no unauth leak) — fall back to RSS + content-API-key leak."""
    parsed = urllib.parse.urlparse(url)
    base = f"{parsed.scheme}://{parsed.netloc}"
    slug_match = re.search(r"/([^/?#]+)/?$", url)
    slug = slug_match.group(1) if slug_match else ""

    # 1) RSS (always served, even through Fastly)
    try:
        r = _get(f"{base}/rss/", anon=anon)
        txt = r.text
        if "<rss" in txt.lower() or "ghost" in txt.lower():
            if slug:
                items = re.findall(r"<item>(.*?)</item>", txt, re.S)
                for it in items:
                    link = re.search(r"<link>([^<]+)</link>", it)
                    if link and slug in link.group(1):
                        title = re.search(r"<title><!\[CDATA\[(.*?)\]\]>|<title>([^<]+)</title>", it, re.S)
                        title = (title.group(1) or title.group(2)) if title else ""
                        desc = re.search(r"<content:encoded[^>]*>(.*?)</content:encoded>", it, re.S) or \
                               re.search(r"<description>(.*?)</description>", it, re.S)
                        body_html = desc.group(1) if desc else ""
                        # author + date from RSS item (dc:creator, pubDate)
                        author = ""
                        am = re.search(r"<dc:creator>(?:<!\[CDATA\[)?(.*?)(?:\]\]>)?</dc:creator>", it, re.S)
                        if am: author = am.group(1).strip()
                        date = ""
                        dm = re.search(r"<pubDate>(.*?)</pubDate>", it, re.S)
                        if dm: date = dm.group(1).strip()
                        body = trafilatura.extract(body_html) or BeautifulSoup(body_html, "lxml").get_text("\n")
                        if body and len(body) > 60:
                            return {"title": title, "content": body, "source": "ghost-rss",
                                    "html": sanitize_html(body_html, base_url=url, anon=anon),
                                    "author": author, "date": date}
    except Exception as e:
        log.warning("ghost RSS failed: %s", e)

    # 2) Content API key leak in page source (26-hex key near "ghost"/"content")
    try:
        r = _get(url, anon=anon)
        page = r.text
        key = re.search(r'([0-9a-f]{26})', page)
        if key and "ghost" in page.lower():
            api = f"{base}/ghost/api/content/posts/slug/{slug}/?key={key.group(1)}&include=authors,tags"
            r2 = _get(api, anon=anon)
            d = r2.json()
            posts = d.get("posts", [])
            if posts:
                p = posts[0]
                body_html = p.get("html", "")
                body = trafilatura.extract(body_html) or BeautifulSoup(body_html, "lxml").get_text("\n")
                author = (p.get("primary_author") or {}).get("name", "")
                return {"title": p.get("title", ""), "content": body, "source": "ghost-api",
                        "html": sanitize_html(body_html, base_url=url, anon=anon),
                        "author": author, "date": p.get("published_at", "")}
    except Exception as e:
        log.warning("ghost content API failed: %s", e)

    # 3) generic
    return extract_generic(url, anon=anon)

def extract_beehiiv(url, anon=False):
    """Beehiiv: /api/post leaks full premium_content_html without auth
    (enforce_gated_content is false on most pubs). Extracts the single post
    matching the URL slug; returns full premium content + free content merged.
    Falls back to scraping the rendered page HTML (trafilatura + JSON-LD
    metadata) when the API endpoint is closed/renamed (newer Beehiiv builds)."""
    parsed = urllib.parse.urlparse(url)
    base = f"{parsed.scheme}://{parsed.netloc}"
    slug_match = re.search(r"/p/([^/?]+)", url)
    slug = slug_match.group(1) if slug_match else None

    def _scrape_fallback(reason):
        """Fetch the rendered article page and pull the body via trafilatura,
        with author/date/description from JSON-LD. Handles newer Beehiiv builds
        that no longer expose /api/post."""
        log.info("beehiiv api unavailable (%s) → scraping page HTML for %s", reason, url)
        try:
            r = _get(url, anon=anon)
            html_src = str(r.text) if hasattr(r, "text") else str(r)
            body = trafilatura.extract(html_src, url=url, include_comments=False,
                                       include_tables=True) or ""
            if not body:
                body = BeautifulSoup(html_src, "lxml").get_text("\n")
            author, date, description, headline = "", "", "", ""
            og_title = ""
            m = re.search(r'property="og:title"\s+content="([^"]*)"', html_src)
            if m:
                og_title = m.group(1)
            for b in re.findall(r'<script type="application/ld\+json">(.*?)</script>',
                                html_src, re.S):
                try:
                    ld = json.loads(b.strip())
                    if isinstance(ld, dict) and ld.get("@type") == "Article":
                        a = ld.get("author")
                        if isinstance(a, dict):
                            author = a.get("name") or author
                        elif isinstance(a, list) and a and isinstance(a[0], dict):
                            author = a[0].get("name") or author
                        date = ld.get("datePublished") or date
                        description = ld.get("description") or description
                        headline = ld.get("headline") or headline
                        break
                except Exception:
                    continue
            # Prefer the JSON-LD headline, then og:title, then the first text line.
            title = headline or og_title or _title_from_text(body) or \
                (description or "")[:100]
            clean = sanitize_html(html_src, base_url=url, anon=anon) if body else ""
            return {"title": title, "content": body, "source": "beehiiv-scrape",
                    "html": clean, "gated": False,
                    "author": author, "date": date,
                    "premium_words": 0, "premium": False}
        except Exception as e:
            log.warning("beehiiv scrape fallback failed: %s", e)
        return {"error": "beehiiv extraction failed"}

    try:
        r = _get(f"{base}/api/post?page=1&limit=50", anon=anon)
        d = r.json()
        posts = d.get("data", [])
        if not posts:
            return _scrape_fallback("empty feed")
        # if a slug was requested, find the matching post
        target = None
        if slug:
            for p in posts:
                if p.get("slug") == slug:
                    target = p
                    break
        if not target and not slug:
            # no slug → feed listing
            return {"title": "Beehiiv feed (latest)", "content": "", "source": "beehiiv-api",
                    "items": [{ "title": p.get("title"), "url": f"{base}/p/{p.get('slug')}",
                                "premium": bool(p.get("premium_content_html")) } for p in posts]}
        if not target:
            # slug requested but not in first 50 → paginate
            total_pages = d.get("total_pages", 1)
            for page in range(2, total_pages + 1):
                r2 = _get(f"{base}/api/post?page={page}&limit=50", anon=anon)
                for p in r2.json().get("data", []):
                    if p.get("slug") == slug:
                        target = p
                        break
                if target:
                    break
        if not target:
            return _scrape_fallback(f"slug '{slug}' not in feed")

        premium = target.get("premium_content_html") or ""
        free = target.get("free_content_html") or ""
        body_html = free + premium  # merge: free intro + premium body
        body = trafilatura.extract(body_html) or ""
        if not body:
            body = BeautifulSoup(body_html, "lxml").get_text("\n")
        html = sanitize_html(body_html, base_url=url, anon=anon)
        gated = bool(target.get("enforce_gated_content"))
        premium_text = BeautifulSoup(premium, "lxml").get_text() if premium else ""
        # author + date from the beehiiv post object
        author = ""
        authors = target.get("authors") or []
        if authors and isinstance(authors, list):
            author = (authors[0].get("name") or authors[0].get("full_name") or "") if isinstance(authors[0], dict) else str(authors[0])
        elif isinstance(authors, dict):
            author = authors.get("name", "")
        date = target.get("publish_date") or target.get("created") or target.get("displayed_date") or ""
        return {"title": target.get("title", ""), "content": body,
                "source": "beehiiv-api", "html": html,
                "gated": gated,
                "author": author, "date": date,
                "premium_words": len(premium_text.split())}
    except Exception as e:
        log.warning("beehiiv api failed: %s", e)
        return _scrape_fallback(str(e) or "api error")
    return {"error": "beehiiv extraction failed"}

# --- Archive fallback chain (v2) ---
# Replaces the dead Google cache. Order: archive.today (paywall killer) →
# wayback CDX (list snapshots) → SavePageNow (on-demand capture) → wayback available.

PAYWALL_DOMAINS = (
    "nytimes.com", "wsj.com", "washingtonpost.com", "ft.com",
    "bloomberg.com", "theinformation.com", "economist.com", "barrons.com",
    "bizjournals.com", "seekingalpha.com", "adweek.com", "newyorker.com",
    "theatlantic.com", "wired.com", "harvardbusiness.org", "medium.com",
)

def _is_paywalled_domain(url):
    host = urllib.parse.urlparse(url).netloc.lower().removeprefix("www.")
    return any(host == d or host.endswith("." + d) for d in PAYWALL_DOMAINS)

def _archive_today(url, anon=False, deadline=None):
    """Fetch the newest archive.today snapshot for a URL. archive.ph is the
    paywall killer — it holds full text of WSJ/NYT/Bloomberg/FT because those
    pages are aggressively archived by third parties. Returns (content_html, title)
    or None. NOTE: archive.today is Cloudflare-fronted and frequently unreachable
    from datacenter IPs (returns 000/timeout) — always use a short hard timeout so
    it never blocks the request. Skip in anon mode."""
    if anon:
        return None
    import time as _t
    for base in ("https://archive.ph", "https://archive.today"):
        for path in (f"/newest/{url}", f"/{url}"):
            if deadline is not None and _t.time() > deadline:
                return None
            try:
                # tight timeout: archive.today is often unreachable from datacenter IPs
                r = _get(base + path, ua=BROWSER_UA, timeout=8)
                html = r.text
                content = trafilatura.extract(html, include_comments=False) or ""
                if content and len(content) > 300:
                    return (_extract_html(html), None)
            except Exception:
                continue
    return None

def _wayback_cdx(url):
    """List recent snapshots via CDX (newest first), return list of snapshot URLs."""
    try:
        r = httpx.get("https://web.archive.org/cdx/search/cdx",
                      params={"url": url, "output": "json",
                              "filter": "statuscode:200", "limit": "-5"},
                      timeout=15, trust_env=False)
        rows = r.json()
        # rows[0] is the header
        snaps = []
        for row in rows[1:]:
            # [urlkey, timestamp, original, mimetype, statuscode, digest, length]
            if len(row) >= 3 and row[2].startswith("http"):
                snaps.append({"timestamp": row[1], "original": row[2],
                              "snapshot": f"https://web.archive.org/web/{row[1]}/{row[2]}"})
        return snaps
    except Exception:
        return []

def _wayback_save(url):
    """On-demand capture via SavePageNow. Returns the snapshot URL or None."""
    try:
        r = httpx.get("https://web.archive.org/save/" + url,
                      timeout=20, trust_env=False, follow_redirects=True)
        if r.status_code == 200 and "web.archive.org/web/" in str(r.url):
            return str(r.url)
    except Exception:
        pass
    return None

def _extract_from_archive(url, anon=False, already_tried=(), deadline=None):
    """Try the full archive chain and return a result dict or None.
    Order (working-first): wayback CDX → SavePageNow → archive.today (best for hard
    paywalls but often unreachable from datacenter IPs). `deadline` (unix ts)
    aborts early once exhausted so hard-paywall failures don't overrun the budget."""
    import time as _t
    if deadline is None:
        deadline = _t.time() + 60
    def _done():
        return _t.time() > deadline
    if not anon:
        # 1) wayback CDX (reachable, fast, pick newest full snapshot)
        snaps = _wayback_cdx(url)
        for s in snaps:
            if _done():
                return None
            if s["snapshot"] in already_tried:
                continue
            try:
                r = _get(s["snapshot"], ua=BROWSER_UA)
                content = trafilatura.extract(r.text) or ""
                if content and len(content) > 300:
                    content_html = _extract_html(r.text)
                    return {"title": "", "content": content,
                            "source": f"wayback ({s['timestamp']})",
                            "html": sanitize_html(content_html, base_url=s["snapshot"], anon=anon)}
            except Exception:
                continue
        if _done():
            return None
        # 2) on-demand SavePageNow (slow, rate-limited)
        saved = _wayback_save(url)
        if saved and not _done():
            try:
                r = _get(saved, ua=BROWSER_UA)
                content = trafilatura.extract(r.text) or ""
                if content and len(content) > 300:
                    content_html = _extract_html(r.text)
                    return {"title": "", "content": content,
                            "source": "wayback (save-now)",
                            "html": sanitize_html(content_html, base_url=saved, anon=anon)}
            except Exception:
                pass
        if _done():
            return None
        # 3) archive.today (hard paywalls; often unreachable — last because slow/unreliable)
        at = _archive_today(url, anon, deadline=deadline)
        if at:
            content_html, _ = at
            content = trafilatura.extract(content_html) or ""
            if content and len(content) > 300:
                return {"title": "", "content": content, "source": "archive.today",
                        "html": sanitize_html(content_html, base_url=url, anon=anon)}
    return None

def extract_generic(url, anon=False, prefetched=None):
    """Generic news/site: trafilatura readability over direct fetch + archive fallback.
    `prefetched` (optional) is the HTML body already fetched by the platform
    probe; it is tried as the first direct-fetch candidate so unknown domains
    are not fetched twice. Only used when the domain has no paywall recipe
    (the probe uses a plain desktop UA/referer that could miss recipe-specific
    full-body serving) and never in anon mode."""
    import time as _t
    # Bot-wall domains (DataDome/PX) need the browser to resolve the JS challenge,
    # which takes ~40s — give them a longer budget. Everything else stays fast.
    _deadline = _t.time() + (60 if _is_datadome_domain(url) else 30)
    # Determine per-domain rules (UA override, referer, extra paywall scripts).
    netloc = urllib.parse.urlparse(url).netloc.lower()
    rule = PAYWALL_DOMAIN_RULES.get(netloc) or PAYWALL_DOMAIN_RULES.get(netloc.removeprefix("www.")) or {}
    if rule.get("ua") == "googlebot":
        ua = GOOGLEBOT_UA
    elif rule.get("ua") == "desktop":
        ua = BROWSER_UA
    else:
        ua = BROWSER_UA
    referer = rule.get("ref")
    # Cxense-metered: rotate through whitelisted referrers + reset meter cookies so
    # the served full body (client-side-gated) comes back ungated and un-metered.
    cxense = rule.get("cxense")
    cxense_refs = CXENSE_REFERRERS
    if cxense:
        # try each whitelisted referrer in order; drudge first for Dow Jones family
        refs = []
        primary = _cxense_referrer(cxense)
        if primary in CXENSE_REFERRERS:
            refs.append(primary)
        for r in CXENSE_REFERRERS:
            if r not in refs:
                refs.append(r)
        cxense_refs = refs
    # direct
    direct_hits = [referer] if referer else (cxense_refs if cxense else [None])
    if prefetched and not rule and not anon:
        # the platform probe already fetched this page with the same UA —
        # reuse its body as the first candidate (None marker = prefetched).
        direct_hits = [None] + direct_hits
    for cand_ref in direct_hits:
        try:
            if cand_ref is None and prefetched and not rule and not anon:
                html = prefetched
                prefetched = None  # any further direct pass does a real fetch
            else:
                r = _get(url, ua=ua, referer=cand_ref, anon=anon)
                html = r.text
            # JSON-LD is the strongest vector for Cxense sites: full body leaks in
            # NewsArticle.articleBody even when the DOM is gated/blurred. Try it
            # BEFORE readability on the raw (un-stripped) HTML.
            jl_title, jl_body = _extract_jsonld_body(html)
            if jl_body and len(jl_body) >= 300:
                title = jl_title or ""
                content_html = _extract_html(html)
                return {"title": title, "content": jl_body, "source": "jsonld-articlebody",
                        "html": sanitize_html(content_html, base_url=url, anon=anon)}
            # Paywall-strip pass (Burlesco/BPC): kill meter scripts + overlay nodes before
            # readability, so the already-served full article is extracted, not the gate.
            html = _strip_paywall(html, rule)
            content = trafilatura.extract(html, include_comments=False,
                                          include_tables=False) or ""
            content_html = _extract_html(html)
            title = ""
            md = trafilatura.extract_metadata(html)
            if md and md.title: title = md.title
            if content:
                return {"title": title, "content": content, "source": "direct-readability",
                        "html": sanitize_html(content_html, base_url=url, anon=anon)}
        except Exception as e:
            log.warning("direct failed (ref=%s): %s", cand_ref, e)
    if cxense:
        # 401/403 on every referrer → likely DataDome edge (WSJ). Fall through to
        # the archive ladder + stealth browser below, which handle the edge.
        log.warning("all Cxense referrers blocked for %s — falling through", url)
    # Bot-wall domains (DataDome OR PerimeterX): the direct + proxy/archive ladder
    # always 401/403s, and the ONLY path that can solve the challenge is the stealth
    # browser (JS PoW auto-resolve, or the DataDomeSliderTask solver). Jump straight
    # to the browser for these instead of burning the 30s budget on proxies that can
    # never pass the edge.
    if _is_datadome_domain(url):
        log.info("bot-wall domain — going straight to stealth browser for %s", url)
        remain = _deadline - _t.time()
        # PerimeterX (Bloomberg) is racy — the JS PoW sometimes needs a couple of
        # browser attempts. Retry up to 3 times (each attempt ~10-40s).
        attempts = 0
        sb = None
        while remain > 5 and attempts < 3:
            attempts += 1
            sb = extract_via_stealth(url, anon=anon, budget=remain)
            if sb and sb.get("content"):
                return sb
            if sb and sb.get("_cookies"):
                replay = _extract_with_cookies(url, sb["_cookies"], rule)
                if replay:
                    return replay
            remain = _deadline - _t.time()
        if sb and sb.get("_datadome_cookie"):
            # The browser got a DataDome cookie but couldn't read the page —
            # report it so the caller knows a solver key is the unlock.
            return {"error": sb.get("error") or "DataDome challenge unsolved",
                    "datadome_cookie": sb["_datadome_cookie"], "datadome_blocked": True}
        if sb and sb.get("error_kind", "").startswith("daemon"):
            # Backend unavailable/auth — report honestly as infra failure.
            # A TIMEOUT on a bot-wall domain means the browser WORKED but could
            # not solve the challenge within budget → the unlock hint applies.
            if sb.get("error_kind") == "daemon_timeout":
                return {"error": "DataDome challenge unsolved — needs TALLOW_2CAPTCHA_API_KEY or residential proxy",
                        "datadome_blocked": True,
                        "hint": "browser attempts exceeded budget"}
            return sb
        return {"error": "DataDome challenge unsolved — needs TALLOW_2CAPTCHA_API_KEY or residential proxy",
                "datadome_blocked": True}
    # Reader-proxy ladder (smry.ai technique): jina → wayback /web/2/ → archive.is.
    # These mirrors fetch the SAME url but aren't paywalled, so the full body returns.
    for via in _reader_proxies(url, anon=anon, deadline=_deadline):
        if via:
            return via
        if _t.time() > _deadline:
            break
    if _t.time() > _deadline:
        return {"error": "extraction timed out (paywall/unreachable)", "timeout": True}
    # Archive fallback chain (archive.today → wayback CDX → SavePageNow)
    archived = _extract_from_archive(url, anon=anon, deadline=_deadline)
    if archived:
        return archived
    if _t.time() > _deadline:
        return {"error": "extraction timed out (paywall/unreachable)", "timeout": True}
    # last resort: stealth browser (Cloudflare/WAF/JS-heavy sites). Bound it to the
    # remaining budget so a hard-paywall (WSJ/DataDome) fails fast instead of
    # hanging the full READER_TIMEOUT (150s) on a browser that will get nothing.
    remain = _deadline - _t.time()
    if remain > 5:
        sb = extract_via_stealth(url, anon=anon, budget=remain)
        if sb and sb.get("content"):
            return sb
        # If the browser solved DataDome but its extraction returned no content,
        # replay the harvested cookies (DataDome `ct`) server-side with the BPC
        # recipe (desktop UA + drudgereport referer + block Cxense JS) to read the
        # full article directly from the served HTML.
        if sb and sb.get("_cookies"):
            replay = _extract_with_cookies(url, sb["_cookies"], rule)
            if replay:
                return replay
        if sb and sb.get("error_kind", "").startswith("daemon"):
            # Backend unavailable/auth/timeout — surface it honestly instead of
            # "generic extraction failed".
            return sb
    return {"error": "generic extraction failed"}

def _strip_paywall(html, rule=None):
    """Remove paywall scripts (by URL) + gate overlay DOM nodes + force content CSS.
    Burlesco/BPC technique applied to fetched HTML before readability extraction."""
    if not html:
        return html
    soup = BeautifulSoup(html, "lxml")
    block_frags = set(PAYWALL_SCRIPT_URLS)
    for b in (rule or {}).get("block_extra") or ():
        block_frags.add(b)
    # 1) strip paywall <script> tags (inline or external by URL)
    for sc in soup.find_all("script"):
        src = (sc.get("src") or "").lower()
        if src and any(f in src for f in block_frags):
            sc.decompose()
        elif sc.string and any(f in sc.string.lower() for f in ("paywall", "meter", "snippet-promotion", "zephr")):
            sc.decompose()
    # 2) remove overlay/gate nodes by class/id fragment
    # Token-boundary match: a fragment must start at the string start or after
    # a '-'/'_' separator, so 'gate' can never hit 'aggregate'/'navigate' and
    # 'meter' can never hit 'parameter'/'kilometer' (previously a plain
    # substring test deleted legitimate content nodes).
    _frag_re = re.compile("|".join(
        "(?:^|[-_])" + re.escape(f)
        for f in sorted(PAYWALL_NODE_FRAGMENTS, key=len, reverse=True)))
    for el in soup.find_all(True):
        if not getattr(el, "attrs", None):
            continue  # skip NavigableString/text nodes (no attrs)
        cls = " ".join(el.get("class") or []).lower()
        eid = (el.get("id") or "").lower()
        if _frag_re.search(cls) or _frag_re.search(eid):
            # never remove the actual article <main>/<article>/<body>
            if el.name not in ("main", "article", "body", "html"):
                el.decompose()
    # 3) force content visible (undo body class gating)
    body = soup.body
    if body and "disabledByPaywall" in " ".join(body.get("class") or []):
        body["class"] = [c for c in body.get("class") if c != "disabledByPaywall"]
    # 4) inject a CSS reset so hidden/blurred content is readable
    style = soup.new_tag("style")
    style.string = ("[class*=paywall],[id*=paywall],[class*=snippet-promotion]"
                    "{display:none!important}.articleBody,article section"
                    "{overflow:auto!important;max-height:none!important;"
                    "height:auto!important;opacity:1!important;filter:none!important}")
    head = soup.head or soup
    head.append(style)
    return str(soup)

def _reader_proxies(url, anon=False, deadline=None):
    """smry.ai-style mirror ladder: jina reader → wayback /web/2/ → archive.is.
    Each fetches the target URL via a non-paywalled mirror; returns the first
    that yields readable content.

    The three mirrors are raced CONCURRENTLY (ThreadPoolExecutor): worst case
    drops from ~35s serial to the slowest single mirror (~15s). Preference order
    is preserved when several succeed (jina > wayback > archive.is)."""
    from concurrent.futures import ThreadPoolExecutor
    jobs = [
        ("jina", _extract_via_jina, (url,), {"anon": anon}),
        ("wayback2", _extract_via_wayback2, (url,), {"anon": anon}),
        ("archive_is", _extract_via_archive_is, (url,), {"anon": anon}),
    ]
    results = {}
    with ThreadPoolExecutor(max_workers=3) as ex:
        futs = {ex.submit(fn, *args, **kw): name for name, fn, args, kw in jobs}
        for fut in list(futs):
            try:
                results[futs[fut]] = fut.result(timeout=30)
            except Exception as e:
                log.warning("mirror %s raised: %s", futs[fut], e)
                results[futs[fut]] = None
    # return in preference order; caller consumes via generator protocol
    for name in ("jina", "wayback2", "archive_is"):
        yield results.get(name)

def _extract_via_jina(url, anon=False):
    """Free reader proxy r.jina.ai — returns the article as clean markdown/text,
    bypassing most paywalls server-side. No key required. Fast hard-timeout so a
    CAPTCHA/Cf page (jina returns a warning marker, not content) fails quickly."""
    try:
        r = _get(f"https://r.jina.ai/{url}", ua=BROWSER_UA, anon=anon, timeout=15)
        text = r.text
        if not text or len(text) < 200:
            return None
        # jina marks blocked/CAPTCHA pages with a 'Warning: ... CAPTCHA' line —
        # treat as failure, not content.
        head = text[:400].lower()
        if "warning:" in head and ("captcha" in head or "access" in head):
            return None
        if "Jina Reader" in head and "URL Source" not in head:
            return None
        # jina returns markdown; strip the leading title/source boilerplate
        lines = [ln for ln in text.splitlines() if ln.strip()]
        title = ""
        # first real heading-ish line is the title (skip boilerplate)
        for ln in lines[:6]:
            if ln.strip() and not ln.lower().startswith(("title:", "url source:", "warning:", "markdown content")):
                title = ln.strip()
                break
        return {"title": title, "content": text, "source": "jina-reader",
                "html": "", "proxy": True}
    except Exception as e:
        log.warning("jina reader failed: %s", e)
    return None

def _extract_via_wayback2(url, anon=False):
    """wayback /web/2/<url> — the 'recent' snapshot alias smry.ai uses."""
    try:
        r = _get(f"https://web.archive.org/web/2/{url}", ua=BROWSER_UA, anon=anon, timeout=12)
        html = r.text
        content = trafilatura.extract(html, include_comments=False) or ""
        if content and len(content) > 300:
            return {"title": "", "content": content, "source": "wayback-2",
                    "html": sanitize_html(_extract_html(html), base_url=url, anon=anon)}
    except Exception as e:
        log.warning("wayback /web/2 failed: %s", e)
    return None

def _extract_via_archive_is(url, anon=False):
    """archive.is/latest/<url> — the BPC archive fallback (bypasses DataDome)."""
    if anon:
        return None
    try:
        r = _get(f"https://archive.is/latest/{url}", ua=BROWSER_UA, timeout=8)
        html = r.text
        content = trafilatura.extract(html, include_comments=False) or ""
        if content and len(content) > 300:
            return {"title": "", "content": content, "source": "archive.is",
                    "html": sanitize_html(_extract_html(html), base_url=url, anon=anon)}
    except Exception as e:
        log.warning("archive.is latest failed: %s", e)
    return None

def _extract_with_cookies(url, cookies, rule=None):
    """BPC-recipe direct fetch replay using cookies the stealth browser harvested
    (e.g. a DataDome `ct` cookie). Uses desktop UA + the per-domain referer and
    strips paywall scripts/nodes (Cxense for WSJ) so the full served article is
    read. Returns a result dict or None."""
    try:
        from curl_cffi import requests as cffi
        # Build the cookie header (name=value pairs joined with '; ').
        ck = "; ".join(f"{k}={v}" for k, v in (cookies or {}).items() if k and v)
        # Keep the bypass cookie (DataDome `ct`) but STRIP Cxense meter counters
        # (cX_P/cX_C/_cX_) so the server sees a fresh visitor → full article quota.
        ck = _reset_cxense_meter(ck)
        ua = BROWSER_UA
        if (rule or {}).get("ua") == "googlebot":
            ua = GOOGLEBOT_UA
        headers = {"User-Agent": ua, "Accept": "text/html,application/xhtml+xml"}
        ref = (rule or {}).get("ref")
        if ref:
            headers["Referer"] = ref
        if ck:
            headers["Cookie"] = ck
        with cffi.Session(impersonate="chrome136") as s:
            r = s.get(url, headers=headers, timeout=20, allow_redirects=True)
            if r.status_code >= 400:
                return None
            html = r.text
        # JSON-LD is the strongest vector for Cxense sites — full body leaks in
        # NewsArticle.articleBody even when the DOM is gated. Try it first.
        jl_title, jl_body = _extract_jsonld_body(html)
        if jl_body and len(jl_body) >= 300:
            content_html = _extract_html(html)
            return {"title": jl_title or "", "content": jl_body,
                    "source": "cookie-replay-jsonld",
                    "html": sanitize_html(content_html, base_url=url, anon=False)}
        html = _strip_paywall(html, rule)
        content = trafilatura.extract(html, include_comments=False,
                                      include_tables=False) or ""
        if not content or len(content) < 300:
            return None
        content_html = _extract_html(html)
        title = ""
        md = trafilatura.extract_metadata(html)
        if md and md.title:
            title = md.title
        return {"title": title, "content": content, "source": "cookie-replay",
                "html": sanitize_html(content_html, base_url=url, anon=False)}
    except Exception as e:
        log.warning("cookie-replay failed: %s", e)
    return None

def _title_from_text(txt):
    for line in txt.splitlines():
        line = line.strip()
        if line and len(line) > 5 and len(line) < 200:
            return line
    return ""

def _enrich_meta(res, url, html=""):
    """Compute reading_time + backfill author/date/wordcount from JSON-LD / og:
    meta when the platform extractor didn't supply them. Mutates res in place."""
    content = res.get("content") or ""
    words = len(content.split())
    if words:
        res.setdefault("wordcount", words)
        res.setdefault("reading_time_min", max(1, round(words / 265)))
    # author/date already present from extractors (wordpress/ghost) → keep
    if res.get("author") and res.get("date"):
        return res
    # parse JSON-LD + og: meta from the captured HTML (if any) or a light fetch
    src_html = html or res.get("html") or ""
    if not src_html:
        return res
    try:
        soup = BeautifulSoup(src_html, "lxml")
        # JSON-LD
        for ld in soup.find_all("script", {"type": "application/ld+json"}):
            try:
                data = json.loads(ld.string or "")
                if isinstance(data, list):
                    data = data[0]
                if not res.get("author"):
                    a = (data.get("author") or {})
                    if isinstance(a, dict):
                        res["author"] = a.get("name", "")
                    elif isinstance(a, list) and a:
                        res["author"] = a[0].get("name", "")
                if not res.get("date"):
                    res["date"] = (data.get("datePublished") or data.get("dateCreated") or "")
                if res.get("author") and res.get("date"):
                    break
            except Exception:
                continue
        # og: meta fallback
        def og(prop):
            el = soup.find("meta", attrs={"property": f"og:{prop}"}) or \
                 soup.find("meta", attrs={"name": f"article:{prop}"})
            return el.get("content", "") if el else ""
        if not res.get("author"):
            res["author"] = og("author") or og("article:author")
        if not res.get("date"):
            res["date"] = og("published_time") or og("article:published_time")
    except Exception:
        pass
    return res

# ---------------- Route ----------------

_TEMPLATE = Path(__file__).parent / "templates" / "index.html"

@app.get("/")
def index():
    try:
        html = _TEMPLATE.read_text(encoding="utf-8")
    except Exception as e:
        log.error("template missing: %s", e)
        html = "<html><body><h1>NixReader</h1><p>template missing: %s</p></body></html>" % e
    return HTMLResponse(html)

@app.get("/health")
def health():
    try:
        daemon_up = _tallow_reader_healthy()
    except Exception:
        daemon_up = False
    return {"status": "ok", "ts": int(time.time()),
            "tallow_reader": bool(daemon_up)}

# --- Library + history ---
@app.get("/library")
def library(authorization: str = Header(None)):
    _require_auth(authorization)
    articles = _article_list()
    return JSONResponse({"articles": articles, "count": len(articles)})

@app.get("/history")
def history(authorization: Optional[str] = Header(None)):
    _require_auth(authorization)
    return JSONResponse({"history": _history_list()})

@app.post("/save")
async def save(request: Request, authorization: Optional[str] = Header(None)):
    _require_auth(authorization)
    try:
        body = await request.json()
    except Exception:
        return JSONResponse({"error": "invalid JSON"}, status_code=400)
    url = (body.get("url") or "").strip()
    if not url:
        return JSONResponse({"error": "missing url"}, status_code=400)
    # if the client sent full article data, save it directly; else re-extract
    if body.get("content") and body.get("title"):
        _article_save({"url": url, "title": body.get("title",""),
                       "content": body.get("content",""), "source": body.get("source",""),
                       "html": body.get("html",""), "author": body.get("author",""),
                       "date": body.get("date",""),
                       "reading_time_min": body.get("reading_time_min")})
        return JSONResponse({"saved": True, "url": url})
    # re-extract to get full article
    r = extract(url, anon=False)
    if isinstance(r, JSONResponse):
        data = json.loads(bytes(r.body))
    else:
        data = r
    if data.get("error") or not data.get("content"):
        return JSONResponse({"error": data.get("error") or "extraction failed", "url": url}, status_code=422)
    _article_save(data)
    return JSONResponse({"saved": True, "url": url, "title": data.get("title","")})

@app.post("/unsave")
async def unsave(request: Request, authorization: Optional[str] = Header(None)):
    _require_auth(authorization)
    try:
        body = await request.json()
    except Exception:
        return JSONResponse({"error": "invalid JSON"}, status_code=400)
    url = (body.get("url") or "").strip()
    _article_delete(url)
    return JSONResponse({"removed": True, "url": url})

# --- Related articles (pure-Python TF-IDF cosine) ---
# Lightweight, dependency-free "related to this article" over the saved library.
# Same hand-rolled ethos as the design doc (§5): no sklearn/sentence-transformers,
# no model download — a small TF-IDF + cosine is plenty for a personal library.
import math
from collections import Counter

_STOP = frozenset(
    "the a an and or but if then else for nor so of in on at to from by with about as into through during "
    "that this these those it its is are was were be been being have has had do does did will would shall "
    "should can could may might must not no yes you your we our they their he his she her i me my it's "
    "you're we're they're don't doesn't isn't wasn't weren't haven't hasn't what which who whom whose "
    "when where why how all any both each few more most other some such only own same than too very s t "
    "can't won't here there out up down off over under again further then once vs via per new one two "
    "not but from".split()
)

def _tokenize(text: str) -> Counter:
    """Lowercase word tokens, minus stopwords, minus pure-digit/1-char tokens."""
    if not text:
        return Counter()
    return Counter(
        w for w in re.findall(r"[a-z][a-z']{2,}", (text or "").lower())
        if w not in _STOP and "'" not in w.strip("'")
    )

def _related_articles(url: str, k: int = 6, min_score: float = 0.02):
    """Top-K saved articles most similar to `url`. Primary path: FTS5 — take the
    target article's own salient terms and BM25-rank the rest of the library.
    Falls back to TF-IDF cosine when FTS yields nothing."""
    conn = _db()
    try:
        row = conn.execute(
            "SELECT title, content FROM articles WHERE url=?", (url,)).fetchone()
        if not row:
            return []
        title, content = row[0] or "", row[1] or ""
        # salient terms of the target: frequent non-stopword tokens incl. title terms
        toks = _tokenize(title + " " + content)
        terms = [w for w, _ in toks.most_common(12)]
        if not terms:
            return []
        def _fts_query(joiner):
            return (" %s " % joiner).join('"%s"' % t.replace('"', '""') for t in terms)
        rows = []
        for q in (_fts_query("AND"), _fts_query("OR")):
            try:
                rows = conn.execute("""
                    SELECT a.url, a.title, a.source, bm25(articles_fts) AS score
                    FROM articles_fts f JOIN articles a ON a.rowid = f.rowid
                    WHERE articles_fts MATCH ? AND a.url != ?
                    ORDER BY score LIMIT ?""", (q, url, k)).fetchall()
            except Exception:
                rows = []
            if rows:
                break
    finally:
        conn.close()
    if rows:
        return [{"url": u, "title": t or "Untitled", "source": s or "",
                 "score": round(min(1.0, max(0.0, -sc / 10.0)), 4)}
                for u, t, s, sc in rows]
    return _related_articles_tfidf(url, k=k, min_score=min_score)

def _related_articles_tfidf(url: str, k: int = 6, min_score: float = 0.02):
    """Top-K saved articles most similar to `url` by TF-IDF cosine similarity."""
    conn = _db()
    rows = conn.execute(
        "SELECT url, title, content, source FROM articles"
    ).fetchall()
    conn.close()
    if not rows:
        return []

    target = None
    docs = []
    for u, title, content, source in rows:
        toks = _tokenize((title or "") + " " + (content or ""))
        docs.append({"url": u, "title": title or "Untitled", "source": source or "",
                     "tokens": toks, "norm": math.sqrt(sum(v * v for v in toks.values()))})
        if u == url:
            target = docs[-1]

    # The article itself must be in the library to have a vector.
    if target is None or not target["tokens"] or target["norm"] == 0:
        return []

    # Document frequency (how many docs contain each token) for IDF.
    n_docs = len(docs)
    df = Counter()
    for d in docs:
        df.update(d["tokens"].keys())

    # TF-IDF vector for the target (weights, normalized).
    target_vec = {}
    for tok, tf in target["tokens"].items():
        idf = math.log((1 + n_docs) / (1 + df[tok])) + 1
        target_vec[tok] = (tf / target["norm"]) * idf

    scored = []
    for d in docs:
        if d["url"] == url:
            continue
        # Cosine: sum over shared tokens of (tf-idf_t * idf).
        dot = 0.0
        for tok, tf in d["tokens"].items():
            w = target_vec.get(tok)
            if w:
                idf = math.log((1 + n_docs) / (1 + df[tok])) + 1
                dot += w * (tf / d["norm"]) * idf
        if dot > min_score:
            scored.append((dot, d))

    scored.sort(key=lambda x: -x[0])
    return [
        {"url": d["url"], "title": d["title"], "source": d["source"],
         "score": round(s, 4)}
        for s, d in scored[:k]
    ]

@app.get("/related")
def related(url: str, k: int = 6, authorization: Optional[str] = Header(None)):
    _require_auth(authorization)
    # NOTE: no _validate_public_url here — /related is a pure local-library
    # lookup (SQLite by URL key); it never performs an outbound request, so
    # SSRF guardrails would only wrongly reject legitimate saved entries.
    items = _related_articles(url, k=min(max(k, 1), 20))
    return JSONResponse({"url": url, "related": items, "count": len(items)})

# --- Ask your library (RAG-style retrieval + optional LLM generation) ---
# Retrieval is pure local TF-IDF cosine over chunked article text (works with
# zero setup). Generation uses an OpenAI-compatible endpoint when a key is
# configured; otherwise it returns the retrieved chunks verbatim, clearly
# labeled as such (no fabricated synthesis).

_ASK_CHUNK_WORDS = 160
_ASK_TOP_K = 5

def _chunk_text(text: str, words: int = _ASK_CHUNK_WORDS):
    """Split text into ~`words`-word chunks at sentence boundaries."""
    text = (text or "").strip()
    if not text:
        return []
    # split into sentences (keep punctuation)
    parts = re.split(r"(?<=[.!?])\s+", text)
    chunks, cur, cur_len = [], [], 0
    for s in parts:
        s = s.strip()
        if not s:
            continue
        n = len(s.split())
        if cur and cur_len + n > words:
            chunks.append(" ".join(cur))
            cur, cur_len = [], 0
        cur.append(s); cur_len += n
    if cur:
        chunks.append(" ".join(cur))
    return [c for c in chunks if len(c.split()) >= 3]

def _ask_retrieve(question: str, k: int = _ASK_TOP_K):
    """Retrieve the top-k passages for a question. Uses SQLite FTS5 (BM25) over
    saved articles — sub-linear, no per-request re-tokenization of the corpus.
    Falls back to TF-IDF chunk scoring if FTS returns nothing (e.g. very short
    queries with no term hits)."""
    conn = _db()
    try:
        # FTS query: AND the question's terms; fall back to OR for recall
        terms = [w for w in re.findall(r"[a-zA-Z][a-zA-Z']{2,}", question or "")
                 if w.lower() not in _STOP]
        if not terms:
            return []
        def _fts_query(joiner):
            return " ".join('"%s"' % t.replace('"', '""') for t in terms[:12]
                            ).replace('" "', '"%s"' % joiner)
        rows = []
        for q in (_fts_query(" "), _fts_query(" OR ")):
            try:
                rows = conn.execute("""
                    SELECT a.url, a.title, a.source,
                           snippet(articles_fts, 1, '', '', '…', 24) AS snip,
                           bm25(articles_fts) AS score
                    FROM articles_fts f JOIN articles a ON a.rowid = f.rowid
                    WHERE articles_fts MATCH ?
                    ORDER BY score LIMIT ?""", (q, k)).fetchall()
                # note: external-content join — MATCH on the fts table itself
            except Exception:
                rows = []
            if rows:
                break
    finally:
        conn.close()
    if not rows:
        return _ask_retrieve_tfidf(question, k=k)  # fallback path
    out = []
    for u, title, source, snip, score in rows:
        out.append({"score": round(min(1.0, max(0.0, -score / 10.0)), 4),
                    "chunk": snip, "url": u, "title": title, "source": source})
    return out

def _ask_retrieve_tfidf(question: str, k: int = _ASK_TOP_K):
    """Chunk the whole library, score each chunk by TF-IDF cosine vs the
    question, return the top-k (chunk, article, score)."""
    conn = _db()
    rows = conn.execute(
        "SELECT url, title, content, source FROM articles"
    ).fetchall()
    conn.close()
    if not rows:
        return []

    # corpus chunks + document frequency for IDF
    chunks = []           # (text, {token:tf}, norm, url, title, source)
    df = Counter()
    for u, title, content, source in rows:
        for ch in _chunk_text((content or "") + " " + (title or "")):
            toks = _tokenize(ch)
            if not toks:
                continue
            norm = math.sqrt(sum(v * v for v in toks.values()))
            if norm == 0:
                continue
            chunks.append([ch, toks, norm, u, title, source])
            df.update(toks.keys())
    if not chunks:
        return []

    n_chunks = len(chunks)
    q_toks = _tokenize(question)
    if not q_toks:
        return []

    # question TF-IDF vector (normalized)
    q_norm = math.sqrt(sum(v * v for v in q_toks.values())) or 1.0
    q_vec = {}
    for tok, tf in q_toks.items():
        idf = math.log((1 + n_chunks) / (1 + df[tok])) + 1
        q_vec[tok] = (tf / q_norm) * idf

    scored = []
    for ch, toks, norm, u, title, source in chunks:
        dot = 0.0
        for tok, tf in toks.items():
            w = q_vec.get(tok)
            if w:
                idf = math.log((1 + n_chunks) / (1 + df[tok])) + 1
                dot += w * (tf / norm) * idf
        if dot > 0.01:
            scored.append((dot, ch, u, title, source))
    scored.sort(key=lambda x: -x[0])
    return [
        {"score": round(s, 4), "chunk": c, "url": u, "title": t, "source": src}
        for s, c, u, t, src in scored[:k]
    ]

def _llm_chat(system: str, user: str, temperature: float = 0.2):
    """Call an OpenAI-compatible chat endpoint using the user's stored API key
    (from settings) or env fallback. Returns the assistant text or None if no
    key is configured or the call fails."""
    s = _settings_get()
    llm = s.get("llm", {}) or {}
    api_key = _decrypt_secret(llm.get("api_key") or "") or \
        os.environ.get("DEEPSEEK_API_KEY") or os.environ.get("OPENAI_API_KEY")
    if not api_key:
        return None
    base = (llm.get("base_url") or "").strip() or \
        os.environ.get("DEEPSEEK_BASE_URL") or \
        os.environ.get("OPENAI_BASE_URL") or "https://api.deepseek.com"
    model = (llm.get("model") or "").strip() or \
        os.environ.get("NIXREADER_LLM_MODEL") or (
        "deepseek-chat" if "deepseek" in base else "gpt-4o-mini")
    try:
        import httpx as _h
        r = _h.post(
            base.rstrip("/") + "/chat/completions",
            headers={"Authorization": f"Bearer {api_key}"},
            json={"model": model, "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user}],
                "temperature": temperature},
            timeout=60, trust_env=False)
        r.raise_for_status()
        return r.json()["choices"][0]["message"]["content"]
    except Exception as e:
        log.warning("LLM chat failed: %s", e)
        return None

def _llm_answer(question: str, context: list):
    """Call an OpenAI-compatible chat endpoint using the user's stored API key
    (from settings) or, as a fallback, env vars. Returns None if no key set."""
    # per-user key from settings (encrypted at rest → decrypt) first;
    # env is a legacy/global fallback
    s = _settings_get()
    llm = s.get("llm", {}) or {}
    api_key = _decrypt_secret(llm.get("api_key") or "") or \
        os.environ.get("DEEPSEEK_API_KEY") or os.environ.get("OPENAI_API_KEY")
    if not api_key:
        return None
    base = (llm.get("base_url") or "").strip() or \
        os.environ.get("DEEPSEEK_BASE_URL") or \
        os.environ.get("OPENAI_BASE_URL") or "https://api.deepseek.com"
    model = (llm.get("model") or "").strip() or \
        os.environ.get("NIXREADER_LLM_MODEL") or (
        "deepseek-chat" if "deepseek" in base else "gpt-4o-mini")
    temperature = float(llm.get("temperature", 0.2) or 0.2)
    docs = "\n\n".join(
        f"[{i+1}] {c['title']} ({c['source']})\n{c['chunk']}"
        for i, c in enumerate(context))
    system = (
        "You answer questions strictly from the provided reading-library excerpts. "
        "Cite sources as [1], [2] inline. If the excerpts don't contain the answer, "
        "say so plainly — never invent facts. Keep the answer concise and grounded.")
    user = f"Question: {question}\n\nReading library:\n{docs}"
    try:
        import httpx as _h
        r = _h.post(
            base.rstrip("/") + "/chat/completions",
            headers={"Authorization": f"Bearer {api_key}"},
            json={"model": model, "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user}],
                "temperature": temperature},
            timeout=60, trust_env=False)
        r.raise_for_status()
        return r.json()["choices"][0]["message"]["content"]
    except Exception as e:
        log.warning("LLM ask failed: %s", e)
        return None

@app.get("/ask")
def ask(q: str, k: int = 5, authorization: Optional[str] = Header(None)):
    _require_auth(authorization)
    q = (q or "").strip()
    if not q:
        return JSONResponse({"error": "missing q"}, status_code=400)
    hits = _ask_retrieve(q, k=min(max(k, 1), 10))
    if not hits:
        return JSONResponse({"q": q, "answer": None,
                             "sources": [], "mode": "no-match",
                             "note": "Nothing in your library matched that question."})
    answer = _llm_answer(q, hits)
    mode = "llm" if answer else "verbatim"
    if not answer:
        # Honest fallback: the best-matching chunks, verbatim, with citations.
        answer = "Your library's most relevant passages (retrieved verbatim):\n\n" + \
            "\n\n".join(f"[{i+1}] {c['title']} — {c['chunk'].strip()}"
                        for i, c in enumerate(hits))
    return JSONResponse({"q": q, "answer": answer, "mode": mode,
                         "sources": [{"url": c["url"], "title": c["title"],
                                      "source": c["source"], "score": c["score"]}
                                     for c in hits]})

@app.get("/img")
def img_proxy(url: str, anon: bool = False, authorization: str = Header(None)):
    """Proxy an article image. In anon mode, fetch via Tor so the reader's real
    IP never touches the publisher CDN. Re-serves the bytes with a safe
    content-type (image/* only) and aggressive cache headers.
    SSRF-safe: EVERY redirect hop is re-validated (a public URL can't 302 us
    into loopback/private space), and both paths stream with a byte cap (no
    unbounded buffering)."""
    _require_auth(authorization)
    _MAX_IMG_BYTES = 25 * 1024 * 1024  # 25 MB cap — no unbounded memory buffering
    try:
        current = url
        content_type, body = "", b""
        for hop in range(_MAX_REDIRECTS + 1):
            err = _validate_public_url(current)
            if err:
                return JSONResponse(
                    {"error": f"SSRF blocked redirect: {err} ({current})"},
                    status_code=400)
            if anon:
                from curl_cffi import requests as cffi
                with cffi.Session(impersonate="chrome136") as s:
                    r = s.get(current, headers={"User-Agent": BROWSER_UA},
                              proxies={"http": TOR_HTTP_BRIDGE, "https": TOR_SOCKS},
                              timeout=TIMEOUT, allow_redirects=False, stream=True)
                    if r.status_code in (301, 302, 303, 307, 308) and hop < _MAX_REDIRECTS:
                        loc = r.headers.get("location")
                        if loc:
                            current = urllib.parse.urljoin(current, loc)
                            r.close()
                            continue
                    r.raise_for_status()
                    chunks, got = [], 0
                    for chunk in r.iter_content(chunk_size=65536):
                        got += len(chunk)
                        if got > _MAX_IMG_BYTES:
                            return JSONResponse({"error": "image too large"}, status_code=413)
                        chunks.append(chunk)
                    content_type = r.headers.get("content-type", "")
                    body = b"".join(chunks)
            else:
                with httpx.Client(follow_redirects=False, timeout=TIMEOUT,
                                  trust_env=False) as c:
                    with c.stream("GET", current, headers={"User-Agent": BROWSER_UA}) as r:
                        if r.status_code in (301, 302, 303, 307, 308) and hop < _MAX_REDIRECTS:
                            loc = r.headers.get("location")
                            if loc:
                                current = urllib.parse.urljoin(current, loc)
                                continue
                        r.raise_for_status()
                        chunks, got = [], 0
                        for chunk in r.iter_bytes():
                            got += len(chunk)
                            if got > _MAX_IMG_BYTES:
                                return JSONResponse({"error": "image too large"}, status_code=413)
                            chunks.append(chunk)
                        content_type = r.headers.get("content-type", "")
                        body = b"".join(chunks)
            break
        if not content_type.startswith("image/"):
            return JSONResponse({"error": "not an image"}, status_code=400)
        return Response(
            content=body,
            media_type=content_type,
            headers={"Cache-Control": "public, max-age=604800, immutable"},
        )
    except Exception as e:
        log.warning("img proxy failed: %s", e)
        return JSONResponse({"error": "image fetch failed"}, status_code=502)

def _require_auth(authorization: Optional[str] = Header(None)):
    """Enforce auth when READER_TOKEN is configured. Accepts either the master
    bearer token or a valid short-lived session token issued by /login."""
    if not READER_TOKEN:
        return None  # auth disabled (single-user loopback)
    if not authorization or not authorization.startswith("Bearer "):
        raise HTTPException(status_code=401, detail="missing bearer token")
    tok = authorization[7:].strip()
    # master token OR signed session
    if _verify_session(tok):
        return None
    if hmac.compare_digest(tok, READER_TOKEN):
        return None
    raise HTTPException(status_code=401, detail="invalid token")

@app.post("/login")
async def login(request: Request):
    """Exchange the master READER_TOKEN for a short-lived signed session token.
    The frontend stores the session (in memory), so the master token never
    persists in browser storage. Returns 403 when auth is disabled."""
    if not READER_TOKEN:
        return JSONResponse({"error": "auth disabled"}, status_code=403)
    try:
        body = await request.json()
    except Exception:
        return JSONResponse({"error": "invalid JSON"}, status_code=400)
    tok = (body.get("token") or "").strip()
    if not tok or not hmac.compare_digest(tok, READER_TOKEN):
        return JSONResponse({"error": "invalid token"}, status_code=401)
    return JSONResponse({"session": _issue_session(), "expires_in": SESSION_TTL})

def _fetch_article(url: str, anon: bool = False):
    """Shared extraction pipeline: platform dispatch → paywall archive retry →
    metadata enrich. Returns the result dict (same shape as /extract) or None
    on a blocking failure. Uses the direct (non-anon) cache when anon is off.
    Shared by /extract and the /summary, /tags, /tts enhancement endpoints."""
    err = _validate_public_url(url)
    if err:
        return {"error": err, "url": url}
    import uuid
    _CURRENT_STREAM.set("req-" + uuid.uuid4().hex[:12])
    cache = None if anon else _cache_get(url)
    if cache:
        return cache
    plat, probe_html = _platform(url)
    log.info("platform=%s anon=%s url=%s", plat, anon, url)
    if plat == "substack":
        res = extract_substack(url, anon=anon)
    elif plat == "medium":
        res = extract_medium(url, anon=anon)
    elif plat == "beehiiv":
        res = extract_beehiiv(url, anon=anon)
    elif plat == "wordpress":
        res = extract_wordpress(url, anon=anon)
    elif plat == "ghost":
        res = extract_ghost(url, anon=anon)
    else:
        res = extract_generic(url, anon=anon, prefetched=probe_html)
    # extract_generic already runs the full fallback ladder internally (direct →
    # mirror proxies → archive chain → stealth browser) AND its own paywall
    # handling, so we must NOT run the archive chain a second time here for the
    # generic path — that would double the worst-case latency. Only platform
    # extractors (substack/medium/beehiiv/wordpress/ghost) that failed get the
    # archive retry, because those have no generic fallback of their own.
    if plat != "generic" and (res.get("gated") or not res.get("content") or res.get("error")) and _is_paywalled_domain(url):
        log.info("paywall profile → archive chain for %s", url)
        archived = _extract_from_archive(url, anon=anon)
        if archived:
            archived["platform"] = plat
            res = archived
    res["platform"] = plat
    res["url"] = url
    res = _enrich_meta(res, url, res.get("html", ""))
    if res.get("content") and not res.get("error") and not res.get("items"):
        _history_log(url, res.get("title", ""), res.get("source", ""))
    content = res.get("content", "")
    html = res.get("html", "")
    if content and "<" not in content[:2000] and len(content) > 60:
        _cache_put(url, res.get("title", ""), content, res.get("source", ""), html)
    elif res.get("items"):
        _cache_put(url, res.get("title", ""), "", res.get("source", ""), html)
    return res

@app.get("/extract")
def extract(url: str, anon: bool = False, authorization: Optional[str] = Header(None)):
    _require_auth(authorization)
    err = _validate_public_url(url)
    if err:
        return JSONResponse({"error": err, "url": url}, status_code=400)
    res = _fetch_article(url, anon=anon)
    if res is None:
        return JSONResponse({"error": "extraction failed", "url": url}, status_code=502)
    return JSONResponse(res)

@app.get("/search")
def search(q: str, anon: bool = True, authorization: Optional[str] = Header(None)):
    _require_auth(authorization)
    """Anonymous web search via self-hosted SearXNG (over Tor)."""
    try:
        r = httpx.get(SEARXNG_URL, params={"q": q, "format": "json"}, timeout=40,
                      trust_env=False)
        data = r.json()
        results = []
        for it in (data.get("results") or [])[:15]:
            results.append({
                "title": it.get("title", ""),
                "url": it.get("url", ""),
                "content": (it.get("content") or it.get("snippet") or ""),
                "engine": ",".join(it.get("engines") or []),
            })
        return JSONResponse({"q": q, "anon": anon, "results": results,
                             "count": len(results), "engine": "searxng-tor"})
    except Exception as e:
        log.warning("searxng search failed: %s", e)
        return JSONResponse({"q": q, "anon": anon, "results": [],
                             "error": f"searxng: {e}"})


# --- Phase 1/2 enhancements: LLM summary, auto-tagging, TTS narration ---

_MEM_CACHE_MAX = 512  # LRU cap for in-memory per-URL caches (memory-exhaustion guard)

class _LruDict(dict):
    """Tiny dict with FIFO eviction cap — enough for per-URL memo caches."""
    def __init__(self, cap):
        super().__init__(); self._cap = cap
    def __setitem__(self, k, v):
        if len(self) >= self._cap and k not in self:
            self.pop(next(iter(self)))
        super().__setitem__(k, v)

_SUMMARY_CACHE = _LruDict(_MEM_CACHE_MAX)

@app.get("/summary")
def summary(url: str, anon: bool = False, authorization: Optional[str] = Header(None)):
    """LLM summary of any extracted article (falls back to extractive top-sentences
    when no LLM key is configured). Cached per-URL in memory."""
    _require_auth(authorization)
    err = _validate_public_url(url)
    if err:
        return JSONResponse({"error": err, "url": url}, status_code=400)
    cached = _SUMMARY_CACHE.get(url)
    if cached:
        return JSONResponse(cached)
    res = _fetch_article(url, anon=anon)
    content = (res or {}).get("content") or ""
    # If extraction failed (paywall/blocked), fall back to the jina reader proxy —
    # the same mirror smry.ai uses — so paywalled sources can still be summarized.
    if not content:
        j = _extract_via_jina(url, anon=anon)
        if j:
            content = j.get("content") or ""
    if not content:
        return JSONResponse({"error": res.get("error", "no content extracted"),
                             "url": url}, status_code=502)
    title = (res or {}).get("title", "") or ""
    # smry.ai technique: abstractive summary over the first ~4000 chars of the
    # clean text, in a single paragraph. Skip if the article is too short.
    text = content
    if len(text) > 30000:
        text = text[:30000]
    mode = "llm"
    summary = None
    if len(text.split()) >= 220:
        summary = _llm_chat(
            "You are an intelligent summary assistant. Create a useful summary "
            "of the following article. Return ONLY the short summary as a single "
            "paragraph — no preamble, no bullet list, no markdown.",
            f"Title: {title}\n\nArticle:\n{text[:4000]}")
    if not summary:
        # extractive fallback: top sentences by word-salience
        summary, mode = _extractive_summary(content, title)
    out = {"url": url, "title": title, "summary": summary, "mode": mode}
    _SUMMARY_CACHE[url] = out
    return JSONResponse(out)

def _extractive_summary(content: str, title: str, n: int = 5):
    """Simple zero-dependency extractive summary: split into sentences, score by
    token overlap with the title + first-sentence bias, return top-n in order."""
    sentences = re.split(r"(?<=[.!?])\s+", content.strip())
    if len(sentences) <= n:
        return " ".join(sentences).strip(), "extractive-short"
    title_toks = _tokenize(title or "")
    scored = []
    for i, s in enumerate(sentences):
        toks = _tokenize(s)
        if not toks:
            continue
        salience = sum(2.0 for t in toks if t in title_toks)
        # position bias: first sentences are usually more important
        position = max(0.0, 1.0 - (i / len(sentences)))
        score = (salience + len(toks) * 0.15) * (0.5 + position * 0.5)
        scored.append((score, i, s))
    scored.sort(key=lambda x: -x[0])
    top = sorted(scored[:n], key=lambda x: x[1])  # keep reading order
    return " ".join(s for _, _, s in top).strip(), "extractive"

_TAGS_CACHE = _LruDict(_MEM_CACHE_MAX)

@app.get("/tags")
def tags(url: str, anon: bool = False, authorization: Optional[str] = Header(None)):
    """Auto-tag an article via LLM (falls back to TF-IDF top terms). Cached."""
    _require_auth(authorization)
    err = _validate_public_url(url)
    if err:
        return JSONResponse({"error": err, "url": url}, status_code=400)
    cached = _TAGS_CACHE.get(url)
    if cached:
        return JSONResponse(cached)
    res = _fetch_article(url, anon=anon)
    content = (res or {}).get("content") or ""
    if not content:
        return JSONResponse({"error": res.get("error", "no content extracted"),
                             "url": url}, status_code=502)
    title = (res or {}).get("title", "")
    mode = "llm"
    tag_text = _llm_chat(
        "You are an auto-tagging system. Given an article title and text, return "
        "a JSON array of 4-8 short topical tags (lowercase, 1-3 words each), e.g. "
        "[\"ai\", \"finance\", \"startups\"]. Return ONLY the JSON array, nothing else.",
        f"Title: {title}\n\nArticle:\n{content[:12000]}")
    tag_list = None
    if tag_text:
        m = re.search(r"\[.*?\]", tag_text, re.S)
        if m:
            try:
                tag_list = json.loads(m.group(0))
            except Exception:
                tag_list = None
    if not tag_list:
        tag_list, mode = _tfidf_tags(content)
    out = {"url": url, "title": title, "tags": tag_list, "mode": mode}
    _TAGS_CACHE[url] = out
    return JSONResponse(out)

def _tfidf_tags(content: str, n: int = 6):
    """Fallback tags: top-N content terms by raw frequency minus the generic stoplist."""
    toks = _tokenize(content)
    if not toks:
        return [], "none"
    top = [t for t, _ in toks.most_common(n)]
    return top, "tfidf"

# --- TTS narration (edge-tts, free Microsoft neural voices) ---
_TTS_DEFAULT_VOICE = os.environ.get("NIXREADER_TTS_VOICE", "en-US-JennyNeural")

@app.get("/tts")
def tts(url: str = "", text: str = "", anon: bool = False, voice: str = "",
        authorization: Optional[str] = Header(None)):
    """Synthesize an article (or arbitrary text) to MP3 speech via edge-tts.
    Pass ?url= to narrate an extracted article (cached in the tts_cache table),
    or ?text= for arbitrary narration (not cached). Returns audio/mpeg."""
    _require_auth(authorization)
    v = voice.strip() or _TTS_DEFAULT_VOICE
    if text.strip():
        body = text.strip()
        cache_key = None
    else:
        err = _validate_public_url(url)
        if err:
            return JSONResponse({"error": err, "url": url}, status_code=400)
        conn = _db()
        row = conn.execute("SELECT audio FROM tts_cache WHERE url=?", (url,)).fetchone()
        conn.close()
        if row:
            return Response(content=row[0], media_type="audio/mpeg",
                            headers={"Cache-Control": "public, max-age=2592000, immutable"})
        res = _fetch_article(url, anon=anon)
        body = (res or {}).get("content") or ""
        if not body:
            return JSONResponse({"error": res.get("error", "no content extracted"),
                                 "url": url}, status_code=502)
        cache_key = url
    # edge-tts has a per-request length ceiling; chunk to keep it fast.
    import asyncio
    body = body.strip()
    if len(body) > 9000:
        body = body[:9000]
    try:
        import edge_tts
        communicate = edge_tts.Communicate(body, v)
        audio = asyncio.run(_tts_collect(communicate))
    except Exception as e:
        log.warning("tts failed: %s", e)
        return JSONResponse({"error": f"tts failed: {e}"}, status_code=502)
    if cache_key:
        conn = _db()
        conn.execute("INSERT OR REPLACE INTO tts_cache VALUES (?,?,?,?)",
                     (cache_key, audio, v, int(time.time())))
        conn.commit(); conn.close()
    return Response(content=audio, media_type="audio/mpeg",
                    headers={"Cache-Control": "public, max-age=2592000, immutable"})

async def _tts_collect(communicate):
    buf = bytearray()
    async for chunk in communicate.stream():
        if chunk["type"] == "audio":
            buf.extend(chunk["data"])
    return bytes(buf)
