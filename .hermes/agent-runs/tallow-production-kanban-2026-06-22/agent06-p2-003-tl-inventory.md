# Agent 06 P2-003 TL script classification/deprecation inventory

- Repo: `/mnt/Personal/Nixe`
- Generated: `2026-06-22T18:45:40+00:00`
- Mode: report-only; no `.tl` files were edited, moved, deleted, or executed.
- Machine-readable inventory: `agent06-tl-inventory.json`

## Commands run / results

| Command | Result |
| --- | --- |
| `git status --short && git rev-parse --show-toplevel && git branch --show-current` | Confirmed repo root `/mnt/Personal/Nixe`, branch `master`; worktree already had extensive unrelated modified/deleted/untracked files. No reset/stash/revert performed. |
| `git ls-files -co --exclude-standard '*.tl'` | Discovery source for inventory; found 470 non-ignored tracked/untracked `.tl` files. |
| `python3 .hermes/agent-runs/tallow-production-kanban-2026-06-22/agent06_generate_tl_inventory.py` | Temporary generator script wrote this report and JSON inventory, then was removed; output summary: total=470, active=136, fixture=104, historical=51, unsafe=107, superseded=72. |
| `python3 -m json.tool .hermes/agent-runs/tallow-production-kanban-2026-06-22/agent06-tl-inventory.json >/tmp/agent06-tl-inventory-jsoncheck.txt` | JSON parse/format check passed. |
| `python3 - <<PY ... inventory validation ... PY` | `validated entries=470 allowed_classifications=5 unclassified=0`; verified inventory paths exactly match `git ls-files -co --exclude-standard '*.tl'`. |

## Summary

- Total `.tl` files inventoried: **470**
- Git-tracked: **220**; untracked: **250**

| Classification | Count | Meaning |
| --- | ---: | --- |
| active example | 136 | Maintained TL source/library/bootstrap files plus language/stdlib examples; not a production live-scraping claim. |
| fixture test | 104 | tests/fixtures, self-host tests, import tests, e2e tests, and report harnesses. |
| historical probe | 51 | tmp/probe/debug/root test/business-specific one-off scripts with no active ownership. |
| unsafe/deprecated | 107 | live/stealth/bypass/tor/proxy/deploy/credential/captcha/headed indicators or live root tests; should not be run without explicit human/legal approval. |
| superseded by manifest/request-plan | 72 | legacy generated HTTP batch, GraphQL/parallel/max/turbo scraper, crawler, and pipeline scripts that should migrate to source manifest/request-plan workflow. |

## Counts by top-level path

| Top-level path | active example | fixture test | historical probe | unsafe/deprecated | superseded by manifest/request-plan | Total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `beboldfurniture` | 0 | 0 | 3 | 4 | 0 | 7 |
| `examples` | 44 | 0 | 0 | 3 | 1 | 48 |
| `hackthecart` | 3 | 10 | 21 | 37 | 10 | 81 |
| `kroger_mega_scrape.tl` | 0 | 0 | 0 | 1 | 0 | 1 |
| `openclaw-tallow` | 44 | 39 | 22 | 1 | 1 | 107 |
| `personal_database` | 0 | 0 | 1 | 3 | 3 | 7 |
| `scripts` | 0 | 4 | 1 | 38 | 41 | 84 |
| `self-host` | 8 | 6 | 0 | 0 | 0 | 14 |
| `smbdealhunter-scraper` | 2 | 0 | 0 | 0 | 0 | 2 |
| `src` | 2 | 0 | 0 | 0 | 0 | 2 |
| `stdlib` | 33 | 0 | 0 | 0 | 0 | 33 |
| `tallow-search` | 0 | 0 | 0 | 8 | 16 | 24 |
| `test_150_live.tl` | 0 | 0 | 0 | 1 | 0 | 1 |
| `test_all_sources.tl` | 0 | 0 | 0 | 1 | 0 | 1 |
| `test_browser.tl` | 0 | 0 | 0 | 1 | 0 | 1 |
| `test_browser2.tl` | 0 | 0 | 0 | 1 | 0 | 1 |
| `test_console.tl` | 0 | 0 | 0 | 1 | 0 | 1 |
| `test_ipv4_sites.tl` | 0 | 0 | 0 | 1 | 0 | 1 |
| `test_kroger_api.tl` | 0 | 0 | 0 | 1 | 0 | 1 |
| `test_kroger_stealth.tl` | 0 | 0 | 0 | 1 | 0 | 1 |
| `test_layer3_bypass.tl` | 0 | 0 | 0 | 1 | 0 | 1 |
| `test_live_sites.tl` | 0 | 0 | 0 | 1 | 0 | 1 |
| `test_medium_tv.tl` | 0 | 0 | 1 | 0 | 0 | 1 |
| `test_news.tl` | 0 | 0 | 1 | 0 | 0 | 1 |
| `test_quick.tl` | 0 | 0 | 0 | 1 | 0 | 1 |
| `test_target_100.tl` | 0 | 0 | 0 | 1 | 0 | 1 |
| `test_zacks_koyfin.tl` | 0 | 0 | 1 | 0 | 0 | 1 |
| `tests` | 0 | 45 | 0 | 0 | 0 | 45 |

