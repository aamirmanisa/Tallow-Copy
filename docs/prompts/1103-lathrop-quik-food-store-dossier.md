# Quik Food Store — 1103 Lathrop St / Lathrop Street Deep-Dive Dossier

Date run: 2026-07-16
Workspace: `/mnt/Personal/Nixe`

## Executive summary

**Quik food store / Quik Food Store is currently shown by Google Maps as operating at `1103 Lathrop St Ste A, Houston, TX 77020`, category `Grocery store`, phone `(713) 675-2133`.** Google Maps also shows **Orlandi Valuta** as located inside Quik food store at the same suite/phone.

A second independent map source, OpenStreetMap/Overpass/Nominatim, confirms a **Quik Food Store** convenience-store POI at the same approximate physical coordinates, but tags the address as **`1102 Lathrop Street`, unit A**, not 1103. Harris County parcel data proves **1102 and 1103 are separate parcels with different owners and land-use classes**, so this address conflict is material and must be resolved before making a legal/permit/license conclusion.

No primary-source legal entity, sales tax permit, food permit, TABC license, tobacco/lottery permit, or assumed-name record was conclusively retrieved in this pass. Search-engine results were noisy/blocked and mostly returned unrelated `Quik` app results. TABC public inquiry is available but requires structured form navigation / anti-automation controls; I reached the roster UI but did not retrieve a specific Quik license record.

## Current business listing evidence

| Source | Finding | Evidence strength |
|---|---|---|
| Google Maps live browser snapshot | `Quik food store`, category `Grocery store`, address `1103 Lathrop St Ste A, Houston, TX 77020`, phone `(713) 675-2133`, plus code `QM9X+MJ Denver Harbor / Port Houston, Houston, TX`, open now, Wednesday hours `7 AM–12 AM`, rating shown `4.1 stars` | Strong current-use listing, but not legal entity proof |
| Google Maps live browser snapshot | `Orlandi Valuta` listed under `At this place`; category `Money transfer service Floor 1`; for Orlandi detail page: address `Quick Food Store, 1103 Lathrop St Ste A`, located in `Quik food store`, website `locations.orlandivaluta.com`, phone `(713) 675-2133` | Strong business-within-business listing, but should be verified on Orlandi/Western Union official locator |
| OpenStreetMap/Nominatim via maps skill | `Quik Food Store`, category `shop=convenience`, address `1102, Lathrop Street`, unit `A`, check_date `2023-05-24`, coordinates `29.7692086,-95.3009047`, distance ~44m from initial 1103 geocode point | Independent POI confirmation, but conflicting address |
| Overpass API | Node `10925049423`: `addr:housenumber=1102`, `addr:street=Lathrop Street`, `addr:unit=A`, `name=Quik Food Store`, `shop=convenience`, `check_date=2023-05-24` | Independent open-map confirmation, same conflict |
| Bing/Google text search via terminal | Queries for `"Quik Food Store" "1103 Lathrop"`, `"Quik Food Store" "713-675-2133"`, `"1103 Lathrop St" "Quik"` produced mostly unrelated/noisy results, not source-backed business records | Weak / no conclusive result |

## Business profile from current evidence

| Field | Value | Source |
|---|---|---|
| Trade name | Quik food store / Quik Food Store | Google Maps + OSM |
| Apparent business type | Grocery store / convenience store | Google Maps says grocery store; OSM says convenience shop |
| Google address | `1103 Lathrop St Ste A, Houston, TX 77020` | Google Maps |
| OSM address | `1102 Lathrop Street`, unit `A` | Nominatim / Overpass |
| Phone | `(713) 675-2133` | Google Maps |
| Website | None shown for Quik itself; Google offers `Add website` | Google Maps |
| Hours captured | Wednesday `7 AM–12 AM`; panel showed open now / closes 12 AM | Google Maps hours expansion |
| Rating/reviews | `4.1 stars`, earlier panel showed `19 Reviews` | Google Maps |
| Accessibility | Wheelchair accessible entrance icon displayed | Google Maps |
| Co-located service | Orlandi Valuta money transfer service | Google Maps |

## Parcel reconciliation: 1102 vs 1103 conflict

### Harris parcel exact-address checks

| Address | HCAD account | Owner | Use/class | Value | Legal description | Notes |
|---|---|---|---|---:|---|---|
| `1102 LATHROP ST` | `0730430010024` | `KING RICHARD ARLLEN` | land_use `1001`, class `A1` | market `$240,688`, appraised `$159,530` | `LT 24 BLK 1`, `DENVER ANNEX` | Appears residential-class parcel in HCAD data |
| `1103 LATHROP ST` | `0533290000001` | `LIEN SANDRA BUI` | land_use `8002`, class `F1` | market/appraised `$273,963` | `LT 1 BLK 27`, `LIBERTY HEIGHTS SEC 3` | Commercial/other class; this aligns better with multi-business storefront |

