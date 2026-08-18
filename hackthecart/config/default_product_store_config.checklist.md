# HackTheCart All-Products Master Checklist

Use this checklist for every product across every store.

## Core Product Data Quality

- [ ] Every product has a valid image URL
- [ ] Every product has the correct display name
- [ ] Every product has correct weight value
- [ ] Every product has correct quantity value
- [ ] Every product has correct unit (`oz`, `lb`, `ct`, `fl oz`, etc.)
- [ ] Every product has clean and correct ingredients text
- [ ] Every product has correct nutrition facts
- [ ] Every product has correct allergen tags
- [ ] Every product has correct dietary tags
- [ ] Every product has correct department
- [ ] Every product has correct category path
- [ ] Every product has correct brand
- [ ] Every product has correct UPC/GTIN when available

## Pricing Quality

- [ ] Every product has valid `min_price_cents`
- [ ] Every product has valid `max_price_cents`
- [ ] Every product passes `min_price_cents <= max_price_cents`
- [ ] Every product has correct price range
- [ ] Every store price row has valid `price_cents`
- [ ] Every product has correct `on_sale` status
- [ ] Every product has correct `on_sale_stores`
- [ ] Every product has correct `price_per_unit_cents` when applicable
- [ ] Every product has recent `last_seen_unix` per store entry

## Store Connection + Cross-Store Compare

- [ ] Every product has a valid `equivalence_group_id`
- [ ] Every equivalence group links matching items across stores
- [ ] Every product has `store_breakdown` entries where available
- [ ] Store breakdown includes all supported chains
- [ ] Product comparison works across all stores
- [ ] Missing-store matches are logged for retry/backfill

## Filters + Search Correctness

- [ ] SNAP filter correctness validated
- [ ] Department filter correctness validated
- [ ] Dietary filter correctness validated
- [ ] Allergen exclusion filter correctness validated
- [ ] Price range filter correctness validated
- [ ] On-sale filter correctness validated
- [ ] Search relevance validated for name/brand/category
- [ ] Synonyms validated for common grocery terms

## Default Config Finalization (`default_product_store_config.toml`)

- [ ] `product.required`: confirm required fields list
- [ ] `product.optional`: confirm optional fields list
- [ ] `product.defaults`: set default values
- [ ] `product.price_policy`: set min/max caps and zero-price policy
- [ ] `product.validation`: set normalization + reject behavior
- [ ] `product.search`: set default sort + allowed filters
- [ ] `product.quality`: set scoring weights
- [ ] `store.required`: confirm per-store required fields
- [ ] `store.defaults`: set fallback store values
- [ ] `store.validation`: set store normalization + reject policy
- [ ] `store.recency`: define stale window
- [ ] `store.rollup`: define min/max recompute strategy
- [ ] `store.display`: set store card display behavior
- [ ] `store.chain_defaults`: confirm chain list
- [ ] `snap_policy`: set SNAP rules and restricted states
- [ ] `ops`: set reject log + metrics behavior

## Validation + Release Gates

- [ ] Run product data validation on sample set
- [ ] Run full validation on full dataset
- [ ] Generate reject/error report
- [ ] Fix top reject causes and rerun
- [ ] Rebuild product docs for Meilisearch
- [ ] Upload docs to Meilisearch
- [ ] Verify indexing task completion
- [ ] Verify live API search results
- [ ] Verify live web product cards
- [ ] Run Playwright smoke test: homepage, search, product page
- [ ] Run Playwright filter test: department, dietary, allergens, SNAP, price range
- [ ] Run Playwright product detail test: image, name, size/quantity, ingredients, nutrition
- [ ] Run Playwright cross-store compare test on matched equivalence groups
- [ ] Run Playwright mobile viewport test for search + product pages
- [ ] Capture Playwright screenshots for pass/fail evidence
- [ ] Sign off All-Products QA pass

## Store-By-Store Rollout Tracker

- [ ] 01. H-E-B
- [ ] 02. Target
- [ ] 03. Kroger
- [ ] 04. Walmart
- [ ] 05. Costco
- [ ] 06. Sam's Club
- [ ] 07. Aldi
- [ ] 08. Amazon Fresh
- [ ] 09. Whole Foods
- [ ] 10. Sprouts
- [ ] 11. Trader Joe's
- [ ] 12. Fiesta
- [ ] 13. H Mart

## Per-Store Completion Gate (run for each store above)

- [ ] Product coverage validated
- [ ] Image coverage validated
- [ ] Name quality validated
- [ ] Size/weight/quantity validated
- [ ] Ingredients validated
- [ ] Nutrition facts validated
- [ ] Department mapping validated
- [ ] Dietary tags validated
- [ ] Price range + min/max integrity validated
- [ ] Store breakdown + cross-store comparison validated
- [ ] Filter behavior validated
- [ ] Playwright smoke + filters + product detail checks passed
- [ ] Store signed off
