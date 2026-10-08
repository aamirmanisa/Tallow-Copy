# Quik Food Store / AMSAL BUSINESS LLC — Next 500x Deeper Information-Locating Prompt

Use this prompt **after** the completed 500x dossier at:

```text
/mnt/Personal/Nixe/docs/reports/quik-food-store-500x-dossier.md
```

The previous run already proved the key relationship:

> **TABC Public Inquiry lists `QUIK FOOD STORE` at `1103 LATHROP ST #A, Houston, TX 77020` with owner/licensee `AMSAL BUSINESS LLC`, license `BQ1085391`, AIMS `106626510`, active, expiring `3/31/2028`.**

This new prompt is not for repeating the same search. It is for locating **deeper, harder-to-find, higher-friction records** that can reveal the store’s permit footprint, regulatory history, DBA/assumed-name trail, physical occupancy, in-store services, and historical operator timeline.

---

## Mission

Go **another 500x deeper** on **Quik Food Store / AMSAL BUSINESS LLC** and locate every remaining public or requestable record connected to:

- the storefront/trade name **QUIK FOOD STORE / Quik Food Store**;
- legal operator/licensee **AMSAL BUSINESS LLC**;
- address **1103 LATHROP ST #A / STE A, Houston, TX 77020**;
- TABC license **BQ1085391** / AIMS **106626510**;
- Comptroller taxpayer ID **32072821633**;
- SOS file **0803493995**;
- phone **713-675-2133**;
- co-located/inside services such as **Orlandi Valuta / Western Union**, ATM, lottery, tobacco/vape, SNAP/EBT/WIC, beer/wine, food retail, and convenience-store operations.

The goal is to produce a **source-backed investigative map** of what exists, what was found, what requires manual portal interaction, and what requires an open-records request.

---

## Known verified facts to start from

### Business/license identity

| Field | Value |
|---|---|
| Trade name | **QUIK FOOD STORE** |
| Legal company / TABC owner | **AMSAL BUSINESS LLC** |
| TABC license | **BQ1085391** |
| AIMS license | **106626510** |
| AIMS license type | **BQ** |
| TABC location | **1103 LATHROP ST #A, Houston, TX 77020** |
| TABC status | **Active** |
| TABC original issue date | **4/1/2020** |
| TABC expiration | **3/31/2028** |
| TABC wine percent | **Upto 17%** |
| TABC mailing address | `335 May Meadow Ln, Richmond, TX 77406` |

### Entity identity

| Field | Value |
|---|---|
| Entity | **AMSAL BUSINESS LLC** |
| Texas taxpayer ID | `32072821633` |
| SOS file number | `0803493995` |
| Formation/effective date | `12/16/2019` |
| Status | Active |
| Registered agent | **MOIZ MANASIA** |
| Registered office | `5318 KRISTEN CIRCLE, SUGAR LAND, TX 77479` |
| Officers/managers | MOIZ MANASIA; SAIFUL SUNESARA |

### Property identity

| Address | HCAD account | Owner | Notes |
|---|---:|---|---|
| `1103 LATHROP ST` | `0533290000001` | LIEN SANDRA BUI | commercial-looking parcel, class/use `F1` / `8002` |
| `1102 LATHROP ST` | `0730430010024` | KING RICHARD ARLLEN | residential-class parcel; OSM conflict source |

### Important conflict

OSM/Nominatim has Quik Food Store at `1102 Lathrop Street Unit A`, but TABC and Google place it at `1103 LATHROP ST #A / Ste A`. Treat **TABC + Google + 1103 parcel** as stronger, but keep the OSM conflict in the log.

---

## Mandatory rules

1. **Do not re-prove what is already proven** unless needed for a source artifact. Start from the completed dossier.
2. **Every factual claim must cite** a source URL, file path, screenshot path, record ID, or requestable agency record type.
3. Separate these confidence levels:
   - `verified official record`
   - `verified listing evidence`
   - `probable match`
   - `unverified lead`
   - `negative search, limited portal`
   - `requires open-records request`
