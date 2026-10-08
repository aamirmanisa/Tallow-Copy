#!/usr/bin/env python3
"""Legitimate anonymous recon of Modisoft CRM public surface (via Tor).

Probes for ACCIDENTALLY-EXPOSED endpoints that need NO login:
- OpenAPI/Swagger docs, actuator/health, version endpoints
- API route listing, static config/dir exposure
- Whether the login POST endpoint leaks behavior (no creds used)
Does NOT attempt auth bypass, password guessing, or reading other users' data.
Read-only; egress verified Tor.
"""
import subprocess, os, json, sys

env = dict(os.environ)
env.update({
    'ALL_PROXY': 'socks5h://127.0.0.1:9050',
    'HTTP_PROXY': 'socks5h://127.0.0.1:9050',
    'HTTPS_PROXY': 'socks5h://127.0.0.1:9050',
})

HOST = 'crm.modisoft.com'
PATHS = [
    '/swagger', '/swagger/index.html', '/swagger/v1/swagger.json', '/swagger/v2/swagger.json',
    '/swagger.json', '/openapi.json', '/api-docs', '/api/swagger', '/v1/swagger.json',
    '/actuator', '/actuator/health', '/actuator/env', '/health', '/healthz', '/version',
    '/api', '/api/', '/api/health', '/graphql', '/api/config', '/config.json',
    '/robots.txt', '/sitemap.xml', '/.env', '/web.config', '/appsettings.json',
    '/lib', '/js/site.js', '/api/values', '/home', '/privacy', '/terms',
]

# verify egress
r = subprocess.run(['curl', '-s', '--max-time', '12', 'https://check.torproject.org/api/ip'],
                   capture_output=True, text=True, env=env)
try:
    ipinfo = json.loads(r.stdout)
    print(f"[opsec] IsTor={ipinfo.get('IsTor')} exit={ipinfo.get('IP')}")
    if not ipinfo.get('IsTor'):
        print("!! NOT TOR — abort"); sys.exit(2)
except Exception:
    print("!! could not verify egress"); sys.exit(2)

print(f"\n=== Modisoft CRM surface scan ({HOST}) ===")
for p in PATHS:
    url = f'https://{HOST}{p}'
    rr = subprocess.run(['curl', '-s', '--max-time', '15', '-o', '/dev/null',
                         '-w', '%{http_code}', url], capture_output=True, text=True, env=env)
    code = rr.stdout.strip()
    if code not in ('404', '000'):
        print(f"  [{code}] {p}")
    # else: quietly skip 404s

print("\n=== login endpoint behavior (no creds) ===")
rr = subprocess.run(['curl', '-s', '--max-time', '15', '-X', 'POST',
                     '-H', 'Content-Type: application/json',
                     '-d', '{}',
                     '-w', '\nHTTP:%{http_code}',
                     f'https://{HOST}/'], capture_output=True, text=True, env=env)
print("POST / with empty body:", rr.stdout[-300:])
