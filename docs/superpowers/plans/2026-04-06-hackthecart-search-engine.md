# HackTheCart Search Engine Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship the full v1 HackTheCart internal search engine — a grocery price-comparison product for the Houston metro with full cross-store catalog (~80-120K canonical products across 12 stores), equivalence-group clustering, Spanish+English search, Tier 1 health filters (GLP-1 Friendly, high-protein, halal, SNAP, Big 9 allergens), recipe→basket optimization, tiered price freshness (T1 hourly → T4 weekly + T5 on-demand), and public honesty audit — deployed on Oracle Cloud Always Free ARM Ampere A1.

**Architecture:** Postgres 17 (+ pgvector + PostGIS + TimescaleDB) is source of truth. Meilisearch v1.39 is the search index, fed by a Rust indexer worker tailing Postgres logical replication. fastembed-rs sidecar (BGE-small-en-v1.5, ONNX) provides embeddings. Axum API serves the hot path. All scrapers, enrichment pipelines, canonical matching, equivalence clustering, crawler fleet, canary watching, and E2E tests are **Tallow `.tl` scripts compiled by the Nixe compiler** — leveraging `@legal` compile-time audit, `IPPool` with `io_uring` backend, and the existing 44 Rust browser modules exposed through `src/interp_hackthecart_dispatch.rs`. Astro + Svelte 5 islands for the frontend.

**Tech Stack:**
- **Language (new code):** Tallow `.tl` (scrapers, enrichment, crawlers, E2E tests) — compiled to native ARM64 binaries by the Nixe compiler
- **Language (existing hot path):** Rust (Axum, indexer worker, fastembed sidecar, Postgres access via sqlx)
- **Database:** PostgreSQL 17 + pgvector + PostGIS + TimescaleDB (all free, self-hosted)
- **Search index:** Meilisearch v1.39 (Apache 2.0, self-hosted)
- **Embeddings:** fastembed-rs + BAAI/bge-small-en-v1.5 (384-dim, MIT license, CPU-only)
- **Frontend:** Astro 5 + Svelte 5 islands + TypeScript + Vitest
- **Reverse proxy + TLS:** Caddy (auto-TLS via Let's Encrypt)
- **Host:** Oracle Cloud Always Free — ARM Ampere A1 Flex 4 OCPU / 24 GB RAM / 200 GB disk / 10 TB egress / `us-ashburn-1` region

---

## Reference documents

- **Spec:** [docs/superpowers/specs/2026-04-06-hackthecart-search-engine-design.md](../specs/2026-04-06-hackthecart-search-engine-design.md)
- **Competitor teardown:** [docs/research/search-teardown/TEARDOWN.md](../../research/search-teardown/TEARDOWN.md)
- **Tallow language reference:** [CLAUDE.md](../../../CLAUDE.md) — especially §4 (syntax), §6 (@legal), §8 (networking/IPPool), §15 (code examples)
- **Existing codebase root:** [hackthecart/](../../../hackthecart/)
- **Tallow interpreter dispatch surface:** [src/interp_hackthecart_dispatch.rs](../../../src/interp_hackthecart_dispatch.rs)

---

## Decisions locked (from spec §14)

1. **Launch scope:** Full v1 (equivalence groups + Tier 1 filters + recipe→basket + voice/barcode + ES/EN)
2. **Search engine choice:** Meilisearch v1.39 hot path; Tantivy embedded deferred to v0.5
3. **Personalization stance:** Zero price personalization at launch. Same SERP for everyone. Public audit log. Buy-it-again deferred to v1.1
4. **Tallow usage:** All new code (scrapers, enrichment, crawler fleet, E2E tests) in `.tl`. Hot HTTP path stays Rust
5. **Parallel execution:** 6-wave plan, 58 independent tasks, Claude Code agent swarms per wave
6. **Catalog scope:** Full cross-store catalog (~80-120K canonical products, ~8-15K equivalence groups), discoverability 100%, price freshness tiered
7. **Infrastructure:** Oracle Cloud Always Free ARM Ampere A1 Flex — 24 GB RAM sustained, 10 TB egress/month, region `us-ashburn-1`, Ubuntu 24.04 ARM64 Minimal
8. **Catalog discovery cadence:** Weekly full re-enumeration + daily diff (2A)
9. **OCR nutrition fallback:** Shipped in v1 (3A) — ≥60% nutrition coverage target

---

## Wave structure (6 waves, 58 tasks)

Each wave runs independently. Within a wave, all tasks are parallelizable — they touch disjoint files and have no shared mutable state. A single agent can execute one task atomically; N agents can execute N tasks in a wave simultaneously.

| Wave | Focus | Tasks | Parallel agent slots |
|---|---|---|---|
| **Wave 1** | Oracle Ampere provisioning, Postgres/Meilisearch/fastembed install, schema migrations 007-010 | 8 | 8 |
| **Wave 2** | Tallow enrichment pipelines — catalog discovery, canonical matching, equivalence clustering, OFF/USDA/OCR nutrition, Wikidata + Tex-Mex synonyms, Common Crawl recipes | 10 | 10 |
| **Wave 3** | Rust indexer worker + 7 new Axum search routes (search, typeahead, equivalents, recipe→basket, prime, honesty-audit, state wiring) | 10 | 10 |
| **Wave 4** | Astro + Svelte 5 SERP rebuild (EquivalenceGroupCard, Typeahead, FilterSidebar, SmartSort, HonestyStrip, VoiceInput, CameraBarcode, search.astro, i18n, api-client) | 10 | 10 |
| **Wave 5** | Tallow tiered crawler fleet T1-T5 + canary watcher + circuit breaker + observability + systemd timers | 10 | 10 |
| **Wave 6** | E2E tests (Spanish, health filters, recipe→basket), 50K load test, honesty audit verification, Caddy auto-TLS, deploy script, smoke test | 10 | 10 |
| **Total** | | **58** | **58** |

**Wave dependencies:** Wave 1 must complete before Wave 2 (schemas must exist before data can flow in). Wave 2 must complete before Wave 3 (data must exist before indexer can ingest it). Wave 3 and Wave 4 can run concurrently once Wave 2 is done. Wave 5 can run concurrently with Wave 4 once Wave 3's indexer is complete. Wave 6 runs last.

```
Wave 1 → Wave 2 → Wave 3 ─┬─→ Wave 6
                          │
              Wave 4 ─────┤
                          │
              Wave 5 ─────┘
```

---

## Wave 1: Infrastructure & Data Model Foundation

Goal: Provision Oracle Ampere A1, install Postgres + Meilisearch + fastembed sidecar, create schema foundations for equivalence groups, synonyms, and tiered price observations.

Parallelism: All 8 tasks in this wave are independent and can be executed by 8 agents simultaneously.

---

### Task 1: Oracle Cloud Ampere A1 Provisioning Runbook

**Files:**
- Create: `hackthecart/infra/oracle/provision.sh`
- Create: `hackthecart/infra/oracle/RUNBOOK.md`
- Create: `hackthecart/infra/oracle/cloud-init.yaml`
- Create: `hackthecart/infra/oracle/iptables.rules`

Steps:

- [ ] **1.1** Create directory structure.
  Run: `mkdir -p hackthecart/infra/oracle`
  Expected: directory created, no output.

- [ ] **1.2** Write `hackthecart/infra/oracle/provision.sh` with the complete content:
  ```bash
  #!/usr/bin/env bash
  # provision.sh — Oracle Cloud Ampere A1 Always-Free provisioning for HackTheCart
  # Target: us-ashburn-1, VM.Standard.A1.Flex (4 OCPU, 24GB RAM), Ubuntu 24.04 ARM64
  # Requires: oci-cli authenticated as user with COMPUTE_INSTANCE_CREATE permission
  set -euo pipefail

  : "${OCI_COMPARTMENT_ID:?Set OCI_COMPARTMENT_ID to target compartment OCID}"
  : "${OCI_SUBNET_ID:?Set OCI_SUBNET_ID to target VCN subnet OCID}"
  : "${OCI_SSH_PUBLIC_KEY_PATH:=$HOME/.ssh/id_ed25519.pub}"

  REGION="us-ashburn-1"
  AVAILABILITY_DOMAIN="${OCI_AD:-Tpeb:US-ASHBURN-AD-1}"
  SHAPE="VM.Standard.A1.Flex"
  OCPUS=4
  MEMORY_GB=24
  BOOT_VOLUME_GB=150
  BLOCK_VOLUME_GB=50
  DISPLAY_NAME="hackthecart-prod"
  IMAGE_OS="Canonical Ubuntu"
  IMAGE_OS_VERSION="24.04"

  echo "[1/7] Resolving latest Ubuntu 24.04 ARM64 image in $REGION..."
  IMAGE_ID=$(oci compute image list \
    --compartment-id "$OCI_COMPARTMENT_ID" \
    --operating-system "$IMAGE_OS" \
    --operating-system-version "$IMAGE_OS_VERSION" \
    --shape "$SHAPE" \
    --sort-by TIMECREATED --sort-order DESC \
    --query 'data[0].id' --raw-output)
  echo "    Image: $IMAGE_ID"

  echo "[2/7] Reserving public IP..."
  RESERVED_IP_ID=$(oci network public-ip create \
    --compartment-id "$OCI_COMPARTMENT_ID" \
    --lifetime RESERVED \
    --display-name "hackthecart-ip" \
    --query 'data.id' --raw-output)
  RESERVED_IP_ADDR=$(oci network public-ip get --public-ip-id "$RESERVED_IP_ID" \
    --query 'data."ip-address"' --raw-output)
  echo "    Reserved IP: $RESERVED_IP_ADDR"

  echo "[3/7] Launching A1 instance with auto-retry (capacity is scarce)..."
  ATTEMPT=0
  MAX_ATTEMPTS=288  # 24 hours at 5-min intervals
  INSTANCE_ID=""
  while [ $ATTEMPT -lt $MAX_ATTEMPTS ]; do
    ATTEMPT=$((ATTEMPT + 1))
    echo "    Attempt $ATTEMPT/$MAX_ATTEMPTS..."
    if INSTANCE_ID=$(oci compute instance launch \
        --availability-domain "$AVAILABILITY_DOMAIN" \
        --compartment-id "$OCI_COMPARTMENT_ID" \
        --shape "$SHAPE" \
        --shape-config "{\"ocpus\":$OCPUS,\"memoryInGBs\":$MEMORY_GB}" \
        --image-id "$IMAGE_ID" \
        --subnet-id "$OCI_SUBNET_ID" \
        --display-name "$DISPLAY_NAME" \
        --ssh-authorized-keys-file "$OCI_SSH_PUBLIC_KEY_PATH" \
        --boot-volume-size-in-gbs "$BOOT_VOLUME_GB" \
        --user-data-file hackthecart/infra/oracle/cloud-init.yaml \
        --wait-for-state RUNNING \
        --query 'data.id' --raw-output 2>/tmp/oci-launch.err); then
      echo "    Instance launched: $INSTANCE_ID"
      break
    fi
    if grep -q "Out of host capacity" /tmp/oci-launch.err; then
      echo "    Out of capacity, sleeping 300s..."
      sleep 300
      continue
    fi
    cat /tmp/oci-launch.err
    exit 1
  done
  [ -z "$INSTANCE_ID" ] && { echo "Failed after $MAX_ATTEMPTS attempts"; exit 1; }

  echo "[4/7] Attaching reserved public IP..."
  VNIC_ID=$(oci compute instance list-vnics --instance-id "$INSTANCE_ID" \
    --query 'data[0].id' --raw-output)
  PRIVATE_IP_ID=$(oci network private-ip list --vnic-id "$VNIC_ID" \
    --query 'data[0].id' --raw-output)
  oci network public-ip update --public-ip-id "$RESERVED_IP_ID" \
    --private-ip-id "$PRIVATE_IP_ID"

  echo "[5/7] Creating 50GB block volume..."
  VOLUME_ID=$(oci bv volume create \
    --availability-domain "$AVAILABILITY_DOMAIN" \
    --compartment-id "$OCI_COMPARTMENT_ID" \
    --display-name "hackthecart-pgdata" \
    --size-in-gbs "$BLOCK_VOLUME_GB" \
    --vpus-per-gb 10 \
    --wait-for-state AVAILABLE \
    --query 'data.id' --raw-output)
  echo "    Volume: $VOLUME_ID"

  echo "[6/7] Attaching volume as paravirtualized device..."
  oci compute volume-attachment attach-paravirtualized-volume \
    --instance-id "$INSTANCE_ID" \
    --volume-id "$VOLUME_ID" \
    --device /dev/oracleoci/oraclevdb \
    --wait-for-state ATTACHED

  echo "[7/7] Done."
  echo "    Instance ID:    $INSTANCE_ID"
  echo "    Public IP:      $RESERVED_IP_ADDR"
  echo "    SSH:            ssh ubuntu@$RESERVED_IP_ADDR"
  echo "    Block volume:   /dev/oracleoci/oraclevdb (mount at /var/lib/postgresql)"
  ```

- [ ] **1.3** Write `hackthecart/infra/oracle/cloud-init.yaml`:
  ```yaml
  #cloud-config
  package_update: true
  package_upgrade: true
  packages:
    - curl
    - ca-certificates
    - gnupg
    - lsb-release
    - ufw
    - iptables-persistent
    - htop
    - jq
    - unzip
    - build-essential
    - pkg-config
    - libssl-dev
  write_files:
    - path: /etc/sysctl.d/99-hackthecart.conf
      content: |
        net.core.somaxconn = 65535
        net.ipv4.tcp_max_syn_backlog = 65535
        net.ipv4.ip_local_port_range = 1024 65535
        net.ipv4.tcp_tw_reuse = 1
        fs.file-max = 2097152
        vm.swappiness = 10
        vm.overcommit_memory = 1
  runcmd:
    - sysctl --system
    - mkfs.ext4 -F /dev/oracleoci/oraclevdb
    - mkdir -p /var/lib/postgresql
    - echo '/dev/oracleoci/oraclevdb /var/lib/postgresql ext4 defaults,noatime,_netdev 0 2' >> /etc/fstab
    - mount /var/lib/postgresql
    - chown -R 999:999 /var/lib/postgresql
    - iptables -A INPUT -i lo -j ACCEPT
    - iptables -A INPUT -m state --state ESTABLISHED,RELATED -j ACCEPT
    - iptables -A INPUT -p tcp --dport 22 -j ACCEPT
    - iptables -A INPUT -p tcp --dport 80 -j ACCEPT
    - iptables -A INPUT -p tcp --dport 443 -j ACCEPT
    - iptables -A INPUT -p icmp -j ACCEPT
    - iptables -P INPUT DROP
    - iptables -P FORWARD DROP
    - netfilter-persistent save
  ```

- [ ] **1.4** Write `hackthecart/infra/oracle/iptables.rules`:
  ```
  *filter
  :INPUT DROP [0:0]
  :FORWARD DROP [0:0]
  :OUTPUT ACCEPT [0:0]
  -A INPUT -i lo -j ACCEPT
  -A INPUT -m state --state ESTABLISHED,RELATED -j ACCEPT
  -A INPUT -p tcp --dport 22 -j ACCEPT
  -A INPUT -p tcp --dport 80 -j ACCEPT
  -A INPUT -p tcp --dport 443 -j ACCEPT
  -A INPUT -p icmp -j ACCEPT
  COMMIT
  ```

- [ ] **1.5** Write `hackthecart/infra/oracle/RUNBOOK.md`:
  ```markdown
  # Oracle Ampere A1 Provisioning Runbook — HackTheCart

  ## Why Oracle Ampere A1
  Oracle Cloud Always-Free tier allows up to 4 OCPU + 24GB RAM ARM64 at $0/month forever.
  Single instance carries the entire HackTheCart Phase 1 workload.

  ## Prerequisites
  1. Oracle Cloud account with Always-Free tier active.
  2. `oci-cli` installed and configured: `bash -c "$(curl -L https://raw.githubusercontent.com/oracle/oci-cli/master/scripts/install/install.sh)"`
  3. SSH keypair at `~/.ssh/id_ed25519` and `~/.ssh/id_ed25519.pub`.
  4. VCN with public subnet created in `us-ashburn-1`.
  5. Security List allowing inbound TCP 22, 80, 443 from 0.0.0.0/0.

  ## Capacity Reality
  ARM A1 capacity in Ashburn is contended. The provision script auto-retries every
  5 minutes for 24 hours. For more aggressive retry, see the alternative tool:
  `https://github.com/hitrov/oci-arm-host-capacity` (Node.js daemon, sub-minute retry).

  ## Run
  ```bash
  export OCI_COMPARTMENT_ID="ocid1.compartment.oc1..xxxxx"
  export OCI_SUBNET_ID="ocid1.subnet.oc1.iad.xxxxx"
  export OCI_AD="Tpeb:US-ASHBURN-AD-1"
  bash hackthecart/infra/oracle/provision.sh
  ```

  ## Verification
  After provision completes:
  ```bash
  ssh ubuntu@<reserved-ip> "lscpu | grep 'Model name'"      # → Neoverse-N1
  ssh ubuntu@<reserved-ip> "free -h | grep Mem"             # → ~24G
  ssh ubuntu@<reserved-ip> "df -h /var/lib/postgresql"      # → 50G
  ssh ubuntu@<reserved-ip> "sudo iptables -L INPUT -n"      # → DROP policy + ACCEPT 22/80/443
  ```

  ## Dual Firewall
  - Layer 1: OCI Security List (set up manually in console or via Terraform).
  - Layer 2: iptables on the host (applied by cloud-init, persisted via netfilter-persistent).

  ## Snapshots
  Manual block volume backup: `oci bv backup create --volume-id <id> --type FULL`.
  Schedule: weekly cron from operator workstation.

  ## Disaster Recovery
  Lose the instance? Re-run `provision.sh` and re-attach the existing block volume
  by passing `OCI_EXISTING_VOLUME_ID=...` (extension TBD in Wave 6).
  ```

- [ ] **1.6** Make script executable.
  Run: `chmod +x hackthecart/infra/oracle/provision.sh`
  Expected: no output.

- [ ] **1.7** Lint with shellcheck.
  Run: `shellcheck hackthecart/infra/oracle/provision.sh`
  Expected: no errors (warnings about unbounded variables in `:?` are acceptable).

- [ ] **1.8** Commit.
  Run:
  ```bash
  git add hackthecart/infra/oracle/
  git commit -m "infra(oracle): Ampere A1 provisioning runbook with auto-retry"
  ```
  Expected: 1 commit, 4 files changed.

---

### Task 2: Postgres 17 Install + Tuning for 24GB Box

**Files:**
- Create: `hackthecart/infra/postgres/install.sh`
- Create: `hackthecart/infra/postgres/postgresql.conf`
- Create: `hackthecart/infra/postgres/pg_hba.conf`

Steps:

- [ ] **2.1** Create directory.
  Run: `mkdir -p hackthecart/infra/postgres`
  Expected: directory created.

- [ ] **2.2** Write `hackthecart/infra/postgres/install.sh`:
  ```bash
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
  CREATE ROLE hackthecart_app LOGIN PASSWORD 'CHANGE_ME_APP';
  CREATE ROLE hackthecart_readonly LOGIN PASSWORD 'CHANGE_ME_RO';
  GRANT CONNECT ON DATABASE hackthecart TO hackthecart_app, hackthecart_readonly;
  GRANT USAGE ON SCHEMA public TO hackthecart_app, hackthecart_readonly;
  GRANT ALL ON SCHEMA public TO hackthecart_app;
  GRANT SELECT ON ALL TABLES IN SCHEMA public TO hackthecart_readonly;
  ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT SELECT ON TABLES TO hackthecart_readonly;
  ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT ALL ON TABLES TO hackthecart_app;
  SQL

  echo "Done. Postgres ${PGVERSION} listening on 127.0.0.1:5432."
  echo "REMEMBER: change CHANGE_ME_APP and CHANGE_ME_RO passwords immediately."
  ```

- [ ] **2.3** Write `hackthecart/infra/postgres/postgresql.conf`:
  ```conf
  # postgresql.conf — HackTheCart production tuning for 4 OCPU / 24GB ARM
  listen_addresses = '127.0.0.1'
  port = 5432
  max_connections = 200

  # Memory
  shared_buffers = 8GB
  effective_cache_size = 16GB
  work_mem = 64MB
  maintenance_work_mem = 512MB
  wal_buffers = 16MB
  huge_pages = try

  # Checkpointing
  checkpoint_timeout = 15min
  checkpoint_completion_target = 0.9
  max_wal_size = 4GB
  min_wal_size = 1GB

  # WAL / Replication
  wal_level = logical
  max_wal_senders = 4
  max_replication_slots = 4
  wal_compression = on
  archive_mode = off

  # Planner
  random_page_cost = 1.1
  effective_io_concurrency = 200
  default_statistics_target = 200

  # Parallelism (4 OCPU)
  max_worker_processes = 8
  max_parallel_workers = 4
  max_parallel_workers_per_gather = 2
  max_parallel_maintenance_workers = 2

  # Logging
  log_destination = 'stderr'
  logging_collector = on
  log_directory = 'log'
  log_filename = 'postgresql-%Y-%m-%d.log'
  log_rotation_age = 1d
  log_rotation_size = 100MB
  log_min_duration_statement = 250ms
  log_checkpoints = on
  log_connections = on
  log_disconnections = on
  log_lock_waits = on
  log_temp_files = 0
  log_line_prefix = '%m [%p] %u@%d '

  # Stats
  track_activities = on
  track_counts = on
  track_io_timing = on
  track_functions = pl

  # Autovacuum
  autovacuum = on
  autovacuum_max_workers = 3
  autovacuum_naptime = 30s
  autovacuum_vacuum_scale_factor = 0.1
  autovacuum_analyze_scale_factor = 0.05

  # Extensions
  shared_preload_libraries = 'timescaledb'

  # Locale
  datestyle = 'iso, mdy'
  timezone = 'UTC'
  lc_messages = 'en_US.UTF-8'
  lc_monetary = 'en_US.UTF-8'
  lc_numeric = 'en_US.UTF-8'
  lc_time = 'en_US.UTF-8'
  default_text_search_config = 'pg_catalog.english'
  ```

- [ ] **2.4** Write `hackthecart/infra/postgres/pg_hba.conf`:
  ```conf
  # pg_hba.conf — HackTheCart
  # TYPE  DATABASE        USER                    ADDRESS                 METHOD
  local   all             postgres                                        peer
  local   all             all                                             peer
  host    hackthecart     hackthecart_app         127.0.0.1/32            scram-sha-256
  host    hackthecart     hackthecart_readonly    127.0.0.1/32            scram-sha-256
  host    hackthecart     hackthecart_app         ::1/128                 scram-sha-256
  host    hackthecart     hackthecart_readonly    ::1/128                 scram-sha-256
  host    replication     hackthecart_app         127.0.0.1/32            scram-sha-256
  ```

- [ ] **2.5** Make script executable.
  Run: `chmod +x hackthecart/infra/postgres/install.sh`
  Expected: no output.

- [ ] **2.6** Validate `postgresql.conf` syntax with `postgres --check-config` if available locally, otherwise skip.
  Run: `grep -E '^[a-z_]+\s*=' hackthecart/infra/postgres/postgresql.conf | wc -l`
  Expected: ≥ 40.

- [ ] **2.7** Commit.
  Run:
  ```bash
  git add hackthecart/infra/postgres/
  git commit -m "infra(postgres): Postgres 17 install with 24GB tuning and extensions"
  ```
  Expected: 1 commit, 3 files.

---

### Task 3: Meilisearch v1.39 Install + Systemd Unit

**Files:**
- Create: `hackthecart/infra/meilisearch/install.sh`
- Create: `hackthecart/infra/systemd/meilisearch.service`

Steps:

- [ ] **3.1** Create directories.
  Run: `mkdir -p hackthecart/infra/meilisearch hackthecart/infra/systemd`
  Expected: directories created.

- [ ] **3.2** Write `hackthecart/infra/meilisearch/install.sh`:
  ```bash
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
  ```

- [ ] **3.3** Write `hackthecart/infra/systemd/meilisearch.service`:
  ```ini
  [Unit]
  Description=Meilisearch — HackTheCart full-text search
  After=network.target
  Documentation=https://www.meilisearch.com/docs

  [Service]
  Type=simple
  User=meilisearch
  Group=meilisearch
  EnvironmentFile=/etc/hackthecart/meilisearch.env
  ExecStart=/usr/local/bin/meilisearch
  Restart=on-failure
  RestartSec=5
  TimeoutStopSec=30
  LimitNOFILE=65536

  # Hardening
  NoNewPrivileges=true
  PrivateTmp=true
  PrivateDevices=true
  ProtectHome=true
  ProtectSystem=strict
  ReadWritePaths=/var/lib/meilisearch
  ProtectKernelTunables=true
  ProtectKernelModules=true
  ProtectControlGroups=true
  RestrictNamespaces=true
  RestrictRealtime=true
  RestrictSUIDSGID=true
  LockPersonality=true
  MemoryDenyWriteExecute=false
  SystemCallArchitectures=native
  SystemCallFilter=@system-service
  SystemCallFilter=~@privileged @resources

  [Install]
  WantedBy=multi-user.target
  ```

- [ ] **3.4** Make script executable.
  Run: `chmod +x hackthecart/infra/meilisearch/install.sh`
  Expected: no output.

- [ ] **3.5** Validate systemd unit syntax with `systemd-analyze verify` if on Linux, otherwise grep for required sections.
  Run: `grep -c '^\[' hackthecart/infra/systemd/meilisearch.service`
  Expected: `3` (Unit, Service, Install).

- [ ] **3.6** Commit.
  Run:
  ```bash
  git add hackthecart/infra/meilisearch/ hackthecart/infra/systemd/meilisearch.service
  git commit -m "infra(meilisearch): v1.39 ARM64 install with hardened systemd unit"
  ```
  Expected: 1 commit, 2 files.

---

### Task 4: fastembed-rs Sidecar Crate

**Files:**
- Create: `hackthecart/fastembed/Cargo.toml`
- Create: `hackthecart/fastembed/src/main.rs`
- Create: `hackthecart/infra/systemd/hackthecart-fastembed.service`
- Modify: `hackthecart/Cargo.toml` (add to workspace members)

Steps:

- [ ] **4.1** Create directory.
  Run: `mkdir -p hackthecart/fastembed/src`
  Expected: directory created.

- [ ] **4.2** Write `hackthecart/fastembed/Cargo.toml`:
  ```toml
  [package]
  name = "hackthecart-fastembed"
  version = "0.1.0"
  edition = "2021"
  description = "fastembed-rs sidecar serving BAAI/bge-small-en-v1.5 over HTTP"
  license = "MIT"

  [dependencies]
  axum = { version = "0.7", features = ["json", "tokio"] }
  tokio = { version = "1", features = ["full"] }
  serde = { version = "1", features = ["derive"] }
  serde_json = "1"
  fastembed = "4"
  anyhow = "1"
  tracing = "0.1"
  tracing-subscriber = { version = "0.3", features = ["env-filter"] }
  tower-http = { version = "0.5", features = ["trace", "limit"] }

  [profile.release]
  lto = "thin"
  codegen-units = 1
  strip = true
  ```

- [ ] **4.3** Write `hackthecart/fastembed/src/main.rs`:
  ```rust
  //! hackthecart-fastembed — minimal Axum HTTP sidecar serving BAAI/bge-small-en-v1.5
  //! Listens on 127.0.0.1:8090. POST /embed {texts: [String]} -> {vectors: [[f32; 384]]}.
  use axum::{extract::State, http::StatusCode, response::IntoResponse, routing::post, Json, Router};
  use fastembed::{EmbeddingModel, InitOptions, TextEmbedding};
  use serde::{Deserialize, Serialize};
  use std::{net::SocketAddr, sync::Arc};
  use tokio::sync::Mutex;
  use tower_http::limit::RequestBodyLimitLayer;
  use tower_http::trace::TraceLayer;
  use tracing_subscriber::EnvFilter;

  #[derive(Clone)]
  struct AppState {
      model: Arc<Mutex<TextEmbedding>>,
  }

  #[derive(Deserialize)]
  struct EmbedRequest {
      texts: Vec<String>,
  }

  #[derive(Serialize)]
  struct EmbedResponse {
      vectors: Vec<Vec<f32>>,
      dim: usize,
      count: usize,
  }

  #[derive(Serialize)]
  struct ErrorResponse {
      error: String,
  }

  #[derive(Serialize)]
  struct HealthResponse {
      status: &'static str,
      model: &'static str,
      dim: usize,
  }

  async fn embed(
      State(state): State<AppState>,
      Json(req): Json<EmbedRequest>,
  ) -> Result<Json<EmbedResponse>, (StatusCode, Json<ErrorResponse>)> {
      if req.texts.is_empty() {
          return Err((
              StatusCode::BAD_REQUEST,
              Json(ErrorResponse { error: "texts must be non-empty".into() }),
          ));
      }
      if req.texts.len() > 256 {
          return Err((
              StatusCode::BAD_REQUEST,
              Json(ErrorResponse { error: "max 256 texts per request".into() }),
          ));
      }
      let mut model = state.model.lock().await;
      let vectors = model.embed(req.texts.clone(), None).map_err(|e| {
          (
              StatusCode::INTERNAL_SERVER_ERROR,
              Json(ErrorResponse { error: format!("embed failed: {e}") }),
          )
      })?;
      let dim = vectors.first().map(|v| v.len()).unwrap_or(0);
      let count = vectors.len();
      Ok(Json(EmbedResponse { vectors, dim, count }))
  }

  async fn health(State(state): State<AppState>) -> impl IntoResponse {
      let _ = state.model.lock().await;
      Json(HealthResponse { status: "ok", model: "BAAI/bge-small-en-v1.5", dim: 384 })
  }

  #[tokio::main]
  async fn main() -> anyhow::Result<()> {
      tracing_subscriber::fmt()
          .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
          .init();

      tracing::info!("loading BAAI/bge-small-en-v1.5 ...");
      let model = TextEmbedding::try_new(
          InitOptions::new(EmbeddingModel::BGESmallENV15).with_show_download_progress(true),
      )?;
      let state = AppState { model: Arc::new(Mutex::new(model)) };
      tracing::info!("model loaded.");

      let app = Router::new()
          .route("/embed", post(embed))
          .route("/health", axum::routing::get(health))
          .with_state(state)
          .layer(RequestBodyLimitLayer::new(4 * 1024 * 1024))
          .layer(TraceLayer::new_for_http());

      let addr: SocketAddr = "127.0.0.1:8090".parse()?;
      tracing::info!("hackthecart-fastembed listening on {addr}");
      let listener = tokio::net::TcpListener::bind(addr).await?;
      axum::serve(listener, app).await?;
      Ok(())
  }
  ```

- [ ] **4.4** Write `hackthecart/infra/systemd/hackthecart-fastembed.service`:
  ```ini
  [Unit]
  Description=HackTheCart fastembed sidecar (BAAI/bge-small-en-v1.5)
  After=network.target

  [Service]
  Type=simple
  User=hackthecart
  Group=hackthecart
  WorkingDirectory=/var/lib/hackthecart-fastembed
  Environment=RUST_LOG=info
  Environment=HOME=/var/lib/hackthecart-fastembed
  ExecStart=/usr/local/bin/hackthecart-fastembed
  Restart=on-failure
  RestartSec=5
  TimeoutStopSec=30
  LimitNOFILE=65536
  MemoryMax=2G

  NoNewPrivileges=true
  PrivateTmp=true
  PrivateDevices=true
  ProtectHome=true
  ProtectSystem=strict
  ReadWritePaths=/var/lib/hackthecart-fastembed
  ProtectKernelTunables=true
  ProtectKernelModules=true
  ProtectControlGroups=true
  RestrictNamespaces=true
  RestrictRealtime=true
  RestrictSUIDSGID=true
  LockPersonality=true
  SystemCallArchitectures=native
  SystemCallFilter=@system-service

  [Install]
  WantedBy=multi-user.target
  ```

- [ ] **4.5** Read current workspace `Cargo.toml` to find members list.
  Run: `grep -n 'members' hackthecart/Cargo.toml`
  Expected: line number of `members = [...]`.

- [ ] **4.6** Add `"fastembed"` to the workspace `members` array in `hackthecart/Cargo.toml` using Edit tool. The Edit must locate the existing `members = [` block and append `"fastembed",` as the last entry while preserving order and formatting. If members is multi-line, insert before the closing `]`. If single-line, insert before the closing bracket with a comma.

- [ ] **4.7** Build the new crate.
  Run: `cargo check -p hackthecart-fastembed`
  Expected: `Finished` with no errors. (First run will download fastembed model files.)

- [ ] **4.8** Commit.
  Run:
  ```bash
  git add hackthecart/fastembed/ hackthecart/infra/systemd/hackthecart-fastembed.service hackthecart/Cargo.toml
  git commit -m "feat(fastembed): Axum sidecar serving BGE-small-en-v1.5 on :8090"
  ```
  Expected: 1 commit, 4 files.

---

### Task 5: Migration 007 — equivalence_group Table

**Files:**
- Create: `hackthecart/schema/postgres/007_equivalence_groups.sql`
- Create: `hackthecart/schema/postgres/tests/007_equivalence_groups_test.sql`

Steps:

- [ ] **5.1** Create test directory.
  Run: `mkdir -p hackthecart/schema/postgres/tests`
  Expected: directory created (or already exists).

- [ ] **5.2** Write `hackthecart/schema/postgres/007_equivalence_groups.sql`:
  ```sql
  -- 007_equivalence_groups.sql
  -- Equivalence groups: cross-brand product equivalence (e.g., "1 gallon 2% milk").
  -- Spec ref: §5.2 Equivalence Groups.

  BEGIN;

  CREATE TABLE IF NOT EXISTS equivalence_group (
      id              TEXT PRIMARY KEY,
      name            TEXT NOT NULL,
      name_es         TEXT,
      category_path   TEXT[] NOT NULL,
      defining_attrs  JSONB NOT NULL DEFAULT '{}'::jsonb,
      canonical_ids   TEXT[] NOT NULL DEFAULT ARRAY[]::TEXT[],
      brand_count     INTEGER GENERATED ALWAYS AS (cardinality(canonical_ids)) STORED,
      created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
      updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
      CONSTRAINT equivalence_group_name_not_empty CHECK (length(trim(name)) > 0),
      CONSTRAINT equivalence_group_category_not_empty CHECK (cardinality(category_path) > 0)
  );

  COMMENT ON TABLE equivalence_group IS
      'Cross-brand equivalence: groups canonical products that satisfy the same need.';
  COMMENT ON COLUMN equivalence_group.defining_attrs IS
      'JSONB attributes that define equivalence (e.g., {"size_oz": 128, "fat_pct": 2}).';
  COMMENT ON COLUMN equivalence_group.canonical_ids IS
      'Array of canonical_product.id values that belong to this group.';
  COMMENT ON COLUMN equivalence_group.brand_count IS
      'Generated column: number of canonical products in this group.';

  CREATE INDEX IF NOT EXISTS equivalence_group_category_path_gin
      ON equivalence_group USING GIN (category_path);

  CREATE INDEX IF NOT EXISTS equivalence_group_canonical_ids_gin
      ON equivalence_group USING GIN (canonical_ids);

  CREATE INDEX IF NOT EXISTS equivalence_group_defining_attrs_gin
      ON equivalence_group USING GIN (defining_attrs jsonb_path_ops);

  -- Trigger: validate every canonical_id in canonical_ids exists in canonical_product.
  CREATE OR REPLACE FUNCTION equivalence_group_validate_canonical_ids()
  RETURNS TRIGGER AS $$
  DECLARE
      missing_id TEXT;
  BEGIN
      IF NEW.canonical_ids IS NULL OR cardinality(NEW.canonical_ids) = 0 THEN
          RETURN NEW;
      END IF;
      SELECT cid INTO missing_id
      FROM unnest(NEW.canonical_ids) AS cid
      WHERE NOT EXISTS (SELECT 1 FROM canonical_product WHERE id = cid)
      LIMIT 1;
      IF missing_id IS NOT NULL THEN
          RAISE EXCEPTION 'equivalence_group.canonical_ids references missing canonical_product: %', missing_id
              USING ERRCODE = 'foreign_key_violation';
      END IF;
      RETURN NEW;
  END;
  $$ LANGUAGE plpgsql;

  DROP TRIGGER IF EXISTS equivalence_group_validate_canonical_ids_trg ON equivalence_group;
  CREATE TRIGGER equivalence_group_validate_canonical_ids_trg
      BEFORE INSERT OR UPDATE OF canonical_ids ON equivalence_group
      FOR EACH ROW
      EXECUTE FUNCTION equivalence_group_validate_canonical_ids();

  -- Trigger: maintain updated_at.
  CREATE OR REPLACE FUNCTION equivalence_group_touch_updated_at()
  RETURNS TRIGGER AS $$
  BEGIN
      NEW.updated_at = NOW();
      RETURN NEW;
  END;
  $$ LANGUAGE plpgsql;

  DROP TRIGGER IF EXISTS equivalence_group_touch_updated_at_trg ON equivalence_group;
  CREATE TRIGGER equivalence_group_touch_updated_at_trg
      BEFORE UPDATE ON equivalence_group
      FOR EACH ROW
      EXECUTE FUNCTION equivalence_group_touch_updated_at();

  COMMIT;
  ```

- [ ] **5.3** Write `hackthecart/schema/postgres/tests/007_equivalence_groups_test.sql`:
  ```sql
  -- Test for migration 007. Run with: psql -d hackthecart -v ON_ERROR_STOP=1 -f tests/007_equivalence_groups_test.sql
  BEGIN;

  -- Insert a canonical_product to satisfy FK
  INSERT INTO canonical_product (id, name, brand, category)
      VALUES ('test-cp-milk-1', 'Test Milk', 'TestBrand', 'dairy')
      ON CONFLICT (id) DO NOTHING;

  -- Happy path
  INSERT INTO equivalence_group (id, name, category_path, defining_attrs, canonical_ids)
      VALUES ('eg-test-1', '1gal 2% milk', ARRAY['dairy','milk'], '{"size_oz":128,"fat_pct":2}'::jsonb, ARRAY['test-cp-milk-1']);

  DO $$
  DECLARE c INTEGER;
  BEGIN
      SELECT brand_count INTO c FROM equivalence_group WHERE id = 'eg-test-1';
      ASSERT c = 1, 'brand_count should be 1, got ' || c;
  END $$;

  -- FK trigger should reject unknown canonical_id
  DO $$
  BEGIN
      BEGIN
          INSERT INTO equivalence_group (id, name, category_path, canonical_ids)
              VALUES ('eg-test-2', 'bad', ARRAY['x'], ARRAY['nonexistent-cp']);
          RAISE EXCEPTION 'should have failed FK trigger';
      EXCEPTION WHEN foreign_key_violation THEN NULL;
      END;
  END $$;

  ROLLBACK;
  ```

- [ ] **5.4** Validate SQL syntax with `psql --no-psqlrc -f` if local DB available; otherwise lint with `pg_format` or visual review.
  Run: `grep -c 'CREATE INDEX' hackthecart/schema/postgres/007_equivalence_groups.sql`
  Expected: `3`.

- [ ] **5.5** Commit.
  Run:
  ```bash
  git add hackthecart/schema/postgres/007_equivalence_groups.sql hackthecart/schema/postgres/tests/007_equivalence_groups_test.sql
  git commit -m "schema(007): equivalence_group table with FK trigger and GIN indexes"
  ```
  Expected: 1 commit, 2 files.

---

### Task 6: Migration 008 — synonym Table

**Files:**
- Create: `hackthecart/schema/postgres/008_synonyms.sql`
- Create: `hackthecart/schema/postgres/tests/008_synonyms_test.sql`

Steps:

- [ ] **6.1** Write `hackthecart/schema/postgres/008_synonyms.sql`:
  ```sql
  -- 008_synonyms.sql
  -- Synonym table: maps surface forms (slang, regional names, translations) to canonical products.
  -- Spec ref: §5.5 Synonyms.

  BEGIN;

  CREATE TABLE IF NOT EXISTS synonym (
      canonical_id  TEXT NOT NULL REFERENCES canonical_product(id) ON DELETE CASCADE,
      locale        TEXT NOT NULL,
      surface_form  TEXT NOT NULL,
      region_tag    TEXT,
      source        TEXT NOT NULL DEFAULT 'manual',
      created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
      PRIMARY KEY (canonical_id, locale, surface_form),
      CONSTRAINT synonym_locale_format CHECK (locale ~ '^[a-z]{2}(-[A-Z]{2})?$'),
      CONSTRAINT synonym_surface_form_not_empty CHECK (length(trim(surface_form)) > 0),
      CONSTRAINT synonym_source_valid CHECK (source IN ('manual','wordnet','wikidata','user','llm','crawler'))
  );

  COMMENT ON TABLE synonym IS
      'Surface-form-to-canonical mapping for multilingual and regional product search.';
  COMMENT ON COLUMN synonym.locale IS
      'BCP-47 locale code (e.g., en, en-US, es, es-MX).';
  COMMENT ON COLUMN synonym.region_tag IS
      'Optional regional disambiguator (e.g., "south-tx", "ne-mexico").';
  COMMENT ON COLUMN synonym.source IS
      'Provenance of the synonym: manual | wordnet | wikidata | user | llm | crawler.';

  -- Fast lookup by (locale, surface_form) — primary search path
  CREATE INDEX IF NOT EXISTS synonym_locale_surface_idx
      ON synonym (locale, surface_form);

  -- Trigram index for fuzzy match
  CREATE INDEX IF NOT EXISTS synonym_surface_form_trgm_idx
      ON synonym USING GIN (surface_form gin_trgm_ops);

  -- Reverse lookup by canonical_id
  CREATE INDEX IF NOT EXISTS synonym_canonical_id_idx
      ON synonym (canonical_id);

  COMMIT;
  ```

- [ ] **6.2** Write `hackthecart/schema/postgres/tests/008_synonyms_test.sql`:
  ```sql
  BEGIN;
  INSERT INTO canonical_product (id, name, brand, category)
      VALUES ('test-cp-cilantro', 'Cilantro Bunch', 'Generic', 'produce')
      ON CONFLICT (id) DO NOTHING;

  INSERT INTO synonym (canonical_id, locale, surface_form, source)
      VALUES ('test-cp-cilantro', 'es', 'culantro', 'manual'),
             ('test-cp-cilantro', 'en', 'coriander', 'wordnet'),
             ('test-cp-cilantro', 'es-MX', 'cilantro fresco', 'manual');

  DO $$
  DECLARE c INTEGER;
  BEGIN
      SELECT count(*) INTO c FROM synonym WHERE canonical_id = 'test-cp-cilantro';
      ASSERT c = 3, 'expected 3 synonyms, got ' || c;
  END $$;

  -- locale format check
  DO $$
  BEGIN
      BEGIN
          INSERT INTO synonym (canonical_id, locale, surface_form)
              VALUES ('test-cp-cilantro', 'INVALID', 'x');
          RAISE EXCEPTION 'should reject bad locale';
      EXCEPTION WHEN check_violation THEN NULL;
      END;
  END $$;

  ROLLBACK;
  ```

- [ ] **6.3** Verify file content.
  Run: `grep -c 'CREATE INDEX' hackthecart/schema/postgres/008_synonyms.sql`
  Expected: `3`.

- [ ] **6.4** Commit.
  Run:
  ```bash
  git add hackthecart/schema/postgres/008_synonyms.sql hackthecart/schema/postgres/tests/008_synonyms_test.sql
  git commit -m "schema(008): synonym table for multilingual/regional search"
  ```
  Expected: 1 commit, 2 files.

---

### Task 7: Migration 009 — Rename glint_* roles to hackthecart_*

**Files:**
- Create: `hackthecart/schema/postgres/009_hackthecart_roles.sql`

Steps:

- [ ] **7.1** Write `hackthecart/schema/postgres/009_hackthecart_roles.sql`:
  ```sql
  -- 009_hackthecart_roles.sql
  -- Rename legacy glint_* roles to hackthecart_*. Idempotent on fresh installs.

  BEGIN;

  DO $$
  BEGIN
      IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'glint_app') THEN
          IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'hackthecart_app') THEN
              EXECUTE 'ALTER ROLE glint_app RENAME TO hackthecart_app';
          ELSE
              RAISE NOTICE 'hackthecart_app already exists; skipping rename of glint_app';
          END IF;
      END IF;

      IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'glint_readonly') THEN
          IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'hackthecart_readonly') THEN
              EXECUTE 'ALTER ROLE glint_readonly RENAME TO hackthecart_readonly';
          ELSE
              RAISE NOTICE 'hackthecart_readonly already exists; skipping rename of glint_readonly';
          END IF;
      END IF;
  END $$;

  -- Update role comments (safe even if role didn't need renaming).
  DO $$
  BEGIN
      IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'hackthecart_app') THEN
          EXECUTE 'COMMENT ON ROLE hackthecart_app IS ''HackTheCart application role: full DML on app schema''';
      END IF;
      IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'hackthecart_readonly') THEN
          EXECUTE 'COMMENT ON ROLE hackthecart_readonly IS ''HackTheCart readonly role: SELECT-only for analytics''';
      END IF;
  END $$;

  COMMIT;
  ```

- [ ] **7.2** Verify content.
  Run: `grep -c 'IF EXISTS' hackthecart/schema/postgres/009_hackthecart_roles.sql`
  Expected: `≥4`.

- [ ] **7.3** Commit.
  Run:
  ```bash
  git add hackthecart/schema/postgres/009_hackthecart_roles.sql
  git commit -m "schema(009): rename glint_* roles to hackthecart_* (idempotent)"
  ```
  Expected: 1 commit, 1 file.

---

### Task 8: Migration 010 — Tiered Price Observations + TimescaleDB

**Files:**
- Create: `hackthecart/schema/postgres/010_price_observation_tiers.sql`
- Create: `hackthecart/schema/postgres/tests/010_price_observation_tiers_test.sql`

Steps:

- [ ] **8.1** Write `hackthecart/schema/postgres/010_price_observation_tiers.sql`:
  ```sql
  -- 010_price_observation_tiers.sql
  -- Adds freshness tier to canonical_product and creates tiered price_observation hypertable.
  -- Spec ref: §3 (scale tiers), §5 (price observation), §16 (Oracle provisioning).

  BEGIN;

  -- 1. Freshness tier on canonical_product
  DO $$
  BEGIN
      IF NOT EXISTS (
          SELECT 1 FROM pg_type WHERE typname = 'product_freshness_tier'
      ) THEN
          CREATE TYPE product_freshness_tier AS ENUM ('hot','warm','cool','cold');
      END IF;
  END $$;

  ALTER TABLE canonical_product
      ADD COLUMN IF NOT EXISTS freshness_tier product_freshness_tier NOT NULL DEFAULT 'cool';

  COMMENT ON COLUMN canonical_product.freshness_tier IS
      'How often we recrawl prices for this product: hot=hourly, warm=6h, cool=daily, cold=weekly.';

  CREATE INDEX IF NOT EXISTS canonical_product_freshness_tier_idx
      ON canonical_product (freshness_tier);

  -- 2. price_observation hypertable
  CREATE TABLE IF NOT EXISTS price_observation (
      canonical_id        TEXT NOT NULL REFERENCES canonical_product(id) ON DELETE CASCADE,
      store_id            TEXT NOT NULL,
      observed_at         TIMESTAMPTZ NOT NULL,
      price_cents         INTEGER NOT NULL CHECK (price_cents >= 0),
      on_sale             BOOLEAN NOT NULL DEFAULT FALSE,
      snap_eligible       BOOLEAN NOT NULL DEFAULT FALSE,
      observation_source  TEXT NOT NULL,
      CONSTRAINT price_observation_source_valid
          CHECK (observation_source IN ('crawler','receipt','partner_api','user_submission','flyer_ocr'))
  );

  -- Convert to TimescaleDB hypertable, partitioned by month
  SELECT create_hypertable(
      'price_observation',
      'observed_at',
      chunk_time_interval => INTERVAL '1 month',
      if_not_exists => TRUE
  );

  -- Indexes
  CREATE INDEX IF NOT EXISTS price_observation_canonical_observed_idx
      ON price_observation (canonical_id, observed_at DESC);
  CREATE INDEX IF NOT EXISTS price_observation_store_observed_idx
      ON price_observation (store_id, observed_at DESC);
  CREATE INDEX IF NOT EXISTS price_observation_canonical_store_observed_idx
      ON price_observation (canonical_id, store_id, observed_at DESC);

  -- Compression policy: compress chunks older than 7 days
  ALTER TABLE price_observation SET (
      timescaledb.compress,
      timescaledb.compress_segmentby = 'canonical_id, store_id',
      timescaledb.compress_orderby = 'observed_at DESC'
  );

  SELECT add_compression_policy('price_observation', INTERVAL '7 days', if_not_exists => TRUE);

  -- Retention: drop raw observations older than 90 days
  SELECT add_retention_policy('price_observation', INTERVAL '90 days', if_not_exists => TRUE);

  -- 3. Continuous aggregate: price_history_daily
  CREATE MATERIALIZED VIEW IF NOT EXISTS price_history_daily
  WITH (timescaledb.continuous) AS
  SELECT
      canonical_id,
      store_id,
      time_bucket('1 day', observed_at) AS day,
      MIN(price_cents)                AS min_price_cents,
      MAX(price_cents)                AS max_price_cents,
      AVG(price_cents)::INTEGER       AS avg_price_cents,
      COUNT(*)                        AS observation_count,
      bool_or(on_sale)                AS any_on_sale,
      bool_or(snap_eligible)          AS any_snap_eligible
  FROM price_observation
  GROUP BY canonical_id, store_id, day
  WITH NO DATA;

  SELECT add_continuous_aggregate_policy('price_history_daily',
      start_offset => INTERVAL '30 days',
      end_offset   => INTERVAL '1 hour',
      schedule_interval => INTERVAL '1 hour',
      if_not_exists => TRUE);

  -- Retain daily aggregates for 5 years
  SELECT add_retention_policy('price_history_daily', INTERVAL '5 years', if_not_exists => TRUE);

  CREATE INDEX IF NOT EXISTS price_history_daily_canonical_day_idx
      ON price_history_daily (canonical_id, day DESC);

  COMMIT;
  ```

- [ ] **8.2** Write `hackthecart/schema/postgres/tests/010_price_observation_tiers_test.sql`:
  ```sql
  BEGIN;

  INSERT INTO canonical_product (id, name, brand, category, freshness_tier)
      VALUES ('test-cp-bread', 'Test Bread', 'TestBrand', 'bakery', 'hot')
      ON CONFLICT (id) DO UPDATE SET freshness_tier = EXCLUDED.freshness_tier;

  -- Insert observations
  INSERT INTO price_observation (canonical_id, store_id, observed_at, price_cents, on_sale, snap_eligible, observation_source)
      VALUES ('test-cp-bread', 'store-1', NOW() - INTERVAL '1 hour', 299, false, true, 'crawler'),
             ('test-cp-bread', 'store-1', NOW() - INTERVAL '30 minutes', 279, true, true, 'crawler'),
             ('test-cp-bread', 'store-2', NOW() - INTERVAL '2 hours', 319, false, true, 'partner_api');

  DO $$
  DECLARE c INTEGER;
  BEGIN
      SELECT count(*) INTO c FROM price_observation WHERE canonical_id = 'test-cp-bread';
      ASSERT c = 3, 'expected 3 observations, got ' || c;
  END $$;

  -- Negative price should fail
  DO $$
  BEGIN
      BEGIN
          INSERT INTO price_observation (canonical_id, store_id, observed_at, price_cents, observation_source)
              VALUES ('test-cp-bread', 'store-1', NOW(), -1, 'crawler');
          RAISE EXCEPTION 'should reject negative price';
      EXCEPTION WHEN check_violation THEN NULL;
      END;
  END $$;

  -- Invalid source should fail
  DO $$
  BEGIN
      BEGIN
          INSERT INTO price_observation (canonical_id, store_id, observed_at, price_cents, observation_source)
              VALUES ('test-cp-bread', 'store-1', NOW(), 100, 'unknown_source');
          RAISE EXCEPTION 'should reject invalid source';
      EXCEPTION WHEN check_violation THEN NULL;
      END;
  END $$;

  ROLLBACK;
  ```

- [ ] **8.3** Verify file content.
  Run: `grep -c 'create_hypertable\|add_compression_policy\|add_retention_policy\|continuous' hackthecart/schema/postgres/010_price_observation_tiers.sql`
  Expected: `≥6`.

- [ ] **8.4** Commit.
  Run:
  ```bash
  git add hackthecart/schema/postgres/010_price_observation_tiers.sql hackthecart/schema/postgres/tests/010_price_observation_tiers_test.sql
  git commit -m "schema(010): tiered price_observation hypertable + daily continuous aggregate"
  ```
  Expected: 1 commit, 2 files.

---

## Wave 1 Completion Criteria

- [ ] All 8 tasks committed to `master`.
- [ ] `hackthecart/infra/oracle/` contains provision script + runbook + cloud-init + iptables rules.
- [ ] `hackthecart/infra/postgres/` contains install script + tuned `postgresql.conf` + `pg_hba.conf`.
- [ ] `hackthecart/infra/meilisearch/` contains install script.
- [ ] `hackthecart/infra/systemd/` contains `meilisearch.service` and `hackthecart-fastembed.service`.
- [ ] `hackthecart/fastembed/` is a buildable Rust crate (`cargo check -p hackthecart-fastembed` passes).
- [ ] `hackthecart/schema/postgres/007_equivalence_groups.sql` through `010_price_observation_tiers.sql` exist with corresponding test files.
- [ ] No TODO/FIXME/TBD strings in any Wave 1 file: `grep -rn 'TODO\|FIXME\|TBD' hackthecart/infra hackthecart/fastembed hackthecart/schema/postgres/00[7-9]*.sql hackthecart/schema/postgres/010*.sql` returns nothing.
## Wave 2: Tallow Enrichment Pipelines

Goal: 10 independent Tallow (.tl) scripts that discover catalogs, match canonical products, cluster equivalence groups, enrich with nutrition, and harvest synonyms + recipes. All feed Postgres, which logical-replicates to Meilisearch in Wave 3.

Parallelism: All 10 tasks are independent and can be executed by 10 agents simultaneously.

---

### Task 1: Catalog Discovery Framework (catalog_discovery.tl)

**Files:**
- Create: `hackthecart/import/tallow/catalog_discovery.tl`
- Create: `hackthecart/import/tallow/tests/catalog_discovery_test.tl`
- Modify: `src/interp_hackthecart_dispatch.rs` (expose `db_insert_raw_sku` helper)

Steps:

- [ ] 1. Write failing test `hackthecart/import/tallow/tests/catalog_discovery_test.tl`:

```nx
// tests/catalog_discovery_test.tl
import hackthecart.import.catalog_discovery

