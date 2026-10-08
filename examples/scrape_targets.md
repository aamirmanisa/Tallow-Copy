# Scrape Targets — SMB Deal Sourcing

Tracks every site feeding the deal pipeline. Tier 1 = confirmed in target HTML.
Tier 2+ = inferred SMB-for-sale universe (sources SMB Deal Hunter curates from but never names).

Difficulty: 🟢 easy (plain fetch) · 🟡 medium (TLS/headers) · 🔴 hard (browser + residential proxy)

## Tier 1 — SMB Deal Hunter own surfaces (CONFIRMED)
| Site | Endpoint | Difficulty | Notes |
|------|----------|-----------|-------|
| smbdealhunter.xyz | `/sitemap.xml` | 🟢 | index of all posts |
| smbdealhunter.xyz | `/p/*` | 🟢 | newsletter deal posts; deal fields here |
| app.smbdealhunter.xyz | `/item-detail?recordId=*` | 🟡 | Softr detail pages, Airtable-backed |
| app.smbdealhunter.xyz | `/all-listings` | 🟡 | JS-rendered, Airtable feed (private base) |

Scraper exists: `examples/smbdealhunter_scraper.tl`

## Tier 2 — on-market marketplaces (general SMB)
| Site | Difficulty | Notes |
|------|-----------|-------|
| bizbuysell.com | 🟡 | biggest US listing site |
| bizquest.com | 🟡 | sister to bizbuysell |
| businessesforsale.com | 🟡 | global |
| businessbroker.net | 🟢 | |
| dealstream.com | 🟢 | |
| loopnet.com | 🔴 | CoStar, heavy anti-bot |
| synergybb.com | 🟢 | broker network |
| sunbeltnetwork.com | 🟡 | many regional sub-sites |
| tworld.com (Transworld) | 🟡 | |
| murphybusiness.com | 🟢 | |

## Tier 2b — commercial real estate (CRE)
| Site | Endpoint | Difficulty | Notes |
|------|----------|-----------|-------|
| crexi.com | `api.crexi.com` (JSON) | 🔴 | PerimeterX/HUMAN + Cloudflare; browser solve PX -> replay `_px3` token on API; residential proxy mandatory |
| loopnet.com | — | 🔴 | see Tier 2 |

## Tier 3 — online / digital business
| Site | Difficulty | Notes |
|------|-----------|-------|
| flippa.com | 🟡 | has API |
| empireflippers.com | 🟢 | |
| quietlight.com | 🟢 | |
| acquire.com | 🔴 | login-gated, need account |
| axial.net | 🔴 | gated M&A network, need account |

## Tier 4 — competitor deal newsletters
| Site | Difficulty | Notes |
|------|-----------|-------|
| smbdealexchange.com | 🟢 | |
| hunterequitypartners.com | 🟢 | Helen Guo own fund |

## Open decisions
1. Geo scope — US-only or global?
2. Gated sites (acquire.com, axial.net) — provision accounts?
3. Proxy budget — residential pool needed for 🔴 tier (crexi, loopnet, acquire).

## @legal note
Public listings -> `basis: .public_data` (hiQ v. LinkedIn). ToS-forbidden sites
(crexi, loopnet) = civil risk only if data public. Set `robots_txt` per site, document basis.
