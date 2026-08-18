# AGENTS.override.md

## Scope

Use this directory for HackTheCart HTTP route work only: request/response behavior, router wiring, auth-visible API behavior, middleware effects on endpoints, and API surface docs. Keep changes as local as possible to `hackthecart/api/` before reaching for other workspace crates.

## Key Directories

- `src/lib.rs`: top-level router assembly, public vs authed branches, middleware stack
- `src/routes/`: endpoint handlers and route-local request/response logic
- `src/auth/`: magic-link, passkey, session, and API key endpoints/helpers
- `src/middleware/`: auth, rate limit, and trace behavior that changes route behavior
- `tests/`: integration tests by route area (`route_search.rs`, `route_gdpr.rs`, `route_billing_webhook.rs`, etc.) plus shared coverage in `routes.rs`
- `src/openapi.rs` and `openapi.yaml`: registered routes and API surface documentation

## Preferred Commands

Run from `e:\Nixe\hackthecart`:

- `cargo test -p hackthecart-api`
- `cargo test -p hackthecart-api --test routes -- --nocapture`
- `cargo test -p hackthecart-api --test route_search -- --nocapture`
- `cargo test -p hackthecart-api --test route_typeahead -- --nocapture`
- `cargo run -p hackthecart-api`

For other route areas, swap in the matching `route_*.rs` test target.

## Test Guidance

Run the narrowest route test that matches the endpoint you changed first. If you touched `src/lib.rs`, shared middleware, or auth/session behavior, also run `--test routes` and the affected auth/billing/GDPR test target. If the HTTP contract changed, make sure the OpenAPI registration/docs move with it.

## Done Means

- Route behavior changes have targeted integration coverage, or the gap is stated explicitly.
- Router/auth/middleware changes were checked with the smallest broader test set needed.
- API surface changes keep `src/openapi.rs` and `openapi.yaml` aligned.
- No unrelated files were edited from this API-only task.
