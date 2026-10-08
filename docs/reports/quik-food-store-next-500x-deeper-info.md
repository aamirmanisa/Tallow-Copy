# Quik Food Store / AMSAL BUSINESS LLC — Next 500x Deeper Information Run

Run timestamp: 2026-07-15T20:40:31-05:00  
Workspace: `/mnt/Personal/Nixe`  
Artifact directory: `/mnt/Personal/Nixe/artifacts/quik_next_500x/`

## 1. Executive summary of new findings only

This deeper run did **not** find a new public portal record that supersedes the prior TABC/Comptroller proof, but it did add several important layers:

1. **Official TABC license-type meaning was verified.** TABC’s own “License and Permit Types” page defines **Wine and Malt Beverage Retailer’s Off-Premise Permit (BQ)** as authorizing “the sale of malt beverages and wine for off-premise consumption.” This clarifies what Quik’s `BQ1085391` license means.
2. **A reproducible Tallow scrape pass was created and run.** It successfully fetched Comptroller, Harris parcel, Orlandi, TABC landing, Houston Health search form, and Houston Permitting pages. Tallow remained weak on Overpass (`406`) and does not bypass TABC CAPTCHA/detail search.
3. **Houston Health food-inspection searches again produced no obvious public portal result** for Quik/Quick/AMSAL/Lathrop variants where the portal returned results pages. Some Houston Health POST attempts hit `503`; this remains a limited negative search, not proof no food permit exists.
4. **Houston Permitting Center and CO/sold-permit sources were mapped and archived.** Recent XLS archives were fetched/scanned, but no exact `1103 LATHROP`/`QUIK`/`AMSAL` permit record was confirmed from those downloaded samples. Full CO/permit history still likely requires manual portal work or open records.
5. **Orlandi/Western Union page and JS bundles were deeply archived.** The page confirms Western Union/Orlandi service context and legal language about WU/OV agents, but the specific `Quick/Quik Food Store` location object or agent ID was not cleanly extractable from static HTML/JS in this pass.
6. **Open-records request packet was created** for the remaining high-friction layers: CO/building permits, Houston Health food records, Comptroller sales-tax/outlet fields, tobacco/nicotine, lottery, TABC full file, and Harris County Clerk assumed-name/real-property records.

## 2. What the previous dossier already proved

The prior 500x dossier already proved:

| Fact | Source |
|---|---|
| `QUIK FOOD STORE` is listed by TABC at `1103 LATHROP ST #A, Houston, TX 77020` | TABC Public Inquiry result artifact: `/mnt/Personal/Nixe/artifacts/quik_500x/tabc_quik_amsal_result.md` |
| TABC owner/licensee is `AMSAL BUSINESS LLC` | Same TABC artifact |
| TABC license is `BQ1085391`, AIMS `106626510`, active, exp. `3/31/2028` | Same TABC artifact |
| AMSAL BUSINESS LLC is active Texas entity `32072821633`, SOS `0803493995` | Comptroller artifact: `/mnt/Personal/Nixe/artifacts/quik_500x/comptroller_detail_32072821633.json` |
| Google listing places Quik at `1103 Lathrop St Ste A` with phone `(713) 675-2133` | Prior Google Maps browser check |
| HCAD parcel for `1103 LATHROP ST` is `0533290000001` | Harris parcel artifact |

## 3. New official records found

### 3.1 TABC BQ license meaning — newly verified

Source archived:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/tabc_license_permit_types.html
```

Official TABC page:

```text
https://www.tabc.texas.gov/services/tabc-licenses-permits/tabc-license-permit-types/
```

TABC definition found:

| Field | Value |
|---|---|
| License/permit type | **Wine and Malt Beverage Retailer’s Off-Premise Permit (BQ)** |
| Official authority description | **Authorizes the sale of malt beverages and wine for off-premise consumption.** |
| Application system | TABC Alcohol Industry Management System (AIMS) |
| Relevant to Quik? | Yes — Quik’s TABC result lists AIMS License Type `BQ` |
| Confidence | verified official record |

### 3.2 TABC result still requires CAPTCHA/manual session for live detail search

Tallow and raw HTTP fetched the public inquiry landing page, but the actual license detail search remains a CAPTCHA/browser workflow. The existing captured TABC result from the prior run is still the primary detail artifact.

Relevant files:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/tabc_public_inquiry_landing.html
/mnt/Personal/Nixe/artifacts/quik_next_500x/tallow/tabc_public_inquiry_landing.html
/mnt/Personal/Nixe/artifacts/quik_500x/tabc_quik_amsal_result.md
```