4. Do **not** infer private lease/ownership from parcel ownership.
5. Do **not** say “no record exists” unless the source definitively supports that. Say “no obvious public portal result found” when appropriate.
6. Keep raw artifacts under:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/
```

7. Save final report to:

```text
/mnt/Personal/Nixe/docs/reports/quik-food-store-next-500x-deeper-info.md
```

8. Save machine-readable relationship graph to:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/deeper_identity_graph.json
```

---

## Workspace setup

```bash
cd /mnt/Personal/Nixe
mkdir -p artifacts/quik_next_500x docs/reports
```

Read these first:

```text
/mnt/Personal/Nixe/AGENTS.md
/mnt/Personal/Nixe/tallow-search/AGENTS.md
/mnt/Personal/Nixe/docs/reports/quik-food-store-500x-dossier.md
/mnt/Personal/Nixe/artifacts/quik_500x/tabc_quik_amsal_result.md
/mnt/Personal/Nixe/artifacts/quik_500x/identity_graph.json
/mnt/Personal/Nixe/docs/prompts/quik-food-store-500x-deep-investigation-prompt.md
```

---

# Phase 1 — TABC deeper extraction

The existing TABC result is the strongest proof. Now dig into TABC deeper.

## 1.1 Re-open TABC Public Inquiry

Open:

```text
https://apps.tabc.texas.gov/publicinquiry/
```

Use:

- License Status Inquiry → Old Layout
- Trade Name: `QUIK`
- City: `HOUSTON`
- Status: Active
- Solve CAPTCHA manually if required.

Locate the record:

- License `BQ1085391`
- AIMS `106626510`
- Trade Name `QUIK FOOD STORE`
- Owner `AMSAL BUSINESS LLC`
- Address `1103 LATHROP ST #A`

## 1.2 Capture/export everything TABC exposes

Try each of these and save artifacts:

- Print Results HTML/PDF
- Export to Excel, if browser download works
- Copy visible result text to Markdown
- Screenshot the relevant result block
- Search by exact license `BQ1085391`
- Search by AIMS ID `106626510`
- Search by owner `AMSAL BUSINESS LLC`
- Search inactive statuses too, if possible, to find prior/cancelled licenses at same address or same owner
- Search administrative violations by license number if available
- Search complaints/protests if available
- Search application status for AMSAL/Quik if available

Save:

```text
artifacts/quik_next_500x/tabc_license_BQ1085391.md
artifacts/quik_next_500x/tabc_license_BQ1085391.html
artifacts/quik_next_500x/tabc_license_BQ1085391_screenshot.png
artifacts/quik_next_500x/tabc_admin_violations_BQ1085391.*
artifacts/quik_next_500x/tabc_owner_AMSAL_search.*
artifacts/quik_next_500x/tabc_inactive_address_1103_lathrop.*
```

## 1.3 Determine exact license meaning

Find official TABC material defining **AIMS License Type `BQ`**.

Search official TABC pages/docs for:

```text
TABC BQ license type
TABC AIMS BQ license
site:tabc.texas.gov BQ license permit type
"Wine and Malt Beverage Retailer's Off-Premise Permit" "BQ"
"BQ" "Texas Alcoholic Beverage Commission" "off-premise"
```

Extract:

- exact permit/license name;
- what it authorizes;
- on-premise vs off-premise status;
- whether beer/malt beverages are included;
- whether wine up to 17% means wine-only or part of a mixed authorization;
- signage requirements if relevant;
- renewal cycles and fee clues if public.

Add a confidence note if no official definition is found.

---

# Phase 2 — Harris County Clerk: DBA / assumed name / real property / liens / UCC

This is the highest-yield missing layer.

## 2.1 Harris County Clerk assumed-name search

Search Harris County Clerk records for:

```text
AMSAL BUSINESS LLC
AMSAL BUSINESS
QUIK FOOD STORE
QUICK FOOD STORE
QUIK FOOD
QUICK FOOD
MOIZ MANASIA
SAIFUL SUNESARA
1103 LATHROP
LATHROP ST
BQ1085391
106626510
335 MAY MEADOW
5318 KRISTEN
7136752133
```