## Deprecation guidance

- Treat `unsafe/deprecated` entries as non-canonical and blocked from production/example use unless a future card adds explicit legal/compliance/live approvals and fail-closed preflight gates.
- Treat `superseded by manifest/request-plan` entries as migration candidates to `sources_manifest.json` + `request-plan.v1.json`; do not advertise them as current production examples.
- Treat `historical probe` entries as archive/debug material only. Promote only with owner, tests, docs, and classification update.
- `active example` includes maintained TL source/library files and language examples. This label does **not** assert live/browser/vault production readiness.

## Notable unsafe/deprecated entries

- `beboldfurniture/benchmark_max.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `beboldfurniture/scrape_all.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `beboldfurniture/scrape_full.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `beboldfurniture/turbo_scrape.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `examples/mbs_browser_recon.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `examples/mbs_scraper.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `examples/smbdealhunter_public_max_graphjson.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/benchmark_scrape.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/import/tallow/fallback_scraper.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `hackthecart/import/tallow/ingredient_parser.tl` — unsafe/live/stealth/deploy indicator
- `hackthecart/import/tallow/kroger_api_catalog.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/import/tallow/kroger_debug.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/import/tallow/kroger_debug2.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/import/tallow/kroger_full_enrich.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `hackthecart/import/tallow/kroger_test.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/import/tallow/recipe_url_extractor.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/import/tallow/scrape_heb_full.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/import/tallow/scrape_heb_now.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/import/tallow/store_selectors/houston_stores.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/import/tallow/store_sources.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/import/tallow/test_kroger_detail.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, tmp/probe/debug/test-name indicator
- `hackthecart/infra/deploy/smoke_test.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/infra/scripts/stealth_verify.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/infra/scripts/target_10000x.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/infra/scripts/target_browser_api.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/infra/scripts/target_gp99_encrypt.tl` — unsafe/live/stealth/deploy indicator
- `hackthecart/infra/scripts/target_gp99_scrape.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/infra/scripts/target_hybrid.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `hackthecart/infra/scripts/target_scrape.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/infra/scripts/target_stealth_full.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/infra/scripts/target_stealth_test.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/infra/scripts/target_stealth_v2.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/infra/scripts/target_tallow_max_5levels.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `hackthecart/pipeline.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `hackthecart/pipeline_kroger.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `hackthecart/pipeline_target.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `hackthecart/pipeline_walmart.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `hackthecart/scrape_heb_max.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/site_check.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, tmp/probe/debug/test-name indicator
- `hackthecart/tallow_1000x.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/tallow_headed.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/tallow_max_scrape.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/tallow_single.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `hackthecart/test_i18n.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, tmp/probe/debug/test-name indicator
- `kroger_mega_scrape.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `openclaw-tallow/scripts/swarm10/lane-a2/companion_graphql_parallel_lane_a2.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `personal_database/ashraf_ali_business_inquiry/ashraf_ali_business_inquiry.runnable-summary.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `personal_database/ashraf_ali_business_inquiry/ashraf_ali_texas_business_live_scrape.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `personal_database/ashraf_ali_business_inquiry/test_tceq_post.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, tmp/probe/debug/test-name indicator
- `scripts/amazon_tech_errors.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `scripts/apollo_turbo_max_parallel_graphql_json.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `scripts/brooks_glycerin.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `scripts/chat-research.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `scripts/check_domains.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/check_domains_fast.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, tmp/probe/debug/test-name indicator
- `scripts/coke_search.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, tmp/probe/debug/test-name indicator
- `scripts/costco_test.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, tmp/probe/debug/test-name indicator
- `scripts/find_raspi.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, tmp/probe/debug/test-name indicator
- `scripts/find_raspi2.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, tmp/probe/debug/test-name indicator
- `scripts/find_watch.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, tmp/probe/debug/test-name indicator
- `scripts/flipp_test.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, tmp/probe/debug/test-name indicator
- `scripts/free_search.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `scripts/grocery_test.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, tmp/probe/debug/test-name indicator
- `scripts/hackthecart_raspi.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `scripts/raspi_links.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, tmp/probe/debug/test-name indicator
- `scripts/raspi_verify.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, tmp/probe/debug/test-name indicator
- `scripts/render_mockup.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `scripts/sams_test.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, tmp/probe/debug/test-name indicator
- `scripts/samsung_tv.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `scripts/samsung_tv_links.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `scripts/scrape_deals.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `scripts/shopify_test.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, tmp/probe/debug/test-name indicator
- `scripts/shopify_test2.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/smbdealhunter_public_pipeline.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `scripts/tallow_max_scraper_graphql_json_parallel.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `scripts/tallow_max_scraper_graphql_json_parallel_v2.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `scripts/tallow_max_stealth_parallel_graphql_json_scraper.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `scripts/tech_deals.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `scripts/trending_products.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- `scripts/trending_tor.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator
- ... 27 more in JSON inventory

