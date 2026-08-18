# Security Hardening Feasibility Evidence

Date: 2026-04-28
Scope: HackTheCart security checklist feasibility for:
- `Argon2id password hashing live`
- `TLS 1.3 with PQC hybrid enabled`

## Current Evidence Snapshot

### 1) Argon2id in live auth flows

Status: **Not evidenced in live auth paths**

Evidence:
- Auth routes are passwordless (`passkey` + `magic-link`) and do not expose password endpoints: `hackthecart/api/src/auth/routes.rs:4`.
- Login/session issuance in auth handlers returns a `session_token` after passkey/magic-link flows: `hackthecart/api/src/auth/routes.rs:100`, `hackthecart/api/src/auth/routes.rs:134`, `hackthecart/api/src/auth/routes.rs:283`.
- User creation in magic-link verify only inserts `email` and `created_at`: `hackthecart/api/src/auth/routes.rs:265`.
- Session tokens are hashed with SHA-256, not Argon2id: `hackthecart/api/src/auth/sessions.rs:205`, `hackthecart/api/src/auth/sessions.rs:206`.
- Schema includes a `password_hash` column comment mentioning Argon2id, but this is schema-level metadata, not runtime proof: `hackthecart/schema/postgres/04_users_households_pg.sql:10`.
- Cargo manifests/lockfiles for HackTheCart API do not currently reference an `argon2` crate (`hackthecart/Cargo.toml`, `hackthecart/Cargo.lock`, `hackthecart/api/Cargo.toml`).

Feasibility note:
- With current passwordless auth architecture, checklist language tied specifically to "password hashing live" is not directly satisfiable without adding password auth flows or re-scoping the control statement.

### 2) TLS/PQC evidencing via docs/config

Status: **Partially evidenced for TLS, not evidenced for PQC hybrid**

Evidence:
- API process binds plain TCP (`0.0.0.0:8080`), indicating TLS termination is handled upstream: `hackthecart/api/src/config.rs:51`, `hackthecart/api/src/main.rs:58`.
- Nginx reverse-proxy config explicitly enables `TLSv1.2 TLSv1.3` (not TLS1.3-only): `hackthecart/infra/nginx/hackthecart.conf:27`, `hackthecart/infra/nginx/hackthecart.conf:68`.
- Caddy config has TLS blocks and HTTP/1-2-3 protocol settings, but no explicit PQC curve/hybrid directive: `hackthecart/infra/caddy/Caddyfile:13`, `hackthecart/infra/caddy/Caddyfile:74`, `hackthecart/infra/caddy/Caddyfile:82`.
- Legal/marketing docs claim ML-KEM hybrid use: `hackthecart/legal/PRIVACY_POLICY.md:110`, `hackthecart/growth/SHOW_HN_POST.md:51`.

Feasibility note:
- Repository config supports evidencing "TLS termination exists" and "TLS 1.3 allowed", but does not currently provide direct, auditable proof of PQC hybrid negotiation from deployment config alone.

## Implemented in this workspace

- Added auth surface regression test to keep password routes absent and passwordless routes present:
  - `hackthecart/api/tests/route_auth_passwordless_surface.rs`

## Recommended next repo-feasible follow-ups (not applied here)

1. Add deployment verification artifacts (command output snapshots) proving negotiated TLS version and key exchange group from production endpoints.
2. If checklist language must stay as-is, implement explicit password auth flows backed by Argon2id; otherwise, reword control to match passwordless architecture and cryptographic controls actually in use.
