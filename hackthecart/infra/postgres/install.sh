#!/usr/bin/env bash
# install.sh — Postgres 17 + extensions on Ubuntu 24.04 ARM64
# Run as root (or via sudo) on the Oracle Ampere instance.
set -euo pipefail

PGVERSION=17
PGDATA=/var/lib/postgresql/${PGVERSION}/main

echo "[1/8] Installing PGDG apt repo..."
install -d -m 0755 /etc/apt/keyrings
curl -fsSL https://www.postgresql.org/media/keys/ACCC4CF8.asc \
  | gpg --dearmor -o /etc/apt/keyrings/pgdg.gpg
echo "deb [signed-by=/etc/apt/keyrings/pgdg.gpg] http://apt.postgresql.org/pub/repos/apt $(lsb_release -cs)-pgdg main" \
  > /etc/apt/sources.list.d/pgdg.list

echo "[2/8] Installing TimescaleDB apt repo..."
curl -fsSL https://packagecloud.io/timescale/timescaledb/gpgkey \
  | gpg --dearmor -o /etc/apt/keyrings/timescaledb.gpg
echo "deb [signed-by=/etc/apt/keyrings/timescaledb.gpg] https://packagecloud.io/timescale/timescaledb/ubuntu/ $(lsb_release -cs) main" \
  > /etc/apt/sources.list.d/timescaledb.list

apt-get update

echo "[3/8] Installing Postgres ${PGVERSION} + extensions..."
apt-get install -y \
  postgresql-${PGVERSION} \
  postgresql-client-${PGVERSION} \
  postgresql-contrib-${PGVERSION} \
  postgresql-${PGVERSION}-postgis-3 \
  postgresql-${PGVERSION}-pgvector \
  timescaledb-2-postgresql-${PGVERSION}

echo "[4/8] Stopping postgres for config swap..."
systemctl stop postgresql

echo "[5/8] Installing tuned configs..."
install -m 0644 -o postgres -g postgres \
  hackthecart/infra/postgres/postgresql.conf \
  /etc/postgresql/${PGVERSION}/main/postgresql.conf
install -m 0640 -o postgres -g postgres \
  hackthecart/infra/postgres/pg_hba.conf \
  /etc/postgresql/${PGVERSION}/main/pg_hba.conf

echo "[6/8] Tuning timescaledb..."
timescaledb-tune --quiet --yes --conf-path /etc/postgresql/${PGVERSION}/main/postgresql.conf || true

echo "[7/8] Starting postgres..."
systemctl start postgresql
systemctl enable postgresql

echo "[8/8] Creating database, roles, extensions..."
sudo -u postgres psql <<'SQL'
CREATE DATABASE hackthecart;
\c hackthecart
CREATE EXTENSION IF NOT EXISTS "uuid-ossp";
CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE EXTENSION IF NOT EXISTS postgis;
CREATE EXTENSION IF NOT EXISTS vector;
CREATE EXTENSION IF NOT EXISTS timescaledb;
CREATE ROLE hackthecart_app LOGIN PASSWORD '${HACKTHECART_DB_APP_PASSWORD:-changeme_app}';
CREATE ROLE hackthecart_readonly LOGIN PASSWORD '${HACKTHECART_DB_RO_PASSWORD:-changeme_ro}';
GRANT CONNECT ON DATABASE hackthecart TO hackthecart_app, hackthecart_readonly;
GRANT USAGE ON SCHEMA public TO hackthecart_app, hackthecart_readonly;
GRANT ALL ON SCHEMA public TO hackthecart_app;
GRANT SELECT ON ALL TABLES IN SCHEMA public TO hackthecart_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT SELECT ON TABLES TO hackthecart_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT ALL ON TABLES TO hackthecart_app;
SQL

if [ "${HACKTHECART_DB_APP_PASSWORD:-}" = "" ]; then
  echo "WARNING: HACKTHECART_DB_APP_PASSWORD not set — using default 'changeme_app'."
  echo "Set this env var before production deployment!"
fi
echo "Done. Postgres ${PGVERSION} listening on 127.0.0.1:5432."
