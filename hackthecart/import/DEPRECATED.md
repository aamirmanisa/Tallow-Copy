# DEPRECATED — use `hackthecart/importers/` instead

This crate (`hackthecart-import`) is the legacy bootstrap importer. It has been
superseded by `hackthecart/importers/` (`hackthecart-importers`), which targets the
current Postgres canonical-product schema and includes a wider source set:

- USDA FoodData Central
- Open Food Facts
- Wikidata brands
- BLS CPI
- Common Crawl recipes

## Migration

New work, new sources, and bug fixes should land in `hackthecart/importers/`. See
that crate's `README.md` for the import order and CLI invocations.

This directory is retained for historical reference and will be removed once
any unique logic still living here has been ported. Do not add new code here.
