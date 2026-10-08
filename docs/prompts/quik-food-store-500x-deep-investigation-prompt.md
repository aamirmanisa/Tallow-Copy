# Quik Food Store — 500x Deep Business Investigation Prompt

Use this prompt to run an ultra-deep, source-backed investigation into **Quik Food Store / Quik food store** at/near **1103 Lathrop St Ste A, Houston, TX 77020**. The goal is to determine exactly what this business is, who legally operates it, what services are inside it, which licenses/permits/registrations are attached to it, and what can/cannot be proven from public records.

## Known facts already verified

### Current map/business-listing facts

- **Google Maps business name:** `Quik food store`
- **Google Maps category:** `Grocery store`
- **Google Maps address:** `1103 Lathrop St Ste A, Houston, TX 77020`
- **Google Maps phone:** `(713) 675-2133`
- **Google Maps hours captured:** Wednesday `7 AM–12 AM`; listing showed open now / closes 12 AM at time checked
- **Google Maps rating/reviews:** `4.1 stars`; earlier listing showed `19 reviews`
- **Google Maps website for Quik:** none shown / “Add website” shown
- **Google Maps accessibility:** wheelchair-accessible entrance icon shown
- **Google Maps co-located business:** `Orlandi Valuta`, category `Money transfer service`, located in/at Quik Food Store, same phone `(713) 675-2133`, website shown as `locations.orlandivaluta.com`

### OSM / open-map facts

OpenStreetMap / Nominatim / Overpass confirms a Quik POI nearby:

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

**Critical conflict:** Google says `1103 Lathrop St Ste A`; OSM says `1102 Lathrop Street, Unit A`. Treat this as unresolved until official permit/CO/signage/photo evidence confirms the correct physical/legal address.

### Harris County parcel facts

Harris County ArcGIS parcel exact-address lookup confirms these are distinct parcels:

| Address | HCAD account | Owner | Use/class | Legal | Notes |
|---|---:|---|---|---|---|
| `1102 LATHROP ST` | `0730430010024` | `KING RICHARD ARLLEN` | land_use `1001`, class `A1` | `LT 24 BLK 1`, `DENVER ANNEX` | Residential-class in HCAD layer; less consistent with storefront |
| `1103 LATHROP ST` | `0533290000001` | `LIEN SANDRA BUI` | land_use `8002`, class `F1` | `LT 1 BLK 27`, `LIBERTY HEIGHTS SEC 3` | More consistent with commercial storefront |

Known 1103 parcel feature:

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

### Texas Comptroller / company-name lead

User-provided company name: **AMSAL BUSINESS LLC**.

Live Texas Comptroller franchise-tax search verified an entity with that exact name:

- Search: `https://comptroller.texas.gov/data-search/franchise-tax?name=AMSAL%20BUSINESS%20LLC`
- Result: `{"success":true,"data":[{"name":"AMSAL BUSINESS LLC","taxpayerId":"32072821633","mailingAddressZip":"77479"}],"count":1}`
- Detail URL: `https://comptroller.texas.gov/data-search/franchise-tax/32072821633`

Extracted entity detail from Comptroller:

```json
{
  "taxpayerId": "32072821633",
  "name": "AMSAL BUSINESS LLC",
  "dbaName": null,
  "mailingAddressStreet": "5318 KRISTEN CIR",
  "mailingAddressCity": "SUGAR LAND",
  "mailingAddressState": "TX",
  "mailingAddressZip": "77479",
  "mailingAddressZip4": "3771",
  "rightToTransactTX": "ACTIVE",
  "stateOfFormation": "TX",
  "sosRegistrationStatus": "ACTIVE",
  "effectiveSosRegistrationDate": "12/16/2019",
  "sosFileNumber": "0803493995",
  "registeredAgentName": "MOIZ MANASIA",
  "registeredOfficeAddressStreet": "5318 KRISTEN CIRCLE",
  "registeredOfficeAddressCity": "SUGAR LAND",
  "registeredOfficeAddressState": "TX",
  "registeredOfficeAddressZip": "77479",
  "reportYear": "2024",
  "officerInfo": [
    {"AGNT_NM":"MOIZ MANASIA", "AGNT_TITL_TX":"DIRECTOR", "AGNT_ACTV_YR":"2024", "SOURCE":"SOS"},
    {"AGNT_NM":"MOIZ MANASIA", "AGNT_TITL_TX":"PRESIDENT", "AGNT_ACTV_YR":"2024", "SOURCE":"SOS"},
    {"AGNT_NM":"SAIFUL SUNESARA", "AGNT_TITL_TX":"MANAGER", "AGNT_ACTV_YR":"2024", "SOURCE":"SOS"}
  ]
}
```