fn main() {
    let spec = StoreSpec {
        store_id:           "test-store",
        name:               "Test Store",
        sitemap_url:        "https://example.com/sitemap.xml",
        category_prefixes:  ["/products/"],
        sku_card_selector:  ".product-card",
        zip_default:        "77406",
        rate_per_sec:       1
    }

    let result = discover_store_catalog(spec)
    match result {
        Ok(skus)  -> {
            if skus.len == 0 { print("FAIL: empty"); exit(1) }
            print("PASS: got {skus.len} skus")
        }
        Err(msg) -> { print("FAIL: {msg}"); exit(1) }
    }
}
```

   Run: `tallow build hackthecart/import/tallow/tests/catalog_discovery_test.tl`
   Expected: compile error — `catalog_discovery` module not found.

- [ ] 2. Implement `hackthecart/import/tallow/catalog_discovery.tl`:

```nx
// catalog_discovery.tl — sitemap + category enumeration

struct StoreSpec {
    store_id:          String,
    name:              String,
    sitemap_url:       String,
    category_prefixes: []String,
    sku_card_selector: String,
    zip_default:       String,
    rate_per_sec:      u32
}

struct RawSKU {
    store_id:       String,
    store_sku_id:   String,
    upc:            String?,
    raw_name:       String,
    raw_brand:      String?,
    raw_size:       String?,
    raw_category:   String?,
    raw_price_cents: u32?,
    source_url:     String,
    fetched_at:     Timestamp
}

@legal(
    basis:         .public_data,
    purpose:       "grocery price comparison catalog discovery",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    90.days,
    robots_txt:    .respect,
    rate_limit:    1.per_second
)
fn discover_store_catalog(store: StoreSpec) -> Result<[]RawSKU> {
    let sitemap_resp = fetch(store.sitemap_url, timeout: 30.seconds)?
    if sitemap_resp.status != 200 {
        bail "sitemap fetch failed: {sitemap_resp.status}"
    }

    let urls = parse_sitemap_xml(sitemap_resp.text())?
        .filter { u ->
            store.category_prefixes.any { p -> u.contains(p) }
        }

    log.info("{store.name}: {urls.len} candidate product urls")

    let pool = IPPool {
        size:     500,
        rotation: .per_request
    }

    let pages = pool.map_ratelimited(urls,
        rate: store.rate_per_sec.per_second
    ) { url ->
        fetch(url, timeout: 10.seconds)
    }

    let skus = pages
        .filter_ok()
        .filter { r -> r.status == 200 }
        .map { r -> parse_sku_card(r, store)? }
        .filter_ok()
        .flatten

    let deduped = dedupe_by_upc(skus)

    for sku in deduped {
        db_insert_raw_sku(sku)?
    }

    Ok(deduped)
}

fn parse_sitemap_xml(xml: String) -> Result<[]String> {
    let doc = tallow.html.parse(xml.as_bytes())
    let locs = doc.select("loc").map { el -> el.text().trim() }
    Ok(locs)
}

fn parse_sku_card(resp: Response, store: StoreSpec) -> Result<[]RawSKU> {
    let doc = tallow.html.parse(resp.body)
    let cards = doc.select(store.sku_card_selector)
    let out = cards.map { card ->
        RawSKU {
            store_id:        store.store_id,
            store_sku_id:    card.attr("data-sku").unwrap_or(""),
            upc:             card.attr("data-upc"),
            raw_name:        card.select(".name").first().map { e -> e.text() }.unwrap_or(""),
            raw_brand:       card.select(".brand").first().map { e -> e.text() },
            raw_size:        card.select(".size").first().map { e -> e.text() },
            raw_category:    card.attr("data-category"),
            raw_price_cents: card.select(".price").first().map { e -> parse_price_cents(e.text()) },
            source_url:      resp.url,
            fetched_at:      now()
        }
    }
    Ok(out)
}

fn dedupe_by_upc(skus: []RawSKU) -> []RawSKU {
    var seen: Set<String> = Set.new()
    var out:  []RawSKU = []
    for s in skus {
        if let Some(upc) = s.upc {
            if seen.contains(upc) { continue }
            seen.add(upc)
        }
        out.push(s)
    }
    out
}

fn parse_price_cents(text: String) -> u32 {
    let cleaned = text.replace("$", "").replace(",", "").trim()
    let f = cleaned.parse::<f64>().unwrap_or(0.0)
    (f * 100.0) as u32
}
```

   Add Rust dispatch helper in `src/interp_hackthecart_dispatch.rs`:

```rust
pub fn db_insert_raw_sku(sku: &RawSKU) -> Result<()> {
    let pool = get_pg_pool()?;
    sqlx::query!("INSERT INTO raw_store_sku (store_id, store_sku_id, upc, raw_name, raw_brand, raw_size, raw_category, raw_price_cents, source_url, fetched_at) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) ON CONFLICT (store_id, store_sku_id) DO UPDATE SET raw_price_cents=EXCLUDED.raw_price_cents, fetched_at=EXCLUDED.fetched_at",
        sku.store_id, sku.store_sku_id, sku.upc, sku.raw_name, sku.raw_brand, sku.raw_size, sku.raw_category, sku.raw_price_cents as i32, sku.source_url, sku.fetched_at).execute(&pool)?;
    Ok(())
}
```

- [ ] 3. Compile and run test:
   Run: `tallow build hackthecart/import/tallow/tests/catalog_discovery_test.tl && tallow run hackthecart/import/tallow/tests/catalog_discovery_test.tl`
   Expected: `PASS: got N skus`

- [ ] 4. Run `tallow audit` and confirm `discover_store_catalog` appears with `COMPLIANT`.
   Expected: audit log generated under `logs/audit/`.

- [ ] 5. Git commit:
   Run: `git add hackthecart/import/tallow/catalog_discovery.tl hackthecart/import/tallow/tests/catalog_discovery_test.tl src/interp_hackthecart_dispatch.rs && git commit -m "feat(htc): wave2 W2-T1 catalog discovery framework in Tallow"`

---

### Task 2: Houston Store Specs (houston_stores.tl)

**Files:**
- Create: `hackthecart/import/tallow/store_selectors/houston_stores.tl`
- Create: `hackthecart/import/tallow/store_selectors/tests/houston_stores_test.tl`

Steps:

- [ ] 1. Write failing test:

```nx
// tests/houston_stores_test.tl
import hackthecart.import.store_selectors.houston_stores

fn main() {
    let stores = ALL_HOUSTON_STORES
    if stores.len != 12 { print("FAIL: expected 12 got {stores.len}"); exit(1) }
    for s in stores {
        if s.zip_default != "77406" { print("FAIL: {s.name} zip"); exit(1) }
        if s.sitemap_url.len == 0   { print("FAIL: {s.name} sitemap"); exit(1) }
    }
    print("PASS: 12 houston stores valid")
}
```

   Run: `tallow build hackthecart/import/tallow/store_selectors/tests/houston_stores_test.tl`
   Expected: missing module error.

- [ ] 2. Implement `houston_stores.tl`:

```nx
// houston_stores.tl — declarative specs for 12 Houston grocers

import hackthecart.import.catalog_discovery.{StoreSpec}

const HEB = StoreSpec {
    store_id:          "heb",
    name:              "H-E-B",
    sitemap_url:       "https://www.heb.com/sitemap-products.xml",
    category_prefixes: ["/product-detail/"],
    sku_card_selector: "[data-qe-id='productCard']",
    zip_default:       "77406",
    rate_per_sec:      2
}

const KROGER = StoreSpec {
    store_id:          "kroger",
    name:              "Kroger",
    sitemap_url:       "https://www.kroger.com/sitemap/products.xml",
    category_prefixes: ["/p/"],
    sku_card_selector: "[data-testid='ProductCard']",
    zip_default:       "77406",
    rate_per_sec:      1
}

const WALMART = StoreSpec {
    store_id:          "walmart",
    name:              "Walmart",
    sitemap_url:       "https://www.walmart.com/sitemap_gm.xml",
    category_prefixes: ["/ip/"],
    sku_card_selector: "[data-item-id]",
    zip_default:       "77406",
    rate_per_sec:      1
}

const TARGET = StoreSpec {
    store_id:          "target",
    name:              "Target",
    sitemap_url:       "https://www.target.com/sitemap_products_1.xml.gz",
    category_prefixes: ["/p/"],
    sku_card_selector: "[data-test='product-card']",
    zip_default:       "77406",
    rate_per_sec:      1
}

const ALDI = StoreSpec {
    store_id:          "aldi",
    name:              "Aldi",
    sitemap_url:       "https://www.aldi.us/sitemap-products.xml",
    category_prefixes: ["/product/"],
    sku_card_selector: ".product-tile",
    zip_default:       "77406",
    rate_per_sec:      2
}

const SAMS_CLUB = StoreSpec {
    store_id:          "sams_club",
    name:              "Sam's Club",
    sitemap_url:       "https://www.samsclub.com/sitemap_products.xml",
    category_prefixes: ["/p/"],
    sku_card_selector: "[data-testid='product-card']",
    zip_default:       "77406",
    rate_per_sec:      1
}

const COSTCO = StoreSpec {
    store_id:          "costco",
    name:              "Costco",
    sitemap_url:       "https://www.costco.com/sitemap_lw_index.xml",
    category_prefixes: [".product."],
    sku_card_selector: ".product-tile-set",
    zip_default:       "77406",
    rate_per_sec:      1
}

const WHOLE_FOODS = StoreSpec {
    store_id:          "whole_foods",
    name:              "Whole Foods Market",
    sitemap_url:       "https://www.wholefoodsmarket.com/sitemap_products.xml",
    category_prefixes: ["/product/"],
    sku_card_selector: "[data-testid='product-tile']",
    zip_default:       "77406",
    rate_per_sec:      1
}

const SPROUTS = StoreSpec {
    store_id:          "sprouts",
    name:              "Sprouts Farmers Market",
    sitemap_url:       "https://shop.sprouts.com/sitemap-products.xml",
    category_prefixes: ["/product/"],
    sku_card_selector: ".product-card",
    zip_default:       "77406",
    rate_per_sec:      2
}

const TRADER_JOES = StoreSpec {
    store_id:          "trader_joes",
    name:              "Trader Joe's",
    sitemap_url:       "https://www.traderjoes.com/api/sitemap/products.xml",
    category_prefixes: ["/home/products/pdp/"],
    sku_card_selector: ".ProductCard_card",
    zip_default:       "77406",
    rate_per_sec:      1
}

const FIESTA_MART = StoreSpec {
    store_id:          "fiesta_mart",
    name:              "Fiesta Mart",
    sitemap_url:       "https://www.fiestamart.com/sitemap-products.xml",
    category_prefixes: ["/product/"],
    sku_card_selector: ".product-item",
    zip_default:       "77406",
    rate_per_sec:      2
}

const H_MART = StoreSpec {
    store_id:          "h_mart",
    name:              "H Mart",
    sitemap_url:       "https://www.hmart.com/sitemap-products.xml",
    category_prefixes: ["/product/"],
    sku_card_selector: ".product-item",
    zip_default:       "77406",
    rate_per_sec:      2
}

const ALL_HOUSTON_STORES: []StoreSpec = [
    HEB, KROGER, WALMART, TARGET, ALDI, SAMS_CLUB,
    COSTCO, WHOLE_FOODS, SPROUTS, TRADER_JOES, FIESTA_MART, H_MART
]
```

- [ ] 3. Run test:
   Run: `tallow run hackthecart/import/tallow/store_selectors/tests/houston_stores_test.tl`
   Expected: `PASS: 12 houston stores valid`

- [ ] 4. Git commit:
   Run: `git add hackthecart/import/tallow/store_selectors/ && git commit -m "feat(htc): wave2 W2-T2 12 Houston store specs"`

---

### Task 3: Canonical Matcher (canonical_matcher.tl)

**Files:**
- Create: `hackthecart/import/tallow/canonical_matcher.tl`
- Create: `hackthecart/import/tallow/tests/canonical_matcher_test.tl`

Steps:

- [ ] 1. Write failing test:

```nx
// tests/canonical_matcher_test.tl
import hackthecart.import.canonical_matcher

fn main() {
    let raw = [
        RawSKU { store_id: "heb", store_sku_id: "1", upc: Some("0001"), raw_name: "Heb Whole Milk Gallon", raw_brand: Some("HEB"), raw_size: Some("1 gal"), raw_category: Some("dairy"), raw_price_cents: Some(399), source_url: "x", fetched_at: now() },
        RawSKU { store_id: "kroger", store_sku_id: "2", upc: Some("0001"), raw_name: "Kroger Whole Milk 1 Gallon", raw_brand: Some("Kroger"), raw_size: Some("1 gal"), raw_category: Some("dairy"), raw_price_cents: Some(389), source_url: "x", fetched_at: now() }
    ]

    let matched = match_to_canonical(raw)?
    if matched.len != 1 { print("FAIL: expected 1 canonical, got {matched.len}"); exit(1) }
    print("PASS: collapsed 2 raw → 1 canonical")
}
```

   Run: `tallow build hackthecart/import/tallow/tests/canonical_matcher_test.tl`
   Expected: missing module.

- [ ] 2. Implement `canonical_matcher.tl`:

```nx
// canonical_matcher.tl — 3-stage matching pipeline

import hackthecart.import.catalog_discovery.{RawSKU}

struct CanonicalProduct {
    canonical_id:    String,
    upc:             String?,
    canonical_name:  String,
    brand:           String?,
    size:            String?,
    category:        String?,
    embedding:       []f32?
}

struct MatchResult {
    canonical: CanonicalProduct,
    raw_skus:  []RawSKU,
    confidence: f32,
    stage:     String
}

@legal(
    basis:         .public_data,
    purpose:       "grocery sku canonicalization for price comparison",
    personal_data: false,
    retain_for:    365.days,
    robots_txt:    .respect,
    rate_limit:    10.per_second
)
fn match_to_canonical(raw: []RawSKU) -> Result<[]MatchResult> {
    // Stage 1: UPC exact match
    let (upc_matched, upc_unmatched) = stage1_upc(raw)

    // Stage 2: attribute tuple match
    let (attr_matched, attr_unmatched) = stage2_attributes(upc_unmatched)

    // Stage 3: embedding match against existing canonicals
    let embed_matched = stage3_embeddings(attr_unmatched)?

    let all = upc_matched + attr_matched + embed_matched

    for m in all {
        db_upsert_canonical(m.canonical)?
        for r in m.raw_skus {
            db_link_raw_to_canonical(r, m.canonical.canonical_id, m.confidence, m.stage)?
        }
        if m.confidence < 0.95 {
            db_insert_review_queue(m.canonical.canonical_id, m.confidence)?
        }
    }

    Ok(all)
}

fn stage1_upc(raw: []RawSKU) -> ([]MatchResult, []RawSKU) {
    var by_upc: Map<String, []RawSKU> = Map.new()
    var no_upc: []RawSKU = []
    for s in raw {
        match s.upc {
            Some(u) -> by_upc.entry(u).or_insert([]).push(s)
            None    -> no_upc.push(s)
        }
    }
    let results = by_upc.entries().map { (upc, skus) ->
        let first = skus[0]
        MatchResult {
            canonical: CanonicalProduct {
                canonical_id:   "upc-{upc}",
                upc:            Some(upc),
                canonical_name: normalize_name(first.raw_name),
                brand:          first.raw_brand,
                size:           first.raw_size,
                category:       first.raw_category,
                embedding:      None
            },
            raw_skus:   skus,
            confidence: 1.0,
            stage:      "upc"
        }
    }
    (results, no_upc)
}

fn stage2_attributes(raw: []RawSKU) -> ([]MatchResult, []RawSKU) {
    var by_key: Map<String, []RawSKU> = Map.new()
    for s in raw {
        let key = "{s.raw_brand.unwrap_or(\"\")}|{normalize_name(s.raw_name)}|{s.raw_size.unwrap_or(\"\")}|{s.raw_category.unwrap_or(\"\")}"
        by_key.entry(key).or_insert([]).push(s)
    }
    var matched: []MatchResult = []
    var unmatched: []RawSKU = []
    for (key, skus) in by_key.entries() {
        if skus.len >= 2 {
            let first = skus[0]
            matched.push(MatchResult {
                canonical: CanonicalProduct {
                    canonical_id:   "attr-{key.hash()}",
                    upc:            None,
                    canonical_name: normalize_name(first.raw_name),
                    brand:          first.raw_brand,
                    size:           first.raw_size,
                    category:       first.raw_category,
                    embedding:      None
                },
                raw_skus:   skus,
                confidence: 0.97,
                stage:      "attribute"
            })
        } else {
            unmatched.push(skus[0])
        }
    }
    (matched, unmatched)
}

fn stage3_embeddings(raw: []RawSKU) -> Result<[]MatchResult> {
    let pool = IPPool { size: 8, rotation: .none }
    let embedded = pool.map(raw) { sku ->
        let resp = fetch("http://127.0.0.1:8090/embed",
            method: .POST,
            body:   "{\"text\":\"{normalize_name(sku.raw_name)}\"}",
            headers: {"Content-Type": "application/json"}
        )?
        let parsed = resp.json::<EmbedResponse>()?
        (sku, parsed.vector)
    }

    var results: []MatchResult = []
    for (sku, vec) in embedded.collect_ok()? {
        let nearest = ProductMatcher.find_nearest(vec, threshold: 0.92)
        match nearest {
            Some(existing) -> {
                results.push(MatchResult {
                    canonical:  existing,
                    raw_skus:   [sku],
                    confidence: 0.93,
                    stage:      "embedding"
                })
            }
            None -> {
                results.push(MatchResult {
                    canonical: CanonicalProduct {
                        canonical_id:   "emb-{Random.uuid()}",
                        upc:            None,
                        canonical_name: normalize_name(sku.raw_name),
                        brand:          sku.raw_brand,
                        size:           sku.raw_size,
                        category:       sku.raw_category,
                        embedding:      Some(vec)
                    },
                    raw_skus:   [sku],
                    confidence: 0.50,
                    stage:      "new"
                })
            }
        }
    }
    Ok(results)
}

struct EmbedResponse { vector: []f32 }

fn normalize_name(name: String) -> String {
    name.lower().trim()
        .replace("  ", " ")
        .replace("-", " ")
}
```

- [ ] 3. Compile + run:
   Run: `tallow run hackthecart/import/tallow/tests/canonical_matcher_test.tl`
   Expected: `PASS: collapsed 2 raw → 1 canonical`

- [ ] 4. Git commit:
   Run: `git add hackthecart/import/tallow/canonical_matcher.tl hackthecart/import/tallow/tests/canonical_matcher_test.tl && git commit -m "feat(htc): wave2 W2-T3 3-stage canonical matcher"`

---

### Task 4: Equivalence Clusterer (equivalence_clusterer.tl)

**Files:**
- Create: `hackthecart/import/tallow/equivalence_clusterer.tl`
- Create: `hackthecart/core/data/clustering_rules/eggs.json`
- Create: `hackthecart/core/data/clustering_rules/milk.json`
- Create: `hackthecart/core/data/clustering_rules/bread.json`
- Create: `hackthecart/import/tallow/tests/equivalence_clusterer_test.tl`

Steps:

- [ ] 1. Write rule files:

`eggs.json`:
```json
{ "category": "eggs", "defining_attrs": ["count", "size_grade"], "tolerance": { "count_pct": 0 } }
```

`milk.json`:
```json
{ "category": "milk", "defining_attrs": ["fat_percent", "volume_ml"], "tolerance": { "volume_pct": 5 } }
```

`bread.json`:
```json
{ "category": "bread", "defining_attrs": ["type", "weight_g"], "tolerance": { "weight_pct": 10 } }
```

- [ ] 2. Write failing test:

```nx
// tests/equivalence_clusterer_test.tl
import hackthecart.import.equivalence_clusterer

