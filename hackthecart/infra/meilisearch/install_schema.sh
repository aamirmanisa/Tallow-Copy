#!/usr/bin/env bash
set -euo pipefail

MEILI_URL="${MEILI_URL:-http://127.0.0.1:7700}"
MEILI_KEY="${MEILI_MASTER_KEY:-}"
HERE="$(cd "$(dirname "$0")" && pwd)"

auth=()
if [[ -n "$MEILI_KEY" ]]; then
  auth=(-H "Authorization: Bearer $MEILI_KEY")
fi

echo "Creating index 'products'..."
curl -fsS -X POST "$MEILI_URL/indexes" \
  "${auth[@]}" \
  -H 'Content-Type: application/json' \
  --data @"$HERE/index_schema.json" || echo "(index may already exist)"

echo "Applying settings..."
curl -fsS -X PATCH "$MEILI_URL/indexes/products/settings" \
  "${auth[@]}" \
  -H 'Content-Type: application/json' \
  --data @"$HERE/settings.json"

echo "Creating typeahead index..."
curl -fsS -X POST "$MEILI_URL/indexes" \
  "${auth[@]}" \
  -H 'Content-Type: application/json' \
  -d '{"uid":"typeahead","primaryKey":"id"}' || true

echo "Done."