## 4. New listing/photo/storefront evidence found

No new clean storefront photo evidence was extracted in this pass. Google Maps storefront/listing evidence remains from the prior run. The new run focused on public portals and reproducible scraping rather than manual photo review.

Still needed:

- Google Maps photos/screenshot evidence of signage;
- address/suite sign visible on building;
- visible beer/wine/tobacco/lottery/EBT/ATM/WU signs;
- health permit placard/window posting if visible.

## 5. License/permit matrix after deeper run

| Category | Result | Status | Artifact/source | Next action |
|---|---|---|---|---|
| Texas entity | AMSAL active, taxpayer `32072821633`, SOS `0803493995` | verified official record | `comptroller_detail_32072821633.json` | optional SOS image/order |
| TABC alcohol | `BQ1085391`, AIMS `106626510`, owner AMSAL, trade `QUIK FOOD STORE`, active | verified official record | prior TABC artifact + TABC portal | request full TABC file |
| TABC license meaning | BQ = Wine and Malt Beverage Retailer’s Off-Premise Permit; malt beverages + wine for off-premise consumption | verified official record | `tabc_license_permit_types.html` | none |
| Food permit/inspection | No obvious Houston Health portal result for searched terms; some 503s | negative search, limited portal | `health_search_*.html` | Houston Health open-records request |
| CO/building permits | Source pages and recent XLS archives fetched; no exact confirmed record in samples | manual/open records needed | `hpc_*`, `coh_*`, `hpc_xls_scan_results.json` | City CO/permit request |
| Harris County DBA | Portal/source pages identified; no confirmed downloadable DBA record found in this pass | manual/open records needed | `harris_clerk_*.html`, Bing searches | Harris Clerk search/request |
| Tobacco/nicotine | Comptroller tobacco info page fetched; no Quik/AMSAL permit found | unresolved | `comptroller_tobacco.html`, Bing searches | tobacco/nicotine request |
| Texas Lottery | Texas Lottery retailer page fetched; no Quik/AMSAL hit confirmed | unresolved | `txlottery_retailers.html`, Bing searches | lottery records request |
| SNAP/EBT | USDA SNAP locator/data pages fetched; no store match extracted | unresolved | `usda_snap_retailer_locator.html`, `usda_snap_retailer_data.html` | use official locator manually / request if needed |
| WIC | Texas WIC public pages were blocked/404 in this run | unresolved/source issue | matrix lines 59–60 | manual browser or WIC request |
| Orlandi/WU | Page and JS bundles archived; WU/OV legal agent context found; no clean agent ID extracted | probable / needs dynamic API extraction | `orlandi_*.html`, JS bundles, `orlandi_scan_summary.json` | browser/API reverse engineering |

## 6. DBA / assumed-name results

No confirmed Harris County assumed-name/DBA filing was retrieved in this run. The run did fetch/identify Harris County Clerk entry points:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/harris_clerk_websearch.html
/mnt/Personal/Nixe/artifacts/quik_next_500x/harris_clerk_personal_records.html
/mnt/Personal/Nixe/artifacts/quik_next_500x/harris_clerk_real_property.html
```

Search terms were queued/attempted via public web search artifacts, but no direct source-backed DBA document was extracted. This is now represented as an open-records/manual-search target:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/open_records_packet/harris_county_clerk_assumed_name_request.md
```

## 7. Food / health inspection results

Houston Health portal endpoint used:

```text
https://houston-tx.healthinspections.us/media/search.cfm
```

Searched terms included:

- `QUIK`
- `QUICK`
- `QUIK FOOD`
- `QUICK FOOD`
- `QUIK FOOD STORE`
- `AMSAL`
- `AMSAL BUSINESS`
- `LATHROP`
- `1103 LATHROP`
- `77020`

Observed results:

| Search | Result |
|---|---|
| `QUICK` | no obvious result / “No records found” |
| `QUIK FOOD STORE` | no obvious result / “No records found” |
| `AMSAL` | no obvious result / “No records found” |
| `AMSAL BUSINESS` | no obvious result / “No records found” |
| `LATHROP` | no obvious result / “No records found” |
| `1103 LATHROP` | no obvious result / “No records found” |
| `77020` | no obvious result / “No records found” |
| `QUIK`, `QUIK FOOD`, `QUICK FOOD` | HTTP 503 in this run |

