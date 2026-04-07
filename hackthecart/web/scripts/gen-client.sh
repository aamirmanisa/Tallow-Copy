#!/usr/bin/env bash
set -e
API_URL="${API_URL:-http://localhost:8080}"
curl -sf "${API_URL}/api-docs/openapi.json" > ./openapi.json
npx openapi-typescript ./openapi.json -o ./src/lib/api-types.ts
echo "Generated src/lib/api-types.ts from ${API_URL}/api-docs/openapi.json"
