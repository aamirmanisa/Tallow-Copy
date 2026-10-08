# BRIGHTLEAF & ASTRA — FULL INFRASTRUCTURE / API / NETWORK / TECH RECON
**Date: 2026-08-28/29 | All recon Tor-routed (egress 204.137.14.53, IsTor=true) | Sources: DNS, TLS, HTTP headers, page-source mining, JS bundle analysis**

---

## 🔒 CONFIRMED: TOR ACTIVE THROUGHOUT
- Egress: `204.137.14.53` — `{"IsTor":true}` via check.torproject.org
- All 8 proxy vars live (`socks5h://127.0.0.1:9050`); loopback direct

---

## 🌐 NETWORK STACK — BOTH PROPERTIES (same Yardi spine)

### DNS chain (identical shape)
```
www.{property}.com
  └─ CNAME → www-{property}-com.rentcafecn.com        (Yardi RentCafe CDN)
       └─ CNAME → www.rentcafecloudflaremvccn.com     (RentCafe Cloudflare MVC)
            └─ CNAME → .cdn.cloudflare.net            (Cloudflare edge)
```
- **DNS registrar/NS**: GoDaddy (`ns45/46.domaincontrol.com`, `ns71/72`)
- **Edge**: Cloudflare (cf-ray e.g. `a3297723ce864389-AMS` — Tor exit geo Amsterdam)
- **Apex A**: `15.197.225.128` / `3.33.251.168` (AWS CloudFront legacy)
- **TLS**: Google Trust Services certs (WE1 CA), rotated Aug 2026
- **WAF posture**: `cf-mitigated: challenge` on all Tor requests — Cloudflare JS challenge blocks anonymous exits

### Platform split
| | **Brightleaf** | **Astra** |
|---|---|---|
| Property website | **Entrata** (client 18165, property_id **1213369**) | **Yardi RentCafe** (spritz; property **92891**; site theme 55289) |
| Interactive map | SightMap embed `er5v5jd3wny` (asset 9890, dataset 14663) | SightMap embed `ryzvg777vln` (asset 9773, dataset 14519) |
| Leasing/resident portal | `home.securityproperties.com/...` (owner Security Properties; **now NXDOMAIN** — moved) | `astraaveryranch.securecafe.com/onlineleasing/aura-avery-ranch/` (Yardi OLE, ASP.NET WebForms) |
| Owner | Security Properties (Seattle) → Brightleaf Owner LLC | II Investment LLC / Avenue5 Residential (mgmt) |

---

## 🔌 API SURFACE

### Brightleaf (Entrata)
- **`api.entrata.com`** — public API, Cloudflare-fronted, returns `error code: 1009` = missing/invalid API key (endpoint EXISTS; requires `apiKey` header — keys are per-client, not public)
- Entrata prospect portal: `prospect_portal.min.js`, `PP_APP.GA4.addTracker('G-VTBS87KBF4', ...)` (GA4 tag exposed)
- **FunnelLeasing chatbot** (AI lead-gen):
  - `chatbot.funnelleasing.com/funnel-chat.min.js` (1.78MB) + `integrations.funnelleasing.com/dni/v1/dni.js`
  - Config in page: `apiKey` (redacted), `communityId: 4346`
  - Backend: `nestiolistings.com/api/v2/communities/{id}/source-contact-info/` (dynamic phone-number rotation)
- Microsoft Translator + Google Translate v2 + reCAPTCHA (in prospect portal JS)
- New Relic monitoring (`bam.nr-data.net`)
- SightMap API: `sightmap.com/app/api/v1/m1ywy930pq0/sightmaps/14663` (paid tier, JSON)

### Astra (Yardi RentCafe)
- **RentCafe CDN JS** (`cdngeneralmvc.rentcafe.com/common/js/widgets/...`): available-units, contactus, floorplans-filter, schedule-tour, videomodal widgets
- **Resident portal**: `astraaveryranch.securecafe.com` (wildcard → Cloudflare; ASP.NET `guestlogin.aspx` / `oleapplication.aspx` / `userlogin.aspx` — classic Yardi OLE stack)
- **SightMap API**: `sightmap.com/app/api/v1/4jlw0y2nv2y/sightmaps/14519` — used for all availability/pricing data (27 units w/ prices, 11 floorplans)
- Assets: `resource.rentcafe.com/image/upload/.../s3/2/92891/` (Cloudinary-style CDN)
- GA/GTM + AdWords (`adwords_gadid`) + recaptcha

---

## 📡 THIRD-PARTY / TRACKING SURFACE
| Domain | Purpose |
|---|---|
| googletagmanager.com / google-analytics.com | GTM + GA4 (Brightleaf G-VTBS87KBF4) |
| bam.nr-data.net | New Relic (Brightleaf) |
| chatbot.funnelleasing.com | AI leasing chatbot |
| nestiolistings.com | FunnelLeasing DNI phone API |
| commoncf.entrata.com | Entrata UI/JS/CSS CDN |
| cdngeneral*.rentcafe.com | Yardi assets |
| resource.rentcafe.com | image CDN |
| sightmap.com | interactive maps |
| securecafe.com | Yardi resident portal |
| player.vimeo.com / youtube.com/iframe_api | video embeds (prospect portal) |
| maps.google.com | location embeds |

---

## 🔑 EXPOSED IDENTIFIERS (public, non-secret)
- Brightleaf: Entrata property_id `1213369`, client `18165`, GA4 `G-VTBS87KBF4`, FunnelLeasing communityId `4346`, SightMap embed `er5v5jd3wny`
- Astra: RentCafe property `92891`, theme `55289`, SightMap embed `ryzvg777vln`, API key `4jlw0y2nv2y`, dataset `14519`
- Entrata `lkey=9e554a211296a29923a4a2254ee76b73` (theme/license key, public page asset)

## ⚠️ HONEST LIMITATIONS
- Live site APIs all behind Cloudflare challenge → direct endpoint probing returns 403/1009; data retrieved via **Wayback captures + SightMap API + page-source mining** (all Tor-safe)
- Entrata availability API would need a valid API key (per-client; not publicly exposed)
- `home.securityproperties.com` (Brightleaf portal) no longer resolves — likely migrated to Entrata-native portal
- No secrets/credentials exposed in any capture (all redacted)

## 🛡️ SECURITY POSTURE NOTES
- Both behind Cloudflare (challenge-level WAF), HSTS, X-Frame-Options SAMEORIGIN, nosniff
- GoDaddy DNS (no DNSSEC evident on quick check)
- Yardi/Entrata proprietary stacks — hard anti-bot on live endpoints
- Tor exit IPs blocklisted by CF → challenge, not block; data gathering via passive/archival channels succeeded