For each hit, extract:

| Field | Required |
|---|---|
| record type | yes |
| filing/instrument number | yes |
| filing date | yes |
| expiration date if DBA | yes |
| owner/registrant | yes |
| assumed name | yes |
| address | yes |
| linked image/PDF URL | yes if available |
| source URL/artifact | yes |
| match confidence | yes |

Save PDFs/images if publicly downloadable.

## 2.2 Clerk real-property search

Search by:

- parcel owner `LIEN SANDRA BUI`;
- mailing address `2207 WINDY MEADOW DR`;
- legal description `LT 1 BLK 27 LIBERTY HEIGHTS SEC 3`;
- property address `1103 LATHROP`;
- AMSAL/Quik/operator names;
- suite address if supported.

Look for:

- leases or memorandum of lease;
- deeds;
- deed of trust;
- assignment;
- liens;
- releases;
- UCC-like filings if in county records;
- assumed name links;
- tax liens;
- lawsuits/judgment abstracts.

Build a timeline.

## 2.3 Texas UCC / Secretary of State collateral search

If accessible, search Texas SOS/UCC for:

```text
AMSAL BUSINESS LLC
MOIZ MANASIA
SAIFUL SUNESARA
QUIK FOOD STORE
1103 LATHROP
```

Look for secured-party filings that could reveal:

- equipment financing;
- inventory collateral;
- POS/ATM equipment;
- lottery/tobacco/alcohol distributor financing;
- business loan lender.

Do not overstate; UCC records show secured transactions, not necessarily ownership of every asset.

---

# Phase 3 — City of Houston certificate of occupancy and permits

## 3.1 Certificate of Occupancy / Occupancy Inspection

Source pages already found:

```text
https://www.houstonpermittingcenter.org/building-code-enforcement/occupancy-inspections
https://www.pdinet.pd.houstontx.gov/cohilms/webs/Inspection_Lookup.asp
https://www.pdinet.pd.houstontx.gov/cohilms/webs/Plan_Lookup.asp
http://cohtora.houstontx.gov/approot/soldpermits/online_permit.htm
```

Search exact variants:

```text
1103 LATHROP ST
1103 LATHROP
1103 LATHROP ST A
1103 LATHROP ST #A
1103 LATHROP STE A
LATHROP 1103
QUIK FOOD STORE
AMSAL BUSINESS LLC
```

Extract:

| Field | Required |
|---|---|
| permit/CO number | yes |
| project/occupancy name | yes |
| address/suite | yes |
| applicant/owner/tenant | yes |
| work description | yes |
| issue date | yes |
| final/inspection date | yes |
| status | yes |
| occupancy/use classification | yes |
| source URL/artifact | yes |

## 3.2 Sold permits and weekly XLS archives

Houston sold permit pages have XLS/XLSX archives. Search recent archives for:

```text
1103 LATHROP
77020
AMSAL
QUIK
```

Do not manually open every file blindly; script downloads and searches text/CSV-converted spreadsheets where possible.

Targets:

- change of use;
- remodel;
- electrical/plumbing/mechanical;
- sign permits;
- occupancy compliance;
- fire alarm/sprinkler if any;
- health/food establishment buildout.

## 3.3 Open-records request if public portal fails

Draft a request to City of Houston asking for:

> All certificates of occupancy, occupancy inspection records, building/electrical/plumbing/mechanical/sign permits, applications, plan review records, violation records, and final inspection records for `1103 LATHROP ST #A`, `1103 LATHROP ST STE A`, and `1103 LATHROP ST`, Houston, TX 77020, from 2018 through present, including records mentioning `QUIK FOOD STORE`, `QUICK FOOD STORE`, or `AMSAL BUSINESS LLC`.

Save draft as:

```text
artifacts/quik_next_500x/open_records_city_houston_co_permits_request.md
```

---

