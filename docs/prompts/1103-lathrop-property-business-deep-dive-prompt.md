# 1103 Lathrop St Houston TX — Property + Business Deep-Dive Prompt

Use this prompt to run a full public-record and business-intelligence investigation on **1103 Lathrop St, Houston, TX 77020** using the Nixe/Tallow workspace plus live public sources. Treat every claim as source-backed; never infer ownership, business status, or licensing from a single source when a public primary source can confirm it.

## Known starting facts from verified live checks

- Address: **1103 Lathrop St, Houston, TX 77020**
- HCAD / Harris tax account: **0533290000001** / formatted **053-329-000-0001**
- Current parcel owner shown by Harris parcel + tax records: **LIEN SANDRA BUI**
- Mailing address: **2207 Windy Meadow Dr, Sugar Land, TX 77478-4335**
- Legal description: **LT 1 BLK 27, LIBERTY HEIGHTS SEC 3, .2295 AC**
- 2025 values: land **$139,972**, improvement/building **$133,991**, total market/appraised/tax value **$273,963**
- 2025 taxes: **paid**, total paid **$5,822.31**, current amount due **$0.00** as of the retrieved Harris Tax Office statement current date.
- Google Maps currently shows the following businesses **at this place / floor 1**:
  1. **Quik food store** — Grocery store — **1103 Lathrop St Ste A** — phone **(713) 675-2133** — rating shown **4.1 / 19 reviews** — open shown as closing 12 AM.
  2. **La Lavadita |Lavanderia |Washateria** — Laundromat — **1103 Lathrop St Ste B** — phone **(713) 818-8602** — rating shown **3.4 / 8 reviews** — hours shown closing 8 PM / opens 8 AM Thursday.
  3. **Orlandi Valuta** — Money transfer service — located in Quik Food Store — **Quick Food Store, 1103 Lathrop St Ste A** — phone **(713) 675-2133** — website shown `locations.orlandivaluta.com` — no reviews shown.
- OpenStreetMap/Overpass separately shows nearby/possibly same-corner POIs as:
  - Quik Food Store, shop=convenience, address in OSM as **1102 Lathrop Street, unit A**, check_date **2023-05-24**.
  - Laundry, shop=laundry, address in OSM as **1102 Lathrop Street, unit B**, check_date **2023-05-24**.
- Important reconciliation issue: OSM/Nominatim point matching can drift across Lathrop Street; Google Maps lists these businesses under **1103**, while OSM tags them as **1102**. Verify with primary records, photos/street view, COH permits, and business licenses before final conclusions.

## Mission

Produce an exhaustive, source-backed report answering:

1. What is physically at **1103 Lathrop St** now?
2. Which businesses operate there now, by suite/unit, trade name, legal entity, phone, website, category, hours, reviews, and likely licensing?
3. Who owns the parcel, who owns/operates each business, and whether there are related entities, DBAs, assumed names, permits, tax IDs, or licenses?
4. What does the property history show: ownership chain, tax/payment history, liens, deeds, permits, code enforcement, certificates of occupancy, environmental/flood/crime/school/utility context?
5. What contradictions exist between sources (Google vs OSM vs HCAD vs COH vs business registries), and what evidence resolves or leaves each unresolved?

## Workspace / Nixe context to use

Start in:

```bash
cd /mnt/Personal/Nixe
```

Read and obey:

```text
/mnt/Personal/Nixe/AGENTS.md
/mnt/Personal/Nixe/tallow-search/AGENTS.md
```

Relevant Nixe files already found:

```text
/mnt/Personal/Nixe/tallow-search/api/src/routes/property_lookup.rs
/mnt/Personal/Nixe/tallow-search/api/src/routes/property_scrapers.rs
/mnt/Personal/Nixe/tallow-search/api/src/routes/texas_county_metadata.rs
/mnt/Personal/Nixe/tallow-search/scripts/kroozin_harris_probe.tl
/mnt/Personal/Nixe/scripts/tmp_hcad_*.tl
```

Use Tallow where it works:

```bash
./target/debug/tallow --help
./target/debug/tallow run <probe>.tl
./target/debug/tallow build-plan <manifest>
./target/debug/tallow run-plan <request-plan>
./target/debug/tallow audit <target>
```

