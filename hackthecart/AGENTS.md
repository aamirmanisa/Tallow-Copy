# AGENTS.md

## Scope

`hackthecart/` is a Rust workspace plus data/import pipelines and an Astro/Svelte frontend.

## Important Areas

- `api/`: HTTP API and route behavior
- `web/`: customer-facing UI
- `import/`, `importers/`, `infra/scripts/`, `pipeline*.{mjs,tl}`: ingest and enrichment pipelines
- `config/`: product/store quality contracts
- `schema/`: database and pipeline tables

## Priorities

- Product data correctness beats scrape throughput.
- Do not invent product fields, dietary flags, nutrition, or cross-store matches.
- Preserve store provenance and update quality gates when schema or enrichment logic changes.
- If pipeline logic changes, review the product checklist/config before finishing.

## Commands

- Workspace: `cargo test`
- API only: `cargo test -p hackthecart-api`
- Web: `cd web && npm run build`
- OpenAPI/API surface changes: run the most targeted route tests you changed

## Key References

- `config/default_product_store_config.toml`
- `config/default_product_store_config.checklist.md`
- `schema/postgres/25_pipeline_tables.sql`

## Done Means

- Data changes are validated against the checklist/config contract.
- API changes include targeted test coverage or explicit test gaps.
- Web changes build successfully or the blocker is stated.
