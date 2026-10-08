# Quik Food Store — Tallow scrape capability check

Date run: 2026-07-16
Working directory: `/mnt/Personal/Nixe`

## Question

Can we use Tallow's scraping/runtime technology to collect anything about businesses/services inside **Quik Food Store** at/near `1103 Lathrop St Ste A, Houston, TX 77020`?

## Short answer

**Yes, partially.** Tallow can scrape several public-source layers that are useful for Quik Food Store and its in-store/co-located services:

- OpenStreetMap / Nominatim POI record for `Quik Food Store`
- Harris County ArcGIS parcel endpoint for the `1103 Lathrop` parcel
- Orlandi Valuta / Western Union location-page shell for the co-located money-transfer service
- TABC public inquiry landing/system pages for alcohol-license follow-up

Tallow's local browser runtime can navigate to Google Maps (`nav=200`), but its headless page text extraction returned essentially empty text for the Google Maps listing in this run. For Google Maps listing details, the Hermes browser tool worked better than Tallow's browser in the current environment.

## Tallow scripts created/tested

| Script | Purpose | Result |
|---|---|---|
| `/mnt/Personal/Nixe/scripts/quik_food_store_tallow_probe.tl` | Quick HTTP batch + public-source probe | Ran successfully; HTTP batch returned statuses and response metadata; individual `http.get` sources worked. |
| `/mnt/Personal/Nixe/scripts/quik_tallow_artifact_probe.tl` | Save scrape artifacts to disk | `check passed`; `run` succeeded; audit says `COMPLIANT`. |
| `/mnt/Personal/Nixe/scripts/quik_google_maps_browser_probe.tl` | Test Tallow browser against Google Maps Quik listing | Browser nav returned `200`, title `Google Maps`, but body text was empty/near-empty and JS extraction hit a string-interpolation issue. Treat Google Maps via Tallow as not reliable yet. |

## Artifacts saved

Directory:

`/mnt/Personal/Nixe/artifacts/quik_tallow_probe/`

| Artifact | Status | Size / evidence |
|---|---:|---|
| `nominatim_quik.json` | `200` | 812 bytes; contains Quik Food Store POI. |
| `harris_parcel_1103.json` | `200` | 6,257 bytes; contains `0533290000001` / LIEN SANDRA BUI / 1103 Lathrop parcel. |
| `orlandi_1103_lathrop.html` | `200` | Tallow capped/saved 1,048,576 bytes from Orlandi/Western Union location page. |
| `tabc_public_inquiry.html` | `200` | 30,620 bytes; TABC Public Inquiry system landing page. |
| `overpass_quik.json` | `406` | 371-byte Overpass error; Tallow POST body/content handling needs adjustment or Python fallback for Overpass. |

## Confirmed scrape results from Tallow artifacts

### 1. Quik Food Store POI via Nominatim

Artifact: `artifacts/quik_tallow_probe/nominatim_quik.json`

Extracted record:

```json
{
  "osm_type": "node",
  "osm_id": 10925049423,
  "lat": "29.7692086",
  "lon": "-95.3009047",
  "category": "shop",
  "type": "convenience",
  "name": "Quik Food Store",
  "display_name": "Quik Food Store, 1102, Lathrop Street, Denver Harbor, Houston, Harris County, Texas, 77020, United States",
  "address": {
    "shop": "Quik Food Store",
    "house_number": "1102",
    "road": "Lathrop Street",
    "city": "Houston",
    "county": "Harris County",
    "state": "Texas",
    "postcode": "77020"
  },
  "extratags": {
    "check_date": "2023-05-24"
  }
}
```

This confirms Tallow can collect the OSM/Nominatim POI, but it preserves the known `1102` vs Google `1103 Ste A` conflict.

### 2. 1103 Lathrop parcel via Harris County ArcGIS

Artifact: `artifacts/quik_tallow_probe/harris_parcel_1103.json`

Extracted parcel feature:

```json
{
  "HCAD_NUM": "0533290000001",
  "acct_num": "0533290000001",
  "owner_name_1": "LIEN SANDRA BUI",
  "site_str_num": 1103,
  "site_str_name": "LATHROP",
  "site_str_sfx": "ST",
  "site_city": "HOUSTON",
  "site_zip": "77020",
  "mail_addr_1": "2207 WINDY MEADOW DR",
  "mail_city": "SUGAR LAND",
  "mail_state": "TX",
  "mail_zip": "77478-4335",
  "total_market_val": 273963,
  "total_appraised_val": 273963,
  "new_owner_date": 596073600000,
  "land_use": "8002",
  "state_class": "F1",
  "legal_dscr_1": "LT 1 BLK 27",
  "legal_dscr_2": "LIBERTY HEIGHTS SEC 3",
  "land_sqft": 9997,
  "acreage_1": 0.2295,
  "tax_year": "2025"
}
```

This is not a Quik legal-entity record, but it anchors the Google-listed suite address to the known commercial parcel.

### 3. Orlandi Valuta / Western Union page

Artifact: `artifacts/quik_tallow_probe/orlandi_1103_lathrop.html`

Tallow successfully fetched the public Orlandi/Western Union page URL:

`https://locations.orlandivaluta.com/tx/houston/1103-lathrop-st-ste-a`

The saved HTML is large and app-rendered. Text search found generic Western Union / Orlandi legal content and many Western Union references, but the first-pass raw HTML did **not** expose a clean `Quick Food Store` / address block. This source is still scrapeable, but likely needs one of:

- browser rendering with Tallow page evaluation,
- parsing embedded Next.js/dehydrated app state,
- or discovering the underlying location API endpoint from JS bundles.

### 4. TABC Public Inquiry

Artifact: `artifacts/quik_tallow_probe/tabc_public_inquiry.html`

Tallow fetched the TABC Public Inquiry system landing page. It can be used as a starting point for TABC license scraping, but the full query flow requires session/form navigation and may include anti-automation/security controls. No Quik-specific TABC license was retrieved in this capability check.

## Tallow audit result

Command:

```bash
cd /mnt/Personal/Nixe
./target/debug/tallow audit scripts/quik_tallow_artifact_probe.tl
```

Result summary:

```text
functions: 2
@legal: 1
network fns: 1
errors: 0
warnings: 6
main: basis=public_data, personal_data=false, robots_txt=respect
COMPLIANT
```

Warnings are about the current compiler not recognizing `fs` / `write_file` cleanly, but the script still checked and ran.

## What Tallow can scrape for “inside Quik Food Store”

| Target | Tallow path | Feasibility | Notes |
|---|---|---|---|
| Quik POI / convenience-store identity | Nominatim / OSM | **Works now** | Confirms POI but gives conflicting `1102` address. |
| In-store Orlandi Valuta / Western Union | Orlandi location page + JS/API discovery | **Partially works** | HTTP fetch works; needs deeper app-state/API extraction for clean location fields. |
| Alcohol license possibility | TABC Public Inquiry | **Partially works** | Tallow can fetch portal pages; query automation needs form/session handling. |
| Parcel/business address anchor | Harris County ArcGIS | **Works now** | Confirms 1103 parcel details. |
| Google Maps Quik listing | Tallow browser | **Weak in this run** | Browser nav worked, but headless extraction returned blank body text. Use Hermes browser or improve Tallow browser wait/selectors. |
| Overpass POI query | Overpass API | **Needs adjustment** | Current Tallow POST attempt returned 406; Python POST worked earlier, so this is a request formatting issue, not a source limitation. |

## Recommended next Tallow improvements

1. Add a focused Orlandi/Western Union JS-state extractor that scans the saved HTML/JS bundles for location JSON, store IDs, agent IDs, address fields, phone, and hours.
2. Build a TABC session/form scraper for Harris/Houston/77020 with search terms `QUIK`, `QUICK FOOD`, `1103 LATHROP`, and `(713) 675-2133`.
3. Fix Overpass POST body handling in Tallow or route Overpass through a request-plan source with encoded POST body.
4. For Google Maps, add explicit waits for `h1`, `[aria-label*=Address]`, and panel selectors, and avoid object-literal `{title: ...}` syntax in Tallow strings unless braces are escaped.
