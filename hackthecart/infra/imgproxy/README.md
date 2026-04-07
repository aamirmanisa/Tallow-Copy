# HackTheCart imgproxy

On-the-fly image processing in front of retailer image hosts.

## What it does

- **Proxies retailer images through your CDN.** HackTheCart never hot-links to
  Walmart / Target / Kroger / HEB / Sam's / Costco directly — every image
  goes through this service so we control caching, headers, and bandwidth.
- **Auto AVIF / WebP conversion.** `IMGPROXY_ENFORCE_AVIF` and
  `IMGPROXY_ENFORCE_WEBP` pick the best format the client supports.
- **Reduces image bandwidth 70-90%** vs the original retailer JPEGs / PNGs.
- **URL signing prevents abuse.** Set `IMGPROXY_KEY` and `IMGPROXY_SALT`
  to non-empty hex values in production and switch the URL builder from
  `/insecure/...` to signed URLs.
- **Allowed-sources whitelist.** `IMGPROXY_ALLOWED_SOURCES` restricts the
  proxy to known retailer hosts so it cannot be used as an open relay.

## Run

```bash
cd hackthecart/infra/imgproxy
docker compose up -d
```

The proxy will listen on `:8080`. In production, put it behind your CDN
(Cloudflare / Bunny / Fastly) at `img.hackthecart.app`.

## Generate signing secrets (production)

```bash
openssl rand -hex 32   # IMGPROXY_KEY
openssl rand -hex 32   # IMGPROXY_SALT
```

Then update `config.env` and restart.

## URL format

Insecure (dev):

```
https://img.hackthecart.app/insecure/resize:fit:400:400/format:avif/<base64url(source_url)>
```

The frontend builds these URLs via `hackthecart/web/src/lib/image.ts`.