## Notable manifest/request-plan superseded entries

- `examples/smbdealhunter_scraper.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `hackthecart/import/tallow/common_crawl_recipes.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `hackthecart/import/tallow/crawler_t1_hot.tl` — generated/manifest/request-plan indicator
- `hackthecart/import/tallow/crawler_t2_warm.tl` — generated/manifest/request-plan indicator
- `hackthecart/import/tallow/crawler_t3_cool.tl` — generated/manifest/request-plan indicator
- `hackthecart/import/tallow/crawler_t4_cold.tl` — generated/manifest/request-plan indicator
- `hackthecart/import/tallow/crawler_t5_prime.tl` — generated/manifest/request-plan indicator
- `hackthecart/import/tallow/enrich_chunk.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `hackthecart/import/tallow/enrich_off.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `hackthecart/import/tallow/price_crawler_common.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `hackthecart/import/tallow/test_batch.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `openclaw-tallow/scripts/swarm10/lane-a1/deep_graphql_parallel_lane_a1.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `personal_database/ashraf_ali_business_inquiry/ashraf_ali_business_inquiry.legacy-http-batch.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `personal_database/search_extraction/outputs/manpasand_public_pricing_2026-06-15/manpasand_public_pricing.legacy-http-batch.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `personal_database/thca_wholesalers/thca_wholesalers.legacy-http-batch.tl` — network/browser/http indicator, unsafe/live/stealth/deploy indicator, generated/manifest/request-plan indicator
- `scripts/apollo_turbo_parallel_check.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `scripts/benchmark_batch_http.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `scripts/classify_site_profiles.tl` — generated/manifest/request-plan indicator
- `scripts/gasbuddy_turbo_max_parallel_json.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `scripts/profile_sites.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `scripts/tmp_arcgis_geocode_probe.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_arcgis_poi_probe.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_arcgis_probe.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_arcgis_query.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_arcgis_query_simple.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_baytown_chamber_probe.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_baytown_layers.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_baytown_queries.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_chambers_dtconst.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_chambers_probe.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_chambers_queries.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_chambers_search.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_chambers_search_more.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_chambers_searchtable_get.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_chamberscad_site_probe.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_harris_8944_grand.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_harris_where_quote.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_hcad_home.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_hcad_js_probe.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_hcad_org_probe.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_hcad_probe.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_hcad_search_probe.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_overpass_kumi.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_overpass_test.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_overpass_test2.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_owner_point_query.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_poi_near_bound.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_poi_nearby.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_probe_sources.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_reverse_kroozin.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_reverse_target.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_stratmap_probe.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_stratmap_urls.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_target_exact_probe.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `scripts/zacks_fill_missing_turbo.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `scripts/zacks_mega_dump.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `tallow-search/scripts/fetch_corpwiki_entities.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `tallow-search/scripts/fetch_liberty_item.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `tallow-search/scripts/fetch_libertycad_map.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `tallow-search/scripts/fetch_libertycad_map_assets.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator
- `tallow-search/scripts/jefferson_owner_queries.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `tallow-search/scripts/kroozin_cad_pages_fetch.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `tallow-search/scripts/kroozin_fetch_sitejs.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `tallow-search/scripts/kroozin_harris_probe.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `tallow-search/scripts/kroozin_jcad_liberty_search.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `tallow-search/scripts/kroozin_reverse_batch.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `tallow-search/scripts/liberty_107_highway90_owner_split.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `tallow-search/scripts/liberty_owner_queries.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `tallow-search/scripts/liberty_ownerid_bruteforce.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `tallow-search/scripts/liberty_property_183606.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `tallow-search/scripts/liberty_property_view_fetch.tl` — network/browser/http indicator, generated/manifest/request-plan indicator
- `tallow-search/scripts/tallow_owner_business_turbo_max_parallel_graphql_json.tl` — network/browser/http indicator, generated/manifest/request-plan indicator

