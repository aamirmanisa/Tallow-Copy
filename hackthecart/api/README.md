# hackthecart-api

HTTP API server for HackTheCart, built on Axum 0.8.

## Quick start

```bash
cargo run -p hackthecart-api
# listens on 0.0.0.0:8080 (override with HACKTHECART_API_ADDR)
```

## Routes

- `GET  /health`, `GET /ready`
- `GET  /api/v1/products/:id`
- `GET  /api/v1/products/search?q=...`
- `POST /api/v1/products/batch`
- `GET  /api/v1/prices/:product_id/:store_id`
- `GET  /api/v1/prices/:product_id/history`
- `GET  /api/v1/prices/near/:zip`
- `POST /api/v1/basket/optimize`
- `GET  /api/v1/watchlists` (auth)
- `POST /api/v1/watchlists` (auth)
- `DELETE /api/v1/watchlists/:id` (auth)
- `GET  /swagger-ui` (OpenAPI explorer)

## Middleware stack

- `tower_http::trace::TraceLayer`
- `tower_http::cors::CorsLayer` (permissive)
- `tower_http::compression::CompressionLayer` (brotli)
- Per-IP rate limit via `tower_governor`
- Session/Bearer auth extractor (`middleware::auth::AuthUser`)

## Configuration

| Env var          | Default        | Purpose                       |
|------------------|----------------|-------------------------------|
| `HACKTHECART_API_ADDR` | `0.0.0.0:8080` | Listen address                |
| `DATABASE_URL`   | (unset)        | Postgres connection string    |
| `RUST_LOG`       | `hackthecart_api=info,tower_http=info` | Tracing filter |

## Notes

DB layer is currently a stub (`src/db.rs`). Handlers return placeholder data
until the schema in `hackthecart/schema/` is wired through `sqlx`.
