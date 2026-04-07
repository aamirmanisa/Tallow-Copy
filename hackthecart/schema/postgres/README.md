# HackTheCart Postgres Schema

Migrations are plain `.sql` files applied in lexicographic order by filename prefix.

## Required extensions

Run once before applying migrations:

```sql
CREATE EXTENSION IF NOT EXISTS "uuid-ossp";
CREATE EXTENSION IF NOT EXISTS pg_trgm;
```

## Migration order

| File | Contents |
|------|----------|
| `00_*` – `09_*` | Core schema (users, households, stores, canonical_products, prices, etc.) |
| `10_recipes.sql` | `recipes`, `recipe_ingredients`, `recipe_nutrition` |
| `11_brands.sql` | `brands` (Wikidata-backed) |
| `12_cpi_trends.sql` | `cpi_trends` (BLS CPI series) |
| `13_auth.sql` | `user_sessions`, `user_credentials` (WebAuthn), `magic_link_tokens`, `api_keys` |
| `14_receipts.sql` | `receipts`, `receipt_items`, `price_drift_reports` |
| `15_shrinkflation_events.sql` | `shrinkflation_events` |
| `16_articles.sql` | `articles` (auto-generated content) |

Files 10–16 depend on `users`, `households`, `stores`, and `canonical_products`
existing from the core migrations (00–09).

## Applying migrations

### Using psql directly

```bash
for f in hackthecart/schema/postgres/*.sql; do
    psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f "$f"
done
```

### Using a single connection

```bash
cat hackthecart/schema/postgres/*.sql | psql "$DATABASE_URL" -v ON_ERROR_STOP=1
```

### Idempotency

All migrations use `CREATE TABLE IF NOT EXISTS` and may be re-applied safely.
Indexes are not guarded with `IF NOT EXISTS` for clarity — drop the database
or use `CREATE INDEX IF NOT EXISTS` if re-running on an existing schema.

## Maintenance

`13_auth.sql` defines `cleanup_expired_auth()` — schedule via cron or
`pg_cron` to purge expired sessions and consumed magic links:

```sql
SELECT cleanup_expired_auth();
```