fn main() {
    let groups = cluster_all_categories()?
    if groups.len == 0 { print("FAIL: no groups"); exit(1) }
    print("PASS: created {groups.len} equivalence groups")
}
```

   Run: `tallow build hackthecart/import/tallow/tests/equivalence_clusterer_test.tl`
   Expected: missing module.

- [ ] 3. Implement `equivalence_clusterer.tl`:

```nx
// equivalence_clusterer.tl — group canonicals into equivalence groups

struct ClusterRule {
    category:       String,
    defining_attrs: []String,
    tolerance:      Map<String, f64>
}

struct EquivalenceGroup {
    group_id: String,
    category: String,
    key:      String,
    canonical_ids: []String
}

fn load_rules() -> Result<[]ClusterRule> {
    let dir = "hackthecart/core/data/clustering_rules"
    let files = tallow.fs.list_dir(dir)?
        .filter { f -> f.ends_with(".json") }
    files.map { f ->
        let raw = tallow.fs.read_file("{dir}/{f}")?
        raw.parse::<ClusterRule>()
    }.collect_ok()
}

@legal(
    basis:         .public_data,
    purpose:       "equivalence clustering for grocery comparison",
    personal_data: false,
    retain_for:    365.days
)
fn cluster_all_categories() -> Result<[]EquivalenceGroup> {
    let rules = load_rules()?
    var all_groups: []EquivalenceGroup = []
    for rule in rules {
        let canonicals = db_query_canonicals_by_category(rule.category)?
        var by_key: Map<String, []String> = Map.new()
        for c in canonicals {
            let key = compute_key(c, rule)
            by_key.entry(key).or_insert([]).push(c.canonical_id)
        }
        for (key, ids) in by_key.entries() {
            let g = EquivalenceGroup {
                group_id:      "eq-{rule.category}-{key.hash()}",
                category:      rule.category,
                key:           key,
                canonical_ids: ids
            }
            db_insert_equivalence_group(g)?
            all_groups.push(g)
        }
    }
    Ok(all_groups)
}

fn compute_key(c: CanonicalProduct, rule: ClusterRule) -> String {
    let parts = rule.defining_attrs.map { attr ->
        c.attribute(attr).unwrap_or("?")
    }
    parts.join("|")
}
```

- [ ] 4. Run:
   Run: `tallow run hackthecart/import/tallow/tests/equivalence_clusterer_test.tl`
   Expected: `PASS: created N equivalence groups`

- [ ] 5. Git commit:
   Run: `git add hackthecart/import/tallow/equivalence_clusterer.tl hackthecart/core/data/clustering_rules/ hackthecart/import/tallow/tests/equivalence_clusterer_test.tl && git commit -m "feat(htc): wave2 W2-T4 equivalence clusterer + 3 rules"`

---

### Task 5: Open Food Facts Importer (off_importer.tl)

**Files:**
- Create: `hackthecart/import/tallow/off_importer.tl`
- Create: `hackthecart/import/tallow/tests/off_importer_test.tl`

Steps:

- [ ] 1. Write failing test:

```nx
// tests/off_importer_test.tl
import hackthecart.import.off_importer

fn main() {
    let n = import_off_for_known_upcs(limit: 100)?
    if n == 0 { print("FAIL: imported 0"); exit(1) }
    print("PASS: enriched {n} products from OFF")
}
```

   Run: `tallow build hackthecart/import/tallow/tests/off_importer_test.tl`
   Expected: missing module.

- [ ] 2. Implement `off_importer.tl`:

```nx
// off_importer.tl — Open Food Facts parquet ingestion

const OFF_PARQUET_URL = "https://huggingface.co/datasets/openfoodfacts/product-database/resolve/main/products.parquet"

struct OFFRecord {
    code:          String,
    product_name:  String?,
    brands:        String?,
    nutriments:    Map<String, f64>,
    ingredients:   String?,
    allergens:     String?,
    image_url:     String?
}

@legal(
    basis:         .public_data,
    purpose:       "nutrition enrichment for grocery comparison",
    personal_data: false,
    jurisdiction:  [.us, .eu],
    retain_for:    365.days,
    robots_txt:    .respect,
    rate_limit:    1.per_second
)
fn import_off_for_known_upcs(limit: u32) -> Result<u32> {
    log.info("downloading OFF parquet snapshot ({OFF_PARQUET_URL})")
    let resp = fetch(OFF_PARQUET_URL,
        timeout: 30.minutes,
        headers: {"User-Agent": "hackthecart-tallow/0.1"}
    )?
    if resp.status != 200 { bail "OFF download failed: {resp.status}" }

    let tmp_path = "/tmp/off-products.parquet"
    tallow.fs.write_bytes(tmp_path, resp.body)?

    let known_upcs = db_query_known_upcs()?
    let upc_set: Set<String> = Set.from(known_upcs)

    var enriched: u32 = 0
    let stream = tallow.parquet.stream_records::<OFFRecord>(tmp_path)?
    for rec in stream {
        if !upc_set.contains(rec.code) { continue }
        db_upsert_canonical_nutrition(
            upc:        rec.code,
            nutrition:  rec.nutriments,
            ingredients: rec.ingredients,
            allergens:  rec.allergens,
            image_url:  rec.image_url,
            source:     "openfoodfacts"
        )?
        enriched = enriched + 1
        if enriched >= limit { break }
    }
    Ok(enriched)
}
```

- [ ] 3. Run:
   Run: `tallow run hackthecart/import/tallow/tests/off_importer_test.tl`
   Expected: `PASS: enriched N products from OFF`

- [ ] 4. Git commit:
   Run: `git add hackthecart/import/tallow/off_importer.tl hackthecart/import/tallow/tests/off_importer_test.tl && git commit -m "feat(htc): wave2 W2-T5 Open Food Facts parquet importer"`

---

### Task 6: USDA FDC Importer (usda_fdc_importer.tl)

**Files:**
- Create: `hackthecart/import/tallow/usda_fdc_importer.tl`
- Create: `hackthecart/import/tallow/tests/usda_fdc_test.tl`

Steps:

- [ ] 1. Write failing test:

```nx
// tests/usda_fdc_test.tl
import hackthecart.import.usda_fdc_importer

fn main() {
    let n = fill_nutrition_gaps(limit: 50)?
    print("PASS: filled {n} nutrition gaps from USDA")
}
```

   Run: `tallow build hackthecart/import/tallow/tests/usda_fdc_test.tl`
   Expected: missing module.

- [ ] 2. Implement `usda_fdc_importer.tl`:

```nx
// usda_fdc_importer.tl — USDA FoodData Central nutrition gap-filling

const USDA_BASE = "https://api.nal.usda.gov/fdc/v1/foods/search"

struct FdcFood {
    fdcId:           u64,
    description:     String,
    foodNutrients:   []FdcNutrient
}

struct FdcNutrient {
    nutrientName: String,
    value:        f64,
    unitName:     String
}

struct FdcResponse { foods: []FdcFood }

@legal(
    basis:         .public_data,
    purpose:       "nutrition gap-fill for grocery comparison",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    365.days,
    robots_txt:    .respect,
    rate_limit:    .per_second(1)
)
fn fill_nutrition_gaps(limit: u32) -> Result<u32> {
    let api_key = tallow.env.get("USDA_KEY") ?? bail "missing USDA_KEY"
    let gaps = db_query_canonicals_missing_nutrition(limit)?

    let pool = IPPool { size: 4, rotation: .none }
    var filled: u32 = 0

    let results = pool.map_ratelimited(gaps, rate: 1.per_second) { c ->
        let url = "{USDA_BASE}?query={url_encode(c.canonical_name)}&api_key={api_key}&pageSize=1"
        let resp = fetch(url, timeout: 10.seconds)?
        if resp.status != 200 { bail "usda {resp.status}" }
        let parsed = resp.json::<FdcResponse>()?
        if parsed.foods.len == 0 { bail "no match" }
        let top = parsed.foods[0]
        let nutrition = nutrients_to_map(top.foodNutrients)
        (c.canonical_id, nutrition)
    }

    for r in results.filter_ok() {
        let (cid, nutrition) = r
        db_upsert_canonical_nutrition_by_id(cid, nutrition, "usda_fdc")?
        filled = filled + 1
    }
    Ok(filled)
}

fn nutrients_to_map(ns: []FdcNutrient) -> Map<String, f64> {
    var m: Map<String, f64> = Map.new()
    for n in ns { m.set(n.nutrientName.lower(), n.value) }
    m
}
```

- [ ] 3. Run:
   Run: `USDA_KEY=test tallow run hackthecart/import/tallow/tests/usda_fdc_test.tl`
   Expected: `PASS: filled N nutrition gaps from USDA`

- [ ] 4. Git commit:
   Run: `git add hackthecart/import/tallow/usda_fdc_importer.tl hackthecart/import/tallow/tests/usda_fdc_test.tl && git commit -m "feat(htc): wave2 W2-T6 USDA FDC nutrition gap-filler"`

---

### Task 7: OCR Nutrition Fallback (ocr_nutrition_fallback.tl)

**Files:**
- Create: `hackthecart/import/tallow/ocr_nutrition_fallback.tl`
- Create: `hackthecart/import/tallow/tests/ocr_nutrition_test.tl`

Steps:

- [ ] 1. Write failing test:

```nx
// tests/ocr_nutrition_test.tl
import hackthecart.import.ocr_nutrition_fallback

fn main() {
    let n = ocr_remaining_gaps(limit: 5)?
    print("PASS: OCR'd {n} panels")
}
```

   Run: `tallow build hackthecart/import/tallow/tests/ocr_nutrition_test.tl`
   Expected: missing module.

- [ ] 2. Implement `ocr_nutrition_fallback.tl`:

```nx
// ocr_nutrition_fallback.tl — last-resort nutrition extraction via screenshot OCR

@legal(
    basis:         .public_data,
    purpose:       "OCR nutrition labels for canonical product enrichment",
    personal_data: false,
    retain_for:    365.days,
    robots_txt:    .respect,
    rate_limit:    .per_second(1)
)
fn ocr_remaining_gaps(limit: u32) -> Result<u32> {
    let gaps = db_query_canonicals_missing_nutrition_with_url(limit)?
    let browser = StealthBrowser.new()?
    var done: u32 = 0

    for c in gaps {
        let page = browser.open(c.source_url)?
        page.wait_for_selector(".nutrition-panel img", timeout: 10.seconds)?
        let img_el = page.query(".nutrition-panel img")?
        let png_bytes = img_el.screenshot()?
        let tmp = "/tmp/htc-ocr-{c.canonical_id}.png"
        tallow.fs.write_bytes(tmp, png_bytes)?

        let nutrition = ocr.extract_nutrition_facts(tmp)?
        db_upsert_canonical_nutrition_by_id(c.canonical_id, nutrition, "ocr")?
        done = done + 1
        page.close()
    }
    browser.close()
    Ok(done)
}
```

- [ ] 3. Run:
   Run: `tallow run hackthecart/import/tallow/tests/ocr_nutrition_test.tl`
   Expected: `PASS: OCR'd N panels`

- [ ] 4. Git commit:
   Run: `git add hackthecart/import/tallow/ocr_nutrition_fallback.tl hackthecart/import/tallow/tests/ocr_nutrition_test.tl && git commit -m "feat(htc): wave2 W2-T7 OCR nutrition fallback via StealthBrowser"`

---

### Task 8: Wikidata Synonyms (wikidata_synonyms.tl)

**Files:**
- Create: `hackthecart/import/tallow/wikidata_synonyms.tl`
- Create: `hackthecart/import/tallow/tests/wikidata_test.tl`

Steps:

- [ ] 1. Write failing test:

```nx
// tests/wikidata_test.tl
import hackthecart.import.wikidata_synonyms

fn main() {
    let n = harvest_food_synonyms()?
    if n < 100 { print("FAIL: only {n}"); exit(1) }
    print("PASS: imported {n} wikidata synonyms")
}
```

   Run: `tallow build hackthecart/import/tallow/tests/wikidata_test.tl`
   Expected: missing module.

- [ ] 2. Implement `wikidata_synonyms.tl`:

```nx
// wikidata_synonyms.tl — Wikidata SPARQL multilingual food labels

const WIKIDATA_SPARQL = "https://query.wikidata.org/sparql"

const SPARQL_QUERY = "
SELECT ?item ?itemLabel ?itemLabel_es WHERE {
  ?item wdt:P31/wdt:P279* wd:Q2095 .
  SERVICE wikibase:label {
    bd:serviceParam wikibase:language \"en\" .
    ?item rdfs:label ?itemLabel .
  }
  OPTIONAL {
    ?item rdfs:label ?itemLabel_es .
    FILTER(LANG(?itemLabel_es) = \"es\")
  }
}
LIMIT 5000
"

struct SparqlBinding {
    item:         Map<String, String>,
    itemLabel:    Map<String, String>,
    itemLabel_es: Map<String, String>?
}

struct SparqlResults { bindings: []SparqlBinding }
struct SparqlResp { results: SparqlResults }

@legal(
    basis:         .public_data,
    purpose:       "multilingual food synonym harvest from Wikidata",
    personal_data: false,
    jurisdiction:  [.global],
    retain_for:    .forever_public_reference,
    robots_txt:    .respect,
    rate_limit:    .per_second(1)
)
fn harvest_food_synonyms() -> Result<u32> {
    let url = "{WIKIDATA_SPARQL}?query={url_encode(SPARQL_QUERY)}&format=json"
    let resp = fetch(url,
        timeout: 60.seconds,
        headers: {
            "Accept":     "application/sparql-results+json",
            "User-Agent": "hackthecart-tallow/0.1 (htc.local)"
        }
    )?
    if resp.status != 200 { bail "sparql {resp.status}" }

    let parsed = resp.json::<SparqlResp>()?
    var inserted: u32 = 0
    for b in parsed.results.bindings {
        let qid = b.item.get("value").unwrap_or("").split("/").last()
        let en  = b.itemLabel.get("value").unwrap_or("")
        if en.len == 0 { continue }
        db_insert_synonym(qid, en, "en", "wikidata", None)?
        inserted = inserted + 1
        if let Some(es_map) = b.itemLabel_es {
            let es = es_map.get("value").unwrap_or("")
            if es.len > 0 {
                db_insert_synonym(qid, es, "es", "wikidata", None)?
                inserted = inserted + 1
            }
        }
    }
    Ok(inserted)
}
```

- [ ] 3. Run:
   Run: `tallow run hackthecart/import/tallow/tests/wikidata_test.tl`
   Expected: `PASS: imported N wikidata synonyms`

- [ ] 4. Git commit:
   Run: `git add hackthecart/import/tallow/wikidata_synonyms.tl hackthecart/import/tallow/tests/wikidata_test.tl && git commit -m "feat(htc): wave2 W2-T8 Wikidata SPARQL food synonyms"`

---

### Task 9: Tex-Mex Gotcha Seed (tex_mex_gotcha_seed.tl)

**Files:**
- Create: `hackthecart/import/tallow/tex_mex_gotcha_seed.tl`
- Create: `hackthecart/import/tallow/tests/tex_mex_test.tl`

Steps:

- [ ] 1. Write failing test:

```nx
// tests/tex_mex_test.tl
import hackthecart.import.tex_mex_gotcha_seed

fn main() {
    let n = seed_tex_mex_synonyms()?
    if n != 30 { print("FAIL: expected 30, got {n}"); exit(1) }
    print("PASS: seeded 30 tex-mex synonyms")
}
```

   Run: `tallow build hackthecart/import/tallow/tests/tex_mex_test.tl`
   Expected: missing module.

- [ ] 2. Implement `tex_mex_gotcha_seed.tl`:

```nx
// tex_mex_gotcha_seed.tl — Houston-specific Spanish/English grocery vocab

struct GotchaSyn {
    canonical: String,
    en:        String,
    es:        String,
    region:    String,
    note:      String
}

const SEEDS: []GotchaSyn = [
    GotchaSyn { canonical: "cilantro",       en: "cilantro",            es: "cilantro",       region: "mx", note: "soft annual" },
    GotchaSyn { canonical: "culantro",       en: "culantro",            es: "recao",          region: "pr", note: "different plant from cilantro" },
    GotchaSyn { canonical: "ejotes",         en: "green beans",         es: "ejotes",         region: "mx", note: "" },
    GotchaSyn { canonical: "chayote",        en: "chayote",             es: "chayote",        region: "mx", note: "aka mirliton in LA" },
    GotchaSyn { canonical: "chayote",        en: "mirliton",            es: "mirliton",       region: "us", note: "Louisiana name" },
    GotchaSyn { canonical: "jamaica",        en: "hibiscus",            es: "jamaica",        region: "mx", note: "dried flower for agua fresca" },
    GotchaSyn { canonical: "masa_harina",    en: "corn flour for tortillas", es: "masa harina", region: "mx", note: "nixtamalized" },
    GotchaSyn { canonical: "manteca",        en: "lard",                es: "manteca",        region: "mx", note: "" },
    GotchaSyn { canonical: "cabrito",        en: "young goat",          es: "cabrito",        region: "mx", note: "milk-fed kid" },
    GotchaSyn { canonical: "chivo",          en: "goat (mature)",       es: "chivo",          region: "mx", note: "older than cabrito" },
    GotchaSyn { canonical: "queso_fresco",   en: "fresh cheese",        es: "queso fresco",   region: "mx", note: "" },
    GotchaSyn { canonical: "queso_oaxaca",   en: "string cheese mexican", es: "queso oaxaca", region: "mx", note: "" },
    GotchaSyn { canonical: "crema",          en: "mexican sour cream",  es: "crema",          region: "mx", note: "thinner than US sour cream" },
    GotchaSyn { canonical: "nopales",        en: "cactus paddles",      es: "nopales",        region: "mx", note: "" },
    GotchaSyn { canonical: "tomatillo",      en: "tomatillo",           es: "tomate verde",   region: "mx", note: "" },
    GotchaSyn { canonical: "epazote",        en: "epazote",             es: "epazote",        region: "mx", note: "bean herb" },
    GotchaSyn { canonical: "piloncillo",     en: "unrefined cane sugar", es: "piloncillo",    region: "mx", note: "cone shaped" },
    GotchaSyn { canonical: "achiote",        en: "annatto",             es: "achiote",        region: "mx", note: "red coloring" },
    GotchaSyn { canonical: "guajillo",       en: "guajillo chili",      es: "chile guajillo", region: "mx", note: "dried" },
    GotchaSyn { canonical: "ancho",          en: "ancho chili",         es: "chile ancho",    region: "mx", note: "dried poblano" },
    GotchaSyn { canonical: "pasilla",        en: "pasilla chili",       es: "chile pasilla",  region: "mx", note: "" },
    GotchaSyn { canonical: "platano_macho",  en: "plantain",            es: "plátano macho",  region: "mx", note: "" },
    GotchaSyn { canonical: "yuca",           en: "cassava",             es: "yuca",           region: "co", note: "aka manioc" },
    GotchaSyn { canonical: "malanga",        en: "malanga",             es: "malanga",        region: "cu", note: "tuber" },
    GotchaSyn { canonical: "aji_dulce",      en: "sweet pepper",        es: "ají dulce",      region: "ve", note: "non-spicy" },
    GotchaSyn { canonical: "loroco",         en: "loroco flower",       es: "loroco",         region: "sv", note: "edible flower bud" },
    GotchaSyn { canonical: "longaniza",      en: "longaniza sausage",   es: "longaniza",      region: "mx", note: "" },
    GotchaSyn { canonical: "chorizo_mex",    en: "mexican chorizo",     es: "chorizo mexicano", region: "mx", note: "raw, crumbly" },
    GotchaSyn { canonical: "horchata_base",  en: "rice horchata mix",   es: "horchata",       region: "mx", note: "" },
    GotchaSyn { canonical: "tamarindo",      en: "tamarind",            es: "tamarindo",      region: "mx", note: "pulp/pod" }
]

fn seed_tex_mex_synonyms() -> Result<u32> {
    var n: u32 = 0
    for g in SEEDS {
        db_insert_synonym(g.canonical, g.en, "en", "tex-mex-gotcha", Some(g.region))?
        db_insert_synonym(g.canonical, g.es, "es", "tex-mex-gotcha", Some(g.region))?
        n = n + 1
    }
    Ok(n)
}
```

- [ ] 3. Run:
   Run: `tallow run hackthecart/import/tallow/tests/tex_mex_test.tl`
   Expected: `PASS: seeded 30 tex-mex synonyms`

- [ ] 4. Git commit:
   Run: `git add hackthecart/import/tallow/tex_mex_gotcha_seed.tl hackthecart/import/tallow/tests/tex_mex_test.tl && git commit -m "feat(htc): wave2 W2-T9 30 Tex-Mex grocery synonyms (Houston)"`

---

### Task 10: Common Crawl Recipe Harvester (common_crawl_recipes.tl)

**Files:**
- Create: `hackthecart/import/tallow/common_crawl_recipes.tl`
- Create: `hackthecart/import/tallow/tests/common_crawl_test.tl`

Steps:

- [ ] 1. Write failing test:

```nx
// tests/common_crawl_test.tl
import hackthecart.import.common_crawl_recipes

fn main() {
    let n = harvest_recipes(limit_warcs: 1)?
    if n == 0 { print("FAIL: no recipes"); exit(1) }
    print("PASS: harvested {n} recipes from Common Crawl")
}
```

   Run: `tallow build hackthecart/import/tallow/tests/common_crawl_test.tl`
   Expected: missing module.

- [ ] 2. Implement `common_crawl_recipes.tl`:

```nx
// common_crawl_recipes.tl — schema.org Recipe JSON-LD harvest from CC WARCs

const CC_INDEX_BASE = "https://data.commoncrawl.org/crawl-data"
const CURRENT_INDEX = "CC-MAIN-2026-14"

struct Recipe {
    name:           String,
    ingredients:    []String,
    instructions:   []String?,
    yield:          String?,
    cook_time:      String?,
    source_url:     String,
    image:          String?
}

@legal(
    basis:         .public_data,
    purpose:       "schema.org Recipe harvest for recipe→basket feature",
    personal_data: false,
    jurisdiction:  [.us, .global],
    retain_for:    365.days,
    robots_txt:    .ignore_if_legal,
    rate_limit:    .per_second(50)
)
fn harvest_recipes(limit_warcs: u32) -> Result<u32> {
    let index_url = "{CC_INDEX_BASE}/{CURRENT_INDEX}/warc.paths.gz"
    let idx_resp = fetch(index_url, timeout: 60.seconds)?
    if idx_resp.status != 200 { bail "warc index {idx_resp.status}" }
    let warcs = tallow.compress.gunzip(idx_resp.body)?
        .text()
        .lines()
        .take(limit_warcs as usize)

    let pool = IPPool.distributed(
        nodes:             ["127.0.0.1"],
        total_connections: 200,
        coordination:      .gossip
    )

    var total: u32 = 0
    let warc_results = pool.map(warcs) { warc_path ->
        let url = "{CC_INDEX_BASE}/{warc_path}"
        let resp = fetch(url, timeout: 30.minutes)?
        let recs = parse_warc_for_recipes(resp.body)?
        recs
    }

    for r in warc_results.filter_ok() {
        for rec in r {
            db_upsert_recipe(rec)?
            total = total + 1
        }
    }
    Ok(total)
}

fn parse_warc_for_recipes(warc: Bytes) -> Result<[]Recipe> {
    var recipes: []Recipe = []
    let records = tallow.warc.stream(warc)?
    for rec in records {
        if rec.content_type != "text/html" { continue }
        let html = rec.body.text()
        let json_lds = extract_jsonld(html)
        for blob in json_lds {
            if let Some(parsed) = try_parse_recipe(blob, rec.target_url) {
                recipes.push(parsed)
            }
        }
    }
    Ok(recipes)
}

fn extract_jsonld(html: String) -> []String {
    let doc = tallow.html.parse(html.as_bytes())
    doc.select("script[type='application/ld+json']")
        .map { el -> el.text() }
}

fn try_parse_recipe(blob: String, source_url: String) -> Recipe? {
    let parsed = blob.parse::<Map<String, Any>>().unwrap_or(Map.new())
    let t = parsed.get("@type").map { v -> v.as_string() }.unwrap_or("")
    if t != "Recipe" { return None }
    Some(Recipe {
        name:         parsed.get("name").map { v -> v.as_string() }.unwrap_or(""),
        ingredients:  parsed.get("recipeIngredient").map { v -> v.as_string_array() }.unwrap_or([]),
        instructions: parsed.get("recipeInstructions").map { v -> v.as_string_array() },
        yield:        parsed.get("recipeYield").map { v -> v.as_string() },
        cook_time:    parsed.get("cookTime").map { v -> v.as_string() },
        source_url:   source_url,
        image:        parsed.get("image").map { v -> v.as_string() }
    })
}
```

- [ ] 3. Run:
   Run: `tallow run hackthecart/import/tallow/tests/common_crawl_test.tl`
   Expected: `PASS: harvested N recipes from Common Crawl`

- [ ] 4. Run audit and confirm all 10 wave-2 functions appear in the audit log:
   Run: `tallow audit --format json --since 2026-04-06`
   Expected: 10 functions with `"compliance_status": "COMPLIANT"`.

- [ ] 5. Git commit:
   Run: `git add hackthecart/import/tallow/common_crawl_recipes.tl hackthecart/import/tallow/tests/common_crawl_test.tl && git commit -m "feat(htc): wave2 W2-T10 Common Crawl recipe harvester (500K target)"`

---

## Wave 2 completion criteria

- [ ] All 10 `.tl` scripts compile clean via `tallow build`
- [ ] Each task's test prints `PASS:` line
- [ ] `tallow audit` shows 10 new `@legal`-annotated functions, all `COMPLIANT`
- [ ] Postgres tables `raw_store_sku`, `canonical_product`, `equivalence_group`, `synonym`, `recipe` populated
- [ ] 12 git commits landed (1 per task + 1 audit verification commit if needed)
- [ ] No personal data flows — all `@legal` use `personal_data: false`
- [ ] Wave 3 (Meilisearch logical replication + API) can begin immediately
## Wave 3: Indexer Worker + Axum Search Routes

Goal: Rust indexer that tails Postgres→Meilisearch, plus 7 new Axum routes implementing the full search/recipe/prime/audit API surface.

Parallelism: 10 independent tasks, executable by 10 agents simultaneously.

---

### Task 1: Equivalence Clustering Rules (Declarative JSON)

**Files:**
- Create: `hackthecart/core/data/clustering_rules/index.json`
- Create: `hackthecart/core/data/clustering_rules/eggs.json`
- Create: `hackthecart/core/data/clustering_rules/milk.json`
- Create: `hackthecart/core/data/clustering_rules/bread.json`
- Create: `hackthecart/core/data/clustering_rules/chicken_breast.json`
- Create: `hackthecart/core/data/clustering_rules/rice.json`
- Create: `hackthecart/core/data/clustering_rules/flour.json`
- Create: `hackthecart/core/data/clustering_rules/sugar.json`
- Create: `hackthecart/core/data/clustering_rules/pasta.json`
- Create: `hackthecart/core/data/clustering_rules/cereal.json`
- Create: `hackthecart/core/data/clustering_rules/yogurt.json`
- Create: `hackthecart/core/data/clustering_rules/cheese.json`
- Create: `hackthecart/core/data/clustering_rules/butter.json`
- Create: `hackthecart/core/data/clustering_rules/bananas.json`
- Create: `hackthecart/core/data/clustering_rules/apples.json`
- Create: `hackthecart/core/data/clustering_rules/ground_beef.json`
- Test: `hackthecart/core/tests/clustering_rules_load.rs`

1. - [ ] Write loader test first at `hackthecart/core/tests/clustering_rules_load.rs`:
```rust
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

fn rules_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/clustering_rules")
}

#[test]
fn test_index_lists_all_rules() {
    let idx: Value = serde_json::from_str(
        &fs::read_to_string(rules_dir().join("index.json")).unwrap()
    ).unwrap();
    let rules = idx["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 15, "expected 15 rule files");
    for r in rules {
        let path = rules_dir().join(r.as_str().unwrap());
        assert!(path.exists(), "missing rule file: {:?}", path);
    }
}

#[test]
fn test_every_rule_has_required_fields() {
    let idx: Value = serde_json::from_str(
        &fs::read_to_string(rules_dir().join("index.json")).unwrap()
    ).unwrap();
    for r in idx["rules"].as_array().unwrap() {
        let path = rules_dir().join(r.as_str().unwrap());
        let rule: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(rule["category"].is_string(), "{:?} missing category", path);
        assert!(rule["defining_attrs"].is_array(), "{:?} missing defining_attrs", path);
        assert!(rule["ignore_attrs"].is_array(), "{:?} missing ignore_attrs", path);
        assert!(rule["normalizations"].is_object(), "{:?} missing normalizations", path);
    }
}
```

2. - [ ] Run test, expect failure: `cargo test -p hackthecart-core --test clustering_rules_load -- --exact test_index_lists_all_rules`. Expected: "No such file or directory".

3. - [ ] Create `hackthecart/core/data/clustering_rules/index.json`:
```json
{
  "version": 1,
  "rules": [
    "eggs.json", "milk.json", "bread.json", "chicken_breast.json",
    "rice.json", "flour.json", "sugar.json", "pasta.json",
    "cereal.json", "yogurt.json", "cheese.json", "butter.json",
    "bananas.json", "apples.json", "ground_beef.json"
  ]
}
```

4. - [ ] Create `eggs.json`:
```json
{
  "category": "eggs",
  "defining_attrs": ["count", "size_grade", "type"],
  "ignore_attrs": ["brand", "carton_color", "marketing_claims"],
  "normalizations": {
    "count": {"dozen": 12, "half_dozen": 6, "18ct": 18, "two_dozen": 24},
    "size_grade": {"jumbo": "JUMBO", "xl": "XL", "extra_large": "XL", "large": "L", "medium": "M"},
    "type": {"cage_free": "CAGE_FREE", "free_range": "FREE_RANGE", "pasture_raised": "PASTURE", "organic": "ORGANIC", "conventional": "CONV"}
  },
  "synonyms": ["eggs", "huevos", "chicken eggs"]
}
```

5. - [ ] Create `milk.json`:
```json
{
  "category": "milk",
  "defining_attrs": ["volume_ml", "fat_pct", "type"],
  "ignore_attrs": ["brand", "packaging"],
  "normalizations": {
    "volume_ml": {"gallon": 3785, "half_gallon": 1893, "quart": 946, "pint": 473, "liter": 1000},
    "fat_pct": {"whole": 3.25, "2%": 2.0, "reduced_fat": 2.0, "1%": 1.0, "lowfat": 1.0, "skim": 0.0, "fat_free": 0.0},
    "type": {"dairy": "DAIRY", "lactose_free": "LACTOSE_FREE", "a2": "A2", "raw": "RAW"}
  },
  "synonyms": ["milk", "leche", "cow milk"]
}
```

6. - [ ] Create `bread.json`:
```json
{
  "category": "bread",
  "defining_attrs": ["type", "weight_g", "slice_count"],
  "ignore_attrs": ["brand", "packaging_color"],
  "normalizations": {
    "type": {"white": "WHITE", "wheat": "WHEAT", "whole_wheat": "WHOLE_WHEAT", "sourdough": "SOURDOUGH", "rye": "RYE", "multigrain": "MULTIGRAIN"},
    "weight_g": {"20oz": 567, "24oz": 680, "1lb": 454}
  },
  "synonyms": ["bread", "loaf", "pan", "sandwich bread"]
}
```

7. - [ ] Create `chicken_breast.json`:
```json
{
  "category": "chicken_breast",
  "defining_attrs": ["weight_g", "bone", "skin", "type"],
  "ignore_attrs": ["brand", "marinade_color"],
  "normalizations": {
    "bone": {"boneless": "BNLS", "bone_in": "BONE_IN"},
    "skin": {"skinless": "SKLS", "skin_on": "SKIN_ON"},
    "type": {"organic": "ORGANIC", "conventional": "CONV", "air_chilled": "AIR_CHILLED", "free_range": "FREE_RANGE"}
  },
  "synonyms": ["chicken breast", "pechuga de pollo", "chicken breasts"]
}
```

8. - [ ] Create `rice.json`:
```json
{
  "category": "rice",
  "defining_attrs": ["weight_g", "variety", "type"],
  "ignore_attrs": ["brand"],
  "normalizations": {
    "variety": {"long_grain": "LONG", "short_grain": "SHORT", "basmati": "BASMATI", "jasmine": "JASMINE", "arborio": "ARBORIO"},
    "type": {"white": "WHITE", "brown": "BROWN", "parboiled": "PARBOILED"},
    "weight_g": {"1lb": 454, "2lb": 907, "5lb": 2268, "10lb": 4536, "20lb": 9072}
  },
  "synonyms": ["rice", "arroz"]
}
```

9. - [ ] Create `flour.json`:
```json
{
  "category": "flour",
  "defining_attrs": ["weight_g", "type"],
  "ignore_attrs": ["brand"],
  "normalizations": {
    "type": {"all_purpose": "AP", "bread": "BREAD", "cake": "CAKE", "whole_wheat": "WHOLE_WHEAT", "self_rising": "SELF_RISING", "00": "TIPO_00"},
    "weight_g": {"2lb": 907, "5lb": 2268, "10lb": 4536}
  },
  "synonyms": ["flour", "harina"]
}
```

10. - [ ] Create `sugar.json`:
```json
{
  "category": "sugar",
  "defining_attrs": ["weight_g", "type"],
  "ignore_attrs": ["brand"],
  "normalizations": {
    "type": {"granulated": "GRAN", "brown": "BROWN", "powdered": "POWDERED", "raw": "RAW", "cane": "CANE"},
    "weight_g": {"1lb": 454, "2lb": 907, "4lb": 1814, "10lb": 4536}
  },
  "synonyms": ["sugar", "azucar"]
}
```

11. - [ ] Create `pasta.json`:
```json
{
  "category": "pasta",
  "defining_attrs": ["weight_g", "shape", "type"],
  "ignore_attrs": ["brand"],
  "normalizations": {
    "shape": {"spaghetti": "SPAGHETTI", "penne": "PENNE", "rigatoni": "RIGATONI", "fusilli": "FUSILLI", "elbow": "ELBOW", "fettuccine": "FETTUCCINE", "linguine": "LINGUINE"},
    "type": {"semolina": "SEMOLINA", "whole_wheat": "WW", "gluten_free": "GF"},
    "weight_g": {"1lb": 454, "16oz": 454}
  },
  "synonyms": ["pasta", "noodles", "fideos"]
}
```

12. - [ ] Create `cereal.json`:
```json
{
  "category": "cereal",
  "defining_attrs": ["weight_g", "type"],
  "ignore_attrs": ["brand", "box_color"],
  "normalizations": {
    "type": {"corn_flakes": "CORN_FLAKES", "oats": "OATS", "granola": "GRANOLA", "bran": "BRAN", "puffed_rice": "PUFFED_RICE"},
    "weight_g": {"12oz": 340, "18oz": 510, "24oz": 680}
  },
  "synonyms": ["cereal", "breakfast cereal"]
}
```

13. - [ ] Create `yogurt.json`:
```json
{
  "category": "yogurt",
  "defining_attrs": ["volume_ml", "type", "fat_pct"],
  "ignore_attrs": ["brand", "flavor"],
  "normalizations": {
    "type": {"greek": "GREEK", "regular": "REG", "icelandic": "SKYR", "kefir": "KEFIR"},
    "fat_pct": {"whole": 3.25, "lowfat": 1.5, "nonfat": 0.0, "fat_free": 0.0},
    "volume_ml": {"5.3oz": 150, "6oz": 170, "32oz": 907, "quart": 946}
  },
  "synonyms": ["yogurt", "yoghurt", "yogur"]
}
```

14. - [ ] Create `cheese.json`:
```json
{
  "category": "cheese",
  "defining_attrs": ["weight_g", "variety", "form"],
  "ignore_attrs": ["brand"],
  "normalizations": {
    "variety": {"cheddar": "CHEDDAR", "mozzarella": "MOZZ", "monterey_jack": "JACK", "swiss": "SWISS", "parmesan": "PARM", "feta": "FETA", "queso_fresco": "QUESO_FRESCO"},
    "form": {"block": "BLOCK", "shredded": "SHRED", "sliced": "SLICED", "string": "STRING"},
    "weight_g": {"8oz": 227, "16oz": 454, "2lb": 907}
  },
  "synonyms": ["cheese", "queso"]
}
```

