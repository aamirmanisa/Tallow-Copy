-- Atlas auth schema — stage 1.
-- SQLite. Constraints do the enforcing; application checks are for messaging, not for safety.
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS users (
  id            INTEGER PRIMARY KEY,
  email_norm    TEXT    NOT NULL UNIQUE,      -- lower(trim(email)); uniqueness is the DB's job
  display_name  TEXT    NOT NULL,
  argon2_hash   TEXT    NOT NULL,             -- PHC string: $argon2id$v=19$m=65536,t=3,p=1$...
  role          TEXT    NOT NULL CHECK (role IN ('owner','admin','viewer')),
  created_at    TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
  last_login_at TEXT,
  failed_count  INTEGER NOT NULL DEFAULT 0,
  locked_until  TEXT,
  totp_secret   TEXT                          -- reserved; nullable
);

-- Exactly one owner may exist. Enforced here, not in a route handler.
CREATE UNIQUE INDEX IF NOT EXISTS one_owner ON users(role) WHERE role = 'owner';

CREATE TABLE IF NOT EXISTS sessions (
  id           INTEGER PRIMARY KEY,
  user_id      INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  token_hash   TEXT    NOT NULL UNIQUE,       -- SHA-256 of the opaque token; the token itself is never stored
  created_at   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
  last_seen_at TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
  expires_at   TEXT    NOT NULL,              -- absolute cap (7d)
  rotated_from INTEGER REFERENCES sessions(id) ON DELETE SET NULL,
  revoked_at   TEXT
);
CREATE INDEX IF NOT EXISTS sessions_live ON sessions(user_id, revoked_at, expires_at);

-- Audit: what happened, never the secret. No passwords, no tokens, no request bodies.
CREATE TABLE IF NOT EXISTS auth_audit (
  id         INTEGER PRIMARY KEY,
  at         TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
  event      TEXT NOT NULL CHECK (event IN ('register','login_ok','login_fail','lockout','logout','rotate','admin_seed')),
  user_id    INTEGER REFERENCES users(id) ON DELETE SET NULL,
  ip_hash    TEXT,                            -- salted hash, not a raw address
  detail     TEXT                             -- bounded, non-sensitive (e.g. 'bad_password')
);

CREATE TABLE IF NOT EXISTS invites (
  id         INTEGER PRIMARY KEY,
  code_hash  TEXT NOT NULL UNIQUE,          -- sha256(code + pepper); the code itself is never stored
  code_hint  TEXT NOT NULL,                 -- first 8 chars, for tracking in the panel only
  created_by INTEGER REFERENCES users(id) ON DELETE SET NULL,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
  expires_at TEXT NOT NULL,
  used_at    TEXT,
  used_by    INTEGER REFERENCES users(id) ON DELETE SET NULL,
  revoked_at TEXT,
  note       TEXT
);
CREATE INDEX IF NOT EXISTS invites_state ON invites(used_at, revoked_at, expires_at);