### Interpretation

- **Google Maps places Quik at 1103 Ste A.**
- **OSM places Quik at 1102 Unit A.**
- **HCAD says 1102 and 1103 are separate parcels.**
- HCAD’s `1103` parcel has state class `F1` and land use `8002`, making it more plausible as the commercial parcel.
- HCAD’s `1102` parcel has state class `A1`, making OSM’s 1102 POI tag suspicious/possibly stale or geocoded to the wrong side/frontage.

**Working conclusion:** Quik Food Store most likely operates at/under the Google-listed **1103 Lathrop St Ste A** storefront, but final legal/permit reporting should flag OSM’s `1102` address as a contradiction until resolved with street-view signage, certificate of occupancy, or city permit/license records.

## Orlandi Valuta relationship

Google Maps evidence shows:

- `Orlandi Valuta`
- Category: `Money transfer service`
- Address: `Quick Food Store, 1103 Lathrop St Ste A, Houston, TX 77020`
- Located in: `Quik food store`
- Phone: `(713) 675-2133`
- Website shown: `locations.orlandivaluta.com`
- Hours: open / closes 11 PM in the snapshot

I attempted `locations.orlandivaluta.com/tx/houston/1103-lathrop-st-ste-a`; the page loaded as a Western Union/Orlandi location page shell with large scripted content, but clean text extraction did not expose a simple source-backed address block in the first pass. This should be rechecked with browser rendering or by inspecting embedded JSON/state scripts.

## Public license / legal entity findings

| Source attempted | Result |
|---|---|
| TABC Public Inquiry | Reached regulatory agreement and roster UI. The system is accessible, but searching requires form workflow/criteria and some pages include anti-automation controls. No Quik-specific license record retrieved in this pass. |
| Search-engine queries for TABC / Houston health / Comptroller | Mostly blocked/noisy/no conclusive Quik-specific records. |
| Texas Comptroller / SOS entity | Not conclusively retrieved. Need targeted manual/API workflow. |
| City of Houston food/health permit | Not conclusively retrieved. Need locate correct public health inspection/food-establishment dataset/portal. |
| Harris County assumed name / DBA | Not retrieved in this pass. Need clerk assumed-name portal search by Quik/Quick Food Store and address/phone. |

## High-confidence facts

1. A Google Maps current business listing exists for **Quik food store** at **1103 Lathrop St Ste A**.
2. It is categorized by Google as a **grocery store**.
3. Google lists phone **(713) 675-2133**.
4. Google shows **Orlandi Valuta** located inside/at Quik Food Store.
5. OSM/Overpass confirms a **Quik Food Store** POI in the immediate location, tagged as **convenience** and unit **A**, but with address **1102**.
6. Harris parcel records prove **1102** and **1103** are distinct parcels, making address reconciliation important.

## Unresolved / next-source checklist

To finish the Quik Food Store dossier at legal-record quality, run these next:

1. **City of Houston food establishment / health inspection search**
   - Search names: `QUIK FOOD STORE`, `QUICK FOOD STORE`, `QUICK FOOD`, `QUIK FOOD`
   - Search address: `1103 LATHROP`, `1103 LATHROP ST`, `1102 LATHROP`
   - Extract permit number, operator/entity, inspection dates, violations, status.
2. **Certificate of occupancy / Houston permitting**
   - Search `1103 LATHROP`, `1103 LATHROP ST STE A`, and `1102 LATHROP`.
   - Extract occupant/business name, use, issue date, permit numbers.
3. **Texas Comptroller taxable entity / sales tax permit**
   - Search exact and variant names plus phone/address.
   - Extract legal entity / taxpayer / status.
4. **TABC Public Inquiry**
   - Search active and inactive licenses in Harris/Houston/77020 and by premise name/address if available.
   - Determine if Quik sells beer/wine/liquor and license holder.
5. **Lottery / tobacco / SNAP retailer lookups**
   - Search by address and phone to determine convenience-store permit footprint.
6. **Harris County Clerk assumed-name records**
   - Search `Quik Food Store`, `Quick Food Store`, `1103 Lathrop`, `7136752133` if supported.
7. **Street View / photos**
   - Capture storefront signs, suite labels, co-tenants, beer/tobacco/lottery/SNAP signage, and whether the physical address posted is 1102 or 1103.

## Source URLs / artifacts

- Google Maps browser search: `https://www.google.com/maps/search/Quik+Food+Store+1103+Lathrop+St+Ste+A+Houston+TX+77020`
- OSM/Nominatim result: queried `Quik Food Store 1102 Lathrop Street Houston TX 77020`
- Overpass result: node `10925049423`
- Harris County parcel FeatureServer: `https://services.arcgis.com/su8ic9KbA7PYVxPS/ArcGIS/rest/services/Harris_County_Parcels/FeatureServer/1/query`
- TABC Public Inquiry: `https://apps.tabc.texas.gov/publicinquiry/`
