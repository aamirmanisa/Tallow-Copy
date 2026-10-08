# Quik Food Store / AMSAL BUSINESS LLC — One-Go Full Execution Report

Run date: 2026-07-15 / 2026-07-16 session  
Workspace: `/mnt/Personal/Nixe`  
One-go artifact directory: `/mnt/Personal/Nixe/artifacts/quik_one_go/`  
Prior deeper artifact directory: `/mnt/Personal/Nixe/artifacts/quik_next_500x/`

## Executive summary

I ran the remaining public-source checks in one consolidated pass and also used browser interaction for portals that could not be handled cleanly by raw HTTP.

The biggest new result is **Harris County Clerk assumed-name/DBA proof**:

> Harris County Clerk’s Assumed Names index has a visible public record row tying **Business: `QUIK FOOD STORE`** to **Owner: `AMSAL BUSINESS LLC`**, file number **`B646764`**, film/document code **`ASN-2020-3747`**, filed **`01/22/2020`**, type **Incorporated**.

This is a second primary-source link beyond TABC. We now have:

| Source | What it proves |
|---|---|
| Texas Comptroller | `AMSAL BUSINESS LLC` is an active Texas entity (`32072821633`, SOS `0803493995`). |
| Harris County Clerk Assumed Names | `QUIK FOOD STORE` is/was an assumed name owned by `AMSAL BUSINESS LLC`, filed `01/22/2020`. |
| TABC Public Inquiry | `QUIK FOOD STORE` at `1103 LATHROP ST #A` is licensed to `AMSAL BUSINESS LLC` under BQ1085391 / AIMS 106626510. |
| TABC license-type page | `BQ` means Wine and Malt Beverage Retailer’s Off-Premise Permit, authorizing malt beverages and wine for off-premise consumption. |

## 1. Confirmed records after one-go run

### 1.1 Harris County Clerk — Assumed Name / DBA

Artifact:

```text
/mnt/Personal/Nixe/artifacts/quik_one_go/harris_county_clerk_assumed_name_quik_amsal_result.md
```

Search performed in browser:

```text
https://www.cclerk.hctx.net/Applications/WebSearch/AN.aspx
Business = QUIK FOOD STORE
```

Visible public index result:

| Field | Value |
|---|---|
| Portal result count | `134 Record(s) Found.` |
| File number | `B646764` |
| Term | `10` |
| Business | `QUIK FOOD STORE` |
| Owner | `AMSAL BUSINESS LLC` |
| Type/status text | `Incorporated` |
| File date | `01/22/2020` |
| Pages | `1` |
| Film/document code | `ASN-2020-3747` |

Attempt to open document image:

- Clicking `ASN-2020-3747` redirected to login.
- The portal says public documents can be viewed free by registered users.
- This session did not have a Harris County Clerk login, so the image was not downloaded.
- The index row itself was public and visible without login.

Significance:

- This is a strong new primary-source bridge: **QUIK FOOD STORE ↔ AMSAL BUSINESS LLC**.
- Filing date `01/22/2020` fits the timeline: AMSAL formed `12/16/2019`; DBA filed `01/22/2020`; TABC original issue `04/01/2020`.

### 1.2 Harris County Clerk — Real Property

Manual browser searches:

| Search | Result |
|---|---|
| Grantor = `AMSAL BUSINESS LLC` | `No records found.` |
| Grantee = `AMSAL BUSINESS LLC` | `No records found.` |

Interpretation:

- No obvious Harris County real-property instrument was found under AMSAL as grantor/grantee in the public portal session.
- This supports the earlier separation: **AMSAL appears to be the business operator/licensee, not the parcel owner**.
- It does not rule out leases, unrecorded lease agreements, or records under related people/entities.

### 1.3 Harris County Clerk — UCC

Manual browser search:

| Search | Result |
|---|---|
| Debtor = `AMSAL BUSINESS LLC` | `0 Record(s) Found.` |

Portal caveat:

- The UCC portal indicates it reflects filings accepted through `9/29/2023`.
- No UCC lien was found there for AMSAL in this session, but newer filings after that date may not be reflected in that specific portal.

### 1.4 USDA SNAP Retailer Locator data

New artifact set:

```text
/mnt/Personal/Nixe/artifacts/quik_one_go/snap_feature_service_meta.json
/mnt/Personal/Nixe/artifacts/quik_one_go/snap_layer_meta.json
/mnt/Personal/Nixe/artifacts/quik_one_go/snap_near_1mile.json
/mnt/Personal/Nixe/artifacts/quik_one_go/snap_addr_lathrop.json
/mnt/Personal/Nixe/artifacts/quik_one_go/snap_name_quik.json
/mnt/Personal/Nixe/artifacts/quik_one_go/snap_name_quik_food.json
```

