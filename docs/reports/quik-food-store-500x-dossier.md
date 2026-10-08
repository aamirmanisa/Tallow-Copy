# Quik Food Store / AMSAL BUSINESS LLC — 500x Public-Records Dossier

Date run: 2026-07-16  
Workspace: `/mnt/Personal/Nixe`  
Artifact directory: `/mnt/Personal/Nixe/artifacts/quik_500x/`

## 1. Executive summary

**Quik Food Store is a storefront/trade name for a convenience/grocery-style retail store at `1103 LATHROP ST #A, Houston, TX 77020`.** The strongest primary-source record found in this run is the **Texas Alcoholic Beverage Commission (TABC) Public Inquiry** record tying:

- Trade name: **QUIK FOOD STORE**
- Owner/licensee: **AMSAL BUSINESS LLC**
- Location: **1103 LATHROP ST #A, Houston, TX 77020**
- License: **BQ1085391** / AIMS **106626510**
- Status: **Active**
- Original issue: **4/1/2020**
- Expiration: **3/31/2028**
- Wine percent: **Upto 17%**

This resolves the previous operator question for at least the **TABC alcohol retail license**: **AMSAL BUSINESS LLC is the TABC-listed owner/licensee for QUIK FOOD STORE at 1103 LATHROP ST #A.**

Google Maps also lists `Quik food store` at `1103 Lathrop St Ste A`, category `Grocery store`, phone `(713) 675-2133`, and shows **Orlandi Valuta** as located inside/at the store. OpenStreetMap confirms a nearby `Quik Food Store` convenience POI but incorrectly/conflictingly tags it as `1102 Lathrop Street Unit A`; official Harris parcel and TABC records strongly support the **1103 #A** address.

## 2. Highest-confidence identity table

| Claim | Status | Evidence | Confidence | Next proof needed |
|---|---|---|---|---|
| Quik Food Store exists at Lathrop | Verified | Google Maps listing; OSM POI; TABC license | High | none |
| Correct licensed address is `1103 LATHROP ST #A` | Verified for TABC | TABC Public Inquiry BQ1085391 | High | CO/food permit can independently confirm occupancy |
| Quik Food Store owner/licensee for alcohol license is AMSAL BUSINESS LLC | Verified for TABC | TABC Public Inquiry BQ1085391 | High | DBA/food/sales permits to confirm broader operator identity |
| AMSAL BUSINESS LLC is an active Texas entity | Verified | Texas Comptroller franchise-tax detail `32072821633` | High | Texas SOS filing images for formation docs if needed |
| Store type is grocery/convenience | Verified/probable | Google category `Grocery store`; OSM `shop=convenience`; TABC off-premise-style BQ listing | High | food/sales permit classification |
| Orlandi Valuta / Western Union is inside Quik | Probable | Google Maps `located in Quik`; Orlandi URL exists | Medium-high | Orlandi/WU rendered page or app-state location object |
| Food establishment permit | Unresolved | Houston Health search by Quik/Quick/AMSAL returned no records | Low/unknown | Search by permit holder/address/manual portal/open records |
| Tobacco/lottery/SNAP/WIC | Unresolved | Not conclusively found in public web pass | Unknown | dedicated retailer lists/locators |

## 3. Legal entity: AMSAL BUSINESS LLC

Source artifacts:

- `artifacts/quik_500x/comptroller_search_AMSAL_BUSINESS_LLC.json`
- `artifacts/quik_500x/comptroller_detail_32072821633.json`

Texas Comptroller franchise-tax result:

| Field | Value |
|---|---|
| Entity name | **AMSAL BUSINESS LLC** |
| Taxpayer ID | `32072821633` |
| SOS file number | `0803493995` |
| Right to transact in Texas | **ACTIVE** |
| SOS registration status | **ACTIVE** |
| Effective SOS registration date | `12/16/2019` |
| Registered agent | **MOIZ MANASIA** |
| Registered office | `5318 KRISTEN CIRCLE, SUGAR LAND, TX 77479` |
| Mailing address | `5318 KRISTEN CIR, SUGAR LAND, TX 77479-3771` |
| Report year | `2024` |
| Officer/director/manager info | MOIZ MANASIA — Director / President; SAIFUL SUNESARA — Manager |

Officer information as shown by Comptroller:

| Name | Title | Year | Address shown | Source |
|---|---|---:|---|---|
| MOIZ MANASIA | Director | 2024 | `5318 KRISTEN CI, SUGAR LAND, TX 77479` | SOS |
| MOIZ MANASIA | President | 2024 | `5318 KRISTEN CI, SUGAR LAND, TX 77479` | SOS |
| SAIFUL SUNESARA | Manager | 2024 | `14231 FM 1464 APT 8307, SUGAR LAND, TX 77498` | SOS |

## 4. TABC alcohol-license record — major finding

Source artifact: `artifacts/quik_500x/tabc_quik_amsal_result.md`  
Source system: TABC Public Inquiry, `https://apps.tabc.texas.gov/publicinquiry/`

Search performed:

- License Status Inquiry → Old Layout
- Trade Name: `QUIK`
- City: `HOUSTON`
- Status: Active
- CAPTCHA solved manually from the page image

Relevant record:

| Field | Value |
|---|---|
| License # | **BQ1085391** |
| AIMS License Type | **BQ** |
| AIMS License # | **106626510** |
| Trade Name | **QUIK FOOD STORE** |
| Owner | **AMSAL BUSINESS LLC** |
| Location Address | **1103 LATHROP ST #A, Houston, TX 77020, UNITED STATES** |
| Mailing Address | `335 May Meadow Ln, Richmond, TX 77406, United States` |
| County | Harris |
| Original issue date | `4/1/2020` |
| Status | **Active** |
| Expiration date | `3/31/2028` |
| Wine percent | `Upto 17%` |
| Location phone | blank in visible TABC result |

### Interpretation

This is the strongest record found. It proves that **AMSAL BUSINESS LLC is publicly listed by TABC as the owner/licensee of QUIK FOOD STORE at `1103 LATHROP ST #A`.** It also supports that the store is licensed for alcohol-related retail activity under AIMS type `BQ`, with wine up to 17% indicated by the TABC result.

Other active Houston `QUIK` results were visible in the same TABC query, but they are different locations/operators and should not be merged with this store:

| Trade name | Owner | Address | License |
|---|---|---|---|
| NEW QUIK N EASY | B K SINGH ENTERPRISES INC. | `8360 WINDFERN RD, Houston, TX 77040` | `BQ941038` |
| QUIK FOOD STORE | RAFIKA INVESTMENT LLC | `115 E CANINO RD, Houston, TX 77037-4405` | `BQ820529` |

## 5. Business-listing/storefront profile

Known current listing facts from prior live Google Maps check:

| Field | Value |
|---|---|
| Google listing name | `Quik food store` |
| Category | `Grocery store` |
| Address | `1103 Lathrop St Ste A, Houston, TX 77020` |
| Phone | `(713) 675-2133` |
| Hours captured | Wednesday `7 AM–12 AM`; listing showed open now / closes 12 AM |
| Rating/reviews | `4.1 stars`; earlier panel showed `19 reviews` |
| Website | no Quik website shown |
| Accessibility | wheelchair-accessible entrance icon shown |
| At this place | Orlandi Valuta |

## 6. Orlandi Valuta / Western Union inside-store service

Known from Google Maps and prior Tallow scrape capability check:

| Field | Value |
|---|---|
| Service/business name | Orlandi Valuta |
| Category | Money transfer service |
| Google relation | Located in / at Quik food store |
| Address shown by Google | `Quick Food Store, 1103 Lathrop St Ste A, Houston, TX 77020` |
| Phone | `(713) 675-2133` |
| Website shown | `locations.orlandivaluta.com` |
| URL probed | `https://locations.orlandivaluta.com/tx/houston/1103-lathrop-st-ste-a` |
| Artifact | `artifacts/quik_tallow_probe/orlandi_1103_lathrop.html` |

The Orlandi/Western Union page was fetchable but app-rendered/large; first-pass raw HTML did not expose a simple clean location object. This remains a strong lead but needs rendered app-state/API extraction for a fully verified Orlandi agent record.

## 7. Address conflict: 1102 vs 1103

### Sources saying 1103 / #A

| Source | Address | Strength |
|---|---|---|
| TABC Public Inquiry | `1103 LATHROP ST #A` | Primary regulator; strongest |
| Google Maps | `1103 Lathrop St Ste A` | Current listing evidence |
| Harris County parcel | `1103 LATHROP ST`, HCAD `0533290000001` | Primary parcel source; commercial/other class |

### Sources saying 1102 / Unit A