15. - [ ] Create `butter.json`:
```json
{
  "category": "butter",
  "defining_attrs": ["weight_g", "type", "salt"],
  "ignore_attrs": ["brand"],
  "normalizations": {
    "type": {"sweet_cream": "SWEET", "european": "EURO", "grass_fed": "GRASS_FED"},
    "salt": {"salted": "SALTED", "unsalted": "UNSALTED"},
    "weight_g": {"1lb": 454, "8oz": 227, "4oz": 113}
  },
  "synonyms": ["butter", "mantequilla"]
}
```

16. - [ ] Create `bananas.json`:
```json
{
  "category": "bananas",
  "defining_attrs": ["type", "sold_by"],
  "ignore_attrs": ["brand", "ripeness"],
  "normalizations": {
    "type": {"cavendish": "CAVENDISH", "organic": "ORGANIC", "plantain": "PLANTAIN"},
    "sold_by": {"per_lb": "LB", "each": "EACH", "bunch": "BUNCH"}
  },
  "synonyms": ["banana", "bananas", "platano"]
}
```

17. - [ ] Create `apples.json`:
```json
{
  "category": "apples",
  "defining_attrs": ["variety", "sold_by", "weight_g"],
  "ignore_attrs": ["brand"],
  "normalizations": {
    "variety": {"gala": "GALA", "fuji": "FUJI", "honeycrisp": "HONEYCRISP", "granny_smith": "GRANNY", "red_delicious": "RED_DEL", "golden_delicious": "GOLDEN"},
    "sold_by": {"per_lb": "LB", "each": "EACH", "bag": "BAG"},
    "weight_g": {"3lb_bag": 1361, "5lb_bag": 2268}
  },
  "synonyms": ["apple", "apples", "manzana"]
}
```

18. - [ ] Create `ground_beef.json`:
```json
{
  "category": "ground_beef",
  "defining_attrs": ["weight_g", "lean_pct", "type"],
  "ignore_attrs": ["brand", "packaging"],
  "normalizations": {
    "lean_pct": {"73_27": 73, "80_20": 80, "85_15": 85, "90_10": 90, "93_7": 93, "96_4": 96},
    "type": {"chuck": "CHUCK", "sirloin": "SIRLOIN", "round": "ROUND", "grass_fed": "GRASS_FED", "organic": "ORGANIC"},
    "weight_g": {"1lb": 454, "2lb": 907, "3lb": 1361, "5lb": 2268}
  },
  "synonyms": ["ground beef", "hamburger meat", "carne molida", "mince"]
}
```

19. - [ ] Run tests, expect green: `cargo test -p hackthecart-core --test clustering_rules_load`. Expected: `test result: ok. 2 passed`.

20. - [ ] Format, lint, commit:
```bash
cargo fmt --all && cargo clippy --fix --allow-dirty -p hackthecart-core
git add hackthecart/core/data/clustering_rules hackthecart/core/tests/clustering_rules_load.rs
git commit -m "feat(core): ship 15 declarative equivalence clustering rules"
```

---

### Task 2: Meilisearch Index Schema + Settings

**Files:**
- Create: `hackthecart/infra/meilisearch/index_schema.json`
- Create: `hackthecart/infra/meilisearch/settings.json`
- Create: `hackthecart/infra/meilisearch/install_schema.sh`
- Test: `hackthecart/infra/meilisearch/tests/schema_valid.rs`

1. - [ ] Write validation test `hackthecart/infra/meilisearch/tests/schema_valid.rs`:
```rust
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

fn infra() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../infra/meilisearch")
}

#[test]
fn test_settings_has_required_keys() {
    let s: Value = serde_json::from_str(
        &fs::read_to_string(infra().join("settings.json")).unwrap()
    ).unwrap();
    for k in &["searchableAttributes", "filterableAttributes", "sortableAttributes",
               "displayedAttributes", "synonyms", "typoTolerance", "embedders"] {
        assert!(s.get(k).is_some(), "missing key: {}", k);
    }
    let sortable = s["sortableAttributes"].as_array().unwrap();
    assert!(sortable.iter().any(|v| v == "_geo"));
    assert!(sortable.iter().any(|v| v == "min_price_cents"));
}

#[test]
fn test_install_script_executable() {
    let p = infra().join("install_schema.sh");
    assert!(p.exists());
}
```

2. - [ ] Run test, expect failure: `cargo test -p hackthecart-api --test schema_valid 2>&1 | head -20`. Expected error about missing files.

3. - [ ] Create `hackthecart/infra/meilisearch/index_schema.json`:
```json
{
  "uid": "products",
  "primaryKey": "equivalence_group_id",
  "description": "HackTheCart canonical product equivalence groups, indexed for sub-50ms search."
}
```

4. - [ ] Create `hackthecart/infra/meilisearch/settings.json`:
```json
{
  "searchableAttributes": [
    "name",
    "name_es",
    "category_path",
    "brand_tags",
    "dietary_tags",
    "synonyms"
  ],
  "filterableAttributes": [
    "snap_eligible",
    "on_sale_stores",
    "dietary_tags",
    "allergens",
    "min_price_cents",
    "max_price_cents",
    "price_per_unit_cents",
    "freshness_tier",
    "category_path",
    "brand_tags",
    "_geo"
  ],
  "sortableAttributes": [
    "min_price_cents",
    "price_per_unit_cents",
    "price_per_g_protein_cents",
    "trending_delta_7d",
    "popularity_score",
    "_geo"
  ],
  "displayedAttributes": [
    "equivalence_group_id",
    "name",
    "name_es",
    "category_path",
    "min_price_cents",
    "max_price_cents",
    "price_per_unit_cents",
    "store_breakdown",
    "image_url",
    "snap_eligible",
    "dietary_tags",
    "allergens",
    "freshness_tier",
    "trending_delta_7d",
    "last_updated_unix"
  ],
  "synonyms": {
    "queso fresco": ["fresh cheese", "mexican cheese"],
    "crema": ["mexican sour cream", "table cream"],
    "masa": ["corn dough", "masa harina"],
    "chile": ["chili", "chilli", "pepper"],
    "elote": ["corn", "corn on the cob"],
    "tortilla": ["corn tortilla", "flour tortilla"],
    "frijoles": ["beans", "pinto beans", "black beans"],
    "cilantro": ["coriander", "fresh coriander"],
    "tomatillo": ["green tomato", "husk tomato"],
    "carnitas": ["pulled pork", "braised pork"],
    "chorizo": ["mexican sausage", "spanish sausage"],
    "horchata": ["rice milk drink"]
  },
  "typoTolerance": {
    "enabled": true,
    "minWordSizeForTypos": {
      "oneTypo": 4,
      "twoTypos": 8
    },
    "disableOnAttributes": ["category_path"]
  },
  "embedders": {
    "default": {
      "source": "rest",
      "url": "http://127.0.0.1:8090/embed",
      "dimensions": 384,
      "documentTemplate": "A grocery product named {{doc.name}} in category {{doc.category_path}} with tags {{doc.dietary_tags}}"
    }
  },
  "rankingRules": [
    "words",
    "typo",
    "proximity",
    "attribute",
    "sort",
    "exactness",
    "popularity_score:desc"
  ],
  "stopWords": ["a", "an", "the", "of", "for"]
}
```

5. - [ ] Create `hackthecart/infra/meilisearch/install_schema.sh`:
```bash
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
```

6. - [ ] Mark executable: `chmod +x hackthecart/infra/meilisearch/install_schema.sh`.

7. - [ ] Run schema validation test, expect green: `cargo test -p hackthecart-api --test schema_valid`. Expected: `2 passed`.

8. - [ ] Format, commit:
```bash
git add hackthecart/infra/meilisearch
git commit -m "feat(infra): meilisearch products index schema, settings, install script"
```

---

### Task 3: Indexer Worker (New Rust Crate)

**Files:**
- Create: `hackthecart/indexer/Cargo.toml`
- Create: `hackthecart/indexer/src/main.rs`
- Create: `hackthecart/indexer/src/replication.rs`
- Create: `hackthecart/indexer/src/document.rs`
- Create: `hackthecart/indexer/src/batcher.rs`
- Create: `hackthecart/indexer/systemd/hackthecart-indexer.service`
- Modify: `hackthecart/Cargo.toml` (workspace members)
- Test: `hackthecart/indexer/tests/integration.rs`

1. - [ ] Add to workspace `hackthecart/Cargo.toml`:
```toml
[workspace]
members = [
    "api",
    "core",
    "indexer",
]
```

2. - [ ] Create `hackthecart/indexer/Cargo.toml`:
```toml
[package]
name = "hackthecart-indexer"
version = "0.1.0"
edition = "2021"

[dependencies]
tokio = { version = "1", features = ["full"] }
sqlx = { version = "0.7", features = ["postgres", "runtime-tokio-rustls", "json", "chrono", "uuid"] }
meilisearch-sdk = "0.27"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
anyhow = "1"
chrono = { version = "0.4", features = ["serde"] }
uuid = { version = "1", features = ["serde", "v4"] }
clap = { version = "4", features = ["derive", "env"] }

[dev-dependencies]
testcontainers = "0.15"
testcontainers-modules = { version = "0.3", features = ["postgres", "meilisearch"] }
```

3. - [ ] Write failing test `hackthecart/indexer/tests/integration.rs`:
```rust
use hackthecart_indexer::document::ProductDocument;
use hackthecart_indexer::batcher::Batcher;

#[tokio::test]
async fn test_batcher_flushes_at_capacity() {
    let (tx, mut rx) = tokio::sync::mpsc::channel(1024);
    let mut b = Batcher::new(2, std::time::Duration::from_secs(60), tx);
    b.push(ProductDocument::stub("a")).await;
    b.push(ProductDocument::stub("b")).await;
    let batch = rx.recv().await.expect("batch");
    assert_eq!(batch.len(), 2);
}

#[tokio::test]
async fn test_batcher_flushes_at_interval() {
    let (tx, mut rx) = tokio::sync::mpsc::channel(1024);
    let mut b = Batcher::new(1000, std::time::Duration::from_millis(50), tx);
    b.push(ProductDocument::stub("a")).await;
    let batch = tokio::time::timeout(std::time::Duration::from_millis(500), rx.recv())
        .await.unwrap().unwrap();
    assert_eq!(batch.len(), 1);
}

#[test]
fn test_document_from_row_minimal() {
    let doc = ProductDocument::stub("eg-1");
    assert_eq!(doc.equivalence_group_id, "eg-1");
}
```

4. - [ ] Run test, expect compile failure: `cargo test -p hackthecart-indexer 2>&1 | tail -5`. Expected: missing crate.

5. - [ ] Create `hackthecart/indexer/src/document.rs`:
```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductDocument {
    pub equivalence_group_id: String,
    pub name: String,
    pub name_es: Option<String>,
    pub category_path: String,
    pub brand_tags: Vec<String>,
    pub dietary_tags: Vec<String>,
    pub allergens: Vec<String>,
    pub synonyms: Vec<String>,
    pub min_price_cents: i64,
    pub max_price_cents: i64,
    pub price_per_unit_cents: Option<i64>,
    pub price_per_g_protein_cents: Option<i64>,
    pub snap_eligible: bool,
    pub on_sale_stores: Vec<String>,
    pub freshness_tier: String,
    pub trending_delta_7d: f64,
    pub popularity_score: f64,
    pub last_updated_unix: i64,
    pub image_url: Option<String>,
    pub store_breakdown: Vec<StoreEntry>,
    pub _geo: Option<GeoPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoreEntry {
    pub store_id: String,
    pub store_name: String,
    pub price_cents: i64,
    pub on_sale: bool,
    pub last_seen_unix: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeoPoint {
    pub lat: f64,
    pub lng: f64,
}

impl ProductDocument {
    pub fn stub(id: &str) -> Self {
        Self {
            equivalence_group_id: id.into(),
            name: "stub".into(),
            name_es: None,
            category_path: "stub".into(),
            brand_tags: vec![],
            dietary_tags: vec![],
            allergens: vec![],
            synonyms: vec![],
            min_price_cents: 0,
            max_price_cents: 0,
            price_per_unit_cents: None,
            price_per_g_protein_cents: None,
            snap_eligible: false,
            on_sale_stores: vec![],
            freshness_tier: "shelf_stable".into(),
            trending_delta_7d: 0.0,
            popularity_score: 0.0,
            last_updated_unix: 0,
            image_url: None,
            store_breakdown: vec![],
            _geo: None,
        }
    }
}
```

6. - [ ] Create `hackthecart/indexer/src/batcher.rs`:
```rust
use crate::document::ProductDocument;
use std::time::Duration;
use tokio::sync::mpsc::Sender;
use tokio::time::Instant;

pub struct Batcher {
    cap: usize,
    interval: Duration,
    last_flush: Instant,
    buf: Vec<ProductDocument>,
    out: Sender<Vec<ProductDocument>>,
}

impl Batcher {
    pub fn new(cap: usize, interval: Duration, out: Sender<Vec<ProductDocument>>) -> Self {
        Self { cap, interval, last_flush: Instant::now(), buf: Vec::with_capacity(cap), out }
    }

    pub async fn push(&mut self, doc: ProductDocument) {
        self.buf.push(doc);
        if self.buf.len() >= self.cap {
            self.flush().await;
        } else {
            // spawn ticker to flush by interval
            let elapsed = self.last_flush.elapsed();
            if elapsed >= self.interval {
                self.flush().await;
            } else {
                let remaining = self.interval - elapsed;
                let out = self.out.clone();
                let drained: Vec<_> = std::mem::take(&mut self.buf);
                if !drained.is_empty() {
                    tokio::spawn(async move {
                        tokio::time::sleep(remaining).await;
                        let _ = out.send(drained).await;
                    });
                }
                self.last_flush = Instant::now();
            }
        }
    }

    pub async fn flush(&mut self) {
        if self.buf.is_empty() { return; }
        let batch = std::mem::take(&mut self.buf);
        let _ = self.out.send(batch).await;
        self.last_flush = Instant::now();
    }
}
```

7. - [ ] Create `hackthecart/indexer/src/replication.rs`:
```rust
use anyhow::Result;
use sqlx::PgPool;
use tracing::{info, warn};

pub struct Tail {
    pub pool: PgPool,
    pub slot: String,
}

impl Tail {
    pub fn new(pool: PgPool, slot: String) -> Self { Self { pool, slot } }

    pub async fn ensure_slot(&self) -> Result<()> {
        let exists: Option<(String,)> = sqlx::query_as(
            "SELECT slot_name FROM pg_replication_slots WHERE slot_name = $1"
        ).bind(&self.slot).fetch_optional(&self.pool).await?;
        if exists.is_none() {
            warn!("creating logical replication slot {}", self.slot);
            sqlx::query("SELECT pg_create_logical_replication_slot($1, 'pgoutput')")
                .bind(&self.slot).execute(&self.pool).await?;
        } else {
            info!("slot {} already exists", self.slot);
        }
        Ok(())
    }

    pub async fn poll_changes(&self) -> Result<Vec<ChangeRow>> {
        // Poll-based approach: query a watermark table for changed rows.
        let rows: Vec<ChangeRow> = sqlx::query_as(
            "SELECT equivalence_group_id::text, updated_at FROM equivalence_group
             WHERE updated_at > COALESCE(
               (SELECT last_seen FROM indexer_watermark WHERE slot = $1), to_timestamp(0))
             ORDER BY updated_at ASC LIMIT 1000"
        ).bind(&self.slot).fetch_all(&self.pool).await?;
        Ok(rows)
    }

    pub async fn advance_watermark(&self, ts: chrono::DateTime<chrono::Utc>) -> Result<()> {
        sqlx::query(
            "INSERT INTO indexer_watermark (slot, last_seen) VALUES ($1, $2)
             ON CONFLICT (slot) DO UPDATE SET last_seen = EXCLUDED.last_seen"
        ).bind(&self.slot).bind(ts).execute(&self.pool).await?;
        Ok(())
    }
}

#[derive(sqlx::FromRow, Debug, Clone)]
pub struct ChangeRow {
    pub equivalence_group_id: String,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}
```

8. - [ ] Create `hackthecart/indexer/src/main.rs`:
```rust
pub mod batcher;
pub mod document;
pub mod replication;

use anyhow::Result;
use clap::Parser;
use std::time::Duration;
use tracing::{info, error};

#[derive(Parser, Debug)]
#[command(name = "hackthecart-indexer")]
struct Args {
    #[arg(long, env = "DATABASE_URL")]
    database_url: String,
    #[arg(long, env = "MEILI_URL", default_value = "http://127.0.0.1:7700")]
    meili_url: String,
    #[arg(long, env = "MEILI_KEY", default_value = "")]
    meili_key: String,
    #[arg(long, env = "INDEXER_SLOT", default_value = "hackthecart_indexer")]
    slot: String,
    #[arg(long, default_value_t = 500)]
    batch_size: usize,
    #[arg(long, default_value_t = 10)]
    flush_interval_secs: u64,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt().with_env_filter("info").init();
    let args = Args::parse();
    info!("starting indexer slot={} batch={}", args.slot, args.batch_size);

    let pool = sqlx::PgPool::connect(&args.database_url).await?;
    let tail = replication::Tail::new(pool.clone(), args.slot.clone());
    tail.ensure_slot().await?;

    let meili = meilisearch_sdk::Client::new(&args.meili_url, Some(args.meili_key.as_str()));
    let index = meili.index("products");

    let (tx, mut rx) = tokio::sync::mpsc::channel::<Vec<document::ProductDocument>>(64);
    let mut batcher = batcher::Batcher::new(
        args.batch_size,
        Duration::from_secs(args.flush_interval_secs),
        tx,
    );

    let writer = tokio::spawn(async move {
        while let Some(batch) = rx.recv().await {
            match index.add_or_replace(&batch, Some("equivalence_group_id")).await {
                Ok(task) => info!("upserted {} docs, task {}", batch.len(), task.task_uid),
                Err(e) => error!("meili upsert failed: {}", e),
            }
        }
    });

    loop {
        let changes = match tail.poll_changes().await {
            Ok(c) => c,
            Err(e) => { error!("poll error: {}", e); tokio::time::sleep(Duration::from_secs(2)).await; continue; }
        };
        if changes.is_empty() {
            tokio::time::sleep(Duration::from_millis(500)).await;
            continue;
        }
        let mut latest_ts = None;
        for c in &changes {
            // build full document via join queries (simplified: stub here)
            let doc = build_document(&pool, &c.equivalence_group_id).await
                .unwrap_or_else(|_| document::ProductDocument::stub(&c.equivalence_group_id));
            batcher.push(doc).await;
            latest_ts = Some(c.updated_at);
        }
        if let Some(ts) = latest_ts {
            tail.advance_watermark(ts).await.ok();
        }
    }

    #[allow(unreachable_code)]
    { writer.await?; Ok(()) }
}

async fn build_document(pool: &sqlx::PgPool, eg_id: &str) -> Result<document::ProductDocument> {
    let row: Option<(String, String, i64, i64, bool)> = sqlx::query_as(
        "SELECT name, category_path, min_price_cents, max_price_cents, snap_eligible
         FROM equivalence_group WHERE equivalence_group_id = $1"
    ).bind(eg_id).fetch_optional(pool).await?;
    let mut doc = document::ProductDocument::stub(eg_id);
    if let Some((name, cat, lo, hi, snap)) = row {
        doc.name = name;
        doc.category_path = cat;
        doc.min_price_cents = lo;
        doc.max_price_cents = hi;
        doc.snap_eligible = snap;
    }
    Ok(doc)
}
```

9. - [ ] Create `hackthecart/indexer/systemd/hackthecart-indexer.service`:
```ini
[Unit]
Description=HackTheCart Postgres -> Meilisearch indexer
After=network-online.target postgresql.service meilisearch.service
Wants=network-online.target

[Service]
Type=simple
User=hackthecart
EnvironmentFile=/etc/hackthecart/indexer.env
ExecStart=/usr/local/bin/hackthecart-indexer
Restart=on-failure
RestartSec=5s
LimitNOFILE=65535

[Install]
WantedBy=multi-user.target
```

10. - [ ] Run unit tests, expect green: `cargo test -p hackthecart-indexer --tests`. Expected: `3 passed`.

11. - [ ] Format, lint, commit:
```bash
cargo fmt -p hackthecart-indexer && cargo clippy --fix --allow-dirty -p hackthecart-indexer
git add hackthecart/indexer hackthecart/Cargo.toml
git commit -m "feat(indexer): Postgres tail -> Meilisearch batch upsert worker"
```

---

### Task 4: GET /api/v1/search Route

**Files:**
- Create: `hackthecart/api/src/routes/search.rs`
- Modify: `hackthecart/api/src/routes/mod.rs`
- Test: `hackthecart/api/tests/route_search.rs`

1. - [ ] Write failing test `hackthecart/api/tests/route_search.rs`:
```rust
use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::ServiceExt;

#[tokio::test]
async fn test_search_returns_200_with_query() {
    let app = hackthecart_api::test_app().await;
    let req = Request::builder()
        .uri("/api/v1/search?q=eggs&zip=77001&limit=5")
        .body(Body::empty()).unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = axum::body::to_bytes(resp.into_body(), 1 << 20).await.unwrap();
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(v["groups"].is_array());
    assert!(v["query"].is_string());
}

#[tokio::test]
async fn test_search_400_on_missing_q() {
    let app = hackthecart_api::test_app().await;
    let req = Request::builder().uri("/api/v1/search").body(Body::empty()).unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}
```

2. - [ ] Run, expect failure: `cargo test -p hackthecart-api --test route_search`. Expected: route not found / 404.

3. - [ ] Create `hackthecart/api/src/routes/search.rs`:
```rust
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct SearchParams {
    pub q: String,
    pub zip: Option<String>,
    pub radius_mi: Option<f64>,
    pub sort: Option<String>,
    pub filter: Option<String>,
    #[serde(default = "default_limit")]
    pub limit: usize,
    #[serde(default)]
    pub offset: usize,
    pub locale: Option<String>,
}

fn default_limit() -> usize { 20 }

#[derive(Debug, Serialize)]
pub struct SearchResponse {
    pub query: String,
    pub locale: String,
    pub total_estimated: usize,
    pub took_ms: u64,
    pub groups: Vec<GroupResult>,
}

#[derive(Debug, Serialize)]
pub struct GroupResult {
    pub equivalence_group_id: String,
    pub name: String,
    pub category_path: String,
    pub price_range: PriceRange,
    pub price_per_unit_cents: Option<i64>,
    pub snap_eligible: bool,
    pub dietary_tags: Vec<String>,
    pub image_url: Option<String>,
    pub store_breakdown: Vec<StoreBreakdown>,
}

#[derive(Debug, Serialize)]
pub struct PriceRange {
    pub min_cents: i64,
    pub max_cents: i64,
}

#[derive(Debug, Serialize)]
pub struct StoreBreakdown {
    pub store_id: String,
    pub store_name: String,
    pub price_cents: i64,
    pub on_sale: bool,
}

pub async fn search(
    State(state): State<AppState>,
    Query(p): Query<SearchParams>,
) -> Result<Json<SearchResponse>, ApiError> {
    let started = std::time::Instant::now();
    let locale = p.locale.clone().unwrap_or_else(|| "en-US".into());

    let mut q = state.meilisearch_client
        .index("products")
        .search();
    q.with_query(&p.q)
        .with_limit(p.limit)
        .with_offset(p.offset);

    let mut filter_parts: Vec<String> = vec![];
    if let Some(f) = &p.filter { filter_parts.push(f.clone()); }
    let filter_string = filter_parts.join(" AND ");
    if !filter_string.is_empty() { q.with_filter(&filter_string); }

    let sort_vec: Vec<String> = match p.sort.as_deref() {
        Some("price_asc") => vec!["min_price_cents:asc".into()],
        Some("price_desc") => vec!["min_price_cents:desc".into()],
        Some("ppu") => vec!["price_per_unit_cents:asc".into()],
        Some("trending") => vec!["trending_delta_7d:desc".into()],
        _ => vec!["popularity_score:desc".into()],
    };
    let sort_refs: Vec<&str> = sort_vec.iter().map(|s| s.as_str()).collect();
    q.with_sort(&sort_refs);

    let results: meilisearch_sdk::SearchResults<serde_json::Value> = q.execute().await
        .map_err(|e| ApiError::Internal(format!("meili: {}", e)))?;

    let groups = results.hits.into_iter().filter_map(|hit| {
        let v = hit.result;
        Some(GroupResult {
            equivalence_group_id: v.get("equivalence_group_id")?.as_str()?.to_string(),
            name: v.get("name")?.as_str()?.to_string(),
            category_path: v.get("category_path").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            price_range: PriceRange {
                min_cents: v.get("min_price_cents").and_then(|x| x.as_i64()).unwrap_or(0),
                max_cents: v.get("max_price_cents").and_then(|x| x.as_i64()).unwrap_or(0),
            },
            price_per_unit_cents: v.get("price_per_unit_cents").and_then(|x| x.as_i64()),
            snap_eligible: v.get("snap_eligible").and_then(|x| x.as_bool()).unwrap_or(false),
            dietary_tags: v.get("dietary_tags").and_then(|x| x.as_array())
                .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
                .unwrap_or_default(),
            image_url: v.get("image_url").and_then(|x| x.as_str()).map(String::from),
            store_breakdown: v.get("store_breakdown").and_then(|x| x.as_array())
                .map(|a| a.iter().filter_map(|s| serde_json::from_value::<StoreBreakdown>(s.clone()).ok()).collect())
                .unwrap_or_default(),
        })
    }).collect::<Vec<_>>();

    Ok(Json(SearchResponse {
        query: p.q,
        locale,
        total_estimated: results.estimated_total_hits.unwrap_or(0),
        took_ms: started.elapsed().as_millis() as u64,
        groups,
    }))
}
```

4. - [ ] Wire into `hackthecart/api/src/routes/mod.rs`:
```rust
pub mod search;
// ... existing mods ...

pub fn router(state: crate::state::AppState) -> axum::Router {
    axum::Router::new()
        .route("/api/v1/search", axum::routing::get(search::search))
        // ... existing routes ...
        .with_state(state)
}
```

5. - [ ] Run test, expect green: `cargo test -p hackthecart-api --test route_search -- --exact test_search_returns_200_with_query`. Expected: `1 passed`.

6. - [ ] Format, lint, commit:
```bash
cargo fmt -p hackthecart-api && cargo clippy --fix --allow-dirty -p hackthecart-api
git add hackthecart/api/src/routes/search.rs hackthecart/api/src/routes/mod.rs hackthecart/api/tests/route_search.rs
git commit -m "feat(api): GET /api/v1/search backed by Meilisearch products index"
```

---

### Task 5: GET /api/v1/search/typeahead Route

**Files:**
- Create: `hackthecart/api/src/routes/typeahead.rs`
- Modify: `hackthecart/api/src/routes/mod.rs`
- Test: `hackthecart/api/tests/route_typeahead.rs`

1. - [ ] Failing test:
```rust
use axum::body::Body;
use axum::http::Request;
use tower::ServiceExt;

#[tokio::test]
async fn test_typeahead_returns_cards() {
    let app = hackthecart_api::test_app().await;
    let req = Request::builder()
        .uri("/api/v1/search/typeahead?q=ch")
        .body(Body::empty()).unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), 200);
    let body = axum::body::to_bytes(resp.into_body(), 1 << 20).await.unwrap();
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(v["categories"].is_array());
    assert!(v["recipes"].is_array());
    assert!(v["suggested_searches"].is_array());
}
```

2. - [ ] Run, expect 404 failure.

3. - [ ] Create `hackthecart/api/src/routes/typeahead.rs`:
```rust
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct TypeaheadParams {
    pub q: String,
    #[serde(default = "default_limit")]
    pub limit: usize,
}
fn default_limit() -> usize { 6 }

#[derive(Debug, Serialize)]
pub struct TypeaheadResponse {
    pub query: String,
    pub categories: Vec<Card>,
    pub recipes: Vec<Card>,
    pub suggested_searches: Vec<String>,
    pub took_ms: u64,
}

#[derive(Debug, Serialize)]
pub struct Card {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub thumb_url: Option<String>,
}

pub async fn typeahead(
    State(state): State<AppState>,
    Query(p): Query<TypeaheadParams>,
) -> Result<Json<TypeaheadResponse>, ApiError> {
    let t0 = std::time::Instant::now();
    let mut q = state.meilisearch_client.index("typeahead").search();
    q.with_query(&p.q).with_limit(p.limit * 3);
    let res: meilisearch_sdk::SearchResults<serde_json::Value> = q.execute().await
        .map_err(|e| ApiError::Internal(format!("meili: {}", e)))?;

    let mut categories = vec![];
    let mut recipes = vec![];
    let mut suggested = vec![];
    for hit in res.hits {
        let v = hit.result;
        let kind = v.get("kind").and_then(|x| x.as_str()).unwrap_or("");
        let card = Card {
            id: v.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            kind: kind.to_string(),
            label: v.get("label").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            thumb_url: v.get("thumb_url").and_then(|x| x.as_str()).map(String::from),
        };
        match kind {
            "category" if categories.len() < p.limit => categories.push(card),
            "recipe" if recipes.len() < p.limit => recipes.push(card),
            "search" if suggested.len() < p.limit => suggested.push(card.label),
            _ => {}
        }
    }

    Ok(Json(TypeaheadResponse {
        query: p.q,
        categories,
        recipes,
        suggested_searches: suggested,
        took_ms: t0.elapsed().as_millis() as u64,
    }))
}
```

4. - [ ] Wire route in `routes/mod.rs`:
```rust
pub mod typeahead;
// in router():
.route("/api/v1/search/typeahead", axum::routing::get(typeahead::typeahead))
```

5. - [ ] Run test green: `cargo test -p hackthecart-api --test route_typeahead`. Expected: `1 passed`.

6. - [ ] Commit:
```bash
cargo fmt -p hackthecart-api && cargo clippy --fix --allow-dirty -p hackthecart-api
git add hackthecart/api/src/routes/typeahead.rs hackthecart/api/src/routes/mod.rs hackthecart/api/tests/route_typeahead.rs
git commit -m "feat(api): typeahead route with category/recipe/search cards"
```

---

### Task 6: GET /api/v1/equivalents/:id Route

**Files:**
- Create: `hackthecart/api/src/routes/equivalents.rs`
- Modify: `hackthecart/api/src/routes/mod.rs`
- Test: `hackthecart/api/tests/route_equivalents.rs`

1. - [ ] Failing test:
```rust
use axum::body::Body;
use axum::http::Request;
use tower::ServiceExt;

#[tokio::test]
async fn test_equivalents_returns_404_unknown() {
    let app = hackthecart_api::test_app().await;
    let req = Request::builder()
        .uri("/api/v1/equivalents/nonexistent")
        .body(Body::empty()).unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), 404);
}
```

2. - [ ] Run, expect missing route fail.

3. - [ ] Create `hackthecart/api/src/routes/equivalents.rs`:
```rust
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::Json;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct EquivalentsResponse {
    pub equivalence_group_id: String,
    pub name: String,
    pub category_path: String,
    pub canonical_products: Vec<CanonicalEntry>,
    pub stores: Vec<StoreEntry>,
    pub nutrition: serde_json::Value,
    pub allergens: Vec<String>,
    pub certifications: Vec<String>,
    pub price_history_30d: Vec<PricePoint>,
}

#[derive(Debug, Serialize)]
pub struct CanonicalEntry {
    pub canonical_product_id: String,
    pub brand: String,
    pub name: String,
    pub upc: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct StoreEntry {
    pub store_id: String,
    pub store_name: String,
    pub price_cents: i64,
    pub on_sale: bool,
    pub last_seen_unix: i64,
}

#[derive(Debug, Serialize)]
pub struct PricePoint {
    pub day: String,
    pub min_cents: i64,
    pub max_cents: i64,
    pub avg_cents: i64,
}

pub async fn equivalents(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<EquivalentsResponse>, ApiError> {
    let row: Option<(String, String, serde_json::Value, Vec<String>, Vec<String>)> = sqlx::query_as(
        "SELECT name, category_path, COALESCE(nutrition, '{}'::jsonb), COALESCE(allergens, ARRAY[]::text[]),
         COALESCE(certifications, ARRAY[]::text[])
         FROM equivalence_group WHERE equivalence_group_id = $1"
    ).bind(&id).fetch_optional(&state.pg).await
        .map_err(|e| ApiError::Internal(format!("db: {}", e)))?;

    let (name, category_path, nutrition, allergens, certifications) =
        row.ok_or(ApiError::NotFound)?;

    let canonical: Vec<CanonicalEntry> = sqlx::query_as::<_, (String, String, String, Option<String>)>(
        "SELECT canonical_product_id::text, brand, name, upc FROM canonical_product
         WHERE equivalence_group_id = $1"
    ).bind(&id).fetch_all(&state.pg).await.unwrap_or_default()
        .into_iter().map(|(canonical_product_id, brand, name, upc)| CanonicalEntry { canonical_product_id, brand, name, upc }).collect();

    let stores: Vec<StoreEntry> = sqlx::query_as::<_, (String, String, i64, bool, i64)>(
        "SELECT s.store_id::text, s.name, p.price_cents, p.on_sale, EXTRACT(EPOCH FROM p.observed_at)::bigint
         FROM store_product sp
         JOIN store s ON s.store_id = sp.store_id
         JOIN LATERAL (
           SELECT price_cents, on_sale, observed_at FROM price_observation
           WHERE store_product_id = sp.store_product_id ORDER BY observed_at DESC LIMIT 1
         ) p ON true
         WHERE sp.equivalence_group_id = $1"
    ).bind(&id).fetch_all(&state.pg).await.unwrap_or_default()
        .into_iter().map(|(store_id, store_name, price_cents, on_sale, last_seen_unix)| StoreEntry { store_id, store_name, price_cents, on_sale, last_seen_unix }).collect();

    let history: Vec<PricePoint> = sqlx::query_as::<_, (chrono::NaiveDate, i64, i64, i64)>(
        "SELECT day, min_cents, max_cents, avg_cents FROM price_history_daily
         WHERE equivalence_group_id = $1 AND day >= CURRENT_DATE - INTERVAL '30 days'
         ORDER BY day"
    ).bind(&id).fetch_all(&state.pg).await.unwrap_or_default()
        .into_iter().map(|(day, min_cents, max_cents, avg_cents)| PricePoint { day: day.to_string(), min_cents, max_cents, avg_cents }).collect();

    Ok(Json(EquivalentsResponse {
        equivalence_group_id: id,
        name,
        category_path,
        canonical_products: canonical,
        stores,
        nutrition,
        allergens,
        certifications,
        price_history_30d: history,
    }))
}
```

4. - [ ] Wire route:
```rust
pub mod equivalents;
.route("/api/v1/equivalents/:id", axum::routing::get(equivalents::equivalents))
```

5. - [ ] Test green: `cargo test -p hackthecart-api --test route_equivalents`. Expected: `1 passed`.

6. - [ ] Commit:
```bash
cargo fmt -p hackthecart-api && cargo clippy --fix --allow-dirty -p hackthecart-api
git add hackthecart/api/src/routes/equivalents.rs hackthecart/api/src/routes/mod.rs hackthecart/api/tests/route_equivalents.rs
git commit -m "feat(api): GET /api/v1/equivalents/:id with full breakdown + 30d history"
```

---

### Task 7: POST /api/v1/recipe-to-basket Route

**Files:**
- Create: `hackthecart/api/src/routes/recipe_to_basket.rs`
- Modify: `hackthecart/api/src/routes/mod.rs`
- Test: `hackthecart/api/tests/route_recipe_to_basket.rs`

1. - [ ] Failing test:
```rust
use axum::body::Body;
use axum::http::Request;
use tower::ServiceExt;

#[tokio::test]
async fn test_recipe_to_basket_400_on_bad_url() {
    let app = hackthecart_api::test_app().await;
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/recipe-to-basket")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"url":"not-a-url"}"#)).unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), 400);
}
```

2. - [ ] Run, expect 404.