Interpretation: this is still **not** a definitive “no food permit” result. The Houston Health portal appears limited and sometimes unavailable. An open-records request was drafted:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/open_records_packet/houston_health_food_request.md
```

## 8. CO / building permit results

Sources fetched:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/hpc_sold_permits_search.html
/mnt/Personal/Nixe/artifacts/quik_next_500x/hpc_occupancy_inspections.html
/mnt/Personal/Nixe/artifacts/quik_next_500x/coh_sold_permits_online.html
/mnt/Personal/Nixe/artifacts/quik_next_500x/coh_inspection_lookup.html
/mnt/Personal/Nixe/artifacts/quik_next_500x/coh_plan_lookup.html
```

Recent sold-permit XLS archives were downloaded and scanned. The scan produced generic `1103` hits and one `LATHROP` hit at `103 LATHROP ST BLD 1`, but **no confirmed `1103 LATHROP ST #A` / `QUIK` / `AMSAL` permit record** in the sampled archives.

Scan artifact:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/hpc_xls_scan_results.json
```

Open-records request drafted:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/open_records_packet/city_houston_co_permits_request.md
```

## 9. Tobacco / lottery / SNAP / WIC results

### Tobacco / nicotine

Fetched source:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/comptroller_tobacco.html
```

No Quik/AMSAL-specific retailer permit was located in public web/source searches. A request was drafted:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/open_records_packet/tobacco_nicotine_request.md
```

### Texas Lottery

Fetched source:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/txlottery_retailers.html
```

No Quik/AMSAL-specific Texas Lottery retailer record was confirmed. Request drafted:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/open_records_packet/texas_lottery_retailer_request.md
```

### SNAP / EBT

Fetched sources:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/usda_snap_retailer_locator.html
/mnt/Personal/Nixe/artifacts/quik_next_500x/usda_snap_retailer_data.html
```

No confirmed SNAP retailer record was extracted in this pass. The next step is manual use of the USDA locator by coordinates/address or finding a downloadable retailer dataset/API.

### WIC

Texas WIC target pages were blocked/404 in this raw fetch pass. Manual browser lookup or request is still needed.

## 10. Orlandi / Western Union extraction results

Artifacts:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/orlandi_1103_lathrop_page.html
/mnt/Personal/Nixe/artifacts/quik_next_500x/orlandi_js_bundle_index.md
/mnt/Personal/Nixe/artifacts/quik_next_500x/orlandi_scan_summary.json
```

Results:

- The Orlandi URL was fetchable and large: `/tx/houston/1103-lathrop-st-ste-a`.
- JS bundles were downloaded, including a large `_app` bundle.
- Static page/bundle scans found many Western Union/agent/location strings and legal text explaining that Western Union, Vigo, and Orlandi Valuta services are provided by WUFSI/WUIS and typically through agents.
- A clean location object containing the Quik/Quick Food Store name, address, phone, hours, or agent/location ID was **not** extracted from static assets.

Interpretation:

- The Orlandi/WU co-location remains **probable** from Google listing + URL existence.
- Public proof of exact WU/Orlandi agent ID still needs dynamic API discovery/rendered browser extraction.
- Do not call AMSAL itself a licensed MSB based only on this; the Orlandi/WU service likely reflects an agent/service-provider relationship.

## 11. People / related-entity map