| Source | Address | Strength |
|---|---|---|
| OSM/Nominatim | `1102 Lathrop Street`, unit `A` | Open-map community data; conflict |
| Overpass | OSM node `10925049423`, `addr:housenumber=1102`, `addr:unit=A` | Same OSM data; conflict |

### Parcel comparison

Artifacts:

- `artifacts/quik_500x/harris_parcel_1103_full.json`
- `artifacts/quik_500x/harris_parcel_1102_full.json`

| Address | HCAD account | Owner | Class/use | Value | Legal | Interpretation |
|---|---:|---|---|---:|---|---|
| `1103 LATHROP ST` | `0533290000001` | LIEN SANDRA BUI | `F1`, land_use `8002` | `$273,963` | `LT 1 BLK 27`, `LIBERTY HEIGHTS SEC 3` | Commercial/other parcel; matches TABC/Google storefront better |
| `1102 LATHROP ST` | `0730430010024` | KING RICHARD ARLLEN | `A1`, land_use `1001` | `$240,688` market / `$159,530` appraised | `LT 24 BLK 1`, `DENVER ANNEX` | Residential-class parcel; OSM POI address likely stale/wrong/opposite-side geocode |

**Conclusion:** The TABC license largely resolves the legal address conflict in favor of **1103 LATHROP ST #A** for the licensed Quik Food Store. OSM’s `1102` tag should remain in the contradiction log, not used as the legal address unless a future physical sign/permit proves otherwise.

## 8. OpenStreetMap / Overpass nearby POIs

Artifacts:

- `artifacts/quik_500x/nominatim_Quik_Food_Store_1102_Lathrop_Street_Houston_TX_77020.json`
- `artifacts/quik_500x/overpass_500m_pois.json`

Relevant Overpass records within 500m:

| POI | Tags / address | Coordinates | Note |
|---|---|---|---|
| Quik Food Store | `addr:housenumber=1102`, `addr:unit=A`, `shop=convenience`, `check_date=2023-05-24` | `29.7692086, -95.3009047` | Conflicts with TABC/Google address |
| unnamed ATM | `amenity=atm`, `currency:USD=yes`, `drive_through=no`, `check_date=2023-05-24` | `29.7692007, -95.3008587` | Supports ATM at/near storefront |
| Laundry | `addr:housenumber=1102`, `addr:unit=B`, `shop=laundry`, `check_date=2023-05-24` | `29.7691093, -95.3009088` | Likely La Lavadita/washateria mapping conflict |

## 9. Houston Health / food inspection search

Source pages discovered:

- Houston Health Consumer Health permits page: `https://www.houstonhealth.org/services/permits`
- Food Permits page: `https://www.houstonhealth.org/services/permits/food-permits`
- Food inspection reports portal: `https://houston-tx.healthinspections.us/media/`
- Search form: `https://houston-tx.healthinspections.us/media/search.cfm`

Artifacts:

- `artifacts/quik_500x/health_search_Quik.html`
- `artifacts/quik_500x/health_search_Quick.html`
- `artifacts/quik_500x/health_search_AMSAL.html`
- `artifacts/quik_500x/health_search_AMSAL_BUSINESS_LLC.html`
- `artifacts/quik_500x/health_search_Lathrop.html`
- `artifacts/quik_500x/health_search_1103_Lathrop.html`
- `artifacts/quik_500x/health_search_1102_Lathrop.html`

Results observed from form POSTs:

| Search term | Result |
|---|---|
| `Quik` | No records found |
| `Quick` | No records found |
| `AMSAL` | No records found |
| `AMSAL BUSINESS LLC` | No records found |
| `Lathrop` | No records found |
| `1103 Lathrop` | No records found |
| `1102 Lathrop` | No records found |

Caveat: the portal’s main text box is labeled **Establishment Name**, so address searches may not be meaningful unless the portal supports hidden address filtering. The result does **not** prove no food permit exists; it means no obvious portal result appeared under these submitted search terms. An open-records request or alternate permit search may still be needed.

## 10. Houston permitting / certificate of occupancy

Sources discovered:

- Sold permits search page: `https://www.houstonpermittingcenter.org/sold-permits-search`
- Sold permits external search: `http://cohtora.houstontx.gov/approot/soldpermits/online_permit.htm`
- Occupancy inspections page: `https://www.houstonpermittingcenter.org/building-code-enforcement/occupancy-inspections`
- Inspection status page: `https://www.pdinet.pd.houstontx.gov/cohilms/webs/Inspection_Lookup.asp`
- Plan status page: `https://www.pdinet.pd.houstontx.gov/cohilms/webs/Plan_Lookup.asp`