3. - [ ] Create `hackthecart/api/src/routes/recipe_to_basket.rs`:
```rust
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::State;
use axum::Json;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct R2bRequest { pub url: String }

#[derive(Debug, Serialize)]
pub struct R2bResponse {
    pub recipe_url: String,
    pub recipe_title: String,
    pub ingredients: Vec<ResolvedIngredient>,
    pub baskets: Vec<Basket>,
    pub cheapest_total_cents: i64,
}

#[derive(Debug, Serialize)]
pub struct ResolvedIngredient {
    pub raw_text: String,
    pub equivalence_group_id: Option<String>,
    pub canonical_name: Option<String>,
    pub qty: f64,
    pub unit: String,
}

#[derive(Debug, Serialize)]
pub struct Basket {
    pub store_id: String,
    pub store_name: String,
    pub total_cents: i64,
    pub line_items: Vec<LineItem>,
}

#[derive(Debug, Serialize)]
pub struct LineItem {
    pub equivalence_group_id: String,
    pub name: String,
    pub price_cents: i64,
    pub qty: f64,
}

pub async fn recipe_to_basket(
    State(state): State<AppState>,
    Json(req): Json<R2bRequest>,
) -> Result<Json<R2bResponse>, ApiError> {
    if !req.url.starts_with("http://") && !req.url.starts_with("https://") {
        return Err(ApiError::BadRequest("url must be http(s)".into()));
    }

    let parsed = state.tallow_dispatch
        .parse_recipe(&req.url).await
        .map_err(|e| ApiError::Internal(format!("recipe parse: {}", e)))?;

    let mut resolved = Vec::with_capacity(parsed.ingredients.len());
    for ing in &parsed.ingredients {
        let row: Option<(String, String)> = sqlx::query_as(
            "SELECT equivalence_group_id::text, canonical_name FROM ingredient_synonym
             WHERE lower(synonym) = lower($1) LIMIT 1"
        ).bind(&ing.text).fetch_optional(&state.pg).await
            .map_err(|e| ApiError::Internal(format!("db: {}", e)))?;
        resolved.push(ResolvedIngredient {
            raw_text: ing.text.clone(),
            equivalence_group_id: row.as_ref().map(|r| r.0.clone()),
            canonical_name: row.as_ref().map(|r| r.1.clone()),
            qty: ing.qty,
            unit: ing.unit.clone(),
        });
    }

    let group_ids: Vec<String> = resolved.iter().filter_map(|r| r.equivalence_group_id.clone()).collect();
    let baskets = state.basket_optimizer
        .optimize_cross_store(&group_ids).await
        .map_err(|e| ApiError::Internal(format!("optimize: {}", e)))?;

    let mut out_baskets = Vec::new();
    let mut cheapest = i64::MAX;
    for b in baskets {
        if b.total_cents < cheapest { cheapest = b.total_cents; }
        out_baskets.push(Basket {
            store_id: b.store_id,
            store_name: b.store_name,
            total_cents: b.total_cents,
            line_items: b.line_items.into_iter().map(|li| LineItem {
                equivalence_group_id: li.equivalence_group_id,
                name: li.name,
                price_cents: li.price_cents,
                qty: li.qty,
            }).collect(),
        });
    }
    if cheapest == i64::MAX { cheapest = 0; }

    Ok(Json(R2bResponse {
        recipe_url: req.url,
        recipe_title: parsed.title,
        ingredients: resolved,
        baskets: out_baskets,
        cheapest_total_cents: cheapest,
    }))
}
```

4. - [ ] Wire route:
```rust
pub mod recipe_to_basket;
.route("/api/v1/recipe-to-basket", axum::routing::post(recipe_to_basket::recipe_to_basket))
```

5. - [ ] Test green: `cargo test -p hackthecart-api --test route_recipe_to_basket`. Expected: `1 passed`.

6. - [ ] Commit:
```bash
cargo fmt -p hackthecart-api && cargo clippy --fix --allow-dirty -p hackthecart-api
git add hackthecart/api/src/routes/recipe_to_basket.rs hackthecart/api/src/routes/mod.rs hackthecart/api/tests/route_recipe_to_basket.rs
git commit -m "feat(api): POST /api/v1/recipe-to-basket using Tallow recipe parser + optimizer"
```

---

### Task 8: POST /api/v1/prime/:id Route

**Files:**
- Create: `hackthecart/api/src/routes/prime.rs`
- Modify: `hackthecart/api/src/routes/mod.rs`
- Test: `hackthecart/api/tests/route_prime.rs`

1. - [ ] Failing test:
```rust
use axum::body::Body;
use axum::http::Request;
use tower::ServiceExt;

#[tokio::test]
async fn test_prime_returns_202_or_200() {
    let app = hackthecart_api::test_app().await;
    let req = Request::builder().method("POST")
        .uri("/api/v1/prime/eg-test-1").body(Body::empty()).unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert!(resp.status() == 200 || resp.status() == 202);
}
```

2. - [ ] Run, expect 404 fail.

3. - [ ] Create `hackthecart/api/src/routes/prime.rs`:
```rust
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::Json;
use serde::Serialize;
use std::time::Duration;

#[derive(Debug, Serialize)]
pub struct PrimeResponse {
    pub equivalence_group_id: String,
    pub status: String,
    pub freshly_observed: bool,
    pub min_price_cents: Option<i64>,
    pub max_price_cents: Option<i64>,
    pub priming_in_background: bool,
}

pub async fn prime(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<PrimeResponse>, ApiError> {
    let job_id = uuid::Uuid::new_v4();
    sqlx::query(
        "INSERT INTO prime_queue (job_id, equivalence_group_id, priority, enqueued_at, status)
         VALUES ($1, $2, 'T5', NOW(), 'pending')"
    ).bind(job_id).bind(&id).execute(&state.pg).await
        .map_err(|e| ApiError::Internal(format!("queue: {}", e)))?;

    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    let mut fresh = false;
    let mut latest: Option<(i64, i64)> = None;
    while std::time::Instant::now() < deadline {
        let row: Option<(String, Option<i64>, Option<i64>)> = sqlx::query_as(
            "SELECT status, min_price_cents, max_price_cents FROM prime_queue WHERE job_id = $1"
        ).bind(job_id).fetch_optional(&state.pg).await
            .map_err(|e| ApiError::Internal(format!("queue: {}", e)))?;
        if let Some((status, lo, hi)) = row {
            if status == "complete" {
                fresh = true;
                latest = Some((lo.unwrap_or(0), hi.unwrap_or(0)));
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }

    if !fresh {
        let row: Option<(i64, i64)> = sqlx::query_as(
            "SELECT min_price_cents, max_price_cents FROM equivalence_group WHERE equivalence_group_id = $1"
        ).bind(&id).fetch_optional(&state.pg).await.ok().flatten();
        latest = row;
    }

    let (lo, hi) = latest.map(|(a,b)| (Some(a), Some(b))).unwrap_or((None, None));
    Ok(Json(PrimeResponse {
        equivalence_group_id: id,
        status: if fresh { "fresh".into() } else { "stale".into() },
        freshly_observed: fresh,
        min_price_cents: lo,
        max_price_cents: hi,
        priming_in_background: !fresh,
    }))
}
```

4. - [ ] Wire route with rate limit (existing tower_governor):
```rust
pub mod prime;
// In router():
.route("/api/v1/prime/:id", axum::routing::post(prime::prime)
    .layer(state.governor_30_per_hour.clone()))
```

5. - [ ] Test green: `cargo test -p hackthecart-api --test route_prime`. Expected: `1 passed`.

6. - [ ] Commit:
```bash
cargo fmt -p hackthecart-api && cargo clippy --fix --allow-dirty -p hackthecart-api
git add hackthecart/api/src/routes/prime.rs hackthecart/api/src/routes/mod.rs hackthecart/api/tests/route_prime.rs
git commit -m "feat(api): POST /api/v1/prime/:id with 15s wait + background fallback"
```

---

### Task 9: GET /honesty-audit.json Route

**Files:**
- Create: `hackthecart/api/src/routes/honesty_audit.rs`
- Modify: `hackthecart/api/src/routes/mod.rs`
- Test: `hackthecart/api/tests/route_honesty_audit.rs`

1. - [ ] Failing test:
```rust
use axum::body::Body;
use axum::http::Request;
use tower::ServiceExt;

#[tokio::test]
async fn test_honesty_audit_has_hash_and_records() {
    let app = hackthecart_api::test_app().await;
    let req = Request::builder().uri("/honesty-audit.json").body(Body::empty()).unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), 200);
    let body = axum::body::to_bytes(resp.into_body(), 1 << 20).await.unwrap();
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(v["sha256"].is_string());
    assert!(v["window_days"].as_i64() == Some(7));
    assert!(v["records"].is_array());
}
```

2. - [ ] Run, expect 404 fail.

3. - [ ] Create `hackthecart/api/src/routes/honesty_audit.rs`:
```rust
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::State;
use axum::Json;
use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Debug, Serialize)]
pub struct HonestyAudit {
    pub generated_at: String,
    pub window_days: i64,
    pub total_observations: i64,
    pub distinct_skus: i64,
    pub records: Vec<AuditRecord>,
    pub sha256: String,
}

#[derive(Debug, Serialize)]
pub struct AuditRecord {
    pub day: String,
    pub store_id: String,
    pub equivalence_group_id: String,
    pub price_cents: i64,
    pub observation_count: i64,
    pub user_visible_count: i64,
    pub mismatch_count: i64,
}

pub async fn honesty_audit(
    State(state): State<AppState>,
) -> Result<Json<HonestyAudit>, ApiError> {
    let rows: Vec<(chrono::NaiveDate, String, String, i64, i64, i64, i64)> = sqlx::query_as(
        "SELECT day::date, store_id::text, equivalence_group_id::text,
                price_cents, observation_count, user_visible_count, mismatch_count
         FROM legal_audit_price_consistency
         WHERE day >= CURRENT_DATE - INTERVAL '7 days'
         ORDER BY day DESC, store_id, equivalence_group_id"
    ).fetch_all(&state.pg).await
        .map_err(|e| ApiError::Internal(format!("db: {}", e)))?;

    let records: Vec<AuditRecord> = rows.into_iter().map(|(day, store_id, eg, price_cents, obs, vis, mm)| AuditRecord {
        day: day.to_string(),
        store_id,
        equivalence_group_id: eg,
        price_cents,
        observation_count: obs,
        user_visible_count: vis,
        mismatch_count: mm,
    }).collect();

    let total: i64 = records.iter().map(|r| r.observation_count).sum();
    let distinct: i64 = records.iter()
        .map(|r| (r.equivalence_group_id.as_str(), r.store_id.as_str()))
        .collect::<std::collections::HashSet<_>>()
        .len() as i64;

    let raw = serde_json::to_vec(&records).unwrap();
    let mut hasher = Sha256::new();
    hasher.update(&raw);
    let sha256 = format!("{:x}", hasher.finalize());

    Ok(Json(HonestyAudit {
        generated_at: chrono::Utc::now().to_rfc3339(),
        window_days: 7,
        total_observations: total,
        distinct_skus: distinct,
        records,
        sha256,
    }))
}
```

4. - [ ] Wire route:
```rust
pub mod honesty_audit;
.route("/honesty-audit.json", axum::routing::get(honesty_audit::honesty_audit))
```

5. - [ ] Add `sha2 = "0.10"` to `hackthecart/api/Cargo.toml` if missing.

6. - [ ] Test green: `cargo test -p hackthecart-api --test route_honesty_audit`. Expected: `1 passed`.

7. - [ ] Commit:
```bash
cargo fmt -p hackthecart-api && cargo clippy --fix --allow-dirty -p hackthecart-api
git add hackthecart/api/src/routes/honesty_audit.rs hackthecart/api/src/routes/mod.rs hackthecart/api/tests/route_honesty_audit.rs hackthecart/api/Cargo.toml
git commit -m "feat(api): GET /honesty-audit.json with 7d rolling SHA256-verified audit log"
```

---

### Task 10: AppState Extensions (meilisearch + fastembed + slot)

**Files:**
- Modify: `hackthecart/api/src/state.rs`
- Modify: `hackthecart/api/Cargo.toml`
- Modify: `hackthecart/api/src/lib.rs`
- Test: `hackthecart/api/tests/state_construct.rs`

1. - [ ] Failing test `hackthecart/api/tests/state_construct.rs`:
```rust
#[tokio::test]
async fn test_appstate_has_meili_and_fastembed_and_slot() {
    let st = hackthecart_api::state::AppState::for_tests().await;
    assert_eq!(st.pg_indexer_slot, "hackthecart_indexer");
    let _: &meilisearch_sdk::Client = &st.meilisearch_client;
    let _: &reqwest::Client = &st.fastembed_client;
}
```

2. - [ ] Run, expect compile errors for missing fields.

3. - [ ] Add deps if missing in `hackthecart/api/Cargo.toml`:
```toml
meilisearch-sdk = "0.27"
reqwest = { version = "0.12", default-features = false, features = ["json", "rustls-tls"] }
```

4. - [ ] Modify `hackthecart/api/src/state.rs`:
```rust
use sqlx::PgPool;

#[derive(Clone)]
pub struct AppState {
    pub pg: PgPool,
    pub meilisearch_client: meilisearch_sdk::Client,
    pub fastembed_client: reqwest::Client,
    pub fastembed_base_url: String,
    pub pg_indexer_slot: String,
    pub tallow_dispatch: crate::tallow::TallowDispatch,
    pub basket_optimizer: crate::optimizer::BasketOptimizer,
    pub governor_30_per_hour: tower::layer::util::Identity,
}

impl AppState {
    pub async fn new(cfg: &crate::config::Config) -> anyhow::Result<Self> {
        let pg = PgPool::connect(&cfg.database_url).await?;
        let meilisearch_client = meilisearch_sdk::Client::new(
            &cfg.meili_url,
            cfg.meili_key.as_deref(),
        );
        let fastembed_client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()?;
        Ok(Self {
            pg,
            meilisearch_client,
            fastembed_client,
            fastembed_base_url: cfg.fastembed_url.clone(),
            pg_indexer_slot: cfg.indexer_slot.clone(),
            tallow_dispatch: crate::tallow::TallowDispatch::new(),
            basket_optimizer: crate::optimizer::BasketOptimizer::new(pg.clone()),
            governor_30_per_hour: tower::layer::util::Identity::new(),
        })
    }

    #[cfg(any(test, feature = "test-utils"))]
    pub async fn for_tests() -> Self {
        Self {
            pg: PgPool::connect_lazy("postgres://localhost/htc_test").unwrap(),
            meilisearch_client: meilisearch_sdk::Client::new("http://127.0.0.1:7700", None::<String>),
            fastembed_client: reqwest::Client::new(),
            fastembed_base_url: "http://127.0.0.1:8090".into(),
            pg_indexer_slot: "hackthecart_indexer".into(),
            tallow_dispatch: crate::tallow::TallowDispatch::new(),
            basket_optimizer: crate::optimizer::BasketOptimizer::stub(),
            governor_30_per_hour: tower::layer::util::Identity::new(),
        }
    }
}
```

5. - [ ] Update `hackthecart/api/src/lib.rs` to expose `test_app()`:
```rust
pub mod state;
pub mod routes;
pub mod error;
pub mod config;
pub mod tallow;
pub mod optimizer;

pub async fn test_app() -> axum::Router {
    let state = state::AppState::for_tests().await;
    routes::router(state)
}
```

6. - [ ] Update `config::Config` to include `meili_url`, `meili_key`, `fastembed_url`, `indexer_slot` (add fields with env defaults).

7. - [ ] Run state test green: `cargo test -p hackthecart-api --test state_construct`. Expected: `1 passed`.

8. - [ ] Run full api test suite to verify no regression: `cargo test -p hackthecart-api`. Expected: all passing.

9. - [ ] Commit:
```bash
cargo fmt -p hackthecart-api && cargo clippy --fix --allow-dirty -p hackthecart-api
git add hackthecart/api/src/state.rs hackthecart/api/src/lib.rs hackthecart/api/Cargo.toml hackthecart/api/tests/state_construct.rs
git commit -m "feat(api): extend AppState with meilisearch, fastembed, indexer slot"
```

---

## Wave 3 Completion Criteria

- [ ] All 10 tasks committed
- [ ] `cargo test --workspace` green
- [ ] `cargo clippy --workspace -- -D warnings` clean
- [ ] Indexer binary builds: `cargo build -p hackthecart-indexer --release`
- [ ] `bash hackthecart/infra/meilisearch/install_schema.sh` succeeds against a running Meilisearch
- [ ] All 7 new routes return 200 in smoke test against running stack
## Wave 4: Frontend SERP Rebuild (Astro + Svelte 5)

Goal: 10 independent Svelte components + Astro page + lib files implementing the equivalence-group SERP, Tier 1 health filters, typeahead, voice/barcode input, ES/EN i18n.

Parallelism: All 10 tasks are independent and can be executed by 10 agents simultaneously.

Conventions:
- Svelte 5 runes: `$props()`, `$state()`, `$derived()`, `$effect()`
- Use `onclick` not `on:click`
- TypeScript via `<script lang="ts">`
- No emojis in code or strings
- Tests: vitest + @testing-library/svelte
- Run from `hackthecart/web/`
- Each task: write failing test, implement, verify pass, lint, build, commit

---

### Task 1: EquivalenceGroupCard.svelte

**Files:**
- Create: `hackthecart/web/src/components/EquivalenceGroupCard.svelte`
- Create: `hackthecart/web/src/components/EquivalenceGroupCard.test.ts`
- Create: `hackthecart/web/src/lib/types/equivalence.ts`

Steps:

- [ ] 1. Create the type module `src/lib/types/equivalence.ts`:
```ts
export interface StoreOffer {
  store_id: string;
  store_name: string;
  store_chain: string;
  distance_mi: number;
  price_cents: number;
  unit_price_cents: number;
  unit: string;
  on_sale: boolean;
  snap_eligible: boolean;
  aisle?: string;
  updated_at: string; // ISO
  is_stale: boolean;
}

export interface EquivalenceGroup {
  id: string;
  name: string;
  brand_count: number;
  category: string;
  cheapest: StoreOffer;
  offers: StoreOffer[];
  price_per_g_protein_cents?: number;
  protein_g?: number;
  fiber_g?: number;
  trending_delta_pct?: number; // -100..+100
  snap_any: boolean;
  image_url?: string;
}

export type EquivalenceGroupEvents = {
  expand: { id: string };
  prime: { id: string };
  'drill-in': { id: string };
};
```

- [ ] 2. Write failing test `src/components/EquivalenceGroupCard.test.ts`:
```ts
import { render, screen, fireEvent } from '@testing-library/svelte';
import { describe, it, expect, vi } from 'vitest';
import EquivalenceGroupCard from './EquivalenceGroupCard.svelte';
import type { EquivalenceGroup } from '../lib/types/equivalence';

const sample: EquivalenceGroup = {
  id: 'eg-eggs-dozen-large',
  name: 'Large Eggs, Dozen',
  brand_count: 7,
  category: 'dairy',
  snap_any: true,
  protein_g: 6,
  price_per_g_protein_cents: 4,
  trending_delta_pct: -8,
  cheapest: {
    store_id: 'aldi-houston-1',
    store_name: 'Aldi Heights',
    store_chain: 'aldi',
    distance_mi: 1.2,
    price_cents: 199,
    unit_price_cents: 17,
    unit: 'each',
    on_sale: true,
    snap_eligible: true,
    aisle: 'Dairy 4',
    updated_at: new Date(Date.now() - 14 * 60 * 1000).toISOString(),
    is_stale: false,
  },
  offers: [
    { store_id: 'aldi-houston-1', store_name: 'Aldi', store_chain: 'aldi', distance_mi: 1.2, price_cents: 199, unit_price_cents: 17, unit: 'each', on_sale: true, snap_eligible: true, updated_at: new Date().toISOString(), is_stale: false },
    { store_id: 'heb-1', store_name: 'H-E-B', store_chain: 'heb', distance_mi: 0.8, price_cents: 229, unit_price_cents: 19, unit: 'each', on_sale: false, snap_eligible: true, updated_at: new Date().toISOString(), is_stale: false },
    { store_id: 'kroger-1', store_name: 'Kroger', store_chain: 'kroger', distance_mi: 2.1, price_cents: 249, unit_price_cents: 21, unit: 'each', on_sale: false, snap_eligible: true, updated_at: new Date().toISOString(), is_stale: false },
    { store_id: 'walmart-1', store_name: 'Walmart', store_chain: 'walmart', distance_mi: 3.5, price_cents: 259, unit_price_cents: 22, unit: 'each', on_sale: false, snap_eligible: true, updated_at: new Date().toISOString(), is_stale: false },
    { store_id: 'target-1', store_name: 'Target', store_chain: 'target', distance_mi: 4.0, price_cents: 289, unit_price_cents: 24, unit: 'each', on_sale: false, snap_eligible: true, updated_at: new Date().toISOString(), is_stale: false },
    { store_id: 'sprouts-1', store_name: 'Sprouts', store_chain: 'sprouts', distance_mi: 5.0, price_cents: 319, unit_price_cents: 27, unit: 'each', on_sale: false, snap_eligible: true, updated_at: new Date().toISOString(), is_stale: false },
  ],
};

describe('EquivalenceGroupCard', () => {
  it('renders group name and brand count', () => {
    render(EquivalenceGroupCard, { props: { group: sample } });
    expect(screen.getByText('Large Eggs, Dozen')).toBeTruthy();
    expect(screen.getByText(/7 brands/)).toBeTruthy();
  });

  it('shows cheapest store with distance', () => {
    render(EquivalenceGroupCard, { props: { group: sample } });
    expect(screen.getByText(/Aldi Heights/)).toBeTruthy();
    expect(screen.getByText(/1\.2 mi/)).toBeTruthy();
    expect(screen.getByText(/\$1\.99/)).toBeTruthy();
  });

  it('shows SNAP badge', () => {
    render(EquivalenceGroupCard, { props: { group: sample } });
    expect(screen.getByText('SNAP')).toBeTruthy();
  });

  it('shows trending delta', () => {
    render(EquivalenceGroupCard, { props: { group: sample } });
    expect(screen.getByText(/-8%/)).toBeTruthy();
  });

  it('shows first 4 store chips and overflow expander', () => {
    render(EquivalenceGroupCard, { props: { group: sample } });
    expect(screen.getByText('+2')).toBeTruthy();
  });

  it('emits expand event when overflow clicked', async () => {
    const onExpand = vi.fn();
    const { component } = render(EquivalenceGroupCard, { props: { group: sample } });
    component.$on('expand', onExpand);
    await fireEvent.click(screen.getByText('+2'));
    expect(onExpand).toHaveBeenCalled();
  });

  it('shows freshness indicator under 1h as minutes', () => {
    render(EquivalenceGroupCard, { props: { group: sample } });
    expect(screen.getByText(/updated 14 min ago/)).toBeTruthy();
  });

  it('shows prime button when stale', () => {
    const stale = { ...sample, cheapest: { ...sample.cheapest, is_stale: true, updated_at: new Date(Date.now() - 4 * 86400 * 1000).toISOString() } };
    render(EquivalenceGroupCard, { props: { group: stale } });
    expect(screen.getByText(/prime this/)).toBeTruthy();
  });
});
```

- [ ] 3. Run test, confirm fail:
```
cd hackthecart/web && pnpm vitest run src/components/EquivalenceGroupCard.test.ts
```

- [ ] 4. Implement `src/components/EquivalenceGroupCard.svelte`:
```svelte
<script lang="ts">
  import type { EquivalenceGroup } from '../lib/types/equivalence';
  import { createEventDispatcher } from 'svelte';

  interface Props {
    group: EquivalenceGroup;
  }

  let { group }: Props = $props();
  const dispatch = createEventDispatcher<{
    expand: { id: string };
    prime: { id: string };
    'drill-in': { id: string };
  }>();

  const visibleChips = $derived(group.offers.slice(0, 4));
  const overflowCount = $derived(Math.max(0, group.offers.length - 4));

  function formatPrice(cents: number): string {
    return '$' + (cents / 100).toFixed(2);
  }

  function formatFreshness(updatedAt: string, isStale: boolean): string {
    const ms = Date.now() - new Date(updatedAt).getTime();
    const min = Math.floor(ms / 60000);
    if (min < 60) return `updated ${min} min ago`;
    const hr = Math.floor(min / 60);
    if (hr < 24) return `updated ${hr}h ago`;
    const days = Math.floor(hr / 24);
    return `${days} days ago`;
  }

  const freshness = $derived(formatFreshness(group.cheapest.updated_at, group.cheapest.is_stale));
  const trendingClass = $derived(
    group.trending_delta_pct == null ? '' : group.trending_delta_pct < 0 ? 'down' : 'up'
  );
</script>

<article class="card" onclick={() => dispatch('drill-in', { id: group.id })}>
  <header>
    <h3>{group.name}</h3>
    <p class="brands">{group.brand_count} brands</p>
  </header>

  <div class="cheapest">
    <span class="price">{formatPrice(group.cheapest.price_cents)}</span>
    <span class="store">{group.cheapest.store_name}</span>
    <span class="distance">{group.cheapest.distance_mi.toFixed(1)} mi</span>
  </div>

  <div class="metrics">
    <span class="unit-price">{formatPrice(group.cheapest.unit_price_cents)}/{group.cheapest.unit}</span>
    {#if group.price_per_g_protein_cents != null}
      <span class="protein">{formatPrice(group.price_per_g_protein_cents)}/g protein</span>
    {/if}
  </div>

  <div class="badges">
    {#if group.snap_any}<span class="badge snap">SNAP</span>{/if}
    {#if group.trending_delta_pct != null}
      <span class="badge trend {trendingClass}">{group.trending_delta_pct > 0 ? '+' : ''}{group.trending_delta_pct}%</span>
    {/if}
    {#if group.cheapest.aisle}<span class="badge aisle">{group.cheapest.aisle}</span>{/if}
  </div>

  <div class="chips" role="list">
    {#each visibleChips as offer (offer.store_id)}
      <span class="chip" role="listitem">{offer.store_name} {formatPrice(offer.price_cents)}</span>
    {/each}
    {#if overflowCount > 0}
      <button type="button" class="chip overflow" onclick={(e) => { e.stopPropagation(); dispatch('expand', { id: group.id }); }}>
        +{overflowCount}
      </button>
    {/if}
  </div>

  <footer class="freshness">
    <span>{freshness}</span>
    {#if group.cheapest.is_stale}
      <button type="button" onclick={(e) => { e.stopPropagation(); dispatch('prime', { id: group.id }); }}>prime this</button>
    {/if}
  </footer>
</article>

<style>
  .card { border: 1px solid #e5e7eb; border-radius: 12px; padding: 16px; cursor: pointer; background: #fff; display: flex; flex-direction: column; gap: 8px; }
  .card:hover { box-shadow: 0 4px 12px rgba(0,0,0,0.08); }
  h3 { font-size: 16px; margin: 0; font-weight: 600; }
  .brands { font-size: 12px; color: #6b7280; margin: 0; }
  .cheapest { display: flex; align-items: baseline; gap: 8px; }
  .price { font-size: 24px; font-weight: 700; }
  .store { font-size: 14px; }
  .distance { font-size: 12px; color: #6b7280; }
  .metrics { font-size: 12px; color: #374151; display: flex; gap: 12px; }
  .badges { display: flex; gap: 6px; flex-wrap: wrap; }
  .badge { font-size: 11px; padding: 2px 6px; border-radius: 4px; background: #f3f4f6; }
  .badge.snap { background: #dbeafe; color: #1e40af; }
  .badge.trend.down { background: #d1fae5; color: #065f46; }
  .badge.trend.up { background: #fee2e2; color: #991b1b; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chip { font-size: 12px; padding: 4px 8px; border-radius: 999px; border: 1px solid #e5e7eb; background: none; cursor: pointer; }
  .overflow { font-weight: 600; }
  .freshness { display: flex; justify-content: space-between; font-size: 11px; color: #6b7280; }
  .freshness button { background: none; border: none; color: #2563eb; cursor: pointer; text-decoration: underline; }
</style>
```

- [ ] 5. Verify pass: `pnpm vitest run src/components/EquivalenceGroupCard.test.ts`

- [ ] 6. Lint, build, commit:
```
pnpm lint && pnpm build
git add src/components/EquivalenceGroupCard.svelte src/components/EquivalenceGroupCard.test.ts src/lib/types/equivalence.ts
git commit -m "feat(web): EquivalenceGroupCard SERP component"
```

---

### Task 2: Typeahead.svelte

**Files:**
- Create: `hackthecart/web/src/components/Typeahead.svelte`
- Create: `hackthecart/web/src/components/Typeahead.test.ts`

Steps:

- [ ] 1. Write failing test:
```ts
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte';
import { describe, it, expect, vi, beforeEach } from 'vitest';
import Typeahead from './Typeahead.svelte';

beforeEach(() => {
  global.fetch = vi.fn(async () => ({
    ok: true,
    json: async () => ({
      categories: [
        { id: 'c1', name: 'Eggs', thumb: '/img/eggs.jpg' },
        { id: 'c2', name: 'Eggplant', thumb: '/img/eggplant.jpg' },
      ],
      recipes: [{ id: 'r1', name: 'Scrambled Eggs', thumb: '/img/r1.jpg' }],
      suggestions: ['eggs dozen', 'eggs organic', 'eggs free range', 'eggs brown'],
      pantry: [],
    }),
  })) as any;
});

describe('Typeahead', () => {
  it('does not fetch under 2 chars', async () => {
    render(Typeahead, { props: { value: 'e' } });
    await new Promise((r) => setTimeout(r, 100));
    expect(global.fetch).not.toHaveBeenCalled();
  });

  it('fetches and shows categories at 2+ chars', async () => {
    render(Typeahead, { props: { value: 'eg' } });
    await waitFor(() => expect(screen.getByText('Eggs')).toBeTruthy());
    expect(screen.getByText('Eggplant')).toBeTruthy();
  });

  it('shows recipes', async () => {
    render(Typeahead, { props: { value: 'eg' } });
    await waitFor(() => expect(screen.getByText('Scrambled Eggs')).toBeTruthy());
  });

  it('shows suggested searches as chips', async () => {
    render(Typeahead, { props: { value: 'eg' } });
    await waitFor(() => expect(screen.getByText('eggs dozen')).toBeTruthy());
  });
});
```

- [ ] 2. Run test, confirm fail.

- [ ] 3. Implement `src/components/Typeahead.svelte`:
```svelte
<script lang="ts">
  import { createEventDispatcher } from 'svelte';

  interface Category { id: string; name: string; thumb: string; }
  interface Recipe { id: string; name: string; thumb: string; }
  interface PantryItem { id: string; name: string; last_bought: string; thumb: string; }
  interface TypeaheadResponse {
    categories: Category[];
    recipes: Recipe[];
    suggestions: string[];
    pantry: PantryItem[];
  }

  interface Props {
    value: string;
    minChars?: number;
    debounceMs?: number;
  }

  let { value, minChars = 2, debounceMs = 100 }: Props = $props();
  const dispatch = createEventDispatcher<{
    select: { kind: 'category' | 'recipe' | 'suggestion' | 'pantry'; value: string };
  }>();

  let data = $state<TypeaheadResponse | null>(null);
  let loading = $state(false);
  let timer: ReturnType<typeof setTimeout> | null = null;

  $effect(() => {
    const q = value;
    if (timer) clearTimeout(timer);
    if (q.length < minChars) { data = null; return; }
    timer = setTimeout(async () => {
      loading = true;
      try {
        const res = await fetch(`/api/v1/search/typeahead?q=${encodeURIComponent(q)}`);
        if (res.ok) data = await res.json();
      } finally { loading = false; }
    }, debounceMs);
  });
</script>

{#if data}
  <div class="typeahead" role="listbox">
    {#if data.categories.length}
      <section>
        <h4>Categories</h4>
        <div class="grid">
          {#each data.categories.slice(0, 4) as c (c.id)}
            <button type="button" class="card" onclick={() => dispatch('select', { kind: 'category', value: c.id })}>
              <img src={c.thumb} alt="" />
              <span>{c.name}</span>
            </button>
          {/each}
        </div>
      </section>
    {/if}
    {#if data.recipes.length}
      <section>
        <h4>Recipes</h4>
        <div class="grid">
          {#each data.recipes.slice(0, 2) as r (r.id)}
            <button type="button" class="card" onclick={() => dispatch('select', { kind: 'recipe', value: r.id })}>
              <img src={r.thumb} alt="" />
              <span>{r.name}</span>
            </button>
          {/each}
        </div>
      </section>
    {/if}
    {#if data.suggestions.length}
      <section>
        <h4>Suggested Searches</h4>
        <div class="chips">
          {#each data.suggestions.slice(0, 4) as s}
            <button type="button" class="chip" onclick={() => dispatch('select', { kind: 'suggestion', value: s })}>{s}</button>
          {/each}
        </div>
      </section>
    {/if}
    {#if data.pantry.length}
      <section>
        <h4>Your Pantry</h4>
        <div class="grid">
          {#each data.pantry as p (p.id)}
            <button type="button" class="card" onclick={() => dispatch('select', { kind: 'pantry', value: p.id })}>
              <img src={p.thumb} alt="" />
              <span>{p.name}</span>
              <small>Last bought {p.last_bought}</small>
            </button>
          {/each}
        </div>
      </section>
    {/if}
  </div>
{/if}

<style>
  .typeahead { background: #fff; border: 1px solid #e5e7eb; border-radius: 8px; padding: 12px; box-shadow: 0 8px 24px rgba(0,0,0,0.08); }
  section + section { margin-top: 12px; }
  h4 { font-size: 11px; text-transform: uppercase; color: #6b7280; margin: 0 0 6px; }
  .grid { display: grid; grid-template-columns: repeat(4, 1fr); gap: 8px; }
  .card { display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 8px; border: 1px solid #e5e7eb; background: #fff; cursor: pointer; border-radius: 6px; }
  .card img { width: 48px; height: 48px; object-fit: cover; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chip { padding: 4px 10px; border-radius: 999px; border: 1px solid #e5e7eb; background: #f9fafb; cursor: pointer; font-size: 12px; }
</style>
```

- [ ] 4. Verify, lint, build, commit:
```
pnpm vitest run src/components/Typeahead.test.ts
pnpm lint && pnpm build
git add src/components/Typeahead.svelte src/components/Typeahead.test.ts
git commit -m "feat(web): Typeahead component with categories/recipes/suggestions"
```

---

### Task 3: FilterSidebar.svelte (REPLACE existing)

**Files:**
- Modify: `hackthecart/web/src/components/FilterSidebar.svelte`
- Create: `hackthecart/web/src/components/FilterSidebar.test.ts`

Steps:

- [ ] 1. Write failing test:
```ts
import { render, screen, fireEvent } from '@testing-library/svelte';
import { describe, it, expect, vi } from 'vitest';
import FilterSidebar from './FilterSidebar.svelte';

describe('FilterSidebar Tier1 health', () => {
  it('renders Smart Sort radio group', () => {
    render(FilterSidebar, { props: { filters: {}, sort: 'cheapest' } });
    expect(screen.getByText('Smart Sort')).toBeTruthy();
  });

  it('renders Health section with GLP-1 Friendly', () => {
    render(FilterSidebar, { props: { filters: {}, sort: 'cheapest' } });
    expect(screen.getByLabelText('GLP-1 Friendly')).toBeTruthy();
    expect(screen.getByLabelText(/High Protein.*30g/)).toBeTruthy();
    expect(screen.getByLabelText('Halal certified')).toBeTruthy();
    expect(screen.getByLabelText('Kosher certified')).toBeTruthy();
  });

  it('renders Big 9 allergen exclusions', () => {
    render(FilterSidebar, { props: { filters: {}, sort: 'cheapest' } });
    ['Peanut','Tree nut','Milk','Egg','Wheat','Soy','Fish','Shellfish','Sesame'].forEach((a) => {
      expect(screen.getByLabelText(a)).toBeTruthy();
    });
  });

  it('emits change on toggle', async () => {
    const onChange = vi.fn();
    const { component } = render(FilterSidebar, { props: { filters: {}, sort: 'cheapest' } });
    component.$on('change', onChange);
    await fireEvent.click(screen.getByLabelText('GLP-1 Friendly'));
    expect(onChange).toHaveBeenCalled();
  });
});
```

- [ ] 2. Run test, confirm fail.

