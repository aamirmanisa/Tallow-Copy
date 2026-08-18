#!/usr/bin/env bash
set -euo pipefail

is_truthy() {
  case "${1:-}" in
    1|true|TRUE|True|yes|YES|on|ON)
      return 0
      ;;
    *)
      return 1
      ;;
  esac
}

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
TARGETS_FILE="${TARGETS_FILE:-$ROOT_DIR/hackthecart/infra/compliance/audit_targets.txt}"
REPORT_ROOT="${REPORT_ROOT:-$ROOT_DIR/hackthecart/legal/audit-reports}"
UPLOAD_REQUIRED_RAW="${COMPLIANCE_UPLOAD_REQUIRED:-false}"
UPLOAD_RETRIES="${COMPLIANCE_UPLOAD_RETRIES:-3}"
STAMP="$(date -u +%Y%m%dT%H%M%SZ)"
OUT_DIR="$REPORT_ROOT/$STAMP"

if ! [[ "$UPLOAD_RETRIES" =~ ^[0-9]+$ ]] || [[ "$UPLOAD_RETRIES" -lt 1 ]]; then
  UPLOAD_RETRIES=3
fi

TALLOW_BIN="${TALLOW_BIN:-$ROOT_DIR/target/debug/tallow}"
if [[ ! -x "$TALLOW_BIN" ]]; then
  echo "[audit] building tallow binary"
  cargo build --manifest-path "$ROOT_DIR/Cargo.toml" --bin tallow >/dev/null
fi

mkdir -p "$OUT_DIR"

echo "[audit] output dir: $OUT_DIR"

while IFS= read -r target || [[ -n "$target" ]]; do
  [[ -z "$target" ]] && continue
  [[ "$target" =~ ^# ]] && continue

  src="$ROOT_DIR/$target"
  base="$(basename "$target" .tl)"
  out="$OUT_DIR/${base}.json"

  if [[ ! -f "$src" ]]; then
    echo "[audit] missing target: $src"
    exit 1
  fi

  echo "[audit] $target"
  "$TALLOW_BIN" audit --format json "$src" > "$out"

  errors="$(grep -Eo '"errors"[[:space:]]*:[[:space:]]*[0-9]+' "$out" | grep -Eo '[0-9]+' | head -n1)"
  warnings="$(grep -Eo '"warnings"[[:space:]]*:[[:space:]]*[0-9]+' "$out" | grep -Eo '[0-9]+' | head -n1)"

  if [[ "${errors:-1}" != "0" || "${warnings:-1}" != "0" ]]; then
    echo "[audit] non-clean report for $target (errors=$errors warnings=$warnings)"
    exit 1
  fi
done < "$TARGETS_FILE"

upload_required=false
if is_truthy "$UPLOAD_REQUIRED_RAW"; then
  upload_required=true
fi

upload_attempted=false
upload_success=false
archive_status="skipped_no_bucket"
archive_dest=""

if [[ -n "${COMPLIANCE_BUCKET_URL:-}" ]]; then
  scope="${COMPLIANCE_ARCHIVE_PREFIX:-${GITHUB_REPOSITORY:-local}/${GITHUB_RUN_ID:-manual}}"
  scope="${scope//\//-}"
  archive_dest="${COMPLIANCE_BUCKET_URL%/}/$scope/$STAMP"
  upload_attempted=true

  for ((attempt = 1; attempt <= UPLOAD_RETRIES; attempt++)); do
    echo "[audit] archiving reports to $archive_dest (attempt $attempt/$UPLOAD_RETRIES)"
    if "$TALLOW_BIN" copy "$OUT_DIR" "$archive_dest"; then
      upload_success=true
      archive_status="uploaded"
      break
    fi

    echo "[audit] archive attempt $attempt failed"
    if [[ "$attempt" -lt "$UPLOAD_RETRIES" ]]; then
      sleep "$attempt"
    fi
  done

  if [[ "$upload_success" != true ]]; then
    archive_status="upload_failed"
  fi
fi

archive_evidence="$OUT_DIR/archive_evidence.json"
cat > "$archive_evidence" <<EOF
{
  "generated_at_utc": "$STAMP",
  "report_dir": "$OUT_DIR",
  "targets_file": "$TARGETS_FILE",
  "compliance_bucket_url": "${COMPLIANCE_BUCKET_URL:-}",
  "compliance_destination": "$archive_dest",
  "archive_status": "$archive_status",
  "upload_attempted": $upload_attempted,
  "upload_success": $upload_success,
  "upload_required": $upload_required,
  "upload_retries": $UPLOAD_RETRIES
}
EOF

cp "$archive_evidence" "$REPORT_ROOT/latest_archive_evidence.json"
printf '%s\n' "$OUT_DIR" > "$REPORT_ROOT/latest_audit_report_path.txt"

echo "[audit] archive status: $archive_status"
echo "[audit] archive evidence: $archive_evidence"

if [[ "$upload_required" == true && "$upload_success" != true ]]; then
  echo "[audit] compliance upload required but reports were not archived"
  exit 1
fi

echo "[audit] clean reports generated"
