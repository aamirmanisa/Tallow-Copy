#!/usr/bin/env bash
# HackTheCart full deployment script (W6-T9).
#
# Runs on the Oracle Cloud Ampere A1 instance (Ubuntu 24.04 ARM64). Must
# be run as root or with sudo. Idempotent — safe to re-run after config
# edits or binary updates.
#
# Usage:
#   sudo bash hackthecart/infra/deploy/deploy.sh [--skip-build]
#
# Stages:
#   1. apt update + install runtime dependencies
#   2. run Postgres install script and apply all SQL migrations in order
#   3. install Meilisearch and apply the products index schema
#   4. cargo build --release for all HackTheCart Rust crates
#   5. tallow build --release for all HackTheCart Tallow scripts
#   6. copy binaries to /opt/hackthecart/bin
#   7. install systemd units (timers + services)
#   8. reload systemd, enable + start services
#   9. write Caddyfile and reload Caddy
#  10. run smoke test, fail loudly on any non-zero
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../../.." && pwd)"
HTC_HOME="/opt/hackthecart"
HTC_BIN="$HTC_HOME/bin"
HTC_CONF="/etc/hackthecart"
HTC_LOG="/var/log/hackthecart"
HTC_STATE="/var/lib/hackthecart"
HTC_USER="hackthecart"

SKIP_BUILD="${1:-}"

log()  { printf '[deploy] %s\n' "$*"; }
fail() { printf '[deploy][FAIL] %s\n' "$*" >&2; exit 1; }

need_root() {
  if [[ $EUID -ne 0 ]]; then
    fail "must run as root (use sudo)"
  fi
}

stage_1_apt() {
  log "stage 1: apt install runtime deps"
  apt-get update
  apt-get install -y --no-install-recommends \
    ca-certificates curl wget gnupg lsb-release \
    build-essential pkg-config libssl-dev \
    postgresql-client tesseract-ocr \
    caddy jq systemd
}

stage_2_postgres() {
  log "stage 2: postgres install and migrations"
  if ! command -v psql >/dev/null; then
    bash "$REPO_ROOT/hackthecart/infra/postgres/install.sh"
  fi
  log "applying SQL migrations in order"
  if [[ -z "${HACKTHECART_PG_PASSWORD:-}" ]]; then
    fail "HACKTHECART_PG_PASSWORD not set. Refusing to run migrations with default password."
  fi
  export PGHOST=127.0.0.1 PGUSER=postgres PGDATABASE=hackthecart PGPASSWORD="${HACKTHECART_PG_PASSWORD}"
  for f in "$REPO_ROOT/hackthecart/schema/postgres/"*.sql; do
    log "  -> $(basename "$f")"
    psql -v ON_ERROR_STOP=1 -f "$f" || fail "migration failed: $f"
  done
}

stage_3_meilisearch() {
  log "stage 3: meilisearch install and schema"
  if ! command -v meilisearch >/dev/null; then
    bash "$REPO_ROOT/hackthecart/infra/meilisearch/install.sh"
  fi
  systemctl enable --now meilisearch.service
  sleep 3
  bash "$REPO_ROOT/hackthecart/infra/meilisearch/install_schema.sh"
}

stage_4_cargo() {
  if [[ "$SKIP_BUILD" == "--skip-build" ]]; then
    log "stage 4: cargo build SKIPPED"
    return
  fi
  log "stage 4: cargo build --release"
  cd "$REPO_ROOT/hackthecart"
  cargo build --release \
    -p hackthecart-api \
    -p hackthecart-indexer \
    -p hackthecart-fastembed \
    -p hackthecart-jobs \
    -p hackthecart-migrate
}