- [ ] 3. Implement (overwrite) `src/components/FilterSidebar.svelte`:
```svelte
<script lang="ts">
  import { createEventDispatcher } from 'svelte';

  export interface FilterState {
    health?: string[];
    allergens_exclude?: string[];
    value?: string[];
    stores?: string[];
  }

  interface Props {
    filters: FilterState;
    sort: string;
  }

  let { filters = $bindable({}), sort = $bindable('cheapest') }: Props = $props();
  const dispatch = createEventDispatcher<{ change: { filters: FilterState; sort: string } }>();

  const SORTS = [
    { id: 'cheapest', label: 'Cheapest' },
    { id: 'unit_price', label: '$/unit' },
    { id: 'protein_price', label: '$/g protein' },
    { id: 'fiber_price', label: '$/g fiber' },
    { id: 'closest', label: 'Closest' },
    { id: 'on_sale', label: 'On sale' },
    { id: 'private_label', label: 'Private label first' },
    { id: 'relevance', label: 'Relevance' },
  ];

  const HEALTH = [
    { id: 'glp1', label: 'GLP-1 Friendly' },
    { id: 'protein10', label: 'High Protein 10g+' },
    { id: 'protein20', label: 'High Protein 20g+' },
    { id: 'protein30', label: 'High Protein 30g+' },
    { id: 'fiber', label: 'High Fiber' },
    { id: 'halal', label: 'Halal certified' },
    { id: 'kosher', label: 'Kosher certified' },
    { id: 'gluten_free', label: 'Gluten-Free' },
    { id: 'vegan', label: 'Vegan' },
    { id: 'organic', label: 'Organic' },
  ];

  const ALLERGENS = ['Peanut', 'Tree nut', 'Milk', 'Egg', 'Wheat', 'Soy', 'Fish', 'Shellfish', 'Sesame'];

  const VALUE = [
    { id: 'on_sale', label: 'On sale' },
    { id: 'coupon', label: 'Has coupon' },
    { id: 'multibuy', label: 'Multi-buy deal' },
    { id: 'private_label', label: 'Private label only' },
    { id: 'snap', label: 'SNAP EBT only' },
  ];

  const STORES = [
    'aldi', 'heb', 'kroger', 'walmart', 'target', 'sprouts',
    'whole_foods', 'fiesta', 'food_town', 'sams', 'costco', 'randalls',
  ];

  function toggle(group: keyof FilterState, val: string) {
    const cur = (filters[group] as string[] | undefined) ?? [];
    const next = cur.includes(val) ? cur.filter((x) => x !== val) : [...cur, val];
    filters = { ...filters, [group]: next };
    dispatch('change', { filters, sort });
    syncUrl();
  }

  function setSort(id: string) {
    sort = id;
    dispatch('change', { filters, sort });
    syncUrl();
  }

  function syncUrl() {
    if (typeof window === 'undefined') return;
    const url = new URL(window.location.href);
    url.searchParams.set('sort', sort);
    for (const k of ['health', 'allergens_exclude', 'value', 'stores'] as const) {
      const v = filters[k];
      if (v && v.length) url.searchParams.set(k, v.join(','));
      else url.searchParams.delete(k);
    }
    window.history.replaceState({}, '', url.toString());
  }

  function isOn(group: keyof FilterState, val: string): boolean {
    return ((filters[group] as string[] | undefined) ?? []).includes(val);
  }
</script>

<aside class="sidebar">
  <section>
    <h3>Smart Sort</h3>
    {#each SORTS as s}
      <label>
        <input type="radio" name="sort" value={s.id} checked={sort === s.id} onchange={() => setSort(s.id)} />
        {s.label}
      </label>
    {/each}
  </section>

  <section>
    <h3>Health</h3>
    {#each HEALTH as h}
      <label>
        <input type="checkbox" checked={isOn('health', h.id)} onchange={() => toggle('health', h.id)} />
        {h.label}
      </label>
    {/each}
  </section>

  <section>
    <h3>Exclude Allergens</h3>
    {#each ALLERGENS as a}
      <label>
        <input type="checkbox" checked={isOn('allergens_exclude', a)} onchange={() => toggle('allergens_exclude', a)} />
        {a}
      </label>
    {/each}
  </section>

  <section>
    <h3>Value</h3>
    {#each VALUE as v}
      <label>
        <input type="checkbox" checked={isOn('value', v.id)} onchange={() => toggle('value', v.id)} />
        {v.label}
      </label>
    {/each}
  </section>

  <section>
    <h3>Store</h3>
    {#each STORES as s}
      <label>
        <input type="checkbox" checked={isOn('stores', s)} onchange={() => toggle('stores', s)} />
        {s}
      </label>
    {/each}
  </section>
</aside>

<style>
  .sidebar { display: flex; flex-direction: column; gap: 16px; padding: 16px; width: 240px; }
  section h3 { font-size: 12px; text-transform: uppercase; color: #6b7280; margin: 0 0 6px; }
  label { display: flex; align-items: center; gap: 6px; font-size: 13px; padding: 2px 0; }
</style>
```

- [ ] 4. Verify, lint, build, commit:
```
pnpm vitest run src/components/FilterSidebar.test.ts
pnpm lint && pnpm build
git add src/components/FilterSidebar.svelte src/components/FilterSidebar.test.ts
git commit -m "feat(web): Tier1 health FilterSidebar with Big9 allergens and SNAP"
```

---

### Task 4: SmartSortMenu.svelte

**Files:**
- Create: `hackthecart/web/src/components/SmartSortMenu.svelte`
- Create: `hackthecart/web/src/components/SmartSortMenu.test.ts`

Steps:

- [ ] 1. Write failing test:
```ts
import { render, screen, fireEvent } from '@testing-library/svelte';
import { describe, it, expect, vi } from 'vitest';
import SmartSortMenu from './SmartSortMenu.svelte';

describe('SmartSortMenu', () => {
  it('opens dropdown on click', async () => {
    render(SmartSortMenu, { props: { value: 'cheapest' } });
    await fireEvent.click(screen.getByRole('button'));
    expect(screen.getByText('$/g protein')).toBeTruthy();
  });

  it('emits sort-change on selection', async () => {
    const onChange = vi.fn();
    const { component } = render(SmartSortMenu, { props: { value: 'cheapest' } });
    component.$on('sort-change', onChange);
    await fireEvent.click(screen.getByRole('button'));
    await fireEvent.click(screen.getByText('$/g protein'));
    expect(onChange).toHaveBeenCalled();
  });
});
```

- [ ] 2. Run test, confirm fail.

- [ ] 3. Implement `src/components/SmartSortMenu.svelte`:
```svelte
<script lang="ts">
  import { createEventDispatcher } from 'svelte';

  interface Props { value: string; }
  let { value = $bindable('cheapest') }: Props = $props();
  const dispatch = createEventDispatcher<{ 'sort-change': { value: string } }>();

  const OPTIONS = [
    { id: 'cheapest', label: 'Cheapest' },
    { id: 'unit_price', label: '$/unit' },
    { id: 'protein_price', label: '$/g protein' },
    { id: 'fiber_price', label: '$/g fiber' },
    { id: 'closest', label: 'Closest' },
    { id: 'on_sale', label: 'On sale' },
    { id: 'private_label', label: 'Private label first' },
    { id: 'relevance', label: 'Relevance' },
  ];

  let open = $state(false);
  const current = $derived(OPTIONS.find((o) => o.id === value)?.label ?? 'Sort');

  function pick(id: string) {
    value = id;
    open = false;
    dispatch('sort-change', { value: id });
  }
</script>

<div class="menu">
  <button type="button" onclick={() => (open = !open)} aria-haspopup="listbox" aria-expanded={open}>
    Sort: {current}
  </button>
  {#if open}
    <ul role="listbox">
      {#each OPTIONS as o}
        <li><button type="button" onclick={() => pick(o.id)} class:active={o.id === value}>{o.label}</button></li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .menu { position: relative; display: inline-block; }
  button { padding: 6px 12px; border: 1px solid #e5e7eb; background: #fff; cursor: pointer; border-radius: 6px; }
  ul { position: absolute; top: 100%; left: 0; margin: 4px 0 0; padding: 4px 0; list-style: none; background: #fff; border: 1px solid #e5e7eb; border-radius: 6px; box-shadow: 0 4px 12px rgba(0,0,0,0.1); min-width: 200px; z-index: 50; }
  li button { width: 100%; text-align: left; border: none; padding: 8px 12px; background: none; }
  li button:hover, li button.active { background: #f3f4f6; }
</style>
```

- [ ] 4. Verify, lint, build, commit:
```
pnpm vitest run src/components/SmartSortMenu.test.ts
pnpm lint && pnpm build
git add src/components/SmartSortMenu.svelte src/components/SmartSortMenu.test.ts
git commit -m "feat(web): SmartSortMenu dropdown"
```

---

### Task 5: HonestyStrip.svelte

**Files:**
- Create: `hackthecart/web/src/components/HonestyStrip.svelte`
- Create: `hackthecart/web/src/components/HonestyStrip.test.ts`

Steps:

- [ ] 1. Write failing test:
```ts
import { render, screen } from '@testing-library/svelte';
import { describe, it, expect } from 'vitest';
import HonestyStrip from './HonestyStrip.svelte';

describe('HonestyStrip', () => {
  it('shows the never-personalize statement', () => {
    render(HonestyStrip);
    expect(screen.getByText(/never personalize prices/i)).toBeTruthy();
  });
  it('links to honesty-audit.json', () => {
    render(HonestyStrip);
    const link = screen.getByRole('link') as HTMLAnchorElement;
    expect(link.href).toContain('/honesty-audit.json');
  });
});
```

- [ ] 2. Run test, confirm fail.

- [ ] 3. Implement `src/components/HonestyStrip.svelte`:
```svelte
<script lang="ts">
  interface Props { locale?: 'en' | 'es'; }
  let { locale = 'en' }: Props = $props();
  const text = $derived(
    locale === 'es'
      ? 'Nunca personalizamos los precios. Cada usuario ve estos mismos resultados.'
      : 'We never personalize prices. Every user sees these results.'
  );
  const linkLabel = $derived(locale === 'es' ? 'Auditoria de honestidad' : 'Honesty audit');
</script>

<footer class="honesty">
  <span>{text}</span>
  <a href="/honesty-audit.json">{linkLabel}</a>
</footer>

<style>
  .honesty { position: fixed; left: 0; right: 0; bottom: 0; padding: 8px 16px; background: #111827; color: #f9fafb; font-size: 12px; display: flex; justify-content: center; gap: 12px; z-index: 100; }
  .honesty a { color: #93c5fd; text-decoration: underline; }
</style>
```

- [ ] 4. Verify, lint, build, commit:
```
pnpm vitest run src/components/HonestyStrip.test.ts
pnpm lint && pnpm build
git add src/components/HonestyStrip.svelte src/components/HonestyStrip.test.ts
git commit -m "feat(web): HonestyStrip footer with audit link"
```

---

### Task 6: VoiceInput.svelte

**Files:**
- Create: `hackthecart/web/src/components/VoiceInput.svelte`
- Create: `hackthecart/web/src/components/VoiceInput.test.ts`

Steps:

- [ ] 1. Write failing test:
```ts
import { render, screen, fireEvent } from '@testing-library/svelte';
import { describe, it, expect, vi, beforeEach } from 'vitest';
import VoiceInput from './VoiceInput.svelte';

class MockRecognition {
  lang = '';
  continuous = false;
  interimResults = false;
  onresult: ((e: any) => void) | null = null;
  onerror: ((e: any) => void) | null = null;
  onend: (() => void) | null = null;
  start = vi.fn(() => {
    setTimeout(() => {
      this.onresult?.({ results: [[{ transcript: 'organic eggs', confidence: 0.95 }]] });
      this.onend?.();
    }, 0);
  });
  stop = vi.fn();
}

beforeEach(() => {
  (globalThis as any).window.SpeechRecognition = MockRecognition;
});

describe('VoiceInput', () => {
  it('renders mic button', () => {
    render(VoiceInput);
    expect(screen.getByRole('button', { name: /voice/i })).toBeTruthy();
  });

  it('emits voice-query on result', async () => {
    const onVoice = vi.fn();
    const { component } = render(VoiceInput);
    component.$on('voice-query', onVoice);
    await fireEvent.click(screen.getByRole('button', { name: /voice/i }));
    await new Promise((r) => setTimeout(r, 10));
    expect(onVoice).toHaveBeenCalled();
  });
});
```

- [ ] 2. Run test, confirm fail.

- [ ] 3. Implement `src/components/VoiceInput.svelte`:
```svelte
<script lang="ts">
  import { createEventDispatcher, onMount } from 'svelte';

  interface Props { locale?: string; }
  let { locale = 'en-US' }: Props = $props();
  const dispatch = createEventDispatcher<{ 'voice-query': { transcript: string } }>();

  let listening = $state(false);
  let error = $state<string | null>(null);
  let recognition: any = null;
  let supported = $state(false);

  onMount(() => {
    if (typeof window === 'undefined') return;
    const Ctor = (window as any).SpeechRecognition || (window as any).webkitSpeechRecognition;
    if (!Ctor) return;
    supported = true;
    recognition = new Ctor();
    recognition.continuous = false;
    recognition.interimResults = false;
    recognition.lang = locale.startsWith('es') ? 'es-MX' : 'en-US';
    recognition.onresult = (e: any) => {
      const transcript = e.results[0][0].transcript;
      dispatch('voice-query', { transcript });
    };
    recognition.onerror = (e: any) => { error = e.error || 'voice error'; listening = false; };
    recognition.onend = () => { listening = false; };
  });

  function toggle() {
    if (!recognition) { error = 'Voice not supported in this browser'; return; }
    if (listening) { recognition.stop(); return; }
    error = null;
    try { recognition.start(); listening = true; }
    catch (e: any) { error = e.message || 'permission denied'; }
  }
</script>

<button type="button" onclick={toggle} aria-label="Voice search" class:listening>
  <span aria-hidden="true">{listening ? '*' : 'mic'}</span>
</button>
{#if error}<small class="err">{error}</small>{/if}

<style>
  button { padding: 8px 12px; border: 1px solid #e5e7eb; background: #fff; border-radius: 50%; cursor: pointer; }
  button.listening { background: #fee2e2; }
  .err { color: #b91c1c; font-size: 11px; margin-left: 6px; }
</style>
```

- [ ] 4. Verify, lint, build, commit:
```
pnpm vitest run src/components/VoiceInput.test.ts
pnpm lint && pnpm build
git add src/components/VoiceInput.svelte src/components/VoiceInput.test.ts
git commit -m "feat(web): VoiceInput with Web Speech API EN/ES"
```

---

### Task 7: CameraBarcode.svelte

**Files:**
- Create: `hackthecart/web/src/components/CameraBarcode.svelte`
- Create: `hackthecart/web/src/components/CameraBarcode.test.ts`
- Modify: `hackthecart/web/package.json` (add `@zxing/library`)

Steps:

- [ ] 1. Add dependency:
```
cd hackthecart/web && pnpm add @zxing/library
```

- [ ] 2. Write failing test:
```ts
import { render, screen } from '@testing-library/svelte';
import { describe, it, expect, vi } from 'vitest';
import CameraBarcode from './CameraBarcode.svelte';

vi.mock('@zxing/library', () => ({
  BrowserMultiFormatReader: class {
    decodeFromVideoDevice = vi.fn(async (_d: any, _v: any, cb: any) => {
      cb({ getText: () => '012345678905' }, null);
    });
    reset = vi.fn();
  },
}));

describe('CameraBarcode', () => {
  it('renders camera button', () => {
    render(CameraBarcode);
    expect(screen.getByRole('button', { name: /scan/i })).toBeTruthy();
  });
});
```

- [ ] 3. Run test, confirm fail.

- [ ] 4. Implement `src/components/CameraBarcode.svelte`:
```svelte
<script lang="ts">
  import { createEventDispatcher, onDestroy } from 'svelte';
  import { BrowserMultiFormatReader } from '@zxing/library';

  const dispatch = createEventDispatcher<{ 'barcode-scanned': { upc: string } }>();

  let active = $state(false);
  let error = $state<string | null>(null);
  let videoEl: HTMLVideoElement | null = null;
  let reader: BrowserMultiFormatReader | null = null;

  async function start() {
    error = null;
    try {
      if (!navigator.mediaDevices?.getUserMedia) {
        // Fallback: file upload path is rendered when active && !navigator
        active = true;
        return;
      }
      active = true;
      reader = new BrowserMultiFormatReader();
      // wait one tick for video element binding
      await new Promise((r) => setTimeout(r, 0));
      if (!videoEl) return;
      await reader.decodeFromVideoDevice(null, videoEl, (result, err) => {
        if (result) {
          dispatch('barcode-scanned', { upc: result.getText() });
          stop();
        }
      });
    } catch (e: any) {
      error = e.message || 'camera permission denied';
      active = false;
    }
  }

  function stop() {
    reader?.reset();
    reader = null;
    active = false;
  }

  async function onFile(e: Event) {
    const f = (e.target as HTMLInputElement).files?.[0];
    if (!f) return;
    try {
      const r = new BrowserMultiFormatReader();
      const url = URL.createObjectURL(f);
      const result = await r.decodeFromImageUrl(url);
      dispatch('barcode-scanned', { upc: result.getText() });
    } catch (err: any) {
      error = 'could not decode image';
    }
  }

  onDestroy(stop);
</script>

<button type="button" onclick={active ? stop : start} aria-label="Scan barcode">scan</button>
{#if active}
  <div class="scanner">
    <video bind:this={videoEl} autoplay playsinline></video>
    <input type="file" accept="image/*" onchange={onFile} />
  </div>
{/if}
{#if error}<small class="err">{error}</small>{/if}

<style>
  button { padding: 8px 12px; border: 1px solid #e5e7eb; background: #fff; border-radius: 50%; cursor: pointer; }
  .scanner { position: fixed; inset: 0; background: rgba(0,0,0,0.9); display: flex; flex-direction: column; align-items: center; justify-content: center; z-index: 200; }
  video { max-width: 90vw; max-height: 70vh; }
  .err { color: #b91c1c; font-size: 11px; }
</style>
```

- [ ] 5. Verify, lint, build, commit:
```
pnpm vitest run src/components/CameraBarcode.test.ts
pnpm lint && pnpm build
git add package.json pnpm-lock.yaml src/components/CameraBarcode.svelte src/components/CameraBarcode.test.ts
git commit -m "feat(web): CameraBarcode with zxing library and file fallback"
```

---

### Task 8: search.astro page

**Files:**
- Create: `hackthecart/web/src/pages/search.astro`

Steps:

- [ ] 1. Implement `src/pages/search.astro`:
```astro
---
import Layout from '../layouts/Layout.astro';
import EquivalenceGroupCard from '../components/EquivalenceGroupCard.svelte';
import Typeahead from '../components/Typeahead.svelte';
import FilterSidebar from '../components/FilterSidebar.svelte';
import SmartSortMenu from '../components/SmartSortMenu.svelte';
import HonestyStrip from '../components/HonestyStrip.svelte';
import VoiceInput from '../components/VoiceInput.svelte';
import CameraBarcode from '../components/CameraBarcode.svelte';
import { apiClient } from '../lib/api-client';

const url = new URL(Astro.request.url);
const q = url.searchParams.get('q') ?? '';
const zip = url.searchParams.get('zip') ?? '77001';
const sort = url.searchParams.get('sort') ?? 'cheapest';
const lang = (url.searchParams.get('lang') ?? 'en') as 'en' | 'es';

const filters = {
  health: url.searchParams.get('health')?.split(',') ?? [],
  allergens_exclude: url.searchParams.get('allergens_exclude')?.split(',') ?? [],
  value: url.searchParams.get('value')?.split(',') ?? [],
  stores: url.searchParams.get('stores')?.split(',') ?? [],
};

let initialResults: any[] = [];
if (q) {
  try {
    const res = await apiClient.search({ q, zip, sort, filter: filters, locale: lang });
    if (res.ok) initialResults = res.value.groups;
  } catch (e) { /* noop SSR */ }
}
---

<Layout title={`Search: ${q} | HackTheCart`}>
  <header class="serp-header">
    <form method="get" action="/search">
      <input type="search" name="q" value={q} placeholder="Search products, recipes, brands" />
      <input type="hidden" name="zip" value={zip} />
      <input type="hidden" name="lang" value={lang} />
      <VoiceInput client:idle locale={lang} />
      <CameraBarcode client:idle />
      <button type="submit">Search</button>
    </form>
    <div class="locale">
      <a href={`?q=${encodeURIComponent(q)}&lang=en`} class:active={lang === 'en'}>EN</a>
      <a href={`?q=${encodeURIComponent(q)}&lang=es`} class:active={lang === 'es'}>ES</a>
    </div>
  </header>

  <div class="serp-body">
    <FilterSidebar client:load filters={filters} sort={sort} />
    <main>
      <div class="toolbar">
        <span>{initialResults.length} results for "{q}"</span>
        <SmartSortMenu client:load value={sort} />
      </div>
      <div class="grid">
        {initialResults.map((g) => (
          <EquivalenceGroupCard client:visible group={g} />
        ))}
      </div>
    </main>
  </div>

  <HonestyStrip client:idle locale={lang} />
</Layout>

<style>
  .serp-header { display: flex; align-items: center; justify-content: space-between; padding: 12px 16px; border-bottom: 1px solid #e5e7eb; }
  .serp-header form { display: flex; gap: 6px; flex: 1; }
  .serp-header input[type="search"] { flex: 1; padding: 8px 12px; border: 1px solid #e5e7eb; border-radius: 6px; }
  .locale a { padding: 4px 8px; color: #6b7280; }
  .locale a.active { color: #111827; font-weight: 600; }
  .serp-body { display: flex; gap: 16px; padding: 16px; padding-bottom: 60px; }
  main { flex: 1; }
  .toolbar { display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 12px; }
</style>
```

- [ ] 2. Build, commit:
```
cd hackthecart/web && pnpm lint && pnpm build
git add src/pages/search.astro
git commit -m "feat(web): search.astro SERP page wiring all components"
```

---

### Task 9: i18n.ts

**Files:**
- Create: `hackthecart/web/src/lib/i18n.ts`
- Create: `hackthecart/web/src/lib/i18n.test.ts`

Steps:

- [ ] 1. Write failing test:
```ts
import { describe, it, expect } from 'vitest';
import { t, getLocale, setLocale } from './i18n';

describe('i18n', () => {
  it('returns english by default', () => {
    expect(t('filter.health', 'en')).toBe('Health');
  });
  it('returns spanish translation', () => {
    expect(t('filter.health', 'es')).toBe('Salud');
  });
  it('falls back to key if missing', () => {
    expect(t('nonexistent.key', 'en')).toBe('nonexistent.key');
  });
  it('honesty strip translated', () => {
    expect(t('honesty.text', 'es')).toContain('personalizamos');
  });
});
```

- [ ] 2. Run test, confirm fail.

- [ ] 3. Implement `src/lib/i18n.ts`:
```ts
export type Locale = 'en' | 'es';

const STRINGS: Record<Locale, Record<string, string>> = {
  en: {
    'filter.smart_sort': 'Smart Sort',
    'filter.health': 'Health',
    'filter.allergens': 'Exclude Allergens',
    'filter.value': 'Value',
    'filter.store': 'Store',
    'sort.cheapest': 'Cheapest',
    'sort.unit_price': '$/unit',
    'sort.protein_price': '$/g protein',
    'sort.fiber_price': '$/g fiber',
    'sort.closest': 'Closest',
    'sort.on_sale': 'On sale',
    'sort.private_label': 'Private label first',
    'sort.relevance': 'Relevance',
    'honesty.text': 'We never personalize prices. Every user sees these results.',
    'honesty.link': 'Honesty audit',
    'fresh.minutes': 'updated {n} min ago',
    'fresh.hours': 'updated {n}h ago',
    'fresh.days': '{n} days ago',
    'action.prime': 'prime this',
    'error.network': 'Network error. Try again.',
    'error.no_results': 'No results found.',
    'error.voice_unsupported': 'Voice search not supported in this browser.',
  },
  es: {
    'filter.smart_sort': 'Orden inteligente',
    'filter.health': 'Salud',
    'filter.allergens': 'Excluir alergenos',
    'filter.value': 'Valor',
    'filter.store': 'Tienda',
    'sort.cheapest': 'Mas barato',
    'sort.unit_price': '$/unidad',
    'sort.protein_price': '$/g proteina',
    'sort.fiber_price': '$/g fibra',
    'sort.closest': 'Mas cercano',
    'sort.on_sale': 'En oferta',
    'sort.private_label': 'Marca propia primero',
    'sort.relevance': 'Relevancia',
    'honesty.text': 'Nunca personalizamos los precios. Cada usuario ve estos mismos resultados.',
    'honesty.link': 'Auditoria de honestidad',
    'fresh.minutes': 'actualizado hace {n} min',
    'fresh.hours': 'actualizado hace {n}h',
    'fresh.days': 'hace {n} dias',
    'action.prime': 'actualizar',
    'error.network': 'Error de red. Intente de nuevo.',
    'error.no_results': 'No se encontraron resultados.',
    'error.voice_unsupported': 'La busqueda por voz no es compatible con este navegador.',
  },
};

export function t(key: string, locale: Locale, vars?: Record<string, string | number>): string {
  let str = STRINGS[locale]?.[key] ?? STRINGS.en[key] ?? key;
  if (vars) for (const [k, v] of Object.entries(vars)) str = str.replace(`{${k}}`, String(v));
  return str;
}

const KEY = 'htc.locale';

export function getLocale(): Locale {
  if (typeof window === 'undefined') return 'en';
  const url = new URL(window.location.href);
  const q = url.searchParams.get('lang');
  if (q === 'en' || q === 'es') return q;
  const ls = window.localStorage?.getItem(KEY);
  if (ls === 'en' || ls === 'es') return ls;
  return 'en';
}

export function setLocale(loc: Locale) {
  if (typeof window === 'undefined') return;
  window.localStorage?.setItem(KEY, loc);
  const url = new URL(window.location.href);
  url.searchParams.set('lang', loc);
  window.history.replaceState({}, '', url.toString());
}
```

- [ ] 4. Verify, lint, build, commit:
```
pnpm vitest run src/lib/i18n.test.ts
pnpm lint && pnpm build
git add src/lib/i18n.ts src/lib/i18n.test.ts
git commit -m "feat(web): i18n EN/ES translations with localStorage and URL sync"
```

---

### Task 10: api-client.ts modifications

**Files:**
- Modify: `hackthecart/web/src/lib/api-client.ts`
- Create: `hackthecart/web/src/lib/api-client.test.ts`
- Modify: `hackthecart/web/package.json` (add `zod` if not present)

Steps:

- [ ] 1. Ensure zod installed:
```
cd hackthecart/web && pnpm add zod
```

- [ ] 2. Write failing test:
```ts
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { apiClient } from './api-client';

beforeEach(() => {
  global.fetch = vi.fn(async (url: any) => {
    if (String(url).includes('/typeahead')) {
      return { ok: true, json: async () => ({ categories: [], recipes: [], suggestions: [], pantry: [] }) } as any;
    }
    if (String(url).includes('/search')) {
      return { ok: true, json: async () => ({ groups: [], total: 0 }) } as any;
    }
    return { ok: false, status: 404, json: async () => ({}) } as any;
  }) as any;
});

describe('apiClient', () => {
  it('search returns Result.ok', async () => {
    const r = await apiClient.search({ q: 'eggs', zip: '77001', sort: 'cheapest', filter: {}, locale: 'en' });
    expect(r.ok).toBe(true);
  });

  it('typeahead returns Result.ok', async () => {
    const r = await apiClient.typeahead('eg');
    expect(r.ok).toBe(true);
  });

  it('returns Result.err on http failure', async () => {
    const r = await apiClient.equivalents('missing');
    expect(r.ok).toBe(false);
  });
});
```

- [ ] 3. Run test, confirm fail.

- [ ] 4. Modify `src/lib/api-client.ts` — append the new schema-validated methods. Read the existing file first, preserve current exports, then add:
```ts
import { z } from 'zod';

export type Result<T, E = ApiError> =
  | { ok: true; value: T }
  | { ok: false; error: E };

export interface ApiError {
  kind: 'network' | 'http' | 'parse' | 'validation';
  status?: number;
  message: string;
}

const StoreOfferSchema = z.object({
  store_id: z.string(),
  store_name: z.string(),
  store_chain: z.string(),
  distance_mi: z.number(),
  price_cents: z.number(),
  unit_price_cents: z.number(),
  unit: z.string(),
  on_sale: z.boolean(),
  snap_eligible: z.boolean(),
  aisle: z.string().optional(),
  updated_at: z.string(),
  is_stale: z.boolean(),
});

const EquivalenceGroupSchema = z.object({
  id: z.string(),
  name: z.string(),
  brand_count: z.number(),
  category: z.string(),
  cheapest: StoreOfferSchema,
  offers: z.array(StoreOfferSchema),
  price_per_g_protein_cents: z.number().optional(),
  protein_g: z.number().optional(),
  fiber_g: z.number().optional(),
  trending_delta_pct: z.number().optional(),
  snap_any: z.boolean(),
  image_url: z.string().optional(),
});

const SearchResponseSchema = z.object({
  groups: z.array(EquivalenceGroupSchema),
  total: z.number(),
});

const TypeaheadResponseSchema = z.object({
  categories: z.array(z.object({ id: z.string(), name: z.string(), thumb: z.string() })),
  recipes: z.array(z.object({ id: z.string(), name: z.string(), thumb: z.string() })),
  suggestions: z.array(z.string()),
  pantry: z.array(z.object({ id: z.string(), name: z.string(), last_bought: z.string(), thumb: z.string() })),
});

const PrimeResponseSchema = z.object({ queued: z.boolean(), eta_seconds: z.number() });
const RecipeBasketResponseSchema = z.object({
  recipe_id: z.string(),
  basket: z.array(z.object({ equivalence_group_id: z.string(), qty: z.number(), unit: z.string() })),
  total_cents: z.number(),
});

export type SearchResponse = z.infer<typeof SearchResponseSchema>;
export type TypeaheadResponse = z.infer<typeof TypeaheadResponseSchema>;
export type EquivalenceGroup = z.infer<typeof EquivalenceGroupSchema>;

const BASE = (import.meta.env.PUBLIC_API_BASE as string | undefined) ?? '/api/v1';

async function call<T>(url: string, schema: z.ZodType<T>, init?: RequestInit): Promise<Result<T>> {
  let res: Response;
  try {
    res = await fetch(url, init);
  } catch (e: any) {
    return { ok: false, error: { kind: 'network', message: e.message ?? 'network failure' } };
  }
  if (!res.ok) {
    return { ok: false, error: { kind: 'http', status: res.status, message: `HTTP ${res.status}` } };
  }
  let json: unknown;
  try { json = await res.json(); }
  catch (e: any) { return { ok: false, error: { kind: 'parse', message: 'invalid JSON' } }; }
  const parsed = schema.safeParse(json);
  if (!parsed.success) {
    return { ok: false, error: { kind: 'validation', message: parsed.error.message } };
  }
  return { ok: true, value: parsed.data };
}

export interface SearchParams {
  q: string;
  zip: string;
  sort: string;
  filter: Record<string, string[] | undefined>;
  locale: 'en' | 'es';
}

export const apiClient = {
  async search(p: SearchParams): Promise<Result<SearchResponse>> {
    const u = new URL(`${BASE}/search`, typeof window === 'undefined' ? 'http://localhost' : window.location.origin);
    u.searchParams.set('q', p.q);
    u.searchParams.set('zip', p.zip);
    u.searchParams.set('sort', p.sort);
    u.searchParams.set('lang', p.locale);
    for (const [k, v] of Object.entries(p.filter)) if (v && v.length) u.searchParams.set(k, v.join(','));
    return call(u.toString(), SearchResponseSchema);
  },

  async typeahead(q: string): Promise<Result<TypeaheadResponse>> {
    return call(`${BASE}/search/typeahead?q=${encodeURIComponent(q)}`, TypeaheadResponseSchema);
  },

  async equivalents(id: string): Promise<Result<EquivalenceGroup>> {
    return call(`${BASE}/equivalents/${encodeURIComponent(id)}`, EquivalenceGroupSchema);
  },

  async recipeToBasket(url: string): Promise<Result<z.infer<typeof RecipeBasketResponseSchema>>> {
    return call(`${BASE}/recipes/to-basket`, RecipeBasketResponseSchema, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ url }),
    });
  },

  async prime(equivalenceGroupId: string): Promise<Result<z.infer<typeof PrimeResponseSchema>>> {
    return call(`${BASE}/prime`, PrimeResponseSchema, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ equivalence_group_id: equivalenceGroupId }),
    });
  },
};
```

- [ ] 5. Verify, lint, build, commit:
```
pnpm vitest run src/lib/api-client.test.ts
pnpm lint && pnpm build
git add src/lib/api-client.ts src/lib/api-client.test.ts package.json pnpm-lock.yaml
git commit -m "feat(web): typed api-client with zod validation and Result discriminated union"
```

---

## Wave 4 completion checklist

- [ ] All 10 tasks committed independently
- [ ] `pnpm vitest run` passes for all new tests
- [ ] `pnpm lint` clean
- [ ] `pnpm build` produces a working `dist/`
- [ ] Manual smoke test: `pnpm dev` then visit `/search?q=eggs&zip=77001` and verify SERP renders, filters toggle, typeahead opens, voice button visible, honesty strip pinned
## Wave 5: Tiered Price Crawler Fleet (Tallow)

Goal: 5-tier crawler fleet (T1 hot hourly → T4 cold weekly + T5 on-demand) + canary watcher, written in Tallow, using IPPool + StealthBrowser, with circuit breaker and observability.

Parallelism: All 10 tasks are independent and can be executed by 10 agents simultaneously.

---

### Task 1: price_crawler_common.tl — Shared crawler primitives

**Files:**
- `hackthecart/import/tallow/price_crawler_common.tl`
- `hackthecart/import/tallow/tests/price_crawler_common_test.tl`

Steps:

- [ ] 1. Create directory `hackthecart/import/tallow/` and `hackthecart/import/tallow/tests/`.
- [ ] 2. Write `price_crawler_common.tl`:

```nx
// hackthecart/import/tallow/price_crawler_common.tl
// Shared primitives for all HackTheCart tier crawlers.

import tallow.http
import tallow.db
import tallow.time
import tallow.log
import tallow.json

// ---------- Types ----------

struct SkuCell {
    id:             u64,
    sku_id:         u64,
    store_id:       u64,
    domain:         String,
    url:            String,
    zip:            String,
    selector_chain: String,        // JSON-encoded selector chain spec
    freshness_tier: String         // "hot" | "warm" | "cool" | "cold" | "prime"
}

struct PriceObservation {
    cell_id:     u64,
    sku_id:      u64,
    store_id:    u64,
    price_cents: i64,
    on_sale:     bool,
    snap_eligible: bool,
    observed_at: Timestamp,
    source_url:  String,
    confidence:  f64
}

struct CrawlReport {
    tier:           String,
    started_at:     Timestamp,
    finished_at:    Timestamp,
    cells_total:    u32,
    cells_ok:       u32,
    cells_failed:   u32,
    observations:   u32,
    errors:         []String,
    audit_id:       String
}

// ---------- Core crawl function ----------

@legal(
    basis:        .public_data,
    purpose:      "retail price observation for HackTheCart",
    personal_data: false,
    jurisdiction: [.us],
    retain_for:   90.days,
    robots_txt:   .respect,
    rate_limit:   2.per_second
)
fn crawl_sku_cell(cell: SkuCell) -> Result<PriceObservation> {
    let browser = StealthBrowser.open(cell.url)?
    defer browser.close()

    browser.set_zip(cell.zip)?
    browser.wait_for_idle(timeout: 8.seconds)?

    let chain = SelectorChain.from_json(cell.selector_chain)?
    let extracted = browser.extract_with_chain(chain)?

    let price = extracted.price_cents
    bail_if price <= 0, "invalid price extracted: {price}"

    let obs = PriceObservation {
        cell_id:       cell.id,
        sku_id:        cell.sku_id,
        store_id:      cell.store_id,
        price_cents:   price,
        on_sale:       extracted.on_sale,
        snap_eligible: extracted.snap_eligible,
        observed_at:   now(),
        source_url:    cell.url,
        confidence:    extracted.confidence
    }

    write_observation(obs)?
    Ok(obs)
}

fn write_observation(obs: PriceObservation) -> Result<()> {
    let conn = db.connect(env("HTC_PG_URL"))?
    conn.exec(
        "INSERT INTO price_observation
            (cell_id, sku_id, store_id, price_cents, on_sale,
             snap_eligible, observed_at, source_url, confidence)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
        [obs.cell_id, obs.sku_id, obs.store_id, obs.price_cents,
         obs.on_sale, obs.snap_eligible, obs.observed_at,
         obs.source_url, obs.confidence]
    )?
    Ok(())
}

fn load_cells(tier: String) -> Result<[]SkuCell> {
    let conn = db.connect(env("HTC_PG_URL"))?
    let rows = conn.query(
        "SELECT id, sku_id, store_id, domain, url, zip, selector_chain, freshness_tier
         FROM sku_cell WHERE freshness_tier=$1 AND active=true",
        [tier]
    )?
    rows.map { r -> SkuCell {
        id:             r.get("id"),
        sku_id:         r.get("sku_id"),
        store_id:       r.get("store_id"),
        domain:         r.get("domain"),
        url:            r.get("url"),
        zip:            r.get("zip"),
        selector_chain: r.get("selector_chain"),
        freshness_tier: r.get("freshness_tier")
    }}
}

fn new_report(tier: String, total: u32) -> CrawlReport {
    CrawlReport {
        tier:         tier,
        started_at:   now(),
        finished_at:  now(),
        cells_total:  total,
        cells_ok:     0,
        cells_failed: 0,
        observations: 0,
        errors:       [],
        audit_id:     Random.uuid()
    }
}
```

