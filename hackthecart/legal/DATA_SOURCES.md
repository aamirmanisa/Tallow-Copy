# Open Data Sources and Licenses

**Effective Date:** TBD
**Version:** 0.1 (draft)

HackTheCart enriches its product database with several open datasets. This document records each source, its license, our obligations, and how we comply.

## Summary Table

| Source | License | Attribution | Share-Alike | Commercial Use |
|--------|---------|-------------|-------------|----------------|
| Open Food Facts | ODbL 1.0 | Required | Required (derived DB) | Allowed |
| USDA FoodData Central | Public Domain | Courtesy | No | Allowed |
| Wikidata | CC0 | Courtesy | No | Allowed |
| BLS (Bureau of Labor Statistics) | Public Domain | Courtesy | No | Allowed |
| OpenStreetMap | ODbL 1.0 | Required | Required (derived DB) | Allowed |
| Foursquare Open Source Places | Apache 2.0 | Required | No | Allowed |

---

## Open Food Facts

- **URL:** https://world.openfoodfacts.org
- **License:** [Open Database License (ODbL) 1.0](https://opendatacommons.org/licenses/odbl/1-0/)
- **Used for:** Barcoded grocery products, ingredients, nutrition, allergens.

### Obligations
1. **Attribution.** Display "Product data © Open Food Facts contributors, ODbL" on every product page sourced from OFF, plus a link to https://world.openfoodfacts.org.
2. **Share-Alike on derived databases.** If we redistribute a derived database, we must license it under ODbL.
3. **Keep open.** Cannot apply DRM or technical measures restricting access to the underlying open data.

### HackTheCart Compliance
- Footer attribution on every page that uses OFF data.
- Per-product attribution line: "Nutrition data via Open Food Facts (ODbL)".
- Our derived nutrition database is published at hackthecart.app/data/openfoodfacts-derived under ODbL.
- Receipt OCR matches against OFF in-process; the OFF dump is not redistributed except via the published derived dump.

---

## USDA FoodData Central

- **URL:** https://fdc.nal.usda.gov
- **License:** U.S. Public Domain (works of the federal government)
- **Used for:** Generic food nutrition baselines, especially fresh produce and bulk staples.

### Obligations
- None legally required.
- USDA requests courtesy attribution.

### HackTheCart Compliance
- Footer credit: "Includes USDA FoodData Central data (public domain)".

---

## Wikidata

- **URL:** https://www.wikidata.org
- **License:** [CC0 1.0 (public domain dedication)](https://creativecommons.org/publicdomain/zero/1.0/)
- **Used for:** Brand metadata, product hierarchies, manufacturer info, GTIN linkage.

### Obligations
- None legally required.
- Wikidata community requests courtesy attribution and contribution back of corrections.

### HackTheCart Compliance
- Credit in /about/data: "Brand and entity data from Wikidata (CC0)".
- We submit verified corrections back to Wikidata when our editors find errors.

---

## Bureau of Labor Statistics (BLS)

- **URL:** https://www.bls.gov
- **License:** U.S. Public Domain
- **Used for:** Consumer Price Index (CPI) for food categories, regional inflation adjustment.

### Obligations
- None.
- BLS requires that we do not imply endorsement.

### HackTheCart Compliance
- Credit on inflation/trend pages: "Inflation indices via U.S. Bureau of Labor Statistics".
- No BLS logo used; no implied endorsement.

---

## OpenStreetMap (OSM)

- **URL:** https://www.openstreetmap.org
- **License:** [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/)
- **Used for:** Store locations, store hours, addresses, map tiles.

### Obligations
1. **Attribution.** "© OpenStreetMap contributors" on every map view.
2. **Share-Alike** on derived databases.
3. **Tile usage policy.** We use a self-hosted tile server or a paid provider (MapTiler, Stadia) — not the OSMF tile servers, which prohibit production use.

### HackTheCart Compliance
- Map attribution baked into the map widget.
- Self-hosted tiles via Protomaps planet file.
- Derived store database published under ODbL.

---

## Foursquare Open Source Places

- **URL:** https://opensource.foursquare.com/os-places/
- **License:** [Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0)
- **Used for:** Cross-checking store POI data against OSM.

### Obligations
1. **Attribution.** Include Apache 2.0 NOTICE.
2. **State changes.** If we modify and redistribute, note the changes.
3. **No trademark use.** Cannot use Foursquare marks except as required.

### HackTheCart Compliance
- NOTICE file at /about/data/foursquare-notice.txt.
- Credit: "POI data via Foursquare Open Source Places (Apache 2.0)".

---

## Aggregate Attribution Page

All open-data attributions are consolidated at **hackthecart.app/about/data**, linked from the footer of every page. Per-page attribution remains where the source license requires it (OFF, OSM).

## License Compatibility

ODbL is the most restrictive license in our stack (share-alike on derived databases). We treat our entire product catalog database as ODbL-derived to be safe, and publish a periodic dump at hackthecart.app/data/dump.

---

*Draft — pending legal review.*
