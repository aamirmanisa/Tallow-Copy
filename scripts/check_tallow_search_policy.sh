#!/usr/bin/env bash
set -euo pipefail

NULL_SHA="0000000000000000000000000000000000000000"
readonly NULL_SHA

SOURCE_PATHS=(
  "tallow-search/**"
  ":!tallow-search/**/target/**"
  ":!tallow-search/**/node_modules/**"
  ":!tallow-search/**/.astro/**"
  ":!tallow-search/**/dist/**"
  ":!tallow-search/api/.tallow-schemas-test-engine/**"
  ":!tallow-search/**/*.pdf"
  ":!tallow-search/**/*.html"
  ":!tallow-search/**/Cargo.lock"
  ":!tallow-search/**/package-lock.json"
  ":!tallow-search/**/pnpm-lock.yaml"
  ":!tallow-search/**/yarn.lock"
)

if git grep -n --fixed-strings "DEMO_KEY" -- "${SOURCE_PATHS[@]}"; then
  echo "::error title=Tallow policy gate::Hardcoded DEMO_KEY found in tallow-search source."
  exit 1
fi

BASE_SHA="${POLICY_BASE_SHA:-}"
if [[ -z "$BASE_SHA" || "$BASE_SHA" == "$NULL_SHA" ]]; then
  if git rev-parse --verify HEAD^ >/dev/null 2>&1; then
    BASE_SHA="$(git rev-parse HEAD^)"
  else
    BASE_SHA="$(git rev-list --max-parents=0 HEAD)"
  fi
fi

if ! git cat-file -e "${BASE_SHA}^{commit}" 2>/dev/null; then
  BASE_SHA="$(git rev-list --max-parents=0 HEAD)"
fi

DIFF_OUTPUT="$(mktemp)"
trap 'rm -f "$DIFF_OUTPUT"' EXIT

git diff --unified=0 --no-color "${BASE_SHA}...HEAD" -- "${SOURCE_PATHS[@]}" > "$DIFF_OUTPUT"

if grep -E '^\+[^+].*\b(TODO|FIXME|HACK)\b' "$DIFF_OUTPUT"; then
  echo "::error title=Tallow policy gate::New TODO/FIXME/HACK markers detected in tallow-search source."
  exit 1
fi

echo "Tallow policy gate passed."