If Tallow `http.batch` returns empty bodies in this session, use the same source endpoints via Python `urllib`/`requests` and record that fallback explicitly.

## Phase 1 — Normalize identity and source map

Create a canonical entity/address object:

```json
{
  "canonical_address": "1103 Lathrop St, Houston, TX 77020",
  "county": "Harris County",
  "city": "Houston",
  "parcel_account": "0533290000001",
  "formatted_account": "053-329-000-0001",
  "legal_description": "LT 1 BLK 27 LIBERTY HEIGHTS SEC 3 .2295 AC",
  "known_units": ["Ste A", "Ste B"],
  "known_trade_names": ["Quik food store", "La Lavadita |Lavanderia |Washateria", "Orlandi Valuta"],
  "known_owner": "LIEN SANDRA BUI"
}
```

Build a source matrix with columns:

- source name
- source URL / endpoint
- source type: primary government / business listing / open map / third-party / social / inferred
- data fields expected
- reliability grade
- last-updated or retrieval date
- blockers / anti-bot / login needed
- exact query parameters used
- evidence artifact filename

## Phase 2 — Property and parcel records

Run/collect:

1. Harris County ArcGIS parcel FeatureServer exact address query:
   - endpoint: `https://services.arcgis.com/su8ic9KbA7PYVxPS/ArcGIS/rest/services/Harris_County_Parcels/FeatureServer/1/query`
   - where: `site_str_num=1103 AND site_city='HOUSTON' AND site_str_name LIKE '%LATHROP%'`
   - fields: `*`
   - returnGeometry: `true`
2. Point-intersect query at/around Google/OSM coordinates; compare against exact-address result to catch street-side mismatch.
3. HCAD public details by account if available; extract:
   - ownership
   - exemptions
   - land use/state class
   - building cards
   - building area/year built/quality/condition
   - land segments
   - deed/clerk reference if visible
4. Harris County Tax Office:
   - `Actions/AccountsList` account search
   - `TaxStatement?account=<encrypted_account>`
   - `HistoryTab?Account=0533290000001`
   - `FullReceipt` for each available tax year
5. Produce tables:
   - current values
   - 5-year values/taxes by jurisdiction
   - all receipt/payment rows found
   - outstanding amounts, penalties, delinquencies if any

## Phase 3 — Current business occupancy and storefront evidence

Verify all businesses at the location using multiple independent sources.

### Google Maps

Use browser automation:

```text
https://www.google.com/maps/search/1103+Lathrop+St,+Houston,+TX+77020
```

Capture:

- main building listing
- “At this place” businesses
- business name
- category
- suite/unit
- phone
- website
- hours
- reviews/rating
- located-in relation
- photos/street view if accessible

Known Google Maps business checks to confirm:

1. Quik food store
   - Category: grocery store
   - Address shown: 1103 Lathrop St Ste A
   - Phone: (713) 675-2133
   - Rating/reviews: 4.1 / 19 reviews at time checked
2. La Lavadita |Lavanderia |Washateria
   - Category: laundromat
   - Address shown: 1103 Lathrop St Ste B
   - Phone: (713) 818-8602
   - Rating/reviews: 3.4 / 8 reviews at time checked
3. Orlandi Valuta
   - Category: money transfer service
   - Address shown: Quick Food Store, 1103 Lathrop St Ste A
   - Located in: Quik food store
   - Website: locations.orlandivaluta.com
   - Phone: (713) 675-2133

### OpenStreetMap / Overpass

Run:

```overpass
[out:json][timeout:30];
(
  nwr(around:500,29.7690025,-95.3012967)[shop];
  nwr(around:500,29.7690025,-95.3012967)[amenity];
  nwr(around:500,29.7690025,-95.3012967)[office];
  nwr(around:500,29.7690025,-95.3012967)[craft];
);
out tags center;
```

Reconcile OSM’s possible 1102 tagging with Google’s 1103 suite listings.

### Business listing / website checks

For each business, query:

- Google Maps
- Apple Maps if accessible
- Bing Maps
- OpenStreetMap/Nominatim
- Yelp
- Facebook/Instagram pages
- YellowPages / Chamber of Commerce / BBB / Manta / Dun & Bradstreet snippets
- Orlandi/Western Union location page
- store-specific pages if any