## Notable historical probes

- `beboldfurniture/save_catalog.tl` — network/browser/http indicator
- `beboldfurniture/scrape_fast.tl` — network/browser/http indicator
- `beboldfurniture/scrape_parallel.tl` — network/browser/http indicator
- `hackthecart/import/tallow/canary_watcher.tl` — Project/business-specific ad-hoc TL script retained for history, not a canonical current example.
- `hackthecart/import/tallow/canonical_matcher.tl` — network/browser/http indicator
- `hackthecart/import/tallow/catalog_discovery.tl` — network/browser/http indicator
- `hackthecart/import/tallow/circuit_breaker_integration.tl` — Project/business-specific ad-hoc TL script retained for history, not a canonical current example.
- `hackthecart/import/tallow/equivalence_clusterer.tl` — Project/business-specific ad-hoc TL script retained for history, not a canonical current example.
- `hackthecart/import/tallow/image_harvester.tl` — network/browser/http indicator
- `hackthecart/import/tallow/observability.tl` — network/browser/http indicator
- `hackthecart/import/tallow/ocr_nutrition_fallback.tl` — network/browser/http indicator
- `hackthecart/import/tallow/off_importer.tl` — network/browser/http indicator
- `hackthecart/import/tallow/shipt_catalog_discovery.tl` — network/browser/http indicator
- `hackthecart/import/tallow/shipt_markup_compare.tl` — Project/business-specific ad-hoc TL script retained for history, not a canonical current example.
- `hackthecart/import/tallow/substitution_engine.tl` — Project/business-specific ad-hoc TL script retained for history, not a canonical current example.
- `hackthecart/import/tallow/test_fast_json.tl` — network/browser/http indicator, tmp/probe/debug/test-name indicator
- `hackthecart/import/tallow/tex_mex_gotcha_seed.tl` — Project/business-specific ad-hoc TL script retained for history, not a canonical current example.
- `hackthecart/import/tallow/themealdb_seed.tl` — network/browser/http indicator
- `hackthecart/import/tallow/usda_fdc_importer.tl` — network/browser/http indicator
- `hackthecart/import/tallow/wikidata_synonyms.tl` — network/browser/http indicator
- `hackthecart/infra/scripts/heb_mobile_api.tl` — network/browser/http indicator
- `hackthecart/infra/scripts/heb_tallow_test.tl` — network/browser/http indicator
- `hackthecart/infra/scripts/target_max_speed.tl` — network/browser/http indicator
- `hackthecart/infra/scripts/target_parallel_test.tl` — network/browser/http indicator
- `openclaw-tallow/scripts/swarm10/lane-a2/request_worker.tl` — network/browser/http indicator
- `openclaw-tallow/tmp/import_module_with_main.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp/module_with_main.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp/probe_contract_registry.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp/probe_retry.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp/tmp_egress_run_probe.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp/tmp_import_probe.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp_array_assign.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp_array_push_assign.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp_array_return.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp_audit_debug2.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp_audit_debug3.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp_audit_debug4.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp_audit_debug5.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp_audit_debug6.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp_audit_harness_debug.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp_audit_mini.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp_import_probe2.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp_interp.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp_loop_assign.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp_semantics.tl` — tmp/probe/debug/test-name indicator
- `openclaw-tallow/tmp_semantics_struct.tl` — tmp/probe/debug/test-name indicator
- `personal_database/ashraf_ali_business_inquiry/test_fetch.tl` — network/browser/http indicator, tmp/probe/debug/test-name indicator
- `scripts/tmp_chambers_post_probe.tl` — network/browser/http indicator, tmp/probe/debug/test-name indicator
- `test_medium_tv.tl` — network/browser/http indicator, tmp/probe/debug/test-name indicator
- `test_news.tl` — network/browser/http indicator, tmp/probe/debug/test-name indicator
- `test_zacks_koyfin.tl` — network/browser/http indicator, generated/manifest/request-plan indicator, tmp/probe/debug/test-name indicator

## Acceptance status

- No unclassified `.tl` files remain in the generated inventory.
- Full per-file classifications, line counts, byte counts, hashes, tracked/untracked state, and rationale are in `agent06-tl-inventory.json`.
- This task intentionally did not add headers to historical scripts to avoid touching broad dirty worktree areas; the inventory provides the machine-readable classification baseline requested for coordination.