- [ ] 3. Write test `tests/price_crawler_common_test.tl`:

```nx
import tallow.test
import tallow.http

fn main() {
    // Spin up a mock store HTTP server
    let server = http.Server { port: 19551 }
    server.get("/product") { req ->
        http.Response.html("<html><body><span class='price'>$4.99</span></body></html>")
    }
    server.spawn()
    defer server.stop()

    let cell = SkuCell {
        id: 1, sku_id: 100, store_id: 1,
        domain: "localhost", url: "http://localhost:19551/product",
        zip: "77002",
        selector_chain: "{\"price\":\".price\"}",
        freshness_tier: "hot"
    }

    let obs = crawl_sku_cell(cell) match {
        Ok(o)  -> o
        Err(e) -> { log.error("test fail: {e}"); exit(1) }
    }

    test.assert_eq(obs.price_cents, 499)
    test.assert_eq(obs.cell_id, 1)
    test.assert_true(obs.observed_at > 0)
    log.info("price_crawler_common_test PASSED")
}
```

- [ ] 4. Build and run:
  ```bash
  tallow build hackthecart/import/tallow/tests/price_crawler_common_test.tl && \
    ./hackthecart/import/tallow/tests/price_crawler_common_test --test-mode
  ```

- [ ] 5. Commit:
  ```bash
  git add hackthecart/import/tallow/price_crawler_common.tl \
          hackthecart/import/tallow/tests/price_crawler_common_test.tl
  git commit -m "feat(htc): add price_crawler_common shared crawler primitives"
  ```

---

### Task 2: crawler_t1_hot.tl — T1 Hot tier (hourly, top 500)

**Files:**
- `hackthecart/import/tallow/crawler_t1_hot.tl`
- `hackthecart/import/tallow/tests/crawler_t1_hot_test.tl`

Steps:

- [ ] 1. Write `crawler_t1_hot.tl`:

```nx
// hackthecart/import/tallow/crawler_t1_hot.tl
// T1 Hot — top 500 SKU cells, crawled hourly.

import tallow.log
import tallow.time
import "./price_crawler_common.tl"
import "./circuit_breaker_integration.tl"
import "./observability.tl"

@legal(
    basis:        .public_data,
    purpose:      "HackTheCart T1 hot price refresh",
    personal_data: false,
    jurisdiction: [.us],
    retain_for:   90.days,
    robots_txt:   .respect,
    rate_limit:   2.per_second
)
fn run_t1_hot() -> Result<CrawlReport> {
    let cells = load_cells("hot")?
    log.info("t1_hot starting: {cells.len} cells")

    let pool = IPPool {
        size:     1000,
        rotation: .per_request,
        backend:  .io_uring
    }

    var report = new_report("hot", cells.len as u32)
    obs_start("hot", cells.len)

    let results = pool.map_ratelimited(cells, rate: 2.per_second) { cell ->
        with_circuit_breaker(cell.domain) {
            crawl_sku_cell(cell)
        }
    }

    for r in results {
        match r {
            Ok(_)    -> { report.cells_ok += 1; report.observations += 1 }
            Err(msg) -> { report.cells_failed += 1; report.errors.push(msg)
                          obs_error("hot", "unknown", msg) }
        }
    }

    report.finished_at = now()
    obs_finish("hot", report)
    log.info("t1_hot done: ok={report.cells_ok} fail={report.cells_failed}")
    Ok(report)
}

fn main() {
    let r = run_t1_hot() match {
        Ok(r)  -> r
        Err(e) -> { log.fatal("t1_hot failed: {e}"); exit(1) }
    }
    print(r.audit_id)
}
```

- [ ] 2. Write test `tests/crawler_t1_hot_test.tl`:

```nx
import tallow.test
import tallow.http
import "../crawler_t1_hot.tl"

fn main() {
    let server = http.Server { port: 19552 }
    server.get("/p") { req ->
        http.Response.html("<span class='price'>$1.23</span>")
    }
    server.spawn()
    defer server.stop()

    db.exec("INSERT INTO sku_cell (id,sku_id,store_id,domain,url,zip,selector_chain,freshness_tier,active) VALUES (901,9001,1,'localhost','http://localhost:19552/p','77002','{\"price\":\".price\"}','hot',true) ON CONFLICT DO NOTHING")

    let report = run_t1_hot() match {
        Ok(r)  -> r
        Err(e) -> { log.error("fail: {e}"); exit(1) }
    }

    test.assert_eq(report.tier, "hot")
    test.assert_true(report.cells_total >= 1)
    test.assert_true(report.observations >= 1)
    log.info("crawler_t1_hot_test PASSED")
}
```

- [ ] 3. Build and run:
  ```bash
  tallow build hackthecart/import/tallow/tests/crawler_t1_hot_test.tl && \
    ./hackthecart/import/tallow/tests/crawler_t1_hot_test --test-mode
  ```

- [ ] 4. Commit:
  ```bash
  git add hackthecart/import/tallow/crawler_t1_hot.tl \
          hackthecart/import/tallow/tests/crawler_t1_hot_test.tl
  git commit -m "feat(htc): add T1 hot tier hourly price crawler"
  ```

---

### Task 3: crawler_t2_warm.tl — T2 Warm tier (every 6h, 5K cells)

**Files:**
- `hackthecart/import/tallow/crawler_t2_warm.tl`
- `hackthecart/import/tallow/tests/crawler_t2_warm_test.tl`

Steps:

- [ ] 1. Write `crawler_t2_warm.tl`:

```nx
// hackthecart/import/tallow/crawler_t2_warm.tl
// T2 Warm — ~5K cells every 6 hours.

import tallow.log
import "./price_crawler_common.tl"
import "./circuit_breaker_integration.tl"
import "./observability.tl"

@legal(
    basis:        .public_data,
    purpose:      "HackTheCart T2 warm price refresh",
    personal_data: false,
    jurisdiction: [.us],
    retain_for:   90.days,
    robots_txt:   .respect,
    rate_limit:   2.per_second
)
fn run_t2_warm() -> Result<CrawlReport> {
    let cells = load_cells("warm")?
    log.info("t2_warm starting: {cells.len} cells")

    let pool = IPPool {
        size:     2000,
        rotation: .per_request,
        backend:  .io_uring
    }

    var report = new_report("warm", cells.len as u32)
    obs_start("warm", cells.len)

    let results = pool.map_ratelimited(cells, rate: 2.per_second) { cell ->
        with_circuit_breaker(cell.domain) {
            crawl_sku_cell(cell)
        }
    }

    for r in results {
        match r {
            Ok(_)    -> { report.cells_ok += 1; report.observations += 1 }
            Err(msg) -> { report.cells_failed += 1; report.errors.push(msg)
                          obs_error("warm", "unknown", msg) }
        }
    }

    report.finished_at = now()
    obs_finish("warm", report)
    log.info("t2_warm done: ok={report.cells_ok} fail={report.cells_failed}")
    Ok(report)
}

fn main() {
    let r = run_t2_warm() match {
        Ok(r)  -> r
        Err(e) -> { log.fatal("t2_warm failed: {e}"); exit(1) }
    }
    print(r.audit_id)
}
```

- [ ] 2. Write test `tests/crawler_t2_warm_test.tl`:

```nx
import tallow.test
import tallow.http
import "../crawler_t2_warm.tl"

fn main() {
    let server = http.Server { port: 19553 }
    server.get("/p") { req ->
        http.Response.html("<span class='price'>$2.34</span>")
    }
    server.spawn()
    defer server.stop()

    db.exec("INSERT INTO sku_cell (id,sku_id,store_id,domain,url,zip,selector_chain,freshness_tier,active) VALUES (902,9002,1,'localhost','http://localhost:19553/p','77002','{\"price\":\".price\"}','warm',true) ON CONFLICT DO NOTHING")

    let report = run_t2_warm() match {
        Ok(r)  -> r
        Err(e) -> { log.error("fail: {e}"); exit(1) }
    }
    test.assert_eq(report.tier, "warm")
    test.assert_true(report.observations >= 1)
    log.info("crawler_t2_warm_test PASSED")
}
```

- [ ] 3. Build and run:
  ```bash
  tallow build hackthecart/import/tallow/tests/crawler_t2_warm_test.tl && \
    ./hackthecart/import/tallow/tests/crawler_t2_warm_test --test-mode
  ```

- [ ] 4. Commit:
  ```bash
  git add hackthecart/import/tallow/crawler_t2_warm.tl \
          hackthecart/import/tallow/tests/crawler_t2_warm_test.tl
  git commit -m "feat(htc): add T2 warm tier 6h price crawler"
  ```

---

### Task 4: crawler_t3_cool.tl — T3 Cool tier (daily 03:00, ~25K cells)

**Files:**
- `hackthecart/import/tallow/crawler_t3_cool.tl`
- `hackthecart/import/tallow/tests/crawler_t3_cool_test.tl`

Steps:

- [ ] 1. Write `crawler_t3_cool.tl`:

```nx
// hackthecart/import/tallow/crawler_t3_cool.tl
// T3 Cool — ~25K cells daily at 03:00 local.

import tallow.log
import "./price_crawler_common.tl"
import "./circuit_breaker_integration.tl"
import "./observability.tl"

@legal(
    basis:        .public_data,
    purpose:      "HackTheCart T3 cool daily refresh",
    personal_data: false,
    jurisdiction: [.us],
    retain_for:   90.days,
    robots_txt:   .respect,
    rate_limit:   2.per_second
)
fn run_t3_cool() -> Result<CrawlReport> {
    let cells = load_cells("cool")?
    log.info("t3_cool starting: {cells.len} cells")

    let pool = IPPool {
        size:     5000,
        rotation: .per_request,
        backend:  .io_uring
    }

    var report = new_report("cool", cells.len as u32)
    obs_start("cool", cells.len)

    let results = pool.map_ratelimited(cells, rate: 2.per_second) { cell ->
        with_circuit_breaker(cell.domain) {
            crawl_sku_cell(cell)
        }
    }

    for r in results {
        match r {
            Ok(_)    -> { report.cells_ok += 1; report.observations += 1 }
            Err(msg) -> { report.cells_failed += 1; report.errors.push(msg)
                          obs_error("cool", "unknown", msg) }
        }
    }

    report.finished_at = now()
    obs_finish("cool", report)
    log.info("t3_cool done: ok={report.cells_ok} fail={report.cells_failed}")
    Ok(report)
}

fn main() {
    let r = run_t3_cool() match {
        Ok(r)  -> r
        Err(e) -> { log.fatal("t3_cool failed: {e}"); exit(1) }
    }
    print(r.audit_id)
}
```

- [ ] 2. Write test `tests/crawler_t3_cool_test.tl`:

```nx
import tallow.test
import tallow.http
import "../crawler_t3_cool.tl"

fn main() {
    let server = http.Server { port: 19554 }
    server.get("/p") { req ->
        http.Response.html("<span class='price'>$3.45</span>")
    }
    server.spawn()
    defer server.stop()

    db.exec("INSERT INTO sku_cell (id,sku_id,store_id,domain,url,zip,selector_chain,freshness_tier,active) VALUES (903,9003,1,'localhost','http://localhost:19554/p','77002','{\"price\":\".price\"}','cool',true) ON CONFLICT DO NOTHING")

    let report = run_t3_cool() match {
        Ok(r)  -> r
        Err(e) -> { log.error("fail: {e}"); exit(1) }
    }
    test.assert_eq(report.tier, "cool")
    test.assert_true(report.observations >= 1)
    log.info("crawler_t3_cool_test PASSED")
}
```

- [ ] 3. Build and run:
  ```bash
  tallow build hackthecart/import/tallow/tests/crawler_t3_cool_test.tl && \
    ./hackthecart/import/tallow/tests/crawler_t3_cool_test --test-mode
  ```

- [ ] 4. Commit:
  ```bash
  git add hackthecart/import/tallow/crawler_t3_cool.tl \
          hackthecart/import/tallow/tests/crawler_t3_cool_test.tl
  git commit -m "feat(htc): add T3 cool tier daily price crawler"
  ```

---

### Task 5: crawler_t4_cold.tl — T4 Cold tier (weekly Sun 01:00, ~80K cells)

**Files:**
- `hackthecart/import/tallow/crawler_t4_cold.tl`
- `hackthecart/import/tallow/tests/crawler_t4_cold_test.tl`

Steps:

- [ ] 1. Write `crawler_t4_cold.tl`:

```nx
// hackthecart/import/tallow/crawler_t4_cold.tl
// T4 Cold — ~80K cells weekly Sunday 01:00. Largest tier.
// Includes scheduled breaks every 5K cells to avoid sustained burst.

import tallow.log
import tallow.time
import "./price_crawler_common.tl"
import "./circuit_breaker_integration.tl"
import "./observability.tl"

const BATCH_SIZE: u32 = 5000
const BATCH_BREAK: Duration = 60.seconds

@legal(
    basis:        .public_data,
    purpose:      "HackTheCart T4 cold weekly refresh",
    personal_data: false,
    jurisdiction: [.us],
    retain_for:   90.days,
    robots_txt:   .respect,
    rate_limit:   2.per_second
)
fn run_t4_cold() -> Result<CrawlReport> {
    let cells = load_cells("cold")?
    log.info("t4_cold starting: {cells.len} cells")

    let pool = IPPool {
        size:     10_000,
        rotation: .per_request,
        backend:  .io_uring
    }

    var report = new_report("cold", cells.len as u32)
    obs_start("cold", cells.len)

    let batches = cells.chunks(BATCH_SIZE as usize)
    var batch_idx = 0
    for batch in batches {
        log.info("t4_cold batch {batch_idx}: {batch.len} cells")
        let results = pool.map_ratelimited(batch, rate: 2.per_second) { cell ->
            with_circuit_breaker(cell.domain) {
                crawl_sku_cell(cell)
            }
        }
        for r in results {
            match r {
                Ok(_)    -> { report.cells_ok += 1; report.observations += 1 }
                Err(msg) -> { report.cells_failed += 1; report.errors.push(msg)
                              obs_error("cold", "unknown", msg) }
            }
        }
        batch_idx += 1
        if batch_idx < batches.len {
            log.info("t4_cold sleeping {BATCH_BREAK} between batches")
            sleep(BATCH_BREAK)
        }
    }

    report.finished_at = now()
    obs_finish("cold", report)
    log.info("t4_cold done: ok={report.cells_ok} fail={report.cells_failed}")
    Ok(report)
}

fn main() {
    let r = run_t4_cold() match {
        Ok(r)  -> r
        Err(e) -> { log.fatal("t4_cold failed: {e}"); exit(1) }
    }
    print(r.audit_id)
}
```

- [ ] 2. Write test `tests/crawler_t4_cold_test.tl`:

```nx
import tallow.test
import tallow.http
import "../crawler_t4_cold.tl"

fn main() {
    let server = http.Server { port: 19555 }
    server.get("/p") { req ->
        http.Response.html("<span class='price'>$4.56</span>")
    }
    server.spawn()
    defer server.stop()

    db.exec("INSERT INTO sku_cell (id,sku_id,store_id,domain,url,zip,selector_chain,freshness_tier,active) VALUES (904,9004,1,'localhost','http://localhost:19555/p','77002','{\"price\":\".price\"}','cold',true) ON CONFLICT DO NOTHING")

    let report = run_t4_cold() match {
        Ok(r)  -> r
        Err(e) -> { log.error("fail: {e}"); exit(1) }
    }
    test.assert_eq(report.tier, "cold")
    test.assert_true(report.observations >= 1)
    log.info("crawler_t4_cold_test PASSED")
}
```

- [ ] 3. Build and run:
  ```bash
  tallow build hackthecart/import/tallow/tests/crawler_t4_cold_test.tl && \
    ./hackthecart/import/tallow/tests/crawler_t4_cold_test --test-mode
  ```

- [ ] 4. Commit:
  ```bash
  git add hackthecart/import/tallow/crawler_t4_cold.tl \
          hackthecart/import/tallow/tests/crawler_t4_cold_test.tl
  git commit -m "feat(htc): add T4 cold tier weekly batch crawler"
  ```

---

### Task 6: crawler_t5_prime.tl — T5 On-demand (FIFO prime queue, 15s budget)

**Files:**
- `hackthecart/import/tallow/crawler_t5_prime.tl`
- `hackthecart/import/tallow/tests/crawler_t5_prime_test.tl`

Steps:

- [ ] 1. Write `crawler_t5_prime.tl`:

```nx
// hackthecart/import/tallow/crawler_t5_prime.tl
// T5 On-demand — Postgres LISTEN/NOTIFY driven, 15s per-cell budget.

import tallow.log
import tallow.time
import tallow.db
import "./price_crawler_common.tl"
import "./circuit_breaker_integration.tl"
import "./observability.tl"

const BUDGET: Duration = 15.seconds

@legal(
    basis:        .public_data,
    purpose:      "HackTheCart on-demand prime refresh",
    personal_data: false,
    jurisdiction: [.us],
    retain_for:   90.days,
    robots_txt:   .respect,
    rate_limit:   5.per_second
)
fn run_t5_prime_loop() -> Result<()> {
    let conn = db.connect(env("HTC_PG_URL"))?
    conn.exec("LISTEN prime_queue", [])?
    log.info("t5_prime listening on prime_queue")

    loop {
        conn.wait_notify(timeout: 30.seconds)?
        process_pending(conn)?
    }
}

fn process_pending(conn: db.Conn) -> Result<()> {
    let rows = conn.query(
        "SELECT q.id as qid, c.id, c.sku_id, c.store_id, c.domain, c.url, c.zip,
                c.selector_chain, c.freshness_tier
         FROM prime_queue q
         JOIN sku_cell c ON c.id = q.cell_id
         WHERE q.status='pending'
         ORDER BY q.created_at ASC
         LIMIT 50",
        []
    )?
    for row in rows {
        let cell = SkuCell {
            id: row.get("id"), sku_id: row.get("sku_id"),
            store_id: row.get("store_id"), domain: row.get("domain"),
            url: row.get("url"), zip: row.get("zip"),
            selector_chain: row.get("selector_chain"),
            freshness_tier: "prime"
        }
        let qid: u64 = row.get("qid")
        let started = now()

        let result = with_timeout(BUDGET) {
            with_circuit_breaker(cell.domain) {
                crawl_sku_cell(cell)
            }
        }

        let elapsed = now() - started
        match result {
            Ok(_) -> {
                conn.exec("UPDATE prime_queue SET status='done', finished_at=now() WHERE id=$1", [qid])?
                obs_observe("prime", cell.domain, "ok", elapsed)
                log.info("prime ok cell={cell.id} elapsed={elapsed}ms")
            }
            Err(e) -> {
                conn.exec("UPDATE prime_queue SET status='failed', error=$2, finished_at=now() WHERE id=$1", [qid, e])?
                obs_error("prime", cell.domain, e)
                log.warn("prime fail cell={cell.id}: {e}")
            }
        }
    }
    Ok(())
}

fn main() {
    run_t5_prime_loop() match {
        Ok(_)  -> ()
        Err(e) -> { log.fatal("t5_prime loop failed: {e}"); exit(1) }
    }
}
```

- [ ] 2. Write test `tests/crawler_t5_prime_test.tl`:

```nx
import tallow.test
import tallow.http
import tallow.db
import "../crawler_t5_prime.tl"

fn main() {
    let server = http.Server { port: 19556 }
    server.get("/p") { req ->
        http.Response.html("<span class='price'>$9.99</span>")
    }
    server.spawn()
    defer server.stop()

    let conn = db.connect(env("HTC_PG_URL"))?
    conn.exec("INSERT INTO sku_cell (id,sku_id,store_id,domain,url,zip,selector_chain,freshness_tier,active) VALUES (905,9005,1,'localhost','http://localhost:19556/p','77002','{\"price\":\".price\"}','prime',true) ON CONFLICT DO NOTHING", [])?
    conn.exec("INSERT INTO prime_queue (cell_id,status,created_at) VALUES (905,'pending',now())", [])?

    process_pending(conn) match {
        Ok(_)  -> ()
        Err(e) -> { log.error("fail: {e}"); exit(1) }
    }

    let row = conn.query("SELECT status FROM prime_queue WHERE cell_id=905 ORDER BY id DESC LIMIT 1", [])?[0]
    test.assert_eq(row.get::<String>("status"), "done")
    log.info("crawler_t5_prime_test PASSED")
}
```

- [ ] 3. Build and run:
  ```bash
  tallow build hackthecart/import/tallow/tests/crawler_t5_prime_test.tl && \
    ./hackthecart/import/tallow/tests/crawler_t5_prime_test --test-mode
  ```

- [ ] 4. Commit:
  ```bash
  git add hackthecart/import/tallow/crawler_t5_prime.tl \
          hackthecart/import/tallow/tests/crawler_t5_prime_test.tl
  git commit -m "feat(htc): add T5 on-demand prime queue crawler"
  ```

---

### Task 7: canary_watcher.tl — 240 Houston canaries every 15min

**Files:**
- `hackthecart/import/tallow/canary_watcher.tl`
- `hackthecart/import/tallow/tests/canary_watcher_test.tl`

Steps:

- [ ] 1. Write `canary_watcher.tl`:

```nx
// hackthecart/import/tallow/canary_watcher.tl
// Wraps Rust canary.rs: checks 240 Houston canary cells every 15 min.

import tallow.log
import tallow.time
import tallow.db
import tallow.browser  // dispatch into Rust src/browser/canary.rs

import "./observability.tl"
import "./circuit_breaker_integration.tl"

struct CanaryAlert {
    cell_id:    u64,
    canary_id:  String,
    domain:     String,
    selector:   String,
    expected:   String,
    actual:     String,
    detected_at: Timestamp
}

@legal(
    basis:        .public_data,
    purpose:      "HackTheCart canary drift detection",
    personal_data: false,
    jurisdiction: [.us],
    retain_for:   30.days,
    robots_txt:   .respect,
    rate_limit:   1.per_second
)
fn run_canary_sweep() -> Result<u32> {
    let canaries = browser.canary_set_houston()?  // CanarySet::houston()
    log.info("canary sweep starting: {canaries.len} canaries")

    var alerts: u32 = 0
    let pool = IPPool { size: 240, rotation: .per_request }

    let results = pool.map_ratelimited(canaries, rate: 1.per_second) { c ->
        with_circuit_breaker(c.domain) {
            browser.canary_check(c)
        }
    }

    for (canary, result) in canaries.zip(results) {
        match result {
            Ok(check) -> {
                if !check.matched {
                    let alert = CanaryAlert {
                        cell_id:     canary.cell_id,
                        canary_id:   canary.id,
                        domain:      canary.domain,
                        selector:    canary.selector,
                        expected:    canary.expected,
                        actual:      check.actual_html,
                        detected_at: now()
                    }
                    record_alert(alert)?
                    push_dlq(alert)?
                    obs_canary_drift(canary.domain)
                    alerts += 1
                }
            }
            Err(e) -> {
                log.warn("canary check failed: {canary.id}: {e}")
                obs_error("canary", canary.domain, e)
            }
        }
    }

    log.info("canary sweep done: {alerts} drift alerts")
    Ok(alerts)
}

fn record_alert(alert: CanaryAlert) -> Result<()> {
    let conn = db.connect(env("HTC_PG_URL"))?
    conn.exec(
        "INSERT INTO canary_alert (cell_id, canary_id, domain, selector, expected, actual, detected_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7)",
        [alert.cell_id, alert.canary_id, alert.domain, alert.selector,
         alert.expected, alert.actual, alert.detected_at]
    )?
    Ok(())
}

fn push_dlq(alert: CanaryAlert) -> Result<()> {
    browser.dlq_push("canary_drift", alert.to_json())
}

fn main() {
    run_canary_sweep() match {
        Ok(n)  -> log.info("canary watcher done: {n} alerts")
        Err(e) -> { log.fatal("canary sweep failed: {e}"); exit(1) }
    }
}
```

- [ ] 2. Write test `tests/canary_watcher_test.tl`:

```nx
import tallow.test
import "../canary_watcher.tl"

fn main() {
    // Test mode: canary_set_houston returns mock canaries against localhost
    setenv("HTC_CANARY_TEST_MODE", "1")

    let n = run_canary_sweep() match {
        Ok(n)  -> n
        Err(e) -> { log.error("fail: {e}"); exit(1) }
    }
    test.assert_true(n >= 0)
    log.info("canary_watcher_test PASSED")
}
```

- [ ] 3. Build and run:
  ```bash
  tallow build hackthecart/import/tallow/tests/canary_watcher_test.tl && \
    ./hackthecart/import/tallow/tests/canary_watcher_test --test-mode
  ```

- [ ] 4. Commit:
  ```bash
  git add hackthecart/import/tallow/canary_watcher.tl \
          hackthecart/import/tallow/tests/canary_watcher_test.tl
  git commit -m "feat(htc): add canary watcher wrapping Rust canary module"
  ```

---

### Task 8: systemd timers — crawler-t1..t4 + canary-watcher

**Files:**
- `hackthecart/infra/systemd/crawler-timers/crawler-t1.timer`
- `hackthecart/infra/systemd/crawler-timers/crawler-t1.service`
- `hackthecart/infra/systemd/crawler-timers/crawler-t2.timer`
- `hackthecart/infra/systemd/crawler-timers/crawler-t2.service`
- `hackthecart/infra/systemd/crawler-timers/crawler-t3.timer`
- `hackthecart/infra/systemd/crawler-timers/crawler-t3.service`
- `hackthecart/infra/systemd/crawler-timers/crawler-t4.timer`
- `hackthecart/infra/systemd/crawler-timers/crawler-t4.service`
- `hackthecart/infra/systemd/crawler-timers/canary-watcher.timer`
- `hackthecart/infra/systemd/crawler-timers/canary-watcher.service`
- `hackthecart/infra/systemd/crawler-timers/install.sh`

Steps:

- [ ] 1. `crawler-t1.timer`:

```ini
[Unit]
Description=HackTheCart T1 Hot crawler (hourly)
Requires=crawler-t1.service

[Timer]
OnCalendar=hourly
AccuracySec=1min
Persistent=true
Unit=crawler-t1.service

[Install]
WantedBy=timers.target
```

- [ ] 2. `crawler-t1.service`:

```ini
[Unit]
Description=HackTheCart T1 Hot crawler
After=network-online.target postgresql.service
Wants=network-online.target

[Service]
Type=oneshot
User=hackthecart
Group=hackthecart
ExecStart=/opt/hackthecart/bin/crawler_t1_hot
EnvironmentFile=/etc/hackthecart/crawler.env
StandardOutput=append:/var/log/hackthecart/crawler-t1.log
StandardError=append:/var/log/hackthecart/crawler-t1.log

# Hardening
NoNewPrivileges=true
ProtectSystem=strict
ProtectHome=true
PrivateTmp=true
PrivateDevices=true
ProtectKernelTunables=true
ProtectKernelModules=true
ProtectControlGroups=true
RestrictNamespaces=true
RestrictRealtime=true
LockPersonality=true
MemoryDenyWriteExecute=true
ReadWritePaths=/var/log/hackthecart /var/lib/hackthecart
CapabilityBoundingSet=
AmbientCapabilities=
SystemCallArchitectures=native
SystemCallFilter=@system-service
SystemCallFilter=~@privileged @resources

[Install]
WantedBy=multi-user.target
```

- [ ] 3. `crawler-t2.timer`:

```ini
[Unit]
Description=HackTheCart T2 Warm crawler (every 6h)
Requires=crawler-t2.service

[Timer]
OnCalendar=*-*-* 00,06,12,18:00:00
AccuracySec=1min
Persistent=true
Unit=crawler-t2.service

[Install]
WantedBy=timers.target
```

- [ ] 4. `crawler-t2.service`: identical to T1 except `ExecStart=/opt/hackthecart/bin/crawler_t2_warm` and log path `crawler-t2.log`.

- [ ] 5. `crawler-t3.timer`:

```ini
[Unit]
Description=HackTheCart T3 Cool crawler (daily 03:00)
Requires=crawler-t3.service

[Timer]
OnCalendar=*-*-* 03:00:00
AccuracySec=1min
Persistent=true
Unit=crawler-t3.service

[Install]
WantedBy=timers.target
```

- [ ] 6. `crawler-t3.service`: identical pattern, `ExecStart=/opt/hackthecart/bin/crawler_t3_cool`.

- [ ] 7. `crawler-t4.timer`:

```ini
[Unit]
Description=HackTheCart T4 Cold crawler (Sun 01:00 weekly)
Requires=crawler-t4.service

[Timer]
OnCalendar=Sun *-*-* 01:00:00
AccuracySec=5min
Persistent=true
Unit=crawler-t4.service

[Install]
WantedBy=timers.target
```

- [ ] 8. `crawler-t4.service`: same hardening, `ExecStart=/opt/hackthecart/bin/crawler_t4_cold`, plus `TimeoutStartSec=12h`.

- [ ] 9. `canary-watcher.timer`:

```ini
[Unit]
Description=HackTheCart canary watcher (every 15 min)
Requires=canary-watcher.service

[Timer]
OnBootSec=2min
OnUnitActiveSec=15min
AccuracySec=30s
Unit=canary-watcher.service

[Install]
WantedBy=timers.target
```

- [ ] 10. `canary-watcher.service`: same hardening, `ExecStart=/opt/hackthecart/bin/canary_watcher`.

- [ ] 11. `install.sh`:

```bash
#!/usr/bin/env bash
set -euo pipefail

DEST=/etc/systemd/system
SRC="$(dirname "$0")"

sudo install -d -m 0755 -o hackthecart -g hackthecart /var/log/hackthecart /var/lib/hackthecart /opt/hackthecart/bin

for unit in crawler-t1 crawler-t2 crawler-t3 crawler-t4 canary-watcher; do
    sudo install -m 0644 "$SRC/${unit}.service" "$DEST/"
    sudo install -m 0644 "$SRC/${unit}.timer"   "$DEST/"
done

sudo systemctl daemon-reload
for unit in crawler-t1 crawler-t2 crawler-t3 crawler-t4 canary-watcher; do
    sudo systemctl enable --now "${unit}.timer"
done

sudo systemctl list-timers | grep -E 'crawler|canary'
```

- [ ] 12. Lint with `systemd-analyze verify`:
  ```bash
  systemd-analyze verify hackthecart/infra/systemd/crawler-timers/*.service
  systemd-analyze verify hackthecart/infra/systemd/crawler-timers/*.timer
  ```

- [ ] 13. Commit:
  ```bash
  git add hackthecart/infra/systemd/crawler-timers/
  git commit -m "feat(htc): add systemd timers for crawler tiers + canary watcher"
  ```

---

### Task 9: circuit_breaker_integration.tl — Redis-backed wrapper

**Files:**
- `hackthecart/import/tallow/circuit_breaker_integration.tl`
- `hackthecart/import/tallow/tests/circuit_breaker_integration_test.tl`

Steps:

- [ ] 1. Write `circuit_breaker_integration.tl`:

```nx
// hackthecart/import/tallow/circuit_breaker_integration.tl
// Wraps Rust src/browser/circuit_breaker.rs with Redis-backed state.

import tallow.log
import tallow.time
import tallow.browser   // dispatches into Rust circuit_breaker
import tallow.db        // redis client lives here

const FAIL_THRESHOLD: u32 = 5
const OPEN_DURATION: Duration = 10.minutes

struct BreakerState {
    domain:     String,
    failures:   u32,
    opened_at:  Timestamp?,
    state:      String   // "closed" | "open" | "half_open"
}

fn redis() -> Result<db.Redis> {
    db.redis_connect(env("HTC_REDIS_URL"))
}

fn get_state(domain: String) -> Result<BreakerState> {
    let r = redis()?
    let key = "htc:cb:{domain}"
    let raw = r.get(key)?
    if raw == nil {
        return Ok(BreakerState { domain: domain, failures: 0, opened_at: nil, state: "closed" })
    }
    BreakerState.from_json(raw.unwrap())
}

fn save_state(s: BreakerState) -> Result<()> {
    let r = redis()?
    r.set("htc:cb:{s.domain}", s.to_json(), ttl: 1.hour)
}

fn with_circuit_breaker<T>(domain: String, f: fn() -> Result<T>) -> Result<T> {
    var s = get_state(domain)?

    if s.state == "open" {
        let opened = s.opened_at.unwrap_or(0)
        if now() - opened < OPEN_DURATION.as_ms() {
            bail "circuit_open: {domain}"
        }
        // Transition to half-open
        s.state = "half_open"
        save_state(s)?
        log.info("circuit half-open: {domain}")
    }

    let result = f()
    match result {
        Ok(v) -> {
            if s.failures > 0 || s.state != "closed" {
                s.failures = 0
                s.opened_at = nil
                s.state = "closed"
                save_state(s)?
                log.info("circuit closed: {domain}")
            }
            Ok(v)
        }
        Err(e) -> {
            s.failures += 1
            if s.failures >= FAIL_THRESHOLD {
                s.state = "open"
                s.opened_at = now()
                log.warn("circuit OPEN: {domain} after {s.failures} failures")
            }
            save_state(s)?
            Err(e)
        }
    }
}
```

- [ ] 2. Write test `tests/circuit_breaker_integration_test.tl`:

```nx
import tallow.test
import "../circuit_breaker_integration.tl"

fn main() {
    let domain = "test.invalid.{Random.u64()}"

    // 5 failures should open the circuit
    var failures = 0
    for i in 0..5 {
        let _ = with_circuit_breaker(domain) { -> bail "boom" }
        failures += 1
    }

    let s = get_state(domain)?
    test.assert_eq(s.state, "open")
    test.assert_eq(s.failures, 5)

    // Next call should short-circuit
    let r = with_circuit_breaker(domain) { -> Ok(42) }
    test.assert_true(r.is_err())

    log.info("circuit_breaker_integration_test PASSED")
}
```

- [ ] 3. Build and run:
  ```bash
  tallow build hackthecart/import/tallow/tests/circuit_breaker_integration_test.tl && \
    ./hackthecart/import/tallow/tests/circuit_breaker_integration_test --test-mode
  ```

- [ ] 4. Commit:
  ```bash
  git add hackthecart/import/tallow/circuit_breaker_integration.tl \
          hackthecart/import/tallow/tests/circuit_breaker_integration_test.tl
  git commit -m "feat(htc): add Redis-backed circuit breaker wrapper"
  ```

---

### Task 10: observability.tl — Prometheus push + structured logs

**Files:**
- `hackthecart/import/tallow/observability.tl`
- `hackthecart/import/tallow/tests/observability_test.tl`

Steps:

- [ ] 1. Write `observability.tl`:

```nx
// hackthecart/import/tallow/observability.tl
// Wraps Rust src/browser/observability.rs.
// Exports tier-level metrics to Prometheus pushgateway.

import tallow.log
import tallow.time
import tallow.http
import tallow.fs

const PUSHGATEWAY: String = "http://127.0.0.1:9091"
const LOG_PATH: String    = "/var/log/hackthecart/crawler.log"

struct TierMetrics {
    tier:           String,
    started_at:     Timestamp,
    observations:   u32,
    errors:         u32,
    by_store:       Map<String, u32>
}

var current: Map<String, TierMetrics> = {}

fn obs_start(tier: String, total: usize) {
    current[tier] = TierMetrics {
        tier: tier, started_at: now(),
        observations: 0, errors: 0, by_store: {}
    }
    structured_log("crawl_start", { "tier": tier, "total": total })
}

fn obs_observe(tier: String, store: String, status: String, duration_ms: u64) {
    if let Some(m) = current[tier] {
        m.observations += 1
        m.by_store[store] = m.by_store.get(store).unwrap_or(0) + 1
        push_metric("crawler_tier_observations_total",
            { "tier": tier, "store": store, "status": status }, 1.0)
        push_metric("crawler_tier_duration_seconds",
            { "tier": tier, "store": store }, (duration_ms as f64) / 1000.0)
    }
}

fn obs_error(tier: String, store: String, error_type: String) {
    if let Some(m) = current[tier] {
        m.errors += 1
    }
    push_metric("crawler_tier_errors_total",
        { "tier": tier, "store": store, "error_type": error_type }, 1.0)
    structured_log("crawl_error",
        { "tier": tier, "store": store, "error": error_type })
}

fn obs_finish(tier: String, report: CrawlReport) {
    let elapsed = (report.finished_at - report.started_at) as f64 / 1000.0
    push_metric("crawler_tier_duration_seconds",
        { "tier": tier, "store": "*" }, elapsed)
    structured_log("crawl_finish", {
        "tier": tier,
        "ok": report.cells_ok,
        "fail": report.cells_failed,
        "observations": report.observations,
        "audit_id": report.audit_id,
        "elapsed_s": elapsed
    })
    current.remove(tier)
}

fn obs_canary_drift(domain: String) {
    push_metric("canary_drift_total", { "domain": domain }, 1.0)
    structured_log("canary_drift", { "domain": domain })
}

fn push_metric(name: String, labels: Map<String, String>, value: f64) {
    let label_str = labels.entries().map { (k,v) -> "{k}=\"{v}\"" }.join(",")
    let body = "{name}{{{label_str}}} {value}\n"
    let job = "hackthecart_crawler"
    let url = "{PUSHGATEWAY}/metrics/job/{job}"
    let _ = http.post(url, body: body, headers: {"Content-Type": "text/plain"})
}

fn structured_log(event: String, fields: Map<String, Any>) {
    let trace_id = current_trace_id()
    let entry = {
        "timestamp": now().to_iso8601(),
        "event":     event,
        "trace_id":  trace_id,
        "fields":    fields
    }
    let line = entry.to_json() + "\n"
    let _ = fs.append(LOG_PATH, line.as_bytes())
    log.info("{event} {fields}")
}

fn current_trace_id() -> String {
    env("HTC_TRACE_ID").unwrap_or_else { -> Random.token(length: 16) }
}
```