Search patterns:

```text
"1103 Lathrop St" Houston
"1103 Lathrop St Ste A" Houston
"1103 Lathrop St Ste B" Houston
"Quik Food Store" "1103 Lathrop"
"Quik Food Store" "713-675-2133"
"La Lavadita" "1103 Lathrop"
"La Lavadita" "713-818-8602"
"Lavanderia" "1103 Lathrop"
"Washateria" "1103 Lathrop"
"Orlandi Valuta" "1103 Lathrop"
"Western Union" "1103 Lathrop"
"Quick Food Store" "1103 Lathrop"
"Quik food store" "Houston" "Lathrop"
```

For each result, classify as:

- current operating evidence
- historical/possibly stale
- duplicate/alternate address
- neighboring property
- unrelated false positive

## Phase 4 — Legal entities, assumed names, and licenses

For every current/historical trade name and phone/address combination, search:

### Texas Comptroller taxable entity search

Search by:

- exact trade name
- `Quik Food Store`
- `Quick Food Store`
- `La Lavadita`
- `Lavanderia`
- `Washateria`
- `Orlandi Valuta`
- address `1103 Lathrop`
- owner/mailing address `2207 Windy Meadow`
- owner name `LIEN SANDRA BUI`

Extract:

- legal entity name
- taxpayer number if public
- SOS file number if public
- right-to-transact status
- registered agent
- registered office
- franchise tax status

### Harris County assumed names / DBA

Search Harris County Clerk assumed names for:

- Quik Food Store
- Quick Food Store
- La Lavadita
- Lavadita
- Lavanderia
- Washateria
- Orlandi Valuta
- Lien Sandra Bui
- 1103 Lathrop

Extract:

- DBA name
- owner/person/entity
- file date
- expiration if any
- document number

### Texas Secretary of State / OpenCorporates / Bizapedia

Search names and address. Treat third-party pages as leads only; verify against Texas state/county sources where possible.

### Sales tax / mixed beverage / tobacco / lottery / food permits

For grocery/convenience store:

- Texas Comptroller sales tax permit public lookup if accessible
- TABC if alcohol is sold
- Texas Lottery retailer lookup
- tobacco/nicotine retailer permit if public
- SNAP/EBT retailer locator if accessible
- Houston/Harris food establishment permit
- health inspection records

For laundromat/washateria:

- City of Houston certificate of occupancy
- water/wastewater utility records if public
- fire marshal inspection/occupancy if public
- TCEQ wastewater or dry-cleaning/environmental only if applicable

For money transfer:

- Western Union/Orlandi agent listing
- FinCEN MSB registration if the location/entity is registered independently
- Texas Department of Banking / money services references if public
- Orlandi/Western Union state licensing disclosures

## Phase 5 — City of Houston permits, inspections, occupancy, code

Search City of Houston public portals for:

- certificate of occupancy at 1103 Lathrop St
- building permits
- electrical/plumbing/mechanical permits
- sign permits
- food dealer / health permits
- laundromat occupancy/use approvals
- code enforcement cases
- fire marshal inspections
- nuisance/abatement records
- 311 service requests

Queries:

```text
"1103 Lathrop" site:houstonpermittingcenter.org
"1103 Lathrop" site:houstontx.gov
"1103 Lathrop" "permit"
"1103 Lathrop" "certificate of occupancy"
"1103 Lathrop" "code enforcement"
"1103 Lathrop" "health inspection"
```

## Phase 6 — Deeds, liens, UCC, courts

Use Harris County Clerk Real Property records:

Search by:

- legal description: `LT 1 BLK 27 LIBERTY HEIGHTS SEC 3`
- grantor/grantee: `LIEN SANDRA BUI`
- address terms: `1103 LATHROP`
- lot/block/subdivision fields: lot `1`, block `27`, subdivision `LIBERTY HEIGHTS SEC 3`

Extract all documents:

- deed / warranty deed / special warranty deed
- deed of trust / mortgage
- releases
- tax liens
- mechanic’s liens
- abstracts of judgment
- UCC filings if connected
- assignments
- affidavits
- releases of lien