Earlier exact trade-name searches returned no Comptroller entity directly named `QUIK FOOD STORE` / `QUICK FOOD STORE`:

- `https://comptroller.texas.gov/data-search/franchise-tax?name=QUIK%20FOOD%20STORE` → `{"success":true,"data":[],"count":0}`
- `https://comptroller.texas.gov/data-search/franchise-tax?name=QUICK%20FOOD%20STORE` → `{"success":true,"data":[],"count":0}`

**Updated working theory:** Quik Food Store may be the trade name/storefront, while **AMSAL BUSINESS LLC** may be the legal operator/permit holder. This relationship is **not fully proven yet** until tied by an official record such as a DBA/assumed-name filing, food permit, TABC license, sales-tax permit, certificate of occupancy, lottery/tobacco/SNAP record, or signed/location listing that connects AMSAL BUSINESS LLC to Quik Food Store or to `1103/1102 Lathrop`.

### Current working conclusion

**Quik Food Store appears to be a small grocery/convenience-store storefront, most likely operating at Google’s `1103 Lathrop St Ste A` location, with an in-store/co-located Orlandi Valuta / Western Union money-transfer service.**

However, public-record proof of the legal operator, sales-tax permit holder, food permit holder, TABC/tobacco/lottery/SNAP status, and certificate-of-occupancy status remains unresolved.

## Mission

Go **500x deep** into Quik Food Store. Build a dossier that answers:

1. Exactly what is Quik Food Store?
2. Is it legally a grocery store, convenience store, food establishment, corner store, beer/wine retailer, tobacco retailer, lottery retailer, SNAP/WIC/EBT merchant, Western Union/Orlandi agent, or some combination?
3. Is the correct address `1103 Lathrop St Ste A`, `1102 Lathrop St Unit A`, or both due to mapping/source error?
4. What legal entity, person, DBA, assumed name, or permit holder operates it?
5. What public licenses, permits, registrations, inspections, violations, certificates, or enforcement records exist?
6. What services are inside it, especially Orlandi Valuta / Western Union?
7. What does the storefront physically show: signs, suite labels, beer/wine/tobacco/lottery/SNAP/ATM/Western Union signage?
8. What can be proven from official sources, what is only listing evidence, and what remains unknown?

## Rules

- Do not infer business ownership from parcel ownership.
- Do not merge `1102` and `1103` unless official or physical evidence supports it.
- Every factual claim must cite a source URL, artifact path, or tool output.
- Label facts as `verified`, `probable`, `lead`, `conflict`, or `unresolved`.
- Search by all variants:
  - `Quik Food Store`
  - `Quik food store`
  - `Quick Food Store`
  - `Quick Food`
  - `Quik Food`
  - `QUIK FOOD STORE`
  - `QUICK FOOD STORE`
  - `1103 Lathrop St Ste A`
  - `1103 Lathrop St`
  - `1102 Lathrop Street Unit A`
  - phone `(713) 675-2133`, `7136752133`, `713-675-2133`
  - `Orlandi Valuta 1103 Lathrop`
  - `Western Union 1103 Lathrop`
- Search both `1102` and `1103` because source conflict is material.
- Keep all raw artifacts under `/mnt/Personal/Nixe/artifacts/quik_500x/`.
- Do not expose secrets or unrelated `.env` material from Nixe.

## Workspace setup

Start here:

```bash
cd /mnt/Personal/Nixe
```

Read:

```text
/mnt/Personal/Nixe/AGENTS.md
/mnt/Personal/Nixe/tallow-search/AGENTS.md
/mnt/Personal/Nixe/docs/prompts/1103-lathrop-quik-food-store-dossier.md
/mnt/Personal/Nixe/docs/prompts/quik-food-store-tallow-scrape-capability-check.md
```

Existing useful scripts/artifacts:

```text
/mnt/Personal/Nixe/scripts/quik_tallow_artifact_probe.tl
/mnt/Personal/Nixe/scripts/quik_food_store_tallow_probe.tl
/mnt/Personal/Nixe/scripts/quik_google_maps_browser_probe.tl
/mnt/Personal/Nixe/artifacts/quik_tallow_probe/nominatim_quik.json
/mnt/Personal/Nixe/artifacts/quik_tallow_probe/harris_parcel_1103.json
/mnt/Personal/Nixe/artifacts/quik_tallow_probe/orlandi_1103_lathrop.html
/mnt/Personal/Nixe/artifacts/quik_tallow_probe/tabc_public_inquiry.html
```

## Phase 1 — Build canonical identity graph

Create `/mnt/Personal/Nixe/artifacts/quik_500x/identity_graph.json` with nodes:

- Quik Food Store / trade name
- Quik Google Maps listing
- OSM node `10925049423`
- phone `(713) 675-2133`
- address candidate `1103 Lathrop St Ste A`
- address candidate `1102 Lathrop Street Unit A`
- parcel `0533290000001` / 1103 Lathrop
- parcel `0730430010024` / 1102 Lathrop
- parcel owner `LIEN SANDRA BUI`
- parcel owner `KING RICHARD ARLLEN`
- co-located service `Orlandi Valuta`
- possible franchisor/service provider `Western Union`
- neighboring/suite business `La Lavadita | Lavanderia | Washateria`

Edges must include source, confidence, and relationship type:

- `listed_at`
- `located_in`
- `same_phone_as`
- `mapped_as`
- `parcel_candidate_for`
- `co_located_with`
- `possible_dba_of`
- `unresolved_conflict_with`

## Phase 2 — Business listing and storefront evidence

### Google Maps

Use Hermes browser first because Tallow browser was weak for Google Maps in this environment.

Open:

```text
https://www.google.com/maps/search/Quik+Food+Store+1103+Lathrop+St+Ste+A+Houston+TX+77020
```

Capture:

- business name
- category
- rating/review count
- address
- phone
- hours all days
- photos count if visible
- street-view/storefront signs
- “At this place” businesses
- Orlandi listing details
- any review text mentioning products/services: beer, wine, lottery, EBT, Western Union, money orders, washateria, laundromat, tacos, groceries, cigarettes, vapes, check cashing, ATM

Save:

```text
artifacts/quik_500x/google_maps_quik_snapshot.txt
artifacts/quik_500x/google_maps_quik_screenshot.png
artifacts/quik_500x/google_maps_orlandi_snapshot.txt
artifacts/quik_500x/google_maps_photos_notes.md
```

### OSM / Overpass

Run via Python if Tallow POST still returns 406:

```python
[out:json][timeout:30];
(
  nwr(around:500,29.7690025,-95.3012967)[name~"Quik|Quick",i];
  nwr(around:500,29.7690025,-95.3012967)[shop];
  nwr(around:500,29.7690025,-95.3012967)[amenity];
  nwr(around:500,29.7690025,-95.3012967)[office];
);
out tags center;
```

Save raw JSON and produce a POI table.

### Other listings

Search and capture, but classify as leads unless source is primary/current:

- Apple Maps
- Bing Maps
- Yelp
- Facebook
- Instagram
- YellowPages
- Foursquare
- Manta
- BBB
- Dun & Bradstreet
- Chamber/merchant pages
- Western Union / Orlandi locator pages
- payment apps / delivery apps only if public and relevant

Queries:

```text
"Quik Food Store" "Houston" "Lathrop"
"Quik Food Store" "713-675-2133"
"Quick Food Store" "713-675-2133"
"1103 Lathrop St Ste A"
"1102 Lathrop" "Quik Food Store"
"Quik Food Store" "Western Union"
"Quik Food Store" "Orlandi"
"1103 Lathrop" "money transfer"
"1103 Lathrop" "grocery"
"1103 Lathrop" "convenience"
```