Saved here:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/related_entities_people.md
```

Key map:

| Person/entity | Role | Confidence |
|---|---|---|
| AMSAL BUSINESS LLC | Texas entity; TABC owner/licensee | verified official record |
| MOIZ MANASIA | AMSAL registered agent / director / president | verified official record from Comptroller/SOS-sourced fields |
| SAIFUL SUNESARA | AMSAL manager | verified official record from Comptroller/SOS-sourced fields |
| LIEN SANDRA BUI | 1103 parcel owner | verified parcel owner only; not proven business owner |
| Western Union / Orlandi Valuta | in-store service lead | probable; exact agent metadata unresolved |

## 12. Historical timeline

| Date | Event | Source | Confidence |
|---|---|---|---|
| `12/16/2019` | AMSAL BUSINESS LLC effective SOS registration date | Texas Comptroller detail | verified official record |
| `4/1/2020` | TABC original issue date for Quik Food Store license BQ1085391 | TABC Public Inquiry artifact | verified official record |
| `2023-05-24` | OSM check date for Quik Food Store / ATM / laundry POIs near site | OSM/Overpass artifact from prior run | verified listing/community-data timestamp |
| `2024` | AMSAL officer/manager report year in Comptroller detail | Comptroller detail | verified official record |
| `3/31/2028` | TABC BQ1085391 expiration date | TABC Public Inquiry artifact | verified official record |

Still missing timeline anchors:

- food permit issue/inspection dates;
- CO/occupancy dates;
- DBA filing date if any;
- lease/tenant start date;
- lottery/tobacco/SNAP authorization dates;
- Orlandi/WU agent start date;
- historical prior operator before AMSAL, if any.

## 13. Contradiction log

| Conflict | Source A | Source B | Current resolution |
|---|---|---|---|
| 1102 vs 1103 address | OSM/Nominatim says `1102 Lathrop Street Unit A` | TABC and Google say `1103 LATHROP ST #A / Ste A` | TABC is stronger; use 1103 #A for licensed address, keep OSM as stale/conflict |
| Food permit not found | Houston Health search returned no obvious result | TABC proves regulated alcohol/convenience-type store exists | Do not conclude no food permit; request Houston Health records |
| Orlandi/WU exact metadata | Google says Orlandi located in Quik | Static Orlandi page did not expose clean location object | Probable co-location; need dynamic extraction/open source API |
| Parcel owner vs business operator | HCAD owner is LIEN SANDRA BUI | TABC owner/licensee is AMSAL BUSINESS LLC | Treat parcel owner and business operator separately |

## 14. Sources attempted with no result / limited result

See full matrix:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/source_status_matrix.csv
```

Summary:

| Source class | Status |
|---|---|
| Houston Health Tyler portal | multiple no-obvious-result pages; some 503s |
| Harris County Clerk public pages | pages fetched; no confirmed record extracted |
| Houston permitting / CO | pages fetched; no exact record found from sampled XLS scans |
| Texas Lottery | source page fetched; no Quik/AMSAL hit confirmed |
| USDA SNAP | locator/data pages fetched; no store match extracted |
| Texas WIC | raw fetch blocked/404 |
| Search engines | many Bing artifacts saved, mostly noisy/no direct stronger records |

## 15. Open-records requests drafted / still needed

Request packet directory:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/open_records_packet/
```

Files created:

```text
city_houston_co_permits_request.md
houston_health_food_request.md
texas_comptroller_sales_tax_request.md
tobacco_nicotine_request.md
texas_lottery_retailer_request.md
tabc_full_file_request.md
harris_county_clerk_assumed_name_request.md
```

## 16. Tallow reproducibility pass

Script created:

```text
/mnt/Personal/Nixe/scripts/quik_next_500x_public_sources.tl
```