# Phase 4 — Houston Health Department food permits and inspections

Prior Houston Health Tyler portal searches returned no obvious results. Now go deeper.

## 4.1 Tyler portal advanced probing

Start from:

```text
https://houston-tx.healthinspections.us/media/search.cfm
```

Search by establishment name variants:

```text
QUIK
QUICK
QUIK FOOD
QUICK FOOD
QUIK FOOD STORE
AMSAL
AMSAL BUSINESS
LATHROP
```

Try facility types:

- Convenience Grocery - Open Food
- Convenience Grocery - Packaged Food Only
- Convenience Grocery - Self Service
- Retail Food Market - Multi Service
- Retail Food Market with Meat Market
- Other Food Establishment

Try match modes:

- Similar
- Exact

Try zip:

```text
77020
```

Record whether the form supports ZIP/facility filters and whether results appear.

## 4.2 Discover hidden report endpoints

Inspect HTML for links, query params, and form fields:

- `establishment_id`
- `license_id`
- `inspectionID`
- `_report_full.cfm`
- `establishment.cfm`
- `insp_id`
- `permit`

If results exist, fetch inspection reports and parse:

| Field | Required |
|---|---|
| establishment name | yes |
| permit/license number | yes |
| facility type | yes |
| address | yes |
| inspection date | yes |
| inspection type | yes |
| score / demerits | yes |
| violations | yes |
| correction status | yes |
| source URL/artifact | yes |

## 4.3 Open-records request if portal fails

Draft request to Houston Health:

> Please provide all food establishment permits, permit applications, inspection reports, violation notices, enforcement actions, complaints, and related records from 2018 through present for `QUIK FOOD STORE`, `QUICK FOOD STORE`, `AMSAL BUSINESS LLC`, and the location `1103 LATHROP ST #A / STE A, Houston, TX 77020`.

Save:

```text
artifacts/quik_next_500x/open_records_houston_health_food_request.md
```

---

# Phase 5 — Texas Comptroller / sales tax / franchise tax deeper trail

## 5.1 Comptroller entity detail

Fetch/save current details for:

```text
https://comptroller.texas.gov/data-search/franchise-tax/32072821633
```

Extract every field, including:

- entity status;
- right to transact;
- state of formation;
- SOS file;
- registered agent;
- registered office;
- mailing address;
- officer info;
- report year;
- any DBA field;
- data freshness/update date if exposed.

## 5.2 Sales tax permit/public taxable entity limits

Determine if Texas has a public lookup for sales-tax permits by address, taxpayer, or permit holder. Search official Comptroller pages only first.

Search terms:

```text
site:comptroller.texas.gov "sales tax permit" "AMSAL BUSINESS LLC"
site:comptroller.texas.gov "1103 LATHROP"
site:comptroller.texas.gov "taxable entity" "AMSAL BUSINESS LLC"
Texas Comptroller sales tax permit lookup business address
```

If not public, draft open-records/public-information request asking for:

- sales tax permit/account public fields for AMSAL BUSINESS LLC at 1103 Lathrop;
- outlet/location start/end dates;
- DBA/outlet name if public;
- NAICS/SIC if public.

Save:

```text
artifacts/quik_next_500x/open_records_texas_comptroller_sales_tax_request.md
```

---

# Phase 6 — Tobacco / nicotine / cigarette / vape permits

Find the current Texas public authority for cigarette/tobacco/nicotine/vape retail permits.

Search official sources for:

```text
Texas cigarette tobacco retailer permit lookup
Texas comptroller cigarette tobacco permit search
AMSAL BUSINESS LLC tobacco permit
QUIK FOOD STORE tobacco permit
1103 LATHROP tobacco
```

For each source:

- identify agency;
- identify whether public lookup exists;
- search by AMSAL, Quik, address, zip, phone;
- save results or no-result evidence;
- determine if an open-records request is needed.

Draft request if needed:

```text
artifacts/quik_next_500x/open_records_tobacco_nicotine_request.md
```

Request public records for retailer permits/licenses tied to:

- AMSAL BUSINESS LLC;
- QUIK FOOD STORE;
- 1103 LATHROP ST #A;
- 713-675-2133;
- 2020-present.

---

# Phase 7 — Texas Lottery retailer search

Search for a Texas Lottery retailer lookup or downloadable retailer list.

Search terms:

```text
Texas Lottery retailer locator 1103 Lathrop
Texas Lottery retailer list download
site:txlottery.org "QUIK FOOD STORE"
site:txlottery.org "AMSAL BUSINESS"
site:txlottery.org "1103 LATHROP"
```

Search by:

- address;
- business name;
- phone;
- zip `77020`;
- map radius around `29.7692086,-95.3009047` and `29.7690025,-95.3012967`.

Extract:

| Field | Required |
|---|---|
| retailer name | yes |
| retailer number | if public |
| address | yes |
| phone | if public |
| products/services | if public |
| source URL/artifact | yes |
| confidence | yes |

If no public result, draft:

```text
artifacts/quik_next_500x/open_records_texas_lottery_retailer_request.md
```

---

# Phase 8 — SNAP / EBT / WIC authorization

## 8.1 USDA SNAP retailer locator

Use official USDA SNAP retailer locator/data if accessible. Search by:

- `1103 LATHROP ST`
- coordinates near storefront;
- business name `QUIK FOOD STORE`;
- zip `77020`.

Extract:

| Field | Required |
|---|---|
| SNAP retailer name | yes |
| address | yes |
| distance | yes |
| store type | if public |
| authorization status/date | if public |
| source URL/artifact | yes |

## 8.2 Texas WIC vendor search

Search Texas WIC vendor/retailer data by address/name/zip.

Search terms:

```text
Texas WIC vendor locator Quik Food Store Houston
Texas WIC vendor list 77020
site:texaswic.org "QUIK FOOD"
site:hhs.texas.gov "QUIK FOOD STORE"
```

Label WIC separately from SNAP; do not merge.

---

# Phase 9 — Orlandi Valuta / Western Union deep extraction

The previous run fetched:

```text
https://locations.orlandivaluta.com/tx/houston/1103-lathrop-st-ste-a
```

Now extract the real location metadata.

## 9.1 Static and dynamic extraction

From the Orlandi page HTML and JS bundles:

- search for `__NEXT_DATA__`, `window.__`, `apollo`, `graphql`, `location`, `agent`, `store`, `western`, `WU`, `orlandi`, `1103`, `Lathrop`, `713`;
- list external JS bundle URLs;
- download JS bundles;
- search for API endpoints;
- replay API calls if endpoints are public;
- use browser rendering if needed.

Save:

```text
artifacts/quik_next_500x/orlandi_page.html
artifacts/quik_next_500x/orlandi_js_bundle_index.md
artifacts/quik_next_500x/orlandi_location_extracted.json
```

## 9.2 Extract target fields

| Field | Required |
|---|---|
| official location/agent name | yes |
| agent/store ID | if public |
| services offered | yes |
| address | yes |
| phone | yes |
| hours | yes |
| provider relationship to Quik | yes |
| source endpoint/URL | yes |
| confidence | yes |

## 9.3 MSB licensing context

Careful: Western Union/Orlandi may be the licensed money transmitter, while Quik may be an agent location. Do not call Quik a licensed MSB unless official records say so.

Search:

```text
FinCEN MSB registrant AMSAL BUSINESS LLC
FinCEN MSB Quik Food Store Houston
Texas money services business license Orlandi Valuta agent 1103 Lathrop
Western Union agent locator 1103 Lathrop
```

Capture only public records. Label if the public record refers to Western Union/Orlandi rather than AMSAL.

---

# Phase 10 — Storefront photos, signage, and physical evidence

Use Google Maps/Street View/listing photos and other public photos where accessible.

Capture evidence of signs for:

- Quik Food Store name;
- suite/address number `1103` / `A`;
- beer/wine;
- tobacco/cigarettes/vape;
- lottery;
- EBT/SNAP;
- ATM;
- Western Union / Orlandi Valuta;
- hours;
- phone number;
- health permit placard/window permits;
- neighboring `La Lavadita` suite B.

For each photo/screenshot:

| Field | Required |
|---|---|
| source | yes |
| capture date / image date if shown | yes |
| what is visible | yes |
| exact text visible | yes |
| confidence | yes |
| screenshot path | yes |

Save screenshots under:

```text
artifacts/quik_next_500x/storefront_photos/
```

---

# Phase 11 — Reviews, business hours, and operational profile

Collect and summarize current listing/review evidence without overusing personal reviewer data.

Sources:

- Google Maps;
- Bing Places;
- Yelp/Foursquare/MapQuest/YellowPages if source pages load;
- OSM history if relevant.

Extract:

- rating/review count;
- hours;
- categories;
- services mentioned in reviews/photos;
- earliest/latest review dates visible;
- signs of recent operation;
- repeated mentions of products/services.

Avoid quoting private individuals extensively; summarize business-relevant content only.

---

# Phase 12 — Historical operator timeline

Build timeline from 2018-present, anchored by:

- AMSAL formation date `12/16/2019`;
- TABC original issue `4/1/2020`;
- TABC renewal/expiration `3/31/2028`;
- Google/OSM `check_date=2023-05-24`;
- any permits/CO/health inspections;
- any DBA filings;
- any prior TABC inactive licenses at same address;
- property tax/deed dates;
- storefront photo dates.

Timeline row format:

| Date | Event | Entity/name | Source | Confidence |
|---|---|---|---|---|

---

# Phase 13 — People and related-entity mapping

For **MOIZ MANASIA** and **SAIFUL SUNESARA**, search public official/business sources for related entities only when relevant to AMSAL/Quik.

Sources:

- Texas Comptroller entity search;
- Texas SOS if accessible;
- TABC owner/licensee searches;
- Harris assumed-name records;
- UCC records;
- court records only if public and relevant.

Do not speculate on personal information beyond public business roles. Do not publish unrelated personal details unless necessary to disambiguate business records.

Output:

```text
artifacts/quik_next_500x/related_entities_people.md
```

Fields:

| Person/entity | Role | Related record | Source | Relevance | Confidence |
|---|---|---|---|---|---|

---

# Phase 14 — Court, code, and enforcement search

Search public records for:

- Harris County civil cases;
- Houston municipal court/code cases;
- TABC complaints/admin violations;
- health enforcement actions;
- code enforcement/311 cases;
- fire marshal if public.

Queries:

```text
"AMSAL BUSINESS LLC" court
"QUIK FOOD STORE" "1103 LATHROP" violation
"BQ1085391" violation
"106626510" TABC violation
"1103 LATHROP" "code enforcement"
"1103 LATHROP" "Houston" "permit"
```

Do not imply wrongdoing from a mere search hit. For any enforcement/court record, capture:

- case/record number;
- parties;
- filing/date;
- allegation/type;
- disposition/status;
- source;
- whether it actually matches this business/address/entity.

---

# Phase 15 — Advanced Tallow reproducibility pass

Create a reproducible Tallow script that fetches every public non-CAPTCHA source discovered.

Target script:

```text
/mnt/Personal/Nixe/scripts/quik_next_500x_public_sources.tl
```

Required:

- `@legal` annotation with public-record purpose;
- no secrets;
- saves raw artifacts;
- sanitizer for response bodies if needed;
- fetches Comptroller detail, Harris parcel, OSM/Nominatim, Overpass if request format works, Houston Health public pages, Houston Permitting pages, Orlandi page, TABC landing page;
- logs status code and output file path.

Run:

```bash
./target/debug/tallow check scripts/quik_next_500x_public_sources.tl
./target/debug/tallow run scripts/quik_next_500x_public_sources.tl
./target/debug/tallow audit scripts/quik_next_500x_public_sources.tl
```

Save output log:

```text
artifacts/quik_next_500x/tallow_run_log.txt
artifacts/quik_next_500x/tallow_audit.txt
```

If Tallow fails on a source, record the exact error and use Python/browser fallback. Do not fake a successful scrape.

---

# Phase 16 — Open-records request packet

Create a complete request packet directory:

```text
/mnt/Personal/Nixe/artifacts/quik_next_500x/open_records_packet/
```

Include request drafts for:

1. City of Houston Permitting Center / CO / building permits.
2. Houston Health Department food permits/inspections.
3. Texas Comptroller sales-tax/public outlet records.
4. Texas tobacco/nicotine/cigarette retailer permit records.
5. Texas Lottery retailer records.
6. TABC full license/application/violation/public file for BQ1085391.
7. Harris County Clerk assumed-name documents if not downloadable.

Each request must include:

- exact subject names;
- exact address variants;
- date range `2018-present`;
- known IDs;
- requested formats: PDF/CSV/electronic;
- statement requesting public portions only;
- request to withhold/redact confidential info rather than deny entire request;
- contact placeholder `[REQUESTER EMAIL/PHONE]` rather than real private details unless user provides them.

Known IDs to include:

```text
QUIK FOOD STORE
QUICK FOOD STORE
AMSAL BUSINESS LLC
Taxpayer ID: 32072821633
SOS file: 0803493995
TABC license: BQ1085391
AIMS license: 106626510
Address: 1103 LATHROP ST #A / STE A / SUITE A, Houston, TX 77020
Phone: 713-675-2133
HCAD account: 0533290000001
```

---

# Phase 17 — Final deliverables

Produce these files:

```text
/mnt/Personal/Nixe/docs/reports/quik-food-store-next-500x-deeper-info.md
/mnt/Personal/Nixe/artifacts/quik_next_500x/deeper_identity_graph.json
/mnt/Personal/Nixe/artifacts/quik_next_500x/source_status_matrix.csv
/mnt/Personal/Nixe/artifacts/quik_next_500x/open_records_packet/
```

## Final report required sections

1. **Executive summary of new findings only**
2. **What the previous dossier already proved**
3. **New official records found**
4. **New listing/photo/storefront evidence found**
5. **License/permit matrix**
6. **DBA/assumed-name results**
7. **Food/health inspection results**
8. **CO/building permit results**
9. **Tobacco/lottery/SNAP/WIC results**
10. **Orlandi/Western Union extraction results**
11. **People/related-entity map**
12. **Historical timeline**
13. **Contradiction log**
14. **Sources attempted with no result**
15. **Open-records requests drafted / still needed**
16. **Raw artifact index**
17. **Next top 10 actions if still not enough**

## Source status matrix columns

Create `source_status_matrix.csv` with:

```csv
source_name,source_type,url_or_portal,query_terms,status,result_summary,artifact_path,next_action,confidence,notes
```

Statuses:

- `found_record`
- `no_obvious_result`
- `blocked_captcha`
- `manual_needed`
- `open_records_needed`
- `source_unavailable`
- `not_relevant`

---

# Phase 18 — Decision standard

At the end, answer these directly:

1. What is **newly verified** beyond the prior dossier?
2. What remains **not publicly visible without open records**?
3. Which record would most strongly prove the full legal/operator footprint?
4. Is AMSAL BUSINESS LLC tied to Quik only through TABC, or also through food/CO/DBA/sales-tax/other records?
5. Are there signs that Quik offers lottery/tobacco/SNAP/WIC/ATM/Western Union, and which are verified vs only visible/listed?
6. What is the most likely historical timeline from 2019 to now?
7. What should be requested next from government agencies?

---

## Final one-paragraph target answer

The report should be able to end with a short statement like:

> After the deeper run, Quik Food Store is verified as [summary], AMSAL BUSINESS LLC is tied through [records], the storefront’s public license/permit footprint includes [records], unresolved public-record gaps are [gaps], and the highest-yield next action is [specific request/source].

Do not fill this target paragraph until the deeper run is actually completed with source-backed findings.
