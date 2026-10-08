# Tallow Search Engine — Integration + Deploy Plan (Plan 3 of 3)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Wire the Tallow scraper engine into the API backend, add Meilisearch indexing, create the Postgres database on Hetzner, deploy API + frontend behind Caddy, and verify end-to-end.

**Architecture:** API at `search.tallow-lang.org:3001` (or whatever domain later), frontend served by Caddy as static + SSR proxy. Same Hetzner server (204.168.219.219) as HackTheCart, different systemd services and Caddy site block. Meilisearch shared instance (localhost:7700), new index `scrape_results`.

**Tech Stack:** Existing Hetzner infrastructure, Caddy, systemd, Postgres 17, Meilisearch, rsync deploy.

---

## Task 1: Wire Tallow Engine into Job Execution

**Files:**
- Modify: `tallow-search/api/src/routes/execute.rs`
- Modify: `tallow-search/api/src/engine.rs`

The current job runner uses a basic `reqwest` proxied client. Upgrade it to use the FULL tallow engine stack per preset level:

- [ ] **Step 1: Read the current execute.rs** to understand the job runner loop.

- [ ] **Step 2: Modify run_job to use preset-based configuration**

For each URL in the job:
1. Look up the domain in PresetManager
2. Get the LevelConfig for the selected level (from job config JSON)
3. Based on level:
   - L1-L2: Use `stealth_fetch` with Chrome TLS fingerprint
   - L3-L5: Use `stealth_fetch_proxied` with proxy rotation
4. Run vendor detection on each response
5. Run smart extraction (or LLM extraction for L4-L5)
6. Encrypt extracted data through crypto pipeline (BLAKE3 hash at minimum)
7. Store body_hash, extracted JSON, vendor, proxy_used, latency

- [ ] **Step 3: Add extraction to engine.rs**

Add function `extract_data(html: &str, url: &str) -> serde_json::Value` that:
- Tries JSON-LD extraction first
- Falls back to smart_extract (product/article/recipe detection)
- Returns structured JSON with extracted fields

- [ ] **Step 4: Add crypto hashing to engine.rs**

Add function `hash_data(data: &[u8]) -> String` that runs BLAKE3 hash.
Add function `encrypt_data(data: &[u8], key: &[u8]) -> Vec<u8>` that runs AES-256-GCM.

- [ ] **Step 5: Verify compilation, commit**

---

## Task 2: Meilisearch Integration

**Files:**
- Modify: `tallow-search/api/Cargo.toml` (add meilisearch-sdk)
- Create: `tallow-search/api/src/meili.rs`
- Modify: `tallow-search/api/src/state.rs` (add Meilisearch client)
- Modify: `tallow-search/api/src/routes/execute.rs` (index results on scrape)
- Modify: `tallow-search/api/src/routes/search.rs` (search via Meilisearch)

- [ ] **Step 1: Add meilisearch-sdk to Cargo.toml**

```toml
meilisearch-sdk = "0.27"
```

- [ ] **Step 2: Create meili.rs**

```rust
use meilisearch_sdk::Client;

pub async fn initialize(url: &str, key: &str) -> anyhow::Result<Client> {
    let client = Client::new(url, Some(key))?;
    
    // Create index if not exists
    client.create_index("scrape_results", Some("id")).await.ok();
    
    // Configure searchable attributes
    let index = client.index("scrape_results");
    index.set_searchable_attributes(["url", "extracted", "vendor"]).await?;
    index.set_filterable_attributes(["vendor", "job_id", "status_code"]).await?;
    index.set_sortable_attributes(["created_at", "latency_ms", "status_code"]).await?;
    
    Ok(client)
}
```

- [ ] **Step 3: Add Meilisearch client to AppState**

- [ ] **Step 4: Index each scrape result into Meilisearch after DB insert**

In execute.rs run_job, after inserting into Postgres, also add document to Meilisearch index.

- [ ] **Step 5: Replace Postgres ILIKE search with Meilisearch in search.rs**

The `/search` endpoint should query Meilisearch instead of Postgres for instant results.

- [ ] **Step 6: Verify, commit**

---

## Task 3: Postgres Database Setup on Hetzner

- [ ] **Step 1: SSH into Hetzner and create database**

```bash
ssh -i ~/.ssh/hackthecart_deploy root@204.168.219.219 "
  sudo -u postgres psql -c \"CREATE DATABASE tallow_search;\"
  sudo -u postgres psql -c \"CREATE USER tallow WITH PASSWORD 'tallow_secure_pw';\"
  sudo -u postgres psql -c \"GRANT ALL PRIVILEGES ON DATABASE tallow_search TO tallow;\"
  sudo -u postgres psql -d tallow_search -c \"GRANT ALL ON SCHEMA public TO tallow;\"
"
```

- [ ] **Step 2: Create .env file for production**

```bash
ssh root@204.168.219.219 "cat > /etc/tallow-search/api.env << 'EOF'
DATABASE_URL=postgres://tallow:tallow_secure_pw@localhost:5432/tallow_search
SQLITE_PATH=/opt/tallow-search/data/cache.db
TALLOW_PROXY=socks5://127.0.0.1:9050
PORT=3001
CORS_ORIGINS=https://search.tallow-lang.org,http://localhost:4322
AUTH_SECRET=$(openssl rand -hex 32)
MEILI_URL=http://127.0.0.1:7700
MEILI_KEY=c299deec78c7b31d3d0db75b5aa25c5c
RUST_LOG=info
EOF"
```