Artifacts saved in `artifacts/quik_500x/` include those pages. A completed certificate-of-occupancy lookup for `1103 LATHROP ST #A` was **not** obtained in this pass; this remains one of the highest-yield next sources.

## 11. Texas Comptroller search expansion

Artifacts include Comptroller searches for:

- `AMSAL BUSINESS LLC`
- `AMSAL BUSINESS`
- `QUIK FOOD STORE`
- `QUICK FOOD STORE`
- `QUIK FOOD`
- `QUICK FOOD`
- `MOIZ MANASIA`
- `SAIFUL SUNESARA`
- `1103 LATHROP`
- `7136752133`

Important results:

| Query | Finding |
|---|---|
| `AMSAL BUSINESS LLC` | exact active entity found: `32072821633` |
| `QUIK FOOD STORE` | no exact Comptroller franchise-tax entity |
| `QUICK FOOD STORE` | no exact Comptroller franchise-tax entity |
| `MOIZ MANASIA` | no entity-name search result by that name |
| `SAIFUL SUNESARA` | no entity-name search result by that name |
| `1103 LATHROP` | no entity-name search result |
| `7136752133` | no entity-name search result |

The `QUIK FOOD` / `QUICK FOOD` broader searches returned other Texas entities, but the detail checks showed they were unrelated locations/operators or inactive names, not the 1103 Lathrop store. The TABC record, not Comptroller trade-name search, is what ties AMSAL to Quik.

## 12. Public web search layer

Bing and DuckDuckGo-style public web searches for AMSAL/Quik/Lathrop combinations were mostly noisy or blocked by bot challenges. Saved artifacts include Bing HTML/text snippets for AMSAL + Quik/Lathrop/TABC/lottery/SNAP/Western Union and officer names. No stronger public web record was found than the TABC/Comptroller/Google/OSM/Harris official-source chain.

## 13. Current license/permit matrix

| Category | Result | Source / artifact | Status |
|---|---|---|---|
| Texas entity | AMSAL BUSINESS LLC active, taxpayer `32072821633` | Comptroller detail | Verified |
| TABC alcohol license | `BQ1085391`, owner AMSAL BUSINESS LLC, trade name QUIK FOOD STORE, `1103 LATHROP ST #A`, active exp. `3/31/2028` | TABC Public Inquiry | Verified |
| Food establishment permit | No obvious result by Quik/Quick/AMSAL/Lathrop in Houston Health search portal | Houston Health Tyler portal artifacts | Unresolved |
| Certificate of occupancy | Source identified, specific CO result not retrieved | Houston Permitting Center / occupancy page | Unresolved |
| Sales tax permit | No separate public sales-tax permit result found; franchise-tax entity exists | Comptroller franchise-tax only | Unresolved |
| Tobacco/nicotine | Not found in this pass | Web/source search | Unresolved |
| Lottery retailer | Not found in this pass | Web/source search | Unresolved |
| SNAP/EBT/WIC | Not found in this pass | Web/source search | Unresolved |
| Money transfer / Orlandi | Google listing and Orlandi page URL support co-location; app-state not parsed | Google Maps / Orlandi URL artifact | Probable, needs deeper extraction |
| ATM | OSM node near same coordinates | Overpass | Probable |

## 14. What exactly is Quik Food Store?

Based on the strongest available evidence, Quik Food Store is:

1. **A retail convenience/grocery storefront** operating under the trade name **QUIK FOOD STORE**.
2. **Located/licensed at `1103 LATHROP ST #A, Houston, TX 77020`.**
3. **TABC-listed under owner/licensee `AMSAL BUSINESS LLC`** with active license **BQ1085391** / AIMS **106626510**.
4. **A place that likely offers alcohol retail activity under TABC license type `BQ`**, with the result explicitly showing wine up to 17%.
5. **A host/located-in site for Orlandi Valuta / Western Union money-transfer service**, according to Google Maps, though the official Orlandi page still needs deeper parsing.
6. **Likely co-located near/with an ATM and a laundry/washateria suite** per OSM/Google building context.

## 15. What is now proven vs still not proven

### Proven