stage_5_tallow() {
  if [[ "$SKIP_BUILD" == "--skip-build" ]]; then
    log "stage 5: tallow build SKIPPED"
    return
  fi
  log "stage 5: tallow build --release (crawler fleet + importers)"
  cd "$REPO_ROOT"
  if ! command -v tallow >/dev/null; then
    log "tallow binary not found on PATH — skipping tallow compile"
    log "  (install from $REPO_ROOT after bootstrapping the compiler)"
    return
  fi
  for tl in hackthecart/import/tallow/crawler_t{1,2,3,4,5}*.tl \
            hackthecart/import/tallow/canary_watcher.tl \
            hackthecart/import/tallow/catalog_discovery.tl \
            hackthecart/import/tallow/off_importer.tl \
            hackthecart/import/tallow/usda_fdc_importer.tl \
            hackthecart/import/tallow/wikidata_synonyms.tl \
            hackthecart/import/tallow/common_crawl_recipes.tl; do
    [[ -f "$tl" ]] || continue
    log "  -> tallow build $tl"
    tallow build --release "$tl" || log "  WARN: $tl build failed (Tallow compiler WIP)"
  done
}

stage_6_copy_binaries() {
  log "stage 6: copy binaries to $HTC_BIN"
  id "$HTC_USER" >/dev/null 2>&1 || useradd --system --home "$HTC_HOME" --shell /usr/sbin/nologin "$HTC_USER"
  install -d -o "$HTC_USER" -g "$HTC_USER" "$HTC_HOME" "$HTC_BIN" "$HTC_LOG" "$HTC_STATE" "$HTC_CONF"

  local target_dir="$REPO_ROOT/hackthecart/target/release"
  for bin in hackthecart-api hackthecart-indexer hackthecart-fastembed; do
    if [[ -f "$target_dir/$bin" ]]; then
      install -o "$HTC_USER" -g "$HTC_USER" -m 0755 "$target_dir/$bin" "$HTC_BIN/$bin"
    else
      log "  WARN: $bin not found at $target_dir (build may have been skipped)"
    fi
  done

  # Tallow-compiled binaries land next to their source by default.
  for tl_bin in crawler_t1_hot crawler_t2_warm crawler_t3_cool crawler_t4_cold \
                crawler_t5_prime canary_watcher; do
    local candidate="$REPO_ROOT/hackthecart/import/tallow/$tl_bin"
    if [[ -f "$candidate" ]]; then
      install -o "$HTC_USER" -g "$HTC_USER" -m 0755 "$candidate" "$HTC_BIN/$tl_bin"
    fi
  done
}

stage_7_systemd() {
  log "stage 7: install systemd units"
  local src="$REPO_ROOT/hackthecart/infra/systemd"
  for unit in "$src"/*.service "$src"/*.timer; do
    install -m 0644 "$unit" "/etc/systemd/system/$(basename "$unit")"
  done
}

stage_8_enable() {
  log "stage 8: reload systemd, enable + start services"
  systemctl daemon-reload
  systemctl enable --now \
    hackthecart-api.service \
    hackthecart-fastembed.service \
    hackthecart-indexer.service \
    meilisearch.service \
    crawler-t5-prime.service
  systemctl enable --now \
    crawler-t1.timer \
    crawler-t2.timer \
    crawler-t3.timer \
    crawler-t4.timer \
    canary-watcher.timer
}

stage_9_caddy() {
  log "stage 9: install Caddyfile and reload"
  install -m 0644 "$REPO_ROOT/hackthecart/infra/caddy/Caddyfile" /etc/caddy/Caddyfile
  caddy validate --config /etc/caddy/Caddyfile || fail "Caddyfile invalid"
  systemctl reload caddy
}

stage_10_smoke() {
  log "stage 10: smoke test"
  sleep 5
  local resp
  resp=$(curl -sS -o /dev/null -w '%{http_code}' http://127.0.0.1:8080/api/v1/search?q=test || true)
  if [[ "$resp" != "200" && "$resp" != "400" ]]; then
    fail "smoke test: /api/v1/search returned HTTP $resp"
  fi
  log "smoke test OK ($resp)"

  if [[ -f "$HTC_BIN/smoke_test" ]]; then
    "$HTC_BIN/smoke_test" || fail "tallow smoke_test.tl failed"
  fi
}

main() {
  need_root
  stage_1_apt
  stage_2_postgres
  stage_3_meilisearch
  stage_4_cargo
  stage_5_tallow
  stage_6_copy_binaries
  stage_7_systemd
  stage_8_enable
  stage_9_caddy
  stage_10_smoke
  log "deploy complete"
}

main "$@"