- [ ] **Step 3: Commit**

---

## Task 4: Build Release Binaries

- [ ] **Step 1: Cross-compile API for Linux**

```bash
cd tallow-search
cargo build --release --target x86_64-unknown-linux-gnu
```

Or if cross-compilation is complex, build on the server directly.

- [ ] **Step 2: Build frontend**

```bash
cd tallow-search/web
npm run build
```

- [ ] **Step 3: Commit**

---

## Task 5: Deploy to Hetzner

- [ ] **Step 1: Create directory structure on server**

```bash
ssh root@204.168.219.219 "
  mkdir -p /opt/tallow-search/bin
  mkdir -p /opt/tallow-search/web
  mkdir -p /opt/tallow-search/data/exports
  mkdir -p /etc/tallow-search
  useradd -r -s /bin/false tallow-search || true
  chown -R tallow-search:tallow-search /opt/tallow-search
"
```

- [ ] **Step 2: Copy artifacts via rsync**

```bash
# API binary
rsync -avz target/x86_64-unknown-linux-gnu/release/tallow-search-api root@204.168.219.219:/opt/tallow-search/bin/

# Frontend
rsync -avz tallow-search/web/dist/ root@204.168.219.219:/opt/tallow-search/web/
```

- [ ] **Step 3: Create systemd service**

```bash
ssh root@204.168.219.219 "cat > /etc/systemd/system/tallow-search-api.service << 'EOF'
[Unit]
Description=Tallow Search API
After=network.target postgresql.service

[Service]
Type=simple
User=tallow-search
ExecStart=/opt/tallow-search/bin/tallow-search-api
WorkingDirectory=/opt/tallow-search
EnvironmentFile=/etc/tallow-search/api.env
Restart=always
RestartSec=5

# Security hardening
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true
ReadWritePaths=/opt/tallow-search/data

[Install]
WantedBy=multi-user.target
EOF

systemctl daemon-reload
systemctl enable tallow-search-api
systemctl start tallow-search-api
"
```

- [ ] **Step 4: Add Caddy site block**

```bash
ssh root@204.168.219.219 "cat >> /etc/caddy/Caddyfile << 'EOF'

search.tallow-lang.org {
    # Frontend static files
    root * /opt/tallow-search/web
    file_server

    # API proxy
    handle /api/* {
        reverse_proxy localhost:3001
    }

    # SSE proxy (disable buffering)
    handle /api/v1/sse/* {
        reverse_proxy localhost:3001 {
            flush_interval -1
        }
    }

    # SPA fallback for SSR pages
    handle /jobs/* {
        reverse_proxy localhost:3001
    }

    encode gzip
}
EOF

systemctl reload caddy
"
```

- [ ] **Step 5: Verify deployment**

```bash
curl https://search.tallow-lang.org/api/v1/health
curl https://search.tallow-lang.org/api/v1/presets
```

- [ ] **Step 6: Commit deploy scripts**

---

## Task 6: End-to-End Smoke Test

- [ ] **Step 1: Register a user**

```bash
curl -X POST https://search.tallow-lang.org/api/v1/auth/register \
  -H "Content-Type: application/json" \
  -d '{"username": "aamir"}'
# Save the token
```

- [ ] **Step 2: Create a scrape job**

```bash
curl -X POST https://search.tallow-lang.org/api/v1/jobs \
  -H "Authorization: Bearer TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"urls": ["https://www.target.com/c/grocery/-/N-5xt1a"], "rate_limit": 1, "level": "L1Scout"}'
```

- [ ] **Step 3: Start the job**

```bash
curl -X POST https://search.tallow-lang.org/api/v1/jobs/JOB_ID/start \
  -H "Authorization: Bearer TOKEN"
```

- [ ] **Step 4: Monitor SSE progress**

```bash
curl -N https://search.tallow-lang.org/api/v1/sse/jobs/JOB_ID
```

- [ ] **Step 5: Check results**

```bash
curl https://search.tallow-lang.org/api/v1/jobs/JOB_ID/results \
  -H "Authorization: Bearer TOKEN"
```

- [ ] **Step 6: Export as CSV**

```bash
curl -X POST https://search.tallow-lang.org/api/v1/jobs/JOB_ID/export \
  -H "Authorization: Bearer TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"format": "csv"}'
```

- [ ] **Step 7: Search for scraped data**

```bash
curl "https://search.tallow-lang.org/api/v1/search?q=chicken"
```

- [ ] **Step 8: Open frontend in browser and verify all pages**

---

## Summary

| Task | What It Does |
|------|-------------|
| 1 | Wire tallow engine (stealth, vendor detection, extraction, crypto) into job runner |
| 2 | Add Meilisearch for instant search (replaces Postgres ILIKE) |
| 3 | Create Postgres database on Hetzner |
| 4 | Build release binaries (API + frontend) |
| 5 | Deploy to Hetzner (systemd + Caddy + rsync) |
| 6 | End-to-end smoke test (register → create job → scrape → search → export) |