Official data source discovered from USDA page:

```text
https://services1.arcgis.com/RLQu0rK7h4kbsBq5/arcgis/rest/services/snap_retailer_location_data/FeatureServer
```

USDA description says the dataset is:

> “a list of all currently authorized retailers in the USDA SNAP program,” updated every 2 weeks.

Queries run:

| Query | Result |
|---|---|
| SNAP retailers within 1 mile of Quik coordinates | 18 nearby SNAP retailers returned; **Quik Food Store was not among them**. |
| Address contains `LATHROP` | 0 records. |
| Store name contains `QUIK` / `QUICK` | 100 national records returned, none matching Quik at 1103 Lathrop in first result set. |
| Store name contains `QUIK FOOD` / `QUICK FOOD` | 78 national records returned, none matching Houston 1103 Lathrop in visible results. |

Important nearby SNAP result examples:

| Store | Address | Type |
|---|---|---|
| 1 Stop 7 | 904 Lathrop St, Houston TX 77020 | Convenience Store |
| Get Moving Houston Farmers Market | 6402 Market St, Houston TX 77020 | Farmers and Markets |
| Wadani Garifuna Store & Products | 6930 Lyons Ave | Grocery Store |
| Family Dollar 1489 | 6526 Lyons Ave | Other |

Interpretation:

- This is the strongest SNAP check so far.
- **No public USDA SNAP locator evidence currently shows Quik Food Store / AMSAL at 1103 Lathrop as an authorized SNAP retailer.**
- Phrase carefully: “not found in current USDA SNAP locator dataset,” not “never had SNAP.”

### 1.5 Texas Lottery

Artifacts:

```text
/mnt/Personal/Nixe/artifacts/quik_one_go/txlottery_retailers.html
/mnt/Personal/Nixe/artifacts/quik_one_go/txlottery_locator_0.html
/mnt/Personal/Nixe/artifacts/quik_one_go/txlottery_locator_1.html
/mnt/Personal/Nixe/artifacts/quik_one_go/txlottery_locator_2.html
/mnt/Personal/Nixe/artifacts/quik_one_go/txlottery_locator_3.html
```

Result:

- Texas Lottery retailer pages and retailer locator pages were fetched.
- Static pages did not expose Quik/AMSAL/Lathrop hits.
- Retailer Wizard endpoint loads a reCAPTCHA-protected application.

Interpretation:

- Lottery status remains unresolved by public scraping.
- Use the prepared Texas Lottery request if needed.

### 1.6 Texas WIC

Artifacts:

```text
/mnt/Personal/Nixe/artifacts/quik_one_go/texaswic_search.html
/mnt/Personal/Nixe/artifacts/quik_one_go/https_texaswic.org_search_search_store_20locator.html
/mnt/Personal/Nixe/artifacts/quik_one_go/https_texaswic.org_search_search_vendor.html
/mnt/Personal/Nixe/artifacts/quik_one_go/https_texaswic.org_search_search_1103_20Lathrop.html
/mnt/Personal/Nixe/artifacts/quik_one_go/https_texaswic.org_wic-foods-and-recipes_wic-shopping.html
```

Result:

- Texas WIC pages and search pages were fetched.
- Searches for `store locator`, `vendor`, and `1103 Lathrop` did not expose a Quik/AMSAL vendor hit.
- Public Texas WIC site primarily provides participant shopping guidance; it did not expose a vendor dataset in the fetched pages.

Interpretation:

- WIC status remains unresolved.
- No public Texas WIC website evidence found for Quik/AMSAL.

### 1.7 Orlandi / Western Union deeper API sweep

Artifact:

```text
/mnt/Personal/Nixe/artifacts/quik_one_go/orlandi_api_candidate_urls.json
```

Result:

- 563 candidate URLs/strings were extracted from the Orlandi/Western Union JS artifacts.
- Important discovered endpoints/strings include:
  - `/api`
  - `/api/`
  - `/api/securehandler`
  - `/stage-pay/find-location`
  - `/stage-pay/location-confirmation`
  - Western Union legal/privacy endpoints
  - ad/agent locator strings such as `/wu_web/tr/agent_locator/main/anchor`
- Static JS still did not expose a clean Quik location object, store phone, hours, or agent ID.

Interpretation:

- Orlandi/WU co-location remains probable from Google/Orlandi URL context.
- Exact WU/Orlandi agent ID still requires dynamic API/browser reverse engineering or direct records.

## 2. Consolidated source sweep

One-go matrix:

```text
/mnt/Personal/Nixe/artifacts/quik_one_go/one_go_source_matrix.csv
```

One-go text hits:

```text
/mnt/Personal/Nixe/artifacts/quik_one_go/one_go_text_hit_summary.json
```

The consolidated sweep fetched official/source pages for:

