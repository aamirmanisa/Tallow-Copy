# Atlas — agent orientation

Read this first. It is the whole briefing; everything else is detail.

## What this is
A Texas convenience-store intelligence site at `https://atlas.manisahome.com`.
2,471 store locations, live sales feed, map-first dashboard, invite-only auth.

## Layout
- `auth/` — FastAPI-free Python auth service (register/login/OTP/admin), tests, schema
- `mockups/` — static design studies (inert, not deployed)
- `ops/` — domain enablement and server scripts
- `qa/` — verification scripts and screenshots
- `docs/` — design and architecture notes
- `agents/` — five scoped agent workspaces (memory, soul, skills each)

## Two deploy flows — pick the right one

The public pages and the auth service ship separately. Shipping the wrong one silently changes nothing.
Verified 2026-10-30 — see `docs/front-door-2026-10-30.md`.
**Re-verified 2026-10-31: this file was stale on the page front door. Section A is corrected below.**

### A. Pages (the public site)
**The front door is the running `atlas-frontend` app on `127.0.0.1:8101`**, reverse-proxied by the
catch-all `handle { reverse_proxy 127.0.0.1:8101 }` in `/etc/caddy/atlas.caddy` (imported from
`/etc/caddy/Caddyfile`). Its sources live in `/opt/atlas/frontend/` — `app.py`, `shellpage_v2.py`,
`dashboard_v2.py`, `templates/`, `assets/`. Apply a change with `systemctl restart atlas-frontend`.

Prove the door before editing it:
- `systemctl is-active atlas-frontend` → `active`
- `grep -n reverse_proxy /etc/caddy/atlas.caddy` → the `8101` catch-all
- fetch a public page and check it carries the live asset hash

Assets are cache-busted by a content hash (`shellpage_v2._v()` → `?v=<sha1>`) computed over
`shell-v2.css`, `shell-v2.js`, `fonts.css`. `/assets/` is served `max-age=86400`, so **an edit only
takes effect after a restart rotates that hash** — otherwise the browser pins the old bytes and the
fix appears not to work.

A page is verified only when `cf-cache-status: DYNAMIC` (you are reading origin) and the measured
geometry agrees, not when `curl` returns 200.

The static build under `mockups/atlas-rebuild-2026-10-30/` (`build.py`, `pages_a.py`, `pages_b.py`,
`data/fleet.json`) shipping to `/opt/atlas/site` was the **previous** front door and is no longer
wired into the vhost. Running `build.py` and shipping to `/opt/atlas/site` publishes nothing.
`artifacts/txstore/web-astro/dist` and `Atlas/frontend/templates/` are also not the front door.

### B. Auth (login / OTP / admin / `/api/*` gate)
1. edit under `Atlas/auth/`
2. `tar czf - -C auth . | ~/.local/bin/hn 'tar xzf - -C /opt/atlas/auth && systemctl restart atlas-auth'`
3. prove it: `curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:8092/login`
Static assets must be added to the whitelist in `app.py` or they 302 to login — this has bitten twice.

Search, the contact form, CSV export, per-store detail pages and a real 404 **are** live routes in
`app.py` (verified 2026-10-31: `/search`, `/contact`, `/export`, `/store/<cc>_<sid>/` all return 200;
an unknown path returns a genuine 404). They are page code — fix them in `/opt/atlas/frontend/`, not
in the static build.

## Tests (the only definition of "works")
```
cd /opt/atlas/auth
python3 test_stage1.py   # data layer        9 gates
python3 test_stage3.py   # seed/idle/rate    4 gates
python3 test_stage4.py   # invites           6 gates
python3 test_stage6.py   # TOTP              6 gates
python3 test_stage7.py   # crypto hardening  4 gates
python3 test_stage5.py   # admin panel       9 gates (needs a temp instance on :8094)
```

## Rules
- **THE DESIGN IS LOCKED (owner, 2026-10-30).** "Warm Tactile Editorial" v2.6. Authoritative reference:
  `design-system/atlas-design-locked.html` (md5 `e571870d99a44c79d873d309fe1cdf0b`). Never redesign,
  restyle, re-theme or swap templates. Wiring adds behaviour behind this design — never a visual change.
  If a fix appears to need a design change, stop and ask the owner.
- Reply in English. One exact cause per failure, not a menu of guesses.
- A check that did not run is UNKNOWN, never "clean".
- Never handle secrets. Key names and paths only.
- Production changes are additive; the vault is add-only.
- DNS/TLS: Cloudflare must be Full (strict); the origin holds a real Let's Encrypt cert.

## Where the truth lives
- Runtime: `/opt/atlas/auth` on `204.168.219.219`, service `atlas-auth`
- Database: `/var/lib/atlas/atlas.db` (0600, root)
- Secrets: `/etc/atlas-auth.env` (0600) — never read aloud, never copy
