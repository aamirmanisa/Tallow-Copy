# Atlas auth — build plan

Decision on record: **one login**. The app owns authentication; the Caddy `basic_auth`
guard (`console_auth_guard`) is removed from this site at cutover. TLS, HSTS and security
headers stay at the edge.

## Stages (each verified before the next starts)

**Stage 1 — data layer.** `schema.sql` applied to `/var/lib/atlas/atlas.db`; Argon2id
(m=64 MiB, t=3, p=1) hashing and verification; the test suite below. No HTTP surface yet.

**Stage 2 — endpoints & sessions.** `POST /auth/register`, `POST /auth/login`,
`POST /auth/logout`, `GET /auth/me`. Opaque 256-bit session tokens stored SHA-256-hashed,
rotated on login and on role change.

**Stage 3 — admin seed & hardening.** Owner row seeded from `/etc/atlas-auth.env`; CSP,
HSTS, CSRF double-submit; rate limits; audit wiring; Caddy guard removed and the site
switched to app auth.

## Non-negotiables

- The role column is server-authoritative. No route accepts a client-supplied role.
- Login performs a hash comparison even for unknown emails (fixed dummy hash) and returns
  one generic 401 — identical body and timing for both failure modes.
- Registration never reveals whether an email exists; the unique index is the real guard.
- Tokens: 256-bit CSPRNG, `HttpOnly; Secure; SameSite=Lax`, hashed at rest, revocable.
- Audit rows carry event, hashed IP and a bounded detail code — never a secret or PII body.
- Nothing ships to the live hostname until stage 3 passes.

## Test checklist (stage 1 gates)

- [ ] duplicate email rejected by the unique index, not by a pre-check race
- [ ] second `owner` row impossible (partial unique index)
- [ ] Argon2 PHC string round-trips; wrong password fails; tampered hash fails closed
- [ ] hash parameters validated on read; legacy/weak params trigger rehash
- [ ] no password, token or email appears in any log line or audit row
- [ ] schema applies idempotently (`IF NOT EXISTS`) to a fresh and to an existing DB
