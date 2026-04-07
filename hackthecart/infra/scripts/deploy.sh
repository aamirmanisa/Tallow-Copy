#!/usr/bin/env bash
# HackTheCart deployment script.
#
# Builds release binaries, ships them to the target host via rsync, and
# restarts systemd units. Requires SSH access as a user with sudo rights.
#
# Usage:
#   ./deploy.sh production
#   ./deploy.sh staging --skip-build

set -euo pipefail

ENV="${1:-staging}"
shift || true

SKIP_BUILD=0
for arg in "$@"; do
  case "$arg" in
    --skip-build) SKIP_BUILD=1 ;;
  esac
done

case "$ENV" in
  production)
    HOST="deploy@hackthecart.app"
    REMOTE_DIR="/opt/hackthecart"
    ;;
  staging)
    HOST="deploy@staging.hackthecart.app"
    REMOTE_DIR="/opt/hackthecart"
    ;;
  *)
    echo "unknown environment: $ENV" >&2
    exit 1
    ;;
esac

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
API_DIR="${ROOT}/api"
JOBS_DIR="${ROOT}/jobs"
MIGRATE_DIR="${ROOT}/migrate"
WEB_DIR="${ROOT}/web"
INFRA_DIR="${ROOT}/infra"

if [[ "$SKIP_BUILD" -eq 0 ]]; then
  echo "[1/4] Building API + jobs + migrate (release)"
  (cd "$API_DIR" && cargo build --release)
  (cd "$JOBS_DIR" && cargo build --release) || true
  (cd "$MIGRATE_DIR" && cargo build --release) || true

  echo "[2/4] Building web (Astro)"
  (cd "$WEB_DIR" && npm ci && npm run build)
fi

echo "[3/4] Shipping artifacts to $HOST"
rsync -avz --delete \
  "${API_DIR}/target/release/hackthecart-api" \
  "${HOST}:${REMOTE_DIR}/bin/hackthecart-api.new"

rsync -avz --delete \
  "${WEB_DIR}/dist/" \
  "${HOST}:/var/www/hackthecart/"

rsync -avz \
  "${INFRA_DIR}/systemd/" \
  "${HOST}:/etc/systemd/system/"

rsync -avz \
  "${INFRA_DIR}/nginx/hackthecart.conf" \
  "${HOST}:/etc/nginx/sites-available/hackthecart.conf"

echo "[4/4] Activating new release"
ssh "$HOST" bash <<'REMOTE'
set -euo pipefail
sudo mv /opt/hackthecart/bin/hackthecart-api.new /opt/hackthecart/bin/hackthecart-api
sudo chown hackthecart:hackthecart /opt/hackthecart/bin/hackthecart-api
sudo chmod 0755 /opt/hackthecart/bin/hackthecart-api
sudo systemctl daemon-reload
sudo systemctl restart hackthecart-api.service
sudo systemctl restart hackthecart-jobs.service || true
sudo systemctl restart hackthecart-scraper.service || true
sudo nginx -t && sudo systemctl reload nginx
REMOTE

echo "Deploy to $ENV complete."
