# Atlas front door — re-verified 2026-10-31

**Live site is a Python application (`atlas-frontend`) behind Caddy — not a static file server.**

> Superseded. The 2026-10-30 version of this document claimed the front door was
> `file_server` over `/opt/atlas/site` and that `atlas-frontend` was stopped. Both were
> false by 2026-10-31. The structural "consequences" it listed were also all wrong.

- Front door: `atlas-frontend` on `127.0.0.1:8101`, catch-all
  `handle { reverse_proxy 127.0.0.1:8101 }` in `/etc/caddy/atlas.caddy`
  (imported from `/etc/caddy/Caddyfile`).
- Sources: `/opt/atlas/frontend/` — `app.py`, `shellpage_v2.py`, `dashboard_v2.py`,
  `templates/`, `assets/`.
- Apply a change with `systemctl restart atlas-frontend`.
- Host `204.168.219.219`, reached as `hn`.

## Evidence (measured, not inferred)

| Check | Result |
|---|---|
| `systemctl is-active atlas-frontend` | `active` |
| `grep reverse_proxy /etc/caddy/atlas.caddy` | catch-all `handle { reverse_proxy 127.0.0.1:8101 }` |
| Public page asset hash | matches the hash `:8101` currently emits (`shellpage_v2._v()`) |
| `cf-cache-status` on page + assets | `DYNAMIC` → reading origin bytes, not Cloudflare cache |

## What is NOT the front door

| Candidate | Status |
|---|---|
| `/opt/atlas/site` (static build) | previous door; **no longer wired into the vhost** |
| `Atlas/mockups/atlas-rebuild-2026-10-30/` + `build.py` | local build for that previous door; shipping it publishes nothing |
| `artifacts/txstore/web-astro/dist` | not served; retained tree |
| `Atlas/frontend/templates/*.html` | local copies; the served ones are `/opt/atlas/frontend/templates/` |
| `Atlas/api/svc-rust` / `main.rs` | healthy on `:8093` but off the request path for pages |
| Auth (`atlas-auth`, `:8092`) | only the `/login`, `/register`, `/account`, `/admin`, `/api/*` gate |

## Dynamic routes DO exist (correcting the 2026-10-30 doc)

Measured 2026-10-31 against `https://atlas.manisahome.com`:

| Route | 2026-10-30 claim | Measured 2026-10-31 |
|---|---|---|
| `/search?q=mart` | identical rows; no route reads `q` | **200**, 6,754 B with a query vs 5,381 B without — `q` is read |
| `POST /contact` | 405 | **303** (handled, redirects) |
| `/export` | 404 page | **200** |
| `/store/<cc>_<sid>/` | 404 page w/ HTTP 200 for 49 of 50 | **200**, real store page (trailing slash required) |
| unknown path | `/404/index.html` with HTTP 200 | **genuine 404** |

So search, the contact form, CSV export, store detail and a real 404 are page code in
`app.py`. Fix them in `/opt/atlas/frontend/`, not in the static build.

## Correct deploy flow

```
# edit under /opt/atlas/frontend/ (or ship the local copy of Atlas/frontend/ there)
systemctl restart atlas-frontend

# prove it
systemctl is-active atlas-frontend
curl -s https://atlas.manisahome.com/ | grep -o 'shell-v2.css?v=[a-f0-9]*'
curl -sI https://atlas.manisahome.com/ | grep cf-cache-status   # expect DYNAMIC
```

`/assets/` is served `max-age=86400`, so an asset edit only takes effect once the restart
rotates the content hash in `?v=`. Without that, the browser pins the old bytes and the fix
looks like it did nothing.

Auth ships separately: `tar czf - -C auth . | hn 'tar xzf - -C /opt/atlas/auth && systemctl restart atlas-auth'`.
