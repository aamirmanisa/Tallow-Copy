# Production front-door snapshot — 2026-11-01

Files pulled from `root@204.168.219.219:/opt/atlas/frontend/` at 02:5x CDT on 2026-11-01,
immediately after the owner-approved AA + accessibility pass, including the
stacked-form submit button width. md5s verified on copy (`md5sum -c`: 8/8 OK).

These are the exact bytes serving https://atlas.manisahome.com (asset hash `cf2fc41ed754`'s
predecessors). They were never tracked in git before this snapshot; server-side `.bak-*` files
are the only other copies.

| File | md5 |
|---|---|
| assets/shell-v2.css | eea62ca366259ce92301b3d7b65899a1 |
| assets/store-calendar.css | 334c3116e2969b17122067421e4e03e4 |
| assets/atlas-utils.css | 381eda054e4a6d114fc8094d450f3a73 |
| templates/shell.html | 836beff396e263f38aceeced308a0d08 |
| templates/dashboard.html | ca78edb075945c85ad301696f7601ec5 |
| templates/dashboard_v2.html | 253194d94108b65259a4953fb6df7b9e |
| app.py | 90a751d7437551ba058fba031a5163b0 |
| shellpage_v2.py | b69ef64b315994481b649007e549ce60 |

Deploy is still `systemctl restart atlas-frontend` after editing `/opt/atlas/frontend/`; this
snapshot is recovery/review material, not a deploy source. Restoring it wholesale would roll back
anything shipped after 2026-11-01.

## Archived 2026-11-04

Moved from Atlas/frontend-snapshot-2026-11-01 to Atlas/archive/ and archived out of the live tree.
Not deployed and never was. The "Manisa Home" brand string was removed from three files
(shellpage_v2.py, templates/dashboard.html, templates/shell.html) per the owner's instruction that
no Manisa/Aamir naming appears in Atlas branding, so the md5s in the table above no longer match
those three files. Everything else is byte-identical to the 2026-11-01 capture.

The captions/URLs in this manifest still reference atlas.manisahome.com: the domain was explicitly
left in place.