- USDA SNAP retailer data;
- USDA SNAP retailer locator;
- Texas Lottery retailer pages;
- Texas WIC pages/searches;
- TABC license type page;
- Harris County Clerk search portal;
- Houston public information page;
- many exact Bing searches for IDs, names, address, phone, permits, SNAP, lottery, tobacco, and food inspections.

Search-engine results were mostly noisy and did not add stronger source-backed records than the Harris Clerk / SNAP ArcGIS findings above.

## 3. Updated identity graph facts

| Relationship | Confidence | Evidence |
|---|---|---|
| `AMSAL BUSINESS LLC` exists as active TX entity | Verified official | Comptroller detail from prior run |
| `AMSAL BUSINESS LLC` owns/holds DBA `QUIK FOOD STORE` | Verified public index | Harris County Clerk assumed-name row `B646764` / `ASN-2020-3747` |
| `AMSAL BUSINESS LLC` owns TABC license for `QUIK FOOD STORE` | Verified official | TABC Public Inquiry result from prior run |
| `QUIK FOOD STORE` licensed location is `1103 LATHROP ST #A` | Verified official | TABC Public Inquiry |
| Quik’s BQ license allows off-premise malt beverage/wine sales | Verified official | TABC license-type page |
| Quik currently appears in USDA SNAP authorized retailer dataset | Not found | SNAP ArcGIS current authorized retailer dataset queried by name/address/nearby |
| AMSAL owns parcel or recorded property interest | Not found | Harris Real Property grantor/grantee searches returned no records |
| AMSAL has Harris County UCC filing | Not found in portal | UCC debtor search returned 0 records, portal current only through 2023-09-29 |

## 4. Updated timeline

| Date | Event | Source |
|---|---|---|
| `12/16/2019` | AMSAL BUSINESS LLC effective SOS date | Texas Comptroller |
| `01/22/2020` | Harris County assumed-name filing for `QUIK FOOD STORE` owner `AMSAL BUSINESS LLC` | Harris County Clerk, file `B646764`, film `ASN-2020-3747` |
| `04/01/2020` | TABC original issue date for BQ1085391 | TABC Public Inquiry |
| `03/31/2028` | TABC expiration date | TABC Public Inquiry |

## 5. Open-records package finalized

Checklist:

```text
/mnt/Personal/Nixe/artifacts/quik_one_go/open_records_submission_checklist.md
```

Existing request drafts remain here:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/open_records_packet/
```

Requests prepared:

```text
city_houston_co_permits_request.md
houston_health_food_request.md
texas_comptroller_sales_tax_request.md
tobacco_nicotine_request.md
texas_lottery_retailer_request.md
tabc_full_file_request.md
harris_county_clerk_assumed_name_request.md
```

I did not submit requests automatically because most portals require requester contact information/login and would create official correspondence under Aamir’s identity.

## 6. Remaining blockers after “everything in one go”

| Item | Why still blocked |
|---|---|
| Harris Clerk image for `ASN-2020-3747` | Requires registered Harris County Clerk login to view image. Index row is public and visible. |
| TABC full application/violation file | Public inquiry gives key fields; full file requires TABC open-records request or AIMS access. |
| Houston food permit/inspection record | Public portal searches did not expose it; must request from Houston Health or manually search if held under different naming. |
| Certificate of occupancy / permits | Public pages/XLS samples did not expose exact record; request from City/HPC. |
| Tobacco/nicotine retailer permit | Not exposed in public scrape; request needed. |
| Lottery retailer status | Retailer Wizard/relevant app uses reCAPTCHA; request needed. |
| WIC vendor status | Public WIC site did not expose vendor dataset; request/manual vendor app lookup needed. |
| Orlandi/WU agent ID | Static HTML/JS did not expose location object; needs dynamic API reverse engineering or records. |

## 7. Final answer

Running everything public and feasible in one go produced a major new primary-source record: **Harris County Clerk confirms a `QUIK FOOD STORE` assumed-name filing owned by `AMSAL BUSINESS LLC`, file `B646764`, film/document code `ASN-2020-3747`, filed `01/22/2020`.**

That means Quik is now tied to AMSAL by **two independent public-record systems**:

1. **Harris County Clerk assumed-name/DBA index** — trade name owner relationship.
2. **TABC Public Inquiry** — alcohol-license owner/licensee relationship at `1103 LATHROP ST #A`.

The SNAP question is now materially stronger too: the current USDA SNAP authorized-retailer ArcGIS dataset was queried around the store and by name/address; **Quik/AMSAL/1103 Lathrop was not found**, while nearby SNAP retailers were found.

The remaining deeper layers are not reasonably scrapeable without logins, CAPTCHA, or open-records requests, so the request packet/checklist is finalized for submission.