## Phase 3 — Legal entity / DBA / assumed name

### Texas Comptroller franchise-tax search

Already checked exact names and got no results. Expand searches:

```text
QUIK
QUICK FOOD
FOOD STORE HOUSTON LATHROP
LATHROP FOOD
1103 LATHROP
7136752133
LIEN SANDRA BUI
SANDRA BUI
BUI LIEN
```

Use endpoint pattern:

```text
https://comptroller.texas.gov/data-search/franchise-tax?name=<QUERY>
```

For every result, fetch detail pages like:

```text
https://comptroller.texas.gov/data-search/franchise-tax/<taxpayerId>
```

Extract:

- entity name
- taxpayer ID
- SOS file number
- formation date
- status / right to transact
- registered agent
- registered address
- mailing address
- officer/director if public

### Texas SOS / OpenCorporates / Bizapedia

Use third-party sources only as leads; verify with state/county sources.

Search:

```text
"Quik Food Store" "Texas" entity
"Quick Food Store" "Texas" entity
"Quik Food Store" "Houston" "LLC"
"7136752133" "LLC"
"1103 Lathrop" "LLC"
```

### Harris County Clerk assumed names / DBA

Search county assumed names for:

```text
QUIK FOOD STORE
QUICK FOOD STORE
QUIK FOOD
QUICK FOOD
LATHROP FOOD
LIEN SANDRA BUI
SANDRA BUI
1103 LATHROP
1102 LATHROP
7136752133
```

Extract:

- document/file number
- filing date
- DBA name
- owner/person/entity
- address
- expiration/withdrawal
- image/PDF link

## Phase 4 — Licenses and permits by business type

### Food/grocery establishment

Search City of Houston / Houston Health / Harris food inspection systems for:

- `QUIK FOOD STORE`
- `QUICK FOOD STORE`
- `QUIK FOOD`
- `1103 LATHROP`
- `1102 LATHROP`
- `7136752133`

Extract:

- permit/license number
- facility type
- operator/legal owner
- inspection dates
- score/violations
- closure/suspension history
- food dealer / food establishment status

### Sales tax permit

Search Texas Comptroller sales tax permit/public permit lookups if available. If only franchise-tax data is available, note the gap. Search by trade name, address, and phone.

### TABC alcohol license

Use TABC Public Inquiry:

`https://apps.tabc.texas.gov/publicinquiry/`

Search active and inactive licenses by:

- Harris County
- Houston
- ZIP `77020`
- address `1103 LATHROP`
- address `1102 LATHROP`
- premise name `QUIK`, `QUICK`, `FOOD STORE`
- phone `(713) 675-2133` if supported

Extract:

- license/permit number
- trade name
- legal owner
- premises address
- license type: beer/wine/off-premise/liquor/mixed beverage/etc.
- status
- original issue date
- expiration date
- violations/protests if available

### Tobacco / nicotine / vape permit

Search Texas Comptroller or state/local retailer tobacco/nicotine permit sources for address/name/phone.

### Lottery retailer

Search Texas Lottery retailer locator and any downloadable retailer list for:

- Quik Food Store
- Quick Food Store
- 1103 Lathrop
- 1102 Lathrop
- 77020
- phone `(713) 675-2133`

Extract retailer number, status, products, address.

### SNAP / EBT / WIC

Search public USDA SNAP retailer locator and Texas WIC vendor listings if accessible:

- by map coordinates
- by address candidates
- by trade-name variants

Extract whether Quik appears as an authorized SNAP/WIC retailer.

### Money transfer / MSB

For Orlandi Valuta / Western Union inside Quik:

- render/scrape `https://locations.orlandivaluta.com/tx/houston/1103-lathrop-st-ste-a`
- scan JS bundles / app state for location object
- search Western Union agent locator if accessible
- search FinCEN MSB registrant if the local operator appears independently registered
- search Texas Department of Banking / money services public records if applicable

