#!/usr/bin/env bash
set -euo pipefail

# Restore-drill helper for production backup validation.
# Requires:
# - BACKUP_FILE path to a pg_dump custom-format file
# - RESTORE_DB_URL pointing to isolated restore DB
# Optional:
# - SOURCE_DB_URL for source-vs-restore parity checks
# - DRILL_REPORT_PATH output path for JSON evidence report

: "${BACKUP_FILE:?set BACKUP_FILE to backup artifact path}"
: "${RESTORE_DB_URL:?set RESTORE_DB_URL to restore database URL}"
SOURCE_DB_URL="${SOURCE_DB_URL:-}"
DRILL_REPORT_PATH="${DRILL_REPORT_PATH:-restore_drill_report.json}"
STRICT_EVIDENCE_MODE="${STRICT_EVIDENCE_MODE:-true}"
EXPECTED_BACKUP_BASENAME="${EXPECTED_BACKUP_BASENAME:-hackthecart_restore_drill.dump}"
EXPECTED_REPORT_BASENAME="${EXPECTED_REPORT_BASENAME:-hackthecart_restore_drill_report.json}"
EXPECTED_CI_REPORT_PATH="${EXPECTED_CI_REPORT_PATH:-/tmp/hackthecart_restore_drill_report.json}"
EXPECTED_CI_ARTIFACT_NAME="${EXPECTED_CI_ARTIFACT_NAME:-hackthecart-restore-drill-evidence}"
EVIDENCE_SCHEMA_VERSION="${EVIDENCE_SCHEMA_VERSION:-1}"

fail() {
  echo "[restore-drill] $*" >&2
  exit 1
}

normalize_bool() {
  local raw="$1"
  local label="$2"
  local lowered
  lowered="$(echo "${raw}" | tr '[:upper:]' '[:lower:]')"
  case "${lowered}" in
    1|true|yes|on) echo "true" ;;
    0|false|no|off) echo "false" ;;
    *) fail "${label} must be boolean-like (true/false/1/0), got '${raw}'" ;;
  esac
}

assert_nonnegative_int() {
  local value="$1"
  local label="$2"
  [[ "${value}" =~ ^[0-9]+$ ]] || fail "${label} must be a non-negative integer, got '${value}'"
}

query_count() {
  local db_url="$1"
  local table_name="$2"
  psql "${db_url}" -v ON_ERROR_STOP=1 -tA -c "SELECT COUNT(*) FROM ${table_name};" | tr -d '[:space:]'
}

strict_evidence_mode="$(normalize_bool "${STRICT_EVIDENCE_MODE}" "STRICT_EVIDENCE_MODE")"
is_ci_runtime="false"
if [[ "${CI:-}" == "true" || "${GITHUB_ACTIONS:-}" == "true" ]]; then
  is_ci_runtime="true"
fi

[[ -f "${BACKUP_FILE}" ]] || fail "backup file does not exist: ${BACKUP_FILE}"
[[ -s "${BACKUP_FILE}" ]] || fail "backup file is empty: ${BACKUP_FILE}"

backup_basename="$(basename "${BACKUP_FILE}")"
report_basename="$(basename "${DRILL_REPORT_PATH}")"

if [[ "${strict_evidence_mode}" == "true" ]]; then
  [[ "${backup_basename}" == "${EXPECTED_BACKUP_BASENAME}" ]] || fail \
    "backup filename '${backup_basename}' does not match expected '${EXPECTED_BACKUP_BASENAME}'"
  [[ "${report_basename}" == "${EXPECTED_REPORT_BASENAME}" ]] || fail \
    "report filename '${report_basename}' does not match expected '${EXPECTED_REPORT_BASENAME}'"
  if [[ "${is_ci_runtime}" == "true" ]]; then
    [[ "${DRILL_REPORT_PATH}" == "${EXPECTED_CI_REPORT_PATH}" ]] || fail \
      "CI report path '${DRILL_REPORT_PATH}' must equal expected '${EXPECTED_CI_REPORT_PATH}'"
  fi
fi

manifest_entries="$(pg_restore --list "${BACKUP_FILE}" | wc -l | tr -d '[:space:]')"
assert_nonnegative_int "${manifest_entries}" "manifest_entries"
if [[ "${manifest_entries}" == "0" ]]; then
  fail "backup manifest is empty: ${BACKUP_FILE}"
fi

echo "[restore-drill] starting restore from ${BACKUP_FILE}"
pg_restore --clean --if-exists --no-owner --no-privileges \
  --dbname "${RESTORE_DB_URL}" \
  "${BACKUP_FILE}"

echo "[restore-drill] schema sanity checks"
restored_users="$(query_count "${RESTORE_DB_URL}" "users")"
restored_products="$(query_count "${RESTORE_DB_URL}" "canonical_products")"
restored_prices="$(query_count "${RESTORE_DB_URL}" "price_observation")"
assert_nonnegative_int "${restored_users}" "restored_users"
assert_nonnegative_int "${restored_products}" "restored_products"
assert_nonnegative_int "${restored_prices}" "restored_prices"

echo "[restore-drill] restored counts users=${restored_users} products=${restored_products} prices=${restored_prices}"