- AMSAL BUSINESS LLC is an active Texas entity.
- TABC lists AMSAL BUSINESS LLC as owner/licensee of QUIK FOOD STORE at `1103 LATHROP ST #A`.
- The TABC license is active and expires `3/31/2028`.
- TABC license number is `BQ1085391`; AIMS license number is `106626510`.
- The 1103 parcel is HCAD `0533290000001`, owner LIEN SANDRA BUI.
- The store is not simply an OSM artifact; it appears in Google and TABC.

### Probable

- The Google `Quik food store` listing and the TABC `QUIK FOOD STORE` record refer to the same storefront.
- OSM’s `1102` address is stale/wrong or cross-street/addressing error, because TABC and Google both point to 1103/#A.
- Orlandi Valuta / Western Union is operating inside/at Quik Food Store.
- There is an ATM at/near the storefront.

### Unresolved

- Food permit holder and inspection history.
- Certificate of occupancy / occupancy permit history.
- Tobacco/nicotine permit status.
- Lottery retailer status.
- SNAP/EBT/WIC authorization.
- Whether AMSAL has a DBA/assumed-name filing for Quik Food Store at Harris County Clerk.
- Lease relationship between AMSAL and the parcel owner.
- Whether the store has historical prior operators before AMSAL/TABC issue date `4/1/2020`.

## 16. Highest-yield next steps

1. **Harris County Clerk assumed-name search** for `AMSAL BUSINESS LLC`, `QUIK FOOD STORE`, `QUICK FOOD STORE`, `MOIZ MANASIA`, `SAIFUL SUNESARA`, `1103 LATHROP`.
2. **City of Houston certificate-of-occupancy request/search** for `1103 LATHROP ST #A`.
3. **Houston Health open-records request** if the Tyler portal continues returning no obvious results by trade name.
4. **TABC detail/export capture** for BQ1085391 if a CSV/PDF export can be saved from the browser session.
5. **Orlandi/Western Union app-state/API extraction** to confirm the official money-transfer agent/location ID.
6. **Texas Lottery retailer list/locator** search by address and AMSAL/Quik.
7. **SNAP retailer locator** by coordinates/address.
8. **Storefront photos/street view** for signage: beer/wine, tobacco/vape, lottery, EBT, ATM, Western Union/Orlandi, suite/address sign.

## 17. Raw artifact index

Key artifacts:

```text
/mnt/Personal/Nixe/artifacts/quik_500x/identity_graph.json
/mnt/Personal/Nixe/artifacts/quik_500x/tabc_quik_amsal_result.md
/mnt/Personal/Nixe/artifacts/quik_500x/comptroller_detail_32072821633.json
/mnt/Personal/Nixe/artifacts/quik_500x/harris_parcel_1103_full.json
/mnt/Personal/Nixe/artifacts/quik_500x/harris_parcel_1102_full.json
/mnt/Personal/Nixe/artifacts/quik_500x/overpass_500m_pois.json
/mnt/Personal/Nixe/artifacts/quik_500x/nominatim_Quik_Food_Store_1102_Lathrop_Street_Houston_TX_77020.json
/mnt/Personal/Nixe/artifacts/quik_500x/health_search_Quik.html
/mnt/Personal/Nixe/artifacts/quik_500x/health_search_Quick.html
/mnt/Personal/Nixe/artifacts/quik_500x/health_search_AMSAL_BUSINESS_LLC.html
/mnt/Personal/Nixe/artifacts/quik_500x/page_https_www_houstonhealth_org_services_permits_food_permits.html
/mnt/Personal/Nixe/artifacts/quik_500x/page_https_www_houstonpermittingcenter_org_building_code_enforcement_occupancy_inspec.html
```

## 18. Bottom-line answer

The business is **QUIK FOOD STORE**, a convenience/grocery-type store at **1103 LATHROP ST #A**. The legal company now tied to it by primary regulator data is **AMSAL BUSINESS LLC**. The most important new proof is the active **TABC license BQ1085391**, which lists:

> **Trade Name:** QUIK FOOD STORE  
> **Owner:** AMSAL BUSINESS LLC  
> **Location:** 1103 LATHROP ST #A, Houston, TX 77020  
> **Status:** Active  
> **Expiration:** 3/31/2028

This is a substantial upgrade from the earlier “probable” theory: AMSAL is now verified as the TABC-listed owner/licensee for the Quik Food Store at this address. The remaining open work is to tie AMSAL/Quik through food, occupancy, tobacco/lottery/SNAP, DBA, and Orlandi/Western Union records.