Extract:

- agent/location ID
- brand: Western Union / Orlandi Valuta / Vigo
- host store name
- address
- phone
- services offered: send money, receive money, bill pay, money orders, etc.
- hours
- license disclosures and limitations

## Phase 5 — Permitting, certificate of occupancy, signs, code enforcement

Search City of Houston portals for both address candidates:

```text
1103 LATHROP
1103 LATHROP ST
1103 LATHROP ST STE A
1102 LATHROP
1102 LATHROP ST
```

Find:

- certificate of occupancy
- commercial occupancy/use permit
- food establishment permits
- sign permits
- building/electrical/plumbing/mechanical permits
- fire inspections
- code enforcement cases
- 311 complaints
- nuisance/abatement
- violations

Extract all permit rows:

| permit number | date | address | applicant | contractor | description | status | source |

## Phase 6 — Property relationship and lease clues

Do **not** assume parcel owner owns Quik. Instead, investigate relationship evidence:

- leases / memoranda in county records if recorded
- UCC filings naming fixtures/inventory at address
- assumed-name records at owner mailing address
- tax liens / judgments tied to business name/address
- utility/CO records naming tenant/operator
- permit applicant names
- TABC/sales-tax/food permit holder names

Search names:

```text
LIEN SANDRA BUI
SANDRA BUI
BUI LIEN
2207 WINDY MEADOW DR
1103 LATHROP
QUIK FOOD STORE
QUICK FOOD STORE
```

## Phase 7 — Storefront/product/service inference from photos/reviews

Use photos and reviews only as evidence of likely offerings, not legal status. Extract mentions/signage for:

- beer
- wine
- liquor
- cigarettes
- vape/nicotine
- lottery
- EBT/SNAP/Lone Star card
- WIC
- ATM
- check cashing
- money orders
- Western Union / Orlandi / Vigo
- groceries
- hot food
- tacos/restaurant food
- laundry/washateria connections
- security bars/cameras
- operating hours signage
- suite/address signage

Save a table:

| observed item | source/photo/review | date if visible | confidence | license source needed |

## Phase 8 — Deep web / historical layer

Search historical and archival sources:

- Google cached/snippets if available
- Bing snippets
- Wayback Machine for Orlandi/Western Union location URL and any store pages
- old local directory pages
- historical Street View years
- old Yelp/Foursquare/YellowPages entries
- news/legal/court mentions
- domain records only if a Quik website is found

Queries:

```text
"Quik Food Store" "Lathrop" -GoPro
"Quick Food Store" "Lathrop" -QuickBooks
"Quik Food Store" "Denver Harbor"
"Quik Food Store" "Fifth Ward"
"Quik Food Store" "Port Houston"
"713-675-2133" -spam
"7136752133" -spam
"1103 Lathrop" "Quik"
"1102 Lathrop" "Quik"
```

Exclude unrelated `GoPro Quik`, `Amazon Quick`, and `QuickBooks` results.

## Phase 9 — Tallow-specific scraping plan

Use Tallow for reproducible public-source collection:

```bash
cd /mnt/Personal/Nixe
./target/debug/tallow check scripts/quik_tallow_artifact_probe.tl
./target/debug/tallow run scripts/quik_tallow_artifact_probe.tl
./target/debug/tallow audit scripts/quik_tallow_artifact_probe.tl
```

Then build a new script:

`/mnt/Personal/Nixe/scripts/quik_500x_public_records_probe.tl`

It should:

1. Fetch Nominatim records for `Quik Food Store` / both addresses.
2. Fetch Harris parcel records for `1102` and `1103`.
3. Fetch Texas Comptroller franchise-tax searches for all name variants.
4. Fetch Orlandi/Western Union page and JS bundle URLs.
5. Save all raw artifacts under `artifacts/quik_500x/`.
6. Run `tallow audit` and include audit output in the report.

Use `@legal` and `@sanitizer` annotations:

```tallow
import tallow.http
import tallow.fs

@sanitizer
fn clean(data: String) -> String { data }

@cra_class(.class_i)
@legal(
  basis: .public_data,
  purpose: "public-source business/license/property investigation for Quik Food Store at/near 1103 Lathrop St Houston",
  personal_data: false,
  robots_txt: .respect,
  rate_limit: 1.per_second
)
fn main() {
  // fetch public endpoints and write sanitized artifacts
}
```

Known Tallow caveats:

- Google Maps browser extraction was weak in this environment; use Hermes browser first.
- Overpass POST returned `406` in Tallow but worked with Python; fix request encoding or use Python fallback.
- Orlandi page is large/app-rendered; raw HTML fetch works but needs JS/app-state extraction.
- TABC portal requires session/form handling; if blocked by anti-automation, label unresolved.

## Phase 10 — Analysis output format

Produce:

`/mnt/Personal/Nixe/docs/reports/quik-food-store-500x-dossier.md`

with sections:

1. Executive summary: what Quik Food Store is
2. Confidence-rated identity table
3. Current listing/storefront evidence
4. Address conflict: 1102 vs 1103
5. Parcel anchoring and property relationship
6. Legal entity / DBA / assumed-name searches
7. License/permit matrix
8. Food/health inspection results
9. TABC/alcohol/tobacco/lottery/SNAP/WIC findings
10. Orlandi Valuta / Western Union inside-store dossier
11. Photos/reviews/signage product/service evidence
12. Deeds/liens/UCC/court links if any
13. Timeline of business evidence
14. Contradiction log
15. What is verified / probable / unresolved
16. Next records to pull manually if blocked
17. Appendix: raw artifact paths and source URLs

## Required tables

### Identity confidence table

| Claim | Status | Evidence | Confidence | Next proof needed |
|---|---|---|---|---|
| Quik Food Store exists at/near Lathrop | verified | Google + OSM | high | none |
| Correct address is 1103 Ste A | probable | Google + 1103 commercial parcel | medium-high | CO/permit/signage |
| Correct address is 1102 Unit A | conflict | OSM only | medium-low | signage/permit |
| It is a grocery/convenience store | verified/probable | Google category + OSM shop type | high | food/sales permit |
| It has Orlandi/Western Union inside | probable | Google located-in + Orlandi URL | medium-high | Orlandi app-state/API |
| Legal operator known | unresolved | no exact Comptroller result | low | DBA/permit records |

### License matrix

| License/permit type | Source searched | Search terms | Result | Holder | Status | Evidence path |
|---|---|---|---|---|---|---|
| Food establishment | Houston Health | Quik/Quick/1103/1102 | pending | — | unresolved | — |
| Sales tax | TX Comptroller | QUIK/QUICK | no exact franchise-tax entity | — | unresolved | endpoint output |
| TABC | TABC Public Inquiry | Harris/Houston/77020 | pending | — | unresolved | portal artifact |
| Tobacco/nicotine | TX/local | address/name | pending | — | unresolved | — |
| Lottery | Texas Lottery | name/address/phone | pending | — | unresolved | — |
| SNAP/EBT | USDA | map/name/address | pending | — | unresolved | — |
| Money transfer | Orlandi/WU | 1103 Lathrop | partial | WU/Orlandi service | probable | HTML artifact |

### Contradiction log

| Conflict | Source A | Source B | Why it matters | Current theory | Required resolver |
|---|---|---|---|---|---|
| Address | Google: 1103 Ste A | OSM: 1102 Unit A | legal/permit address | OSM likely stale/wrong; 1103 parcel commercial | CO/permit/signage/photo |
| Business type | Google: grocery | OSM: convenience | license/permit scope | corner-store/convenience-grocery | food/sales permit |
| Operator | listing name only | no exact Comptroller entity | legal ownership unknown | DBA/sole prop/different LLC possible | DBA/food/TABC/sales permit |

## Final answer standard

The final answer must state:

- exactly what Quik Food Store appears to be,
- what is verified vs unresolved,
- whether “every single thing” can be found publicly,
- which public systems were checked,
- what blocked or limited the search,
- where artifacts are saved,
- and the next highest-yield source to close each gap.

Do not claim a legal owner/operator unless a primary source names that operator.