source_users="null"
source_products="null"
source_prices="null"
source_db_url_provided="false"
source_parity_checked="false"
source_restore_match="null"

if [[ -n "${SOURCE_DB_URL}" ]]; then
  source_db_url_provided="true"
  source_parity_checked="true"
  source_users="$(query_count "${SOURCE_DB_URL}" "users")"
  source_products="$(query_count "${SOURCE_DB_URL}" "canonical_products")"
  source_prices="$(query_count "${SOURCE_DB_URL}" "price_observation")"
  assert_nonnegative_int "${source_users}" "source_users"
  assert_nonnegative_int "${source_products}" "source_products"
  assert_nonnegative_int "${source_prices}" "source_prices"

  echo "[restore-drill] source counts users=${source_users} products=${source_products} prices=${source_prices}"

  [[ "${source_users}" == "${restored_users}" ]] || {
    echo "[restore-drill] users count mismatch source=${source_users} restored=${restored_users}" >&2
    exit 1
  }
  [[ "${source_products}" == "${restored_products}" ]] || {
    echo "[restore-drill] products count mismatch source=${source_products} restored=${restored_products}" >&2
    exit 1
  }
  [[ "${source_prices}" == "${restored_prices}" ]] || {
    echo "[restore-drill] prices count mismatch source=${source_prices} restored=${restored_prices}" >&2
    exit 1
  }
  source_restore_match="true"
fi

drill_timestamp_utc="$(date -u +"%Y-%m-%dT%H:%M:%SZ")"
backup_sha256="$(sha256sum "${BACKUP_FILE}" | awk '{print $1}')"
backup_size_bytes="$(wc -c < "${BACKUP_FILE}" | tr -d '[:space:]')"
assert_nonnegative_int "${backup_size_bytes}" "backup_size_bytes"
if [[ "${backup_size_bytes}" == "0" ]]; then
  fail "backup file size is zero bytes: ${BACKUP_FILE}"
fi
mkdir -p "$(dirname "${DRILL_REPORT_PATH}")"
export EVIDENCE_SCHEMA_VERSION
export drill_timestamp_utc
export BACKUP_FILE
export backup_basename
export backup_sha256
export backup_size_bytes
export DRILL_REPORT_PATH
export report_basename
export strict_evidence_mode
export source_db_url_provided
export source_parity_checked
export source_restore_match
export EXPECTED_CI_ARTIFACT_NAME
export EXPECTED_CI_REPORT_PATH
export EXPECTED_BACKUP_BASENAME
export manifest_entries
export source_users
export restored_users
export source_products
export restored_products
export source_prices
export restored_prices

python3 - <<'PY' > "${DRILL_REPORT_PATH}"
import json
import os
import sys

def read_bool(name: str) -> bool:
    raw = os.environ[name]
    if raw == "true":
        return True
    if raw == "false":
        return False
    raise SystemExit(f"{name} expected true/false, got {raw!r}")

def read_int(name: str) -> int:
    raw = os.environ[name]
    try:
        value = int(raw)
    except ValueError as exc:
        raise SystemExit(f"{name} expected integer, got {raw!r}") from exc
    if value < 0:
        raise SystemExit(f"{name} expected non-negative integer, got {value}")
    return value

def read_nullable_int(name: str):
    raw = os.environ[name]
    if raw == "null":
        return None
    return read_int(name)

report = {
    "schema_version": read_int("EVIDENCE_SCHEMA_VERSION"),
    "status": "pass",
    "drill_timestamp_utc": os.environ["drill_timestamp_utc"],
    "backup_file": os.environ["BACKUP_FILE"],
    "backup_file_name": os.environ["backup_basename"],
    "backup_sha256": os.environ["backup_sha256"],
    "backup_size_bytes": read_int("backup_size_bytes"),
    "manifest_entries": read_int("manifest_entries"),
    "report_file": os.environ["DRILL_REPORT_PATH"],
    "report_file_name": os.environ["report_basename"],
    "strict_evidence_mode": read_bool("strict_evidence_mode"),
    "source_db_url_provided": read_bool("source_db_url_provided"),
    "source_parity_checked": read_bool("source_parity_checked"),
    "source_restore_match": None if os.environ["source_restore_match"] == "null" else read_bool("source_restore_match"),
    "ci_conventions": {
        "artifact_name": os.environ["EXPECTED_CI_ARTIFACT_NAME"],
        "artifact_report_path": os.environ["EXPECTED_CI_REPORT_PATH"],
        "backup_filename": os.environ["EXPECTED_BACKUP_BASENAME"],
    },
    "tables": {
        "users": {
            "source_count": read_nullable_int("source_users"),
            "restored_count": read_int("restored_users"),
        },
        "canonical_products": {
            "source_count": read_nullable_int("source_products"),
            "restored_count": read_int("restored_products"),
        },
        "price_observation": {
            "source_count": read_nullable_int("source_prices"),
            "restored_count": read_int("restored_prices"),
        },
    },
}

json.dump(report, sys.stdout, indent=2, sort_keys=True)
sys.stdout.write("\n")
PY
echo "[restore-drill] evidence report written to ${DRILL_REPORT_PATH}"

echo "[restore-drill] completed"