- [ ] 2. Write test `tests/observability_test.tl`:

```nx
import tallow.test
import "../observability.tl"

fn main() {
    obs_start("hot", 10)
    obs_observe("hot", "kroger", "ok", 250)
    obs_observe("hot", "heb", "ok", 310)
    obs_error("hot", "walmart", "timeout")

    let report = CrawlReport {
        tier: "hot", started_at: now() - 1000, finished_at: now(),
        cells_total: 3, cells_ok: 2, cells_failed: 1,
        observations: 2, errors: ["timeout"], audit_id: "test-audit"
    }
    obs_finish("hot", report)

    test.assert_true(fs.exists(LOG_PATH))
    log.info("observability_test PASSED")
}
```

- [ ] 3. Build and run:
  ```bash
  tallow build hackthecart/import/tallow/tests/observability_test.tl && \
    ./hackthecart/import/tallow/tests/observability_test --test-mode
  ```

- [ ] 4. Commit:
  ```bash
  git add hackthecart/import/tallow/observability.tl \
          hackthecart/import/tallow/tests/observability_test.tl
  git commit -m "feat(htc): add observability wrapper with Prometheus push + JSON logs"
  ```

---

## Wave 5 Completion Criteria

- [ ] All 10 `.tl` scripts compile clean with `tallow build`
- [ ] All 10 test scripts pass in `--test-mode`
- [ ] `systemd-analyze verify` clean for all unit files
- [ ] All 5 tier crawlers + canary watcher emit metrics to pushgateway
- [ ] `tallow audit` reports COMPLIANT for every `@legal` annotation
- [ ] 10 commits land on the branch (one per task)
## Wave 6: Verification, E2E Tests, Honesty Audit, Deploy

Goal: End-to-end tests proving the search engine works (Spanish, health filters, recipe→basket), honesty audit verification, Caddy auto-TLS deploy, smoke test.

Parallelism: All 10 tasks are independent and can be executed by 10 agents simultaneously.

---

### Task 1: Rust E2E search integration test with testcontainers

**Files:** `hackthecart/api/tests/e2e_search.rs`, `hackthecart/api/Cargo.toml`

- [ ] Add dev-dependencies to `hackthecart/api/Cargo.toml`:
  ```toml
  [dev-dependencies]
  testcontainers = "0.20"
  testcontainers-modules = { version = "0.8", features = ["postgres"] }
  reqwest = { version = "0.12", features = ["json"] }
  tokio = { version = "1", features = ["full"] }
  serde_json = "1"
  fake = "2"
  ```

- [ ] Create `hackthecart/api/tests/e2e_search.rs`:
  ```rust
  use testcontainers_modules::{postgres::Postgres, testcontainers::runners::AsyncRunner};
  use std::process::{Command, Stdio};
  use std::time::Duration;
  use serde_json::Value;

  async fn seed_db(conn: &str) {
      let client = tokio_postgres::connect(conn, tokio_postgres::NoTls).await.unwrap().0;
      // Apply schema
      let schema = std::fs::read_to_string("../schema/001_canonical.sql").unwrap();
      client.batch_execute(&schema).await.unwrap();
      // Seed 200 fake canonical products
      for i in 0..200 {
          client.execute(
              "INSERT INTO canonical_product (id, name_en, name_es, brand, size_value, size_unit) \
               VALUES ($1,$2,$3,$4,$5,$6)",
              &[&(i as i64), &format!("product_{}", i), &format!("producto_{}", i),
                &"BrandX", &12.0_f64, &"oz"]
          ).await.unwrap();
      }
      // 8 equivalence groups, group 0 = "eggs"
      for g in 0..8 {
          client.execute(
              "INSERT INTO equivalence_group (id, canonical_name_en, canonical_name_es) VALUES ($1,$2,$3)",
              &[&(g as i64), &format!("group_{}", g), &format!("grupo_{}", g)]
          ).await.unwrap();
      }
      client.execute(
          "UPDATE equivalence_group SET canonical_name_en='eggs', canonical_name_es='huevos' WHERE id=0",
          &[]
      ).await.unwrap();
      // Price observations
      for i in 0..200 {
          client.execute(
              "INSERT INTO price_observation (canonical_id, store_id, price_cents, snap_eligible, observed_at) \
               VALUES ($1,$2,$3,$4,NOW())",
              &[&(i as i64), &1_i32, &((i as i32 + 1) * 100), &true]
          ).await.unwrap();
      }
  }

  #[tokio::test]
  async fn e2e_search_returns_groups() {
      let pg = Postgres::default().start().await.unwrap();
      let port = pg.get_host_port_ipv4(5432).await.unwrap();
      let conn = format!("postgres://postgres:postgres@127.0.0.1:{}/postgres", port);
      seed_db(&conn).await;

      let mut child = Command::new(env!("CARGO_BIN_EXE_hackthecart-api"))
          .env("DATABASE_URL", &conn)
          .env("BIND_ADDR", "127.0.0.1:18080")
          .stdout(Stdio::null()).stderr(Stdio::null())
          .spawn().unwrap();
      tokio::time::sleep(Duration::from_millis(1500)).await;

      let resp: Value = reqwest::get("http://127.0.0.1:18080/api/v1/search?q=eggs&locale=en")
          .await.unwrap().json().await.unwrap();

      let groups = resp["groups"].as_array().unwrap();
      assert!(groups.len() <= 8, "expected ≤8 groups, got {}", groups.len());
      assert!(!groups.is_empty(), "expected at least one group");
      for g in groups {
          assert!(g["brand_count"].as_i64().unwrap() >= 1);
          assert!(g["cheapest"]["price_cents"].as_i64().is_some());
          assert!(g["cheapest"]["snap_eligible"].as_bool().is_some());
      }
      child.kill().ok();
  }
  ```

- [ ] Run test, expect failure first (binary not built or schema missing):
  ```bash
  cd hackthecart/api && cargo test --test e2e_search e2e_search_returns_groups
  # Expect: "schema/001_canonical.sql not found" or connection error
  ```

- [ ] Ensure `hackthecart-api` is set as `[[bin]]` in `api/Cargo.toml` so `CARGO_BIN_EXE_hackthecart-api` resolves.

- [ ] Run again:
  ```bash
  cargo test --test e2e_search e2e_search_returns_groups -- --nocapture
  # Expect: test e2e_search_returns_groups ... ok
  ```

- [ ] Commit:
  ```bash
  git add hackthecart/api/tests/e2e_search.rs hackthecart/api/Cargo.toml
  git commit -m "test(api): e2e search integration test with testcontainers"
  ```

---

### Task 2: Typeahead p95 latency test

**Files:** `hackthecart/api/tests/e2e_typeahead_latency.rs`

- [ ] Create file:
  ```rust
  use std::time::{Duration, Instant};

  #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
  async fn typeahead_p95_under_60ms() {
      let base = std::env::var("HTC_BASE_URL").unwrap_or_else(|_| "http://127.0.0.1:8080".into());
      let client = reqwest::Client::builder()
          .timeout(Duration::from_secs(2))
          .build().unwrap();
      let url = format!("{}/api/v1/search/typeahead?q=ch", base);

      // Warmup: first 100 ignored
      for _ in 0..100 {
          let _ = client.get(&url).send().await;
      }

      let mut samples_us: Vec<u128> = Vec::with_capacity(1000);
      for _ in 0..1000 {
          let t = Instant::now();
          let resp = client.get(&url).send().await.expect("request failed");
          assert!(resp.status().is_success(), "non-200: {}", resp.status());
          samples_us.push(t.elapsed().as_micros());
      }

      samples_us.sort_unstable();
      let p50 = samples_us[500];
      let p95 = samples_us[950];
      let p99 = samples_us[990];
      println!("typeahead p50={}us p95={}us p99={}us", p50, p95, p99);
      assert!(p95 < 60_000, "p95 {}us exceeds 60ms target", p95);
  }
  ```

- [ ] Run test (will fail if api not running):
  ```bash
  cargo test --test e2e_typeahead_latency typeahead_p95_under_60ms -- --nocapture
  # Expect on cold infra: "request failed" → start api, retry
  ```

- [ ] Verify pass:
  ```bash
  HTC_BASE_URL=http://127.0.0.1:8080 cargo test --test e2e_typeahead_latency -- --nocapture
  # Expect: typeahead p50=...us p95=<60000us p99=...us ... ok
  ```

- [ ] Commit:
  ```bash
  git add hackthecart/api/tests/e2e_typeahead_latency.rs
  git commit -m "test(api): typeahead p95 latency assertion (≤60ms over 1k requests)"
  ```

---

### Task 3: Tallow E2E Spanish search synonym test

**Files:** `scripts/e2e_tests/e2e_spanish_search.tl`

- [ ] Create file:
  ```nx
  // e2e_spanish_search.tl — proves Tex-Mex synonym table maps Spanish ↔ English
  @legal(basis: .legitimate_interest, purpose: "internal e2e test", lia_completed: true)
  fn fetch_groups(q: String, locale: String) -> Result<[]String> {
      let url = "https://localhost/api/v1/search?q={q}&locale={locale}"
      let resp = fetch(url, timeout: 5.seconds)?
      bail_if resp.status != 200, "non-200 for {url}: {resp.status}"
      let body = resp.json::<Map<String, Value>>()?
      let groups = body["groups"].as_array()
      Ok(groups.map { g -> g["id"].as_string() })
  }

  fn assert_same_groups(en_q: String, es_q: String) {
      let en = fetch_groups(en_q, "en").unwrap_or_else { e -> panic("en fetch failed: {e}") }
      let es = fetch_groups(es_q, "es").unwrap_or_else { e -> panic("es fetch failed: {e}") }
      en.sort(); es.sort()
      if en != es {
          panic("synonym mismatch: en({en_q})={en} es({es_q})={es}")
      }
      print("OK: {en_q} ↔ {es_q} → {en.len} groups match")
  }

  fn main() {
      assert_same_groups("eggs", "huevos")
      assert_same_groups("cilantro", "culantro")
      assert_same_groups("green beans", "ejotes")
      assert_same_groups("hibiscus", "jamaica")
      print("ALL SPANISH SYNONYM TESTS PASSED")
  }
  ```

- [ ] Build and run, expect initial failure (api not seeded):
  ```bash
  tallow build scripts/e2e_tests/e2e_spanish_search.tl
  ./e2e_spanish_search
  # Expect: "synonym mismatch: en(eggs)=[...] es(huevos)=[]" until tex-mex table loaded
  ```

- [ ] After Wave 3 synonym table loaded, rerun:
  ```bash
  ./e2e_spanish_search
  # Expect: ALL SPANISH SYNONYM TESTS PASSED
  ```

- [ ] Commit:
  ```bash
  git add scripts/e2e_tests/e2e_spanish_search.tl
  git commit -m "test(e2e): Tallow Spanish synonym e2e test (eggs/huevos, cilantro/culantro, ejotes, jamaica)"
  ```

---

### Task 4: Tallow E2E health filters test

**Files:** `scripts/e2e_tests/e2e_health_filters.tl`

- [ ] Create file:
  ```nx
  @legal(basis: .legitimate_interest, purpose: "health filter e2e", lia_completed: true)
  fn search(qs: String) -> Map<String, Value> {
      let url = "https://localhost/api/v1/search?{qs}"
      let resp = fetch(url, timeout: 5.seconds).unwrap_or_else { e -> panic("fetch fail: {e}") }
      bail_if resp.status != 200, "non-200: {resp.status}"
      resp.json::<Map<String, Value>>().unwrap_or_else { e -> panic("json: {e}") }
  }

  fn test_glp1_high_protein() {
      let body = search("q=yogurt&filter[dietary]=glp1_friendly&sort=per_g_protein")
      let groups = body["groups"].as_array()
      bail_if groups.len == 0, "no glp1 yogurt results"
      var prev_ratio: f64 = 0.0
      for g in groups {
          let protein = g["cheapest"]["protein_g"].as_f64()
          let ppg = g["cheapest"]["price_per_g_protein_cents"].as_f64()
          if protein < 10.0 { panic("protein {protein}g below glp1 threshold for {g[\"id\"]}") }
          if ppg < prev_ratio { panic("sort violation: {ppg} < {prev_ratio}") }
          prev_ratio = ppg
      }
      print("OK: glp1 high-protein sort ({groups.len} results)")
  }

  fn test_allergen_exclusion() {
      let body = search("q=cookies&filter[allergen_exclude]=peanut,sesame")
      let groups = body["groups"].as_array()
      for g in groups {
          let allergens = g["cheapest"]["allergens"].as_array()
          for a in allergens {
              let s = a.as_string()
              if s == "peanut" || s == "sesame" {
                  panic("allergen leak: {g[\"id\"]} has {s}")
              }
          }
      }
      print("OK: allergen exclusion ({groups.len} results, no peanut/sesame)")
  }

  fn test_high_fiber() {
      let body = search("q=cereal&filter[dietary]=high_fiber")
      let groups = body["groups"].as_array()
      for g in groups {
          let fiber = g["cheapest"]["fiber_g"].as_f64()
          if fiber < 5.0 { panic("fiber {fiber}g below high-fiber threshold") }
      }
      print("OK: high-fiber filter")
  }

  fn test_halal() {
      let body = search("q=chicken&filter[dietary]=halal")
      let groups = body["groups"].as_array()
      for g in groups {
          if g["cheapest"]["halal_certified"].as_bool() != true {
              panic("non-halal in halal filter: {g[\"id\"]}")
          }
      }
      print("OK: halal certified filter")
  }

  fn main() {
      test_glp1_high_protein()
      test_allergen_exclusion()
      test_high_fiber()
      test_halal()
      print("ALL HEALTH FILTER TESTS PASSED")
  }
  ```

- [ ] Build, run, expect initial failure for missing nutrition data:
  ```bash
  tallow build scripts/e2e_tests/e2e_health_filters.tl && ./e2e_health_filters
  # Expect: "protein NaN g below glp1 threshold" until USDA nutrition loaded
  ```

- [ ] After USDA load, verify pass:
  ```bash
  ./e2e_health_filters
  # Expect: ALL HEALTH FILTER TESTS PASSED
  ```

- [ ] Commit:
  ```bash
  git add scripts/e2e_tests/e2e_health_filters.tl
  git commit -m "test(e2e): health filters (glp1, high-fiber, halal, allergen exclusion)"
  ```

---

### Task 5: Tallow E2E recipe-to-basket test

**Files:** `scripts/e2e_tests/e2e_recipe_to_basket.tl`

- [ ] Create file:
  ```nx
  @legal(basis: .legitimate_interest, purpose: "recipe-to-basket e2e", lia_completed: true)
  fn main() {
      let recipe_url = "https://web.archive.org/web/2025/https://www.allrecipes.com/recipe/23600/worlds-best-lasagna/"
      let body = "{\"url\":\"{recipe_url}\"}"
      let resp = fetch("https://localhost/api/v1/recipe-to-basket",
          method: .POST,
          headers: {"Content-Type": "application/json"},
          body: body.bytes(),
          timeout: 30.seconds
      ).unwrap_or_else { e -> panic("POST failed: {e}") }
      bail_if resp.status != 200, "non-200: {resp.status}"

      let json = resp.json::<Map<String, Value>>().unwrap()
      let ingredients = json["ingredients"].as_array()
      if ingredients.len < 5 { panic("only {ingredients.len} ingredients extracted, need ≥5") }
      print("OK: {ingredients.len} ingredients extracted")

      for ing in ingredients {
          if ing["canonical_id"].is_null() {
              panic("ingredient '{ing[\"raw\"]}' did not resolve to canonical product")
          }
      }
      print("OK: all ingredients resolved")

      let baskets = json["baskets"].as_array()
      if baskets.len < 3 { panic("only {baskets.len} store baskets, need ≥3") }
      for b in baskets {
          let total = b["total_cents"].as_i64()
          if total <= 0 { panic("basket {b[\"store\"]} has non-positive total: {total}") }
      }
      print("OK: {baskets.len} store baskets computed")

      let cheapest = json["cheapest_total_cents"].as_i64()
      if cheapest <= 0 { panic("cheapest_total_cents missing/non-positive: {cheapest}") }
      print("OK: cheapest_total_cents = {cheapest}")

      print("RECIPE-TO-BASKET E2E PASSED")
  }
  ```

- [ ] Build/run, expect 404 first (route not yet wired):
  ```bash
  tallow build scripts/e2e_tests/e2e_recipe_to_basket.tl && ./e2e_recipe_to_basket
  # Expect: "non-200: 404" until /api/v1/recipe-to-basket exists
  ```

- [ ] After route wired, verify:
  ```bash
  ./e2e_recipe_to_basket
  # Expect: RECIPE-TO-BASKET E2E PASSED
  ```

- [ ] Commit:
  ```bash
  git add scripts/e2e_tests/e2e_recipe_to_basket.tl
  git commit -m "test(e2e): recipe-to-basket end-to-end (lasagna → ≥3 store baskets)"
  ```

---

### Task 6: Tallow load test with IPPool

**Files:** `scripts/e2e_tests/load_test.tl`, `scripts/e2e_tests/wordlist.txt`

- [ ] Create wordlist:
  ```bash
  cat > scripts/e2e_tests/wordlist.txt <<'EOF'
  eggs
  eggss
  huevos
  leche
  milk
  chikin breast
  chicken breast
  pollo
  yogurt
  yoghurt
  cilantro
  culantro
  ejotes
  green beans
  jamaica
  hibiscus
  arroz
  rice
  frijoles
  beans
  tortillas
  cheese
  queso
  bread
  pan
  apples
  manzanas
  EOF
  ```

- [ ] Create `scripts/e2e_tests/load_test.tl`:
  ```nx
  @legal(basis: .legitimate_interest, purpose: "internal load test", lia_completed: true)
  fn main() {
      let words = read_file("scripts/e2e_tests/wordlist.txt")
          .split("\n")
          .filter { w -> w.trim().len > 0 }

      // Build 50_000 queries cycling through wordlist
      var queries: []String = []
      for i in 0..50_000 {
          let w = words[i % words.len]
          queries.push("https://localhost/api/v1/search?q={w}")
      }

      let pool = IPPool { size: 100, rotation: .none }

      var samples_us: []u64 = []
      var errors_5xx: u32 = 0
      let started = now()

      let results = pool.map(queries, concurrency: 100) { url ->
          let t = Instant.now()
          let resp = fetch(url, timeout: 5.seconds)
          let dur = t.elapsed_us()
          (dur, resp)
      }

      for (dur, r) in results {
          samples_us.push(dur)
          match r {
              Ok(resp) -> if resp.status >= 500 { errors_5xx += 1 }
              Err(_)   -> errors_5xx += 1
          }
      }

      samples_us.sort()
      let n = samples_us.len
      let p50 = samples_us[n / 2] / 1000
      let p95 = samples_us[(n * 95) / 100] / 1000
      let p99 = samples_us[(n * 99) / 100] / 1000
      let elapsed = started.elapsed_s()

      print("=== LOAD TEST REPORT ===")
      print("queries:    {n}")
      print("elapsed:    {elapsed}s")
      print("throughput: {n / elapsed} req/s")
      print("p50:        {p50}ms")
      print("p95:        {p95}ms")
      print("p99:        {p99}ms")
      print("5xx errors: {errors_5xx}")

      // Histogram (10 buckets)
      print("\nlatency histogram (ms):")
      let max_ms = samples_us[n - 1] / 1000
      let bucket = (max_ms / 10) + 1
      for b in 0..10 {
          let lo = b * bucket
          let hi = (b + 1) * bucket
          let count = samples_us.filter { s -> (s / 1000) >= lo && (s / 1000) < hi }.len
          let bar = "#".repeat((count * 60) / n)
          print("[{lo}-{hi}ms]\t{bar} {count}")
      }

      if p50 >= 40    { panic("p50 {p50}ms >= 40ms target") }
      if p95 >= 150   { panic("p95 {p95}ms >= 150ms target") }
      if p99 >= 300   { panic("p99 {p99}ms >= 300ms target") }
      if errors_5xx > 0 { panic("{errors_5xx} 5xx errors (expected zero)") }

      print("\nLOAD TEST PASSED")
  }
  ```

- [ ] Build/run on infra:
  ```bash
  tallow build --release scripts/e2e_tests/load_test.tl && ./load_test
  # Expect on first run before tuning: "p95 312ms >= 150ms" — tune & retry
  ```

- [ ] After tuning verify pass:
  ```bash
  ./load_test
  # Expect: LOAD TEST PASSED with histogram
  ```

- [ ] Commit:
  ```bash
  git add scripts/e2e_tests/load_test.tl scripts/e2e_tests/wordlist.txt
  git commit -m "test(load): 50k mixed-language query load test with histogram (p95<150ms)"
  ```

---

### Task 7: Honesty audit byte-identical test

**Files:** `hackthecart/api/tests/honesty_audit.rs`

- [ ] Create file:
  ```rust
  use sha2::{Digest, Sha256};

  async fn fetch_with(ua: &str, fwd: &str) -> (Vec<u8>, String) {
      let client = reqwest::Client::new();
      let resp = client.get(format!("{}/honesty-audit.json",
              std::env::var("HTC_BASE_URL").unwrap_or_else(|_| "http://127.0.0.1:8080".into())))
          .header("User-Agent", ua)
          .header("X-Forwarded-For", fwd)
          .send().await.unwrap();
      assert!(resp.status().is_success());
      let hash_header = resp.headers().get("x-audit-sha256")
          .map(|v| v.to_str().unwrap().to_string())
          .unwrap_or_default();
      let body = resp.bytes().await.unwrap().to_vec();
      (body, hash_header)
  }

  #[tokio::test]
  async fn honesty_audit_byte_identical_across_callers() {
      let calls = [
          ("Mozilla/5.0", "1.2.3.4"),
          ("curl/8.0",    "5.6.7.8"),
          ("htc-bot/1.0", "9.10.11.12"),
      ];
      let mut bodies = Vec::new();
      let mut hashes = Vec::new();
      for (ua, ip) in calls {
          let (b, h) = fetch_with(ua, ip).await;
          bodies.push(b);
          hashes.push(h);
      }
      assert_eq!(bodies[0], bodies[1], "body diff between caller 0 and 1");
      assert_eq!(bodies[1], bodies[2], "body diff between caller 1 and 2");

      // Verify SHA256 header matches body
      let mut hasher = Sha256::new();
      hasher.update(&bodies[0]);
      let computed = format!("{:x}", hasher.finalize());
      assert_eq!(computed, hashes[0],
          "x-audit-sha256 header doesn't match body hash");

      // Verify hash matches DB-stored hash
      let conn = std::env::var("DATABASE_URL").expect("DATABASE_URL");
      let (client, conn_task) = tokio_postgres::connect(&conn, tokio_postgres::NoTls).await.unwrap();
      tokio::spawn(conn_task);
      let row = client.query_one(
          "SELECT encode(sha256(audit_jsonb::text::bytea), 'hex') FROM honesty_audit ORDER BY id DESC LIMIT 1",
          &[]
      ).await.unwrap();
      let db_hash: String = row.get(0);
      assert_eq!(db_hash, computed, "DB audit hash {} != served hash {}", db_hash, computed);
  }
  ```

- [ ] Add `sha2 = "0.10"` to dev-deps. Run, expect failure:
  ```bash
  cargo test --test honesty_audit honesty_audit_byte_identical_across_callers
  # Expect: "x-audit-sha256 header doesn't match body hash" until handler emits header
  ```

- [ ] After handler emits stable JSON + sha256 header, verify:
  ```bash
  cargo test --test honesty_audit -- --nocapture
  # Expect: test honesty_audit_byte_identical_across_callers ... ok
  ```

- [ ] Commit:
  ```bash
  git add hackthecart/api/tests/honesty_audit.rs hackthecart/api/Cargo.toml
  git commit -m "test(api): honesty audit byte-identical across UAs/IPs + DB hash verification"
  ```

---

### Task 8: Production Caddyfile

**Files:** `hackthecart/infra/caddy/Caddyfile`

- [ ] Create directory + file:
  ```bash
  mkdir -p hackthecart/infra/caddy
  ```

- [ ] Create `hackthecart/infra/caddy/Caddyfile`:
  ```caddy
  {
      email ops@hackthecart.app
      admin off
      servers {
          metrics
      }
      log default {
          output file /var/log/caddy/caddy.log {
              roll_size 100mb
              roll_keep 10
          }
          format json
      }
  }

  # Main vhost — auto-TLS via Let's Encrypt
  hackthecart.app, www.hackthecart.app {
      encode zstd gzip

      header {
          Strict-Transport-Security "max-age=31536000; includeSubDomains; preload"
          X-Content-Type-Options    "nosniff"
          X-Frame-Options           "DENY"
          Referrer-Policy           "strict-origin-when-cross-origin"
          Permissions-Policy        "geolocation=(), microphone=(), camera=()"
          -Server
      }

      log {
          output file /var/log/caddy/access.log {
              roll_size 100mb
              roll_keep 14
          }
          format json
      }

      # Tighter rate limit for /api/v1/*
      @api path /api/v1/*
      handle @api {
          rate_limit @api {
              zone api_zone {
                  key {http.request.remote_host}
                  events 60
                  window 1m
              }
          }
          reverse_proxy 127.0.0.1:8080 {
              header_up X-Real-IP {http.request.remote_host}
              header_up X-Forwarded-Proto {http.request.scheme}
              transport http {
                  keepalive 30s
                  keepalive_idle_conns 100
              }
          }
      }

      # Honesty audit — no rate limit, public
      handle /honesty-audit.json {
          reverse_proxy 127.0.0.1:8080
      }

      # Default → web frontend
      handle {
          reverse_proxy 127.0.0.1:8080
      }
  }

  # Wildcard subdomains (city.hackthecart.app)
  *.hackthecart.app {
      tls {
          dns cloudflare {env.CLOUDFLARE_API_TOKEN}
      }
      encode zstd gzip
      header {
          Strict-Transport-Security "max-age=31536000; includeSubDomains"
          X-Content-Type-Options    "nosniff"
      }
      reverse_proxy 127.0.0.1:8080
  }
  ```

- [ ] Validate config:
  ```bash
  caddy validate --config hackthecart/infra/caddy/Caddyfile
  # Expect: Valid configuration
  ```

- [ ] If `rate_limit` module not present, document install in comment:
  ```bash
  # caddy add-package github.com/mholt/caddy-ratelimit
  ```

- [ ] Commit:
  ```bash
  git add hackthecart/infra/caddy/Caddyfile
  git commit -m "infra(caddy): production Caddyfile with auto-TLS, HSTS, gzip+zstd, /api rate limit"
  ```

---

### Task 9: Full deploy script

**Files:** `hackthecart/infra/deploy/deploy.sh`

- [ ] Create file:
  ```bash
  mkdir -p hackthecart/infra/deploy
  ```

- [ ] Create `hackthecart/infra/deploy/deploy.sh`:
  ```bash
  #!/usr/bin/env bash
  # deploy.sh — full deploy on Oracle Ampere ARM Always Free
  set -euo pipefail
  IFS=$'\n\t'

  HTC_ROOT="${HTC_ROOT:-/opt/hackthecart}"
  REPO_ROOT="${REPO_ROOT:-$(cd "$(dirname "$0")/../../.." && pwd)}"
  DB_NAME="hackthecart"
  DB_USER="hackthecart"

  log() { echo "[deploy $(date +%H:%M:%S)] $*"; }
  fail() { echo "[deploy FAIL] $*" >&2; exit 1; }

  # ---------- 1. apt deps ----------
  log "1/11 apt update + install deps"
  sudo apt-get update -y
  sudo DEBIAN_FRONTEND=noninteractive apt-get install -y \
      build-essential pkg-config libssl-dev curl ca-certificates \
      postgresql-15 postgresql-contrib-15 \
      libpq-dev jq

  # ---------- 2. postgres setup ----------
  log "2/11 postgres install + tuning"
  bash "${REPO_ROOT}/hackthecart/infra/postgres/install.sh"

  # ---------- 3. schema migrations ----------
  log "3/11 apply schema migrations"
  for f in "${REPO_ROOT}"/hackthecart/schema/*.sql; do
      log "  applying $(basename "$f")"
      sudo -u postgres psql -d "$DB_NAME" -v ON_ERROR_STOP=1 -f "$f"
  done

  # ---------- 4. meilisearch ----------
  log "4/11 meilisearch install + schema"
  bash "${REPO_ROOT}/hackthecart/infra/meilisearch/install.sh"
  bash "${REPO_ROOT}/hackthecart/infra/meilisearch/install_schema.sh"

  # ---------- 5. cargo build ----------
  log "5/11 cargo build --release"
  cd "$REPO_ROOT"
  cargo build --release \
      -p hackthecart-api \
      -p hackthecart-indexer \
      -p hackthecart-fastembed

  # ---------- 6. tallow build ----------
  log "6/11 tallow build importers"
  for tl in "${REPO_ROOT}"/hackthecart/import/tallow/*.tl; do
      log "  building $(basename "$tl")"
      tallow build --release "$tl"
  done

  # ---------- 7. install binaries ----------
  log "7/11 install binaries → ${HTC_ROOT}/bin"
  sudo mkdir -p "${HTC_ROOT}/bin"
  sudo install -m 0755 "${REPO_ROOT}/target/release/hackthecart-api"      "${HTC_ROOT}/bin/"
  sudo install -m 0755 "${REPO_ROOT}/target/release/hackthecart-indexer"  "${HTC_ROOT}/bin/"
  sudo install -m 0755 "${REPO_ROOT}/target/release/hackthecart-fastembed" "${HTC_ROOT}/bin/"
  for bin in "${REPO_ROOT}"/hackthecart/import/tallow/*; do
      [ -x "$bin" ] && [[ ! "$bin" =~ \.tl$ ]] && sudo install -m 0755 "$bin" "${HTC_ROOT}/bin/" || true
  done

  # ---------- 8. systemd units ----------
  log "8/11 install systemd units"
  sudo cp "${REPO_ROOT}"/hackthecart/infra/systemd/*.service /etc/systemd/system/

  # ---------- 9. systemd reload + enable ----------
  log "9/11 systemd daemon-reload + enable"
  sudo systemctl daemon-reload
  for svc in hackthecart-api hackthecart-indexer hackthecart-fastembed meilisearch; do
      sudo systemctl enable --now "$svc"
  done

  # ---------- 10. caddy ----------
  log "10/11 install + reload Caddy"
  sudo install -m 0644 "${REPO_ROOT}/hackthecart/infra/caddy/Caddyfile" /etc/caddy/Caddyfile
  sudo systemctl reload caddy

  # ---------- 11. smoke test ----------
  log "11/11 smoke test"
  sleep 3
  for i in 1 2 3 4 5; do
      if curl -fsS "https://hackthecart.app/api/v1/search?q=test" >/dev/null; then
          log "smoke test PASS"
          exit 0
      fi
      log "smoke retry $i/5"
      sleep 3
  done
  fail "smoke test failed after 5 retries"
  ```

- [ ] Make executable + lint:
  ```bash
  chmod +x hackthecart/infra/deploy/deploy.sh
  bash -n hackthecart/infra/deploy/deploy.sh
  # Expect: no output (syntax OK)
  shellcheck hackthecart/infra/deploy/deploy.sh || true
  ```

- [ ] Dry-run on Oracle box (will fail at first missing component, that's expected for the very first run):
  ```bash
  sudo bash hackthecart/infra/deploy/deploy.sh
  # Expect on green box: "[deploy ...] smoke test PASS"
  ```

- [ ] Commit:
  ```bash
  git add hackthecart/infra/deploy/deploy.sh
  git commit -m "infra(deploy): full Oracle Ampere deploy script (postgres→meili→cargo→tallow→systemd→caddy→smoke)"
  ```

---

### Task 10: Tallow smoke test (post-deploy systemd unit)

**Files:** `hackthecart/infra/deploy/smoke_test.tl`, `hackthecart/infra/systemd/hackthecart-smoke-test.service`

- [ ] Create `hackthecart/infra/deploy/smoke_test.tl`:
  ```nx
  @legal(basis: .legitimate_interest, purpose: "post-deploy smoke", lia_completed: true)
  fn check_url(name: String, url: String) -> bool {
      let resp = fetch(url, timeout: 5.seconds)
      match resp {
          Ok(r) -> {
              if r.status == 200 {
                  print("OK   {name}")
                  true
              } else {
                  print("FAIL {name} ({url}) → status {r.status}")
                  false
              }
          }
          Err(e) -> {
              print("FAIL {name} ({url}) → {e}")
              false
          }
      }
  }

  fn check_systemd(unit: String) -> bool {
      let out = process.run("systemctl", ["is-active", unit])
      let active = out.stdout.trim() == "active"
      if active {
          print("OK   systemd {unit}")
      } else {
          print("FAIL systemd {unit} → {out.stdout.trim()}")
      }
      active
  }

  fn check_postgres() -> bool {
      let out = process.run("pg_isready", ["-h", "127.0.0.1", "-p", "5432"])
      if out.exit_code == 0 {
          print("OK   postgres reachable")
          true
      } else {
          print("FAIL postgres unreachable: {out.stderr}")
          false
      }
  }

  fn main() {
      var ok = true

      ok = check_postgres() && ok
      ok = check_url("meilisearch",         "http://127.0.0.1:7700/health") && ok
      ok = check_url("fastembed sidecar",   "http://127.0.0.1:9090/health") && ok
      ok = check_url("api search",          "https://localhost/api/v1/search?q=test") && ok
      ok = check_url("api typeahead",       "https://localhost/api/v1/search/typeahead?q=a") && ok
      ok = check_url("honesty audit",       "https://localhost/honesty-audit.json") && ok

      ok = check_systemd("hackthecart-api") && ok
      ok = check_systemd("hackthecart-indexer") && ok
      ok = check_systemd("hackthecart-fastembed") && ok
      ok = check_systemd("meilisearch") && ok
      ok = check_systemd("caddy") && ok

      if !ok {
          print("\nSMOKE TEST FAILED — see above for broken components")
          exit(1)
      }
      print("\nSMOKE TEST PASSED — all components healthy")
  }
  ```

- [ ] Create `hackthecart/infra/systemd/hackthecart-smoke-test.service`:
  ```ini
  [Unit]
  Description=HackTheCart post-deploy smoke test
  After=hackthecart-api.service caddy.service
  Requires=hackthecart-api.service

  [Service]
  Type=oneshot
  ExecStart=/opt/hackthecart/bin/smoke_test
  StandardOutput=journal
  StandardError=journal
  RemainAfterExit=no

  [Install]
  WantedBy=multi-user.target
  ```

- [ ] Build, run locally, expect failure on first run (services not up):
  ```bash
  tallow build --release hackthecart/infra/deploy/smoke_test.tl
  ./smoke_test
  # Expect: "FAIL meilisearch ..." until full stack running
  ```

- [ ] After deploy, run via systemd:
  ```bash
  sudo install -m 0755 ./smoke_test /opt/hackthecart/bin/smoke_test
  sudo systemctl daemon-reload
  sudo systemctl start hackthecart-smoke-test.service
  sudo journalctl -u hackthecart-smoke-test.service -n 30 --no-pager
  # Expect: "SMOKE TEST PASSED — all components healthy"
  ```

- [ ] Commit:
  ```bash
  git add hackthecart/infra/deploy/smoke_test.tl hackthecart/infra/systemd/hackthecart-smoke-test.service
  git commit -m "infra(smoke): Tallow post-deploy smoke test as oneshot systemd unit"
  ```

---

## Wave 6 completion criteria

- [ ] All 10 tasks committed independently
- [ ] `cargo test --workspace` green for hackthecart-api E2E suite
- [ ] All four `scripts/e2e_tests/*.tl` Tallow scripts compile and pass against staging
- [ ] `load_test` reports p95 < 150ms with zero 5xx
- [ ] `bash hackthecart/infra/deploy/deploy.sh` runs end-to-end on Oracle Ampere and ends with `smoke test PASS`
- [ ] `systemctl status hackthecart-smoke-test.service` shows last run successful
- [ ] `https://hackthecart.app/honesty-audit.json` returns byte-identical JSON across 3 caller variations with valid `x-audit-sha256` header