Run artifacts:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/tallow_check.txt
/mnt/Personal/Nixe/artifacts/quik_next_500x/tallow_run_log.txt
/mnt/Personal/Nixe/artifacts/quik_next_500x/tallow_audit.txt
/mnt/Personal/Nixe/artifacts/quik_next_500x/tallow/
```

Tallow run output summary:

| Target | Status |
|---|---:|
| Comptroller AMSAL detail | `200` |
| Harris parcel 1103 | `200` |
| Nominatim Quik 1103 search | `200`, empty `[]` |
| Overpass | `406` |
| Orlandi page | `200`, 1MB captured by Tallow |
| TABC public inquiry landing | `200` |
| Houston Health search form | `200` |
| Houston Permitting sold permits page | `200` |

Tallow audit result: **COMPLIANT**, with warnings about `fs`/`write_file` being possibly undefined but runtime succeeded.

## 17. Raw artifact index

Important new files:

```text
/mnt/Personal/Nixe/docs/reports/quik-food-store-next-500x-deeper-info.md
/mnt/Personal/Nixe/artifacts/quik_next_500x/deeper_identity_graph.json
/mnt/Personal/Nixe/artifacts/quik_next_500x/source_status_matrix.csv
/mnt/Personal/Nixe/artifacts/quik_next_500x/open_records_packet/
/mnt/Personal/Nixe/artifacts/quik_next_500x/tabc_license_permit_types.html
/mnt/Personal/Nixe/artifacts/quik_next_500x/orlandi_1103_lathrop_page.html
/mnt/Personal/Nixe/artifacts/quik_next_500x/orlandi_js_bundle_index.md
/mnt/Personal/Nixe/artifacts/quik_next_500x/orlandi_scan_summary.json
/mnt/Personal/Nixe/artifacts/quik_next_500x/hpc_xls_scan_results.json
/mnt/Personal/Nixe/scripts/quik_next_500x_public_sources.tl
```

## 18. Direct answers

### 1. What is newly verified beyond the prior dossier?

The **meaning of the BQ license** is now officially verified from TABC: **Wine and Malt Beverage Retailer’s Off-Premise Permit (BQ)** authorizes **sale of malt beverages and wine for off-premise consumption**.

### 2. What remains not publicly visible without open records?

Likely hidden/request-only or manual-only layers:

- food permit/inspection history;
- certificate of occupancy;
- building/sign/electrical/plumbing permit history tied exactly to suite A;
- sales-tax outlet/location public fields;
- tobacco/nicotine permit status;
- lottery retailer status;
- SNAP/WIC authorization;
- TABC full application/renewal file;
- DBA/assumed-name filings if not found in public web search;
- lease or tenant records, unless recorded.

### 3. Which record would most strongly prove the full legal/operator footprint?

The strongest next records would be:

1. **Houston Health food permit** showing establishment name, permit holder, address/suite, facility type.
2. **Certificate of Occupancy / occupancy inspection** for `1103 LATHROP ST #A` showing business/tenant/use.
3. **Harris County assumed-name/DBA filing** tying `QUIK FOOD STORE` to `AMSAL BUSINESS LLC`.
4. **Comptroller sales-tax outlet record** if public/releasable, tying AMSAL to the Lathrop retail location.

### 4. Is AMSAL tied to Quik only through TABC, or also through food/CO/DBA/sales-tax/other records?

As of this deeper run, **AMSAL is still verified through TABC and Comptroller only**:

- Comptroller verifies AMSAL exists and is active.
- TABC verifies AMSAL is owner/licensee for QUIK FOOD STORE at 1103 LATHROP ST #A.

No food/CO/DBA/sales-tax/tobacco/lottery/SNAP record tying AMSAL to Quik was conclusively found yet.

### 5. Are lottery/tobacco/SNAP/WIC/ATM/Western Union signs/services verified?

| Service | Current status |
|---|---|
| Alcohol beer/wine/malt/wine off-premise | verified by TABC BQ license |
| Western Union / Orlandi | probable from Google/Orlandi URL; exact agent ID unresolved |
| ATM | probable from OSM nearby ATM POI from prior run |
| Tobacco/nicotine | unresolved |
| Lottery | unresolved |
| SNAP/EBT | unresolved |
| WIC | unresolved |
| Food permit | unresolved |

### 6. Most likely historical timeline from 2019 to now

- AMSAL formed/effective: `12/16/2019`.
- TABC license for Quik at 1103 #A originally issued: `4/1/2020`.
- OSM checked Quik/nearby POIs: `2023-05-24`.
- AMSAL officer info visible for report year 2024.
- TABC license currently active through `3/31/2028`.

### 7. What should be requested next?

Use the prepared request packet. Priority order:

1. Houston Health food permit/inspection request.
2. City of Houston CO/building/sign permit request.
3. Harris County Clerk DBA/assumed-name search/request.
4. TABC full file for BQ1085391.
5. Comptroller sales-tax outlet public fields.
6. Tobacco/nicotine permit records.
7. Texas Lottery retailer records.
8. SNAP/WIC manual locator/open records.

## 19. Final target answer

After the deeper run, **Quik Food Store is still best described as a convenience/grocery storefront at `1103 LATHROP ST #A`, legally tied to `AMSAL BUSINESS LLC` through active TABC license `BQ1085391`.** The new verified detail is that `BQ` is officially a **Wine and Malt Beverage Retailer’s Off-Premise Permit**, authorizing sale of malt beverages and wine for off-premise consumption. No public portal in this pass conclusively exposed food, CO, DBA, sales-tax, tobacco, lottery, SNAP/WIC, or Orlandi agent-ID records; those are now packaged into targeted open-records requests and manual portal next steps.