Then build a chronological ownership and encumbrance chain with:

- instrument number / file number
- recording date
- document type
- grantor
- grantee
- legal description
- consideration if public
- notes
- direct source link or artifact filename

Also search:

- Harris County Civil Court
- Harris County District Clerk
- Justice of the Peace cases
- Bankruptcy PACER only if authorized / not required by public-only scope
- UCC state filings if accessible

## Phase 7 — Environmental, flood, crime, neighborhood, schools, utilities

Run context checks:

- FEMA flood map / MSC panel
- Harris County Flood Control / watershed
- City drainage/floodplain map if available
- EPA Envirofacts by lat/lon
- TCEQ regulated sites nearby
- Superfund/brownfield/leaking petroleum storage tank nearby
- Houston crime map / HPD public data near parcel
- sex offender registry nearby, if relevant and legally appropriate
- school district and assigned schools
- public transit, parks, surrounding POIs
- broadband/FCC location summary
- utility districts / MUD if any

## Phase 8 — Contradiction handling

Explicitly reconcile:

- Google Maps lists businesses at **1103 Ste A/B**.
- OSM/Nominatim/Overpass may tag the same/nearby businesses as **1102 Lathrop**.
- HCAD exact-address parcel says **1103** and owner/value/legal description.
- Nominatim geocode point-intersect can hit the neighboring/opposite parcel if used naively.

Do not collapse 1102 and 1103 unless evidence proves they are the same building/parcel or a source typo. Use parcel geometry, street view, suite signs, building frontage, and official business permits to resolve.

## Phase 9 — Output report format

Produce a Markdown report with these sections:

1. Executive summary
2. Confidence-rated current business occupancy table
3. Property identity and parcel details
4. Current owner and ownership evidence
5. Business-by-business dossiers
   - Quik food store / Quick Food Store
   - La Lavadita / Lavanderia / Washateria
   - Orlandi Valuta / Western Union agent
   - any other discovered current/historical businesses
6. Licenses/permits/registrations
7. Tax and payment history
8. Deed/ownership/lien chain
9. Permits/code/health inspections
10. Environmental/flood/crime/neighborhood context
11. Source contradiction log
12. Unresolved questions and next steps
13. Appendix: all raw source URLs and artifact paths

## Evidence rules

- Every factual row must cite a source or artifact path.
- Use primary sources first: HCAD, Harris Tax, Harris Clerk, City of Houston, Texas Comptroller, TABC, TDLR/TCEQ/FEMA/EPA.
- Google Maps/Yelp/OSM are current-use leads, not final legal proof.
- Third-party aggregators are leads only unless no primary source exists.
- Never claim a person owns a business solely because they own the parcel.
- Never claim a business is active solely because an old directory page exists; require current map/listing/permit/review/website or label as stale.

## Quick starter commands

```bash
cd /mnt/Personal/Nixe

# Inspect relevant code/scraper configs
python3 - <<'PY'
from pathlib import Path
for p in [
 'tallow-search/api/src/routes/property_lookup.rs',
 'tallow-search/api/src/routes/property_scrapers.rs',
 'tallow-search/api/src/routes/texas_county_metadata.rs',
]:
    print('\n##', p)
    txt=Path(p).read_text(errors='ignore')
    for term in ['HCAD', 'Harris County Tax Office', 'hctax.net', 'cclerk.hctx.net', 'find_data_sources']:
        if term in txt:
            print('contains', term)
PY

# Maps/OSM nearby businesses
python3 /home/aamir/.hermes/skills/productivity/maps/scripts/maps_client.py nearby 29.7690025 -95.3012967 convenience_store --radius 250 --limit 20
python3 /home/aamir/.hermes/skills/productivity/maps/scripts/maps_client.py nearby 29.7690025 -95.3012967 laundry --radius 250 --limit 20

# Google Maps browser check
# Open: https://www.google.com/maps/search/1103+Lathrop+St,+Houston,+TX+77020
```

## Final answer standard

The final answer should say clearly:

- What businesses are currently shown at the property.
- Which are verified by which source.
- Which items remain unresolved.
- What exact next public source would close each unresolved point.
