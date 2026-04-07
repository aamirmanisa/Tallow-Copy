#!/usr/bin/env bash
# install.sh — Meilisearch v1.39 ARM64 install for HackTheCart
set -euo pipefail

MEILI_VERSION="v1.39.0"
MEILI_BIN=/usr/local/bin/meilisearch
MEILI_USER=meilisearch
MEILI_DATA=/var/lib/meilisearch
MEILI_ENV=/etc/hackthecart/meilisearch.env

echo "[1/6] Creating system user..."
if ! id -u "$MEILI_USER" >/dev/null 2>&1; then
  useradd --system --home "$MEILI_DATA" --shell /usr/sbin/nologin "$MEILI_USER"
fi

echo "[2/6] Creating data directory..."
install -d -o "$MEILI_USER" -g "$MEILI_USER" -m 0750 "$MEILI_DATA"
install -d -o root -g root -m 0755 /etc/hackthecart

echo "[3/6] Downloading Meilisearch ${MEILI_VERSION} ARM64 binary..."
curl -fsSL -o /tmp/meilisearch \
  "https://github.com/meilisearch/meilisearch/releases/download/${MEILI_VERSION}/meilisearch-linux-aarch64"
install -m 0755 -o root -g root /tmp/meilisearch "$MEILI_BIN"
rm /tmp/meilisearch

echo "[4/6] Generating master key if missing..."
if [ ! -f "$MEILI_ENV" ]; then
  MASTER_KEY=$(head -c 48 /dev/urandom | base64)
  cat >"$MEILI_ENV" <<EOF
MEILI_MASTER_KEY=${MASTER_KEY}
MEILI_ENV=production
MEILI_HTTP_ADDR=127.0.0.1:7700
MEILI_DB_PATH=${MEILI_DATA}/data.ms
MEILI_DUMP_DIR=${MEILI_DATA}/dumps
MEILI_LOG_LEVEL=INFO
MEILI_NO_ANALYTICS=true
EOF
  chmod 0640 "$MEILI_ENV"
  chown root:"$MEILI_USER" "$MEILI_ENV"
fi

echo "[5/6] Installing systemd unit..."
install -m 0644 hackthecart/infra/systemd/meilisearch.service \
  /etc/systemd/system/meilisearch.service
systemctl daemon-reload
systemctl enable meilisearch.service

echo "[6/6] Starting Meilisearch..."
systemctl start meilisearch.service
sleep 2
systemctl status meilisearch.service --no-pager

echo "Done. Meilisearch listening on 127.0.0.1:7700."
echo "Master key stored at: $MEILI_ENV"
